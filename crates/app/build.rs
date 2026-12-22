//! Donne son icône à `studio.exe`.

fn main() {
    println!("cargo:rerun-if-changed=icone/studio.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("icone/studio.ico").set("ProductName", "Studio").set("FileDescription", "Studio");
        r.compile().expect("icône");
    }
}
