fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=../rust-explorer/app.manifest");
    println!("cargo:rerun-if-changed=../wintools/icons/player.ico");
    embed_resource::compile("app.rc", embed_resource::NONE).manifest_required().unwrap();
}
