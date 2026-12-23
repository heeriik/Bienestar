// Mete en el .exe el icono, la version y el manifiesto (escalado y controles modernos).
fn main() {
    println!("cargo:rerun-if-changed=recursos");
    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("recursos/Bienestar.ico");
    r.set_manifest_file("recursos/Bienestar.manifest");
    r.set("ProductName", "Bienestar");
    r.set("FileDescription", "Bienestar");
    if let Err(e) = r.compile() {
        panic!("no se pudieron compilar los recursos: {e}");
    }
}
