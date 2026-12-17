use winreg::{enums::*, RegKey};

const CV: &str = r"Software\Microsoft\Windows\CurrentVersion";
const STORE: &str =
    r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Compatibility Assistant\Store";
const MUI: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\Shell\MuiCache";

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

fn setup(path: &str) -> bool {
    let Some(name) = path
        .rsplit_once('\\')
        .and_then(|(_, n)| n.strip_prefix("Fadely-"))
    else {
        return false;
    };
    let Some((version, suffix)) = name.split_once("-x64-Setup") else {
        return false;
    };
    version.split('.').count() == 3
        && version.split('.').all(digits)
        && (suffix == ".exe"
            || suffix
                .strip_prefix(" (")
                .and_then(|s| s.strip_suffix(").exe"))
                .is_some_and(digits))
}

// Windows stores unescaped paths in these strings. Accept only a single
// flat record with the observed exact identity, never a shared list.
fn owned_event(name: &str, value: &str, exe: &str) -> bool {
    if value.matches('{').count() != 1 || value.matches('}').count() != 1 {
        return false;
    }
    if name
        .strip_prefix("ListOfEventDrivenBackedUpApps_")
        .is_some_and(digits)
    {
        return value.starts_with(r#"[{"appId":"Fadely","#)
            && value.ends_with("}]")
            && value.matches("\"appId\"").count() == 1
            && (value.contains(r#""wingetId":"ARP\User\X64\Fadely""#)
                || value.contains(r#""appName":"", "action":"2""#));
    }
    name.strip_prefix("ListOfEventDrivenBackedUpTiles_")
        .is_some_and(digits)
        && value.starts_with(&format!(r#"{{"tileId":"W~{exe}","#))
        && value.ends_with('}')
}

fn prune(key: &RegKey, matches: impl Fn(&str) -> bool) {
    let names: Vec<_> = key
        .enum_values()
        .flatten()
        .map(|(n, _)| n)
        .filter(|n| matches(n))
        .collect();
    for n in names {
        if matches(&n) {
            let _ = key.delete_value(n);
        }
    }
}

pub fn clean(user: &RegKey, dir: &str, link: &str) {
    let exe = format!(r"{dir}\Fadely.exe");
    let un = format!(r"{dir}\Uninstall.exe");
    let writable = KEY_QUERY_VALUE | KEY_SET_VALUE;
    if let Ok(store) = user.open_subkey_with_flags(STORE, writable) {
        prune(&store, |n| {
            n.eq_ignore_ascii_case(&exe) || n.eq_ignore_ascii_case(&un) || setup(n)
        });
    }
    if let Ok(mui) = user.open_subkey_with_flags(MUI, writable) {
        prune(&mui, |n| {
            n.strip_suffix(".FriendlyAppName").is_some_and(setup)
                && mui.get_value::<String, _>(n).as_deref().ok() == Some("Fadely Setup")
        });
    }
    let Ok(cv) = user.open_subkey(CV) else { return };
    // TileProperties mirrors the absolute path as a tree of registry keys.
    let tile_dir = format!(r"Start\TileProperties\W~{dir}");
    if let Ok(tiles) = cv.open_subkey_with_flags(&tile_dir, KEY_READ | KEY_WRITE) {
        for name in ["Fadely.exe", "Uninstall.exe"] {
            let _ = tiles.delete_subkey_all(name);
        }
        if tiles
            .query_info()
            .is_ok_and(|i| i.sub_keys == 0 && i.values == 0)
        {
            drop(tiles);
            let _ = cv.delete_subkey(&tile_dir);
        }
    }
    if let Ok(shc) = cv.open_subkey_with_flags(r"UFH\SHC", writable) {
        prune(&shc, |n| {
            digits(n)
                && shc.get_value::<Vec<String>, _>(n).is_ok_and(|v| {
                    v.len() == 2
                        && v[0].eq_ignore_ascii_case(link)
                        && v[1].eq_ignore_ascii_case(&exe)
                })
        });
    }
    if let Ok(backup) = cv.open_subkey_with_flags("AppListBackup", KEY_READ | KEY_WRITE) {
        let names: Vec<_> = backup.enum_keys().flatten().collect();
        for n in names {
            let Ok(k) = backup.open_subkey_with_flags(&n, writable) else {
                continue;
            };
            if k.get_value::<String, _>(&n)
                .is_ok_and(|v| owned_event(&n, &v, &exe))
                && k.delete_value(&n).is_ok()
                && k.enum_values().next().is_none()
            {
                drop(k);
                let _ = backup.delete_subkey(n);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn isolated_uninstall() {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let path = format!(
        r"Software\FadelyTest-{:?}",
        windows::core::GUID::new().unwrap()
    );
    let (root, _) = user.create_subkey(&path).unwrap();
    let dir = r"C:\Programs\Fadely";
    let exe = r"C:\Programs\Fadely\Fadely.exe";
    let link = r"C:\Start\Fadely.lnk";
    let (cv, _) = root.create_subkey(CV).unwrap();
    let tile_dir = format!(r"Start\TileProperties\W~{dir}");
    let (tiles, _) = cv.create_subkey(&tile_dir).unwrap();
    tiles.create_subkey(r"Fadely.exe\Properties").unwrap();
    tiles.create_subkey("Other.exe").unwrap();
    clean(&root, dir, link);
    let remaining = tiles.enum_keys().flatten().collect::<Vec<_>>();
    tiles.delete_subkey("Other.exe").unwrap();
    tiles.set_value("Other", &1u32).unwrap();
    clean(&root, dir, link);
    let preserved = cv.open_subkey(&tile_dir).is_ok();
    tiles.delete_value("Other").unwrap();
    tiles.create_subkey("Uninstall.exe").unwrap();
    drop(tiles);
    let (shc, _) = cv.create_subkey(r"UFH\SHC").unwrap();
    for (name, target) in [("1", exe), ("2", exe), ("3", r"D:\Dev\Fadely.exe")] {
        shc.set_value(name, &vec![link.to_string(), target.to_string()])
            .unwrap();
    }
    let (backup, _) = cv.create_subkey("AppListBackup").unwrap();
    let single = r#"[{"appId":"Fadely", "appName":"", "action":"2"}]"#;
    let mixed = r#"[{"appId":"Fadely", "appName":"", "action":"2"},{"appId":"Other"}]"#;
    for (i, v) in [single, mixed].iter().enumerate() {
        let n = format!("ListOfEventDrivenBackedUpApps_{i}");
        backup
            .create_subkey(&n)
            .unwrap()
            .0
            .set_value(&n, v)
            .unwrap();
    }
    let (store, _) = root.create_subkey(STORE).unwrap();
    for n in [
        exe,
        r"D:\Dev\Fadely.exe",
        r"C:\Downloads\Fadely-1.2.3-x64-Setup (1).exe",
        r"C:\Downloads\Fadely-1.2.3-x64-Setup-other.exe",
    ] {
        store.set_value(n, &1u32).unwrap();
    }
    clean(&root, dir, link);
    clean(&root, dir, link);
    let left = shc.enum_values().flatten().map(|v| v.0).collect::<Vec<_>>();
    let events = backup.enum_keys().flatten().collect::<Vec<_>>();
    let count = store.enum_values().count();
    let removed = cv
        .open_subkey(&tile_dir)
        .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    user.delete_subkey_all(&path).unwrap();
    assert_eq!(remaining, ["Other.exe"]);
    assert!(preserved && removed);
    assert_eq!(left, ["3"]);
    assert_eq!(events, ["ListOfEventDrivenBackedUpApps_1"]);
    assert_eq!(count, 2);
}
