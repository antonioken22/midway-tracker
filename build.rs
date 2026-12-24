fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
        let res_obj = format!("{out_dir}/app_icon.o");
        let status = std::process::Command::new("windres")
            .args(["assets/app.rc", "-O", "coff", "-o", &res_obj])
            .status()
            .expect("failed to execute windres");
        assert!(status.success(), "windres failed");
        println!("cargo:rustc-link-arg={res_obj}");
        println!("cargo:rerun-if-changed=assets/app.rc");
        println!("cargo:rerun-if-changed=assets/app_icon.ico");
    }
}
