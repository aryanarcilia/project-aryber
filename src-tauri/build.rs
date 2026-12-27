use std::{env, path::PathBuf, process::Command};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "macos" {
        println!("cargo:rerun-if-changed=native");
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        let target = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
            "aarch64" => "arm64-apple-macosx11.0",
            _ => "x86_64-apple-macosx10.15",
        };
        let mut swift = Command::new("xcrun");
        swift.args([
            "swiftc",
            "-swift-version",
            "5",
            "-emit-library",
            "-static",
            "-O",
            "-module-name",
            "AryberHardware",
            "-target",
            target,
        ]);
        for dir in ["native", "native/SMCKit"] {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().is_some_and(|s| s == "swift") {
                    swift.arg(path);
                }
            }
        }
        assert!(swift
            .arg("-o")
            .arg(out.join("libAryberHardware.a"))
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-search=native={}", out.display());
        println!("cargo:rustc-link-search=native=/usr/lib/swift");
        let tools = Command::new("xcrun")
            .args(["--find", "swiftc"])
            .output()
            .unwrap();
        let bin = PathBuf::from(String::from_utf8(tools.stdout).unwrap().trim());
        println!(
            "cargo:rustc-link-search=native={}",
            bin.parent().unwrap().join("../lib/swift/macosx").display()
        );
        println!("cargo:rustc-link-lib=static=AryberHardware");
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    tauri_build::build()
}
