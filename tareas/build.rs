fn main() {
    let manifiesto = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("app.manifest");
    println!("cargo:rerun-if-changed={}", manifiesto.display());
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    // El nivel de permisos va en el manifiesto: que el enlazador no agregue el suyo.
    println!("cargo:rustc-link-arg-bins=/MANIFESTUAC:NO");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifiesto.display());
    // Icono y descripción del ejecutable.
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-changed=app.rc");
    embed_resource::compile("app.rc", embed_resource::NONE).manifest_optional().unwrap();
}
