use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo::rerun-if-env-changed=FENNEC_BRAND_KIT");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("tray.ico");
    if let Some(archive) = env::var_os("FENNEC_BRAND_KIT") {
        let script = "../../packaging/icon.mjs";
        println!("cargo::rerun-if-changed={}", archive.display());
        println!("cargo::rerun-if-changed={script}");
        println!("cargo::rerun-if-changed=../../../../scripts/brand.mjs");
        println!("cargo::rerun-if-changed=../../../../assets/brand/kit.json");
        let status = Command::new("node")
            .arg(script)
            .arg(output)
            .status()
            .expect("run Node to verify the Overlays icon");
        assert!(status.success(), "could not prepare the Overlays icon");
    } else {
        // Public CI and contributors without the private kit can still run the app.
        let snapshot = "../../assets/brand/favicon.ico";
        println!("cargo::rerun-if-changed={snapshot}");
        std::fs::copy(snapshot, output).expect("copy the snapshot icon");
    }
}
