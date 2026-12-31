fn main() {
    println!("cargo:rerun-if-changed=assets/ferratune.ico");
    // CARGO_CFG_TARGET_OS is the real target; cfg(windows) in a build
    // script describes the host, which breaks cross-compiling from Linux.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let icon = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("assets/ferratune.ico");
    let host_is_windows = std::env::var("HOST")
        .map(|h| h.contains("windows"))
        .unwrap_or(false);
    if host_is_windows {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(&icon.to_string_lossy());
        res.set("ProductName", "FerraTune");
        res.set("FileDescription", "FerraTune");
        res.compile().expect("embed Windows resources");
    } else {
        // Cross-compiling: compile the .rc with llvm-rc and hand the
        // resulting .res to the linker directly.
        let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let rc = out_dir.join("ferratune.rc");
        let res = out_dir.join("ferratune.res");
        std::fs::write(
            &rc,
            format!(
                "1 ICON \"{}\"\n1 VERSIONINFO\nFILEVERSION 0,1,0,0\nPRODUCTVERSION 0,1,0,0\nBEGIN\n  BLOCK \"StringFileInfo\"\n  BEGIN\n    BLOCK \"040904b0\"\n    BEGIN\n      VALUE \"FileDescription\", \"FerraTune\"\n      VALUE \"ProductName\", \"FerraTune\"\n    END\n  END\n  BLOCK \"VarFileInfo\"\n  BEGIN\n    VALUE \"Translation\", 0x409, 1200\n  END\nEND\n",
                icon.display()
            ),
        )
        .expect("write rc file");
        let llvm_rc = ["llvm-rc", "llvm-rc-23", "/usr/lib/llvm-23/bin/llvm-rc"]
            .into_iter()
            .find(|c| {
                std::process::Command::new(c)
                    .arg("--version")
                    .output()
                    .is_ok()
            })
            .expect("llvm-rc not found (install llvm to cross-compile)");
        let status = std::process::Command::new(llvm_rc)
            .arg(format!("/fo{}", res.display()))
            .arg(&rc)
            .status()
            .expect("run llvm-rc (install llvm to cross-compile)");
        assert!(status.success(), "llvm-rc failed");
        println!("cargo:rustc-link-arg={}", res.display());
    }
}
