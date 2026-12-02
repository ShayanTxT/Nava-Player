fn main() {
    println!("cargo:rerun-if-changed=nava.ico");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=build.rs");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("nava.ico");
        res.set_manifest_file("app.manifest");
        res.set("ProductName", "Nava Player");
        res.set("FileDescription", "Nava Player — Ultra-lightweight Offline Music Player");
        res.set("CompanyName", "Nava");
        res.set("InternalName", "Nava");
        res.set("OriginalFilename", "Nava.exe");
        res.set("LegalCopyright", "MIT License");
        res.set("FileVersion", "2.0.0.0");
        res.set("ProductVersion", "2.0.0.0");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource compile skipped: {err}");
        }
    }
}
