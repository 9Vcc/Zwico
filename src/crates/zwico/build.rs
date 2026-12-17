fn main() {
    println!("cargo:rerun-if-changed=../../assets/windows/zwico.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/windows/zwico.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon(icon);
        res.set("ProductName", "Zwico");
        res.set("FileDescription", "Zwico - Zed file association icon manager");
        res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        res.set("FileVersion", env!("CARGO_PKG_VERSION"));
        res.compile().expect("cannot embed the windows resources");
    }
}
