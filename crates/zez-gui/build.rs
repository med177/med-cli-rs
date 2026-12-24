fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app-icon.ico");

    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let result =
                embed_resource::compile("assets/app.rc", embed_resource::NONE).manifest_optional();
            if let Err(err) = result {
                println!("cargo:warning=Uygulama ikonu gömülemedi: {err}");
            }
            // GPUI debug derlemelerinde Windows'un 1 MB varsayılan main-thread stack'i
            // yetersiz kalabilir; Linux/macOS ile uyumlu olacak şekilde 8 MB ayır.
            let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
            if target_env == "msvc" {
                println!("cargo:rustc-link-arg-bins=/STACK:8388608");
            } else {
                println!("cargo:rustc-link-arg-bins=-Wl,--stack,8388608");
            }
        }
    }
}
