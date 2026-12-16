use std::{env, path::PathBuf, process::Command};
fn main() {
    for f in ["assets/Fadely.ico", "assets/application.rc"] {
        println!("cargo:rerun-if-changed={f}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let res = out.join("app.res");
    let obj = out.join("app.o");
    let gnu = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu";
    let rc = Command::new("rc.exe")
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("assets/application.rc")
        .status();
    let input = match rc {
        Ok(status) => {
            assert!(status.success());
            res
        }
        Err(_) if gnu => PathBuf::from("assets/application.rc"),
        Err(e) => panic!("Windows SDK rc.exe: {e}"),
    };
    let result = if gnu {
        assert!(Command::new("windres")
            .arg(input)
            .args(["-O", "coff", "-o"])
            .arg(&obj)
            .status()
            .unwrap()
            .success());
        obj
    } else {
        input
    };
    println!("cargo:rustc-link-arg={}", result.display());
}
