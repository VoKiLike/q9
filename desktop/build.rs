fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=../assets/Q9.ico");
    println!("cargo:rerun-if-changed=q9.rc");
    embed_resource::compile_for("host.rc", ["Q9"], embed_resource::NONE)
        .manifest_required()
        .unwrap();
    embed_resource::compile("q9.rc", embed_resource::NONE)
        .manifest_required()
        .expect("Windows application resources");
}
