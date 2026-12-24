# Eklenti Sistemi & WASM Sandbox

**Kaynaklar:** `src/tools/{plugins,plugins_extra}.rs` | **Şema:** `schemas/plugin.schema.json` | **CLI:** `src/cli/plugin.rs` | **GUI:** `forms_plugins.rs`.

## Komutlar
- `plugin list` / `dir` / `info <id>` / `init-sample` / `init-wasm [--dir <yol>]`
- `plugin install <git-url> [--dir <yol>]` — Git deposundan eklenti kurar veya günceller.
- `plugin validate <plugin.json>` — Şema kurallarına göre doğrulama raporu üretir.
- `plugin run <id> [--allow-perms <izinler>] -- ...` — Manifest izinlerini denetler; `runtime: "wasm"` ise sandbox'ta çalıştırır.
- `plugin run-wasm <dosya.wasm> [--func run] [--fuel 100000] [arg...]` — Doğrudan `wasmi` sandbox çalıştırma.

## Güvenlik Modeli
- Tanımlı izinler: `network`, `fs_read`, `fs_write`, `exec`.
- WASM çalıştırıcı yakıt (`fuel`) sınırlıdır; ağ ve dosya sistemi erişimi vermez.

İlgili karar: [0003-wasm-sandbox-and-plugin-permissions.md](../decisions/0003-wasm-sandbox-and-plugin-permissions.md)
