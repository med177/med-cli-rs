fn main() {
    println!("cargo:rerun-if-changed=assets/cli.rc");
    println!("cargo:rerun-if-changed=assets/cli-icon.ico");

    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let result =
                embed_resource::compile_for("assets/cli.rc", ["zez"], embed_resource::NONE)
                    .manifest_optional();
            if let Err(err) = result {
                println!("cargo:warning=CLI uygulama ikonu gömülemedi: {err}");
            }
        }
    }
}
