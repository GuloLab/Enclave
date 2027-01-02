fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../../src/Enclave/UI/enclave.ico");
        res.set_manifest_file("../../../src/Enclave/app.manifest");
        res.set("ProductName", "Enclave");
        res.set(
            "FileDescription",
            "Enclave — Organisateur de bureau Windows",
        );
        res.set("FileVersion", "0.2.0.0");
        res.set("ProductVersion", "0.2.0.0");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winresource failed: {e}");
        }
    }
}
