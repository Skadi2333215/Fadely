$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    # Prefer this workspace's isolated toolchain when present.
    if(Test-Path '.lab/cargo/bin/cargo.exe'){
        $env:RUSTUP_HOME="$PWD\.lab\rustup"
        $env:CARGO_HOME="$PWD\.lab\cargo"
        $env:Path="$env:CARGO_HOME\bin;$env:Path"
        $rustBin="$(rustc --print sysroot)\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained"
        $env:Path="$PWD\.lab\sdk\bin\10.0.26100.0\x64;$PWD\.lab\ucrt64\bin;$rustBin;$PWD\.lab\nsis\Bin;$env:Path"
    }
    cargo test --locked
    if($LASTEXITCODE){throw 'Tests failed'}
    cargo build --release --locked
    if($LASTEXITCODE){throw 'Build failed'}
    New-Item -ItemType Directory -Force dist | Out-Null
    makensis.exe /INPUTCHARSET UTF8 /V2 installer.nsi
    if($LASTEXITCODE){throw 'Packaging failed'}
    Get-FileHash dist/Fadely-1.2.0-x64-Setup.exe
} finally { Pop-Location }


