fn main() {
    println!("cargo:rerun-if-changed=assets/muscx.rc");
    println!("cargo:rerun-if-changed=assets/muscx.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/muscx.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Windows resources could not be compiled");
    }
}
