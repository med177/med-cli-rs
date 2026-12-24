# Plan: `plugin init-wasm` Şablonu ve `pipe --workflow` İş Akışı Dosyası Desteği

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-24
- **Dal / Commit:** `main` (devam eden çalışma)
- **Etkilenen Alanlar:** `src/tools/plugins_extra.rs`, `src/tools/pipeline.rs`, `src/lib.rs`, `src/cli/plugin.rs`, `src/cli/pipe.rs`, `tests/roadmap_core.rs`, `tests/cli_integration.rs`

## Amaç
`wiki/backlog.md` içindeki iki yeni özellik maddesini eklemek:
1. `zez plugin init-wasm`: `wasmi` sandbox'ında doğrudan çalıştırılabilen örnek bir `.wasm` eklenti şablonu (`plugin.json`, `plugin.wasm`, `README.md`) üretmek.
2. `zez pipe --workflow <dosya.json|dosya.yaml>`: JSON/YAML dosyasında tanımlı iş akışı adımlarını (ve opsiyonel başlangıç girdisini) yükleyip çalıştırmak.

## Adımlar
- [x] 1. `src/tools/plugins_extra.rs` içine `create_sample_wasm_plugin` ekle (dış bağımlılık gerektirmeyen hazır minimal ikili `.wasm` baytları + `plugin.json` + `README.md`).
- [x] 2. `src/tools/pipeline.rs` içine `WorkflowSpec`, `load_workflow_file` (JSON ve YAML destekli) ekle.
- [x] 3. `src/lib.rs` dışa aktarımlarını güncelle.
- [x] 4. `src/cli/plugin.rs` içine `InitWasm`, `src/cli/pipe.rs` içine `--workflow` (`-w`) ekle.
- [x] 5. Çekirdek ve CLI entegrasyon testlerini ekle (`tests/roadmap_core.rs`, `tests/cli_integration.rs`).
- [x] 6. `cargo fmt --check`, `cargo test -p zez`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo check --workspace` ve wiki link kontrolü çalıştır.
- [x] 7. Wiki (`log.md`, `backlog.md`, `tools/plugins.md`, `tools/devtools.md`, `index.md`, bu plan) güncellemesi ve commit/push.

## Kararlar & Notlar
- `create_sample_wasm_plugin` üretimde `wat` dev-dependency'sine ihtiyaç duymaz; `add(i32, i32) -> i32` ve `run(i32, i32) -> i32` dışa aktaran sabit geçerli WASM baytları yazar ve mevcut `run_wasm_plugin` ile anında çalışır.
- `WorkflowSpec` JSON ve YAML (uzantıya göre `.yaml`/`.yml` veya JSON) destekler; CLI'dan verilen `input`/`--file` varsa dosyadaki `input` alanını ezer.

## Doğrulama
- [x] `cargo fmt --check` → 0 fark.
- [x] `cargo test -p zez` → 49/49 geçti (31 birim + 8 CLI entegrasyon + 10 çekirdek).
- [x] `cargo clippy -p zez --all-targets -- -D warnings` → 0 hata, 0 uyarı.
- [x] `cargo check --workspace` → 0 hata, 0 uyarı.

## Sonuç
İki özellik de tamamlandı; özet kayıt [log.md](../log.md) içine eklendi.
