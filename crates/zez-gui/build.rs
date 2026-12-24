fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app-icon.ico");

    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let result = embed_resource::compile("assets/app.rc", embed_resource::NONE)
                .manifest_optional();
            if let Err(err) = result {
                println!("cargo:warning=Uygulama ikonu gömülemedi: {err}");
            }
        }
    }
}
