# Plan: Sayfa Bazlı `RoadmapState` ve Tüm Formları Kapsayan Ön Ayarlar (`presets`)

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-24
- **Dal / Commit:** `main` (devam eden çalışma)
- **Etkilenen Alanlar:** `crates/zez-gui/src/forms_roadmap.rs`, `crates/zez-gui/src/app_actions.rs`, `crates/zez-gui/src/ui_header.rs`, `crates/zez-gui/src/presets.rs` (yeni modül), `crates/zez-gui/src/main.rs`, `Cargo.toml`, `crates/zez-gui/Cargo.toml`

## Amaç
`wiki/backlog.md` içindeki son teknik borçları kapatmak:
1. 21 yeni `roadmap` sayfasının birbirinin alan değerlerini ezmesini engellemek (sayfa bazlı `HashMap<Page, RoadmapPageData>`).
2. Ön ayar (`presets`) kaydet/yükle özelliğini yeni formlarla sınırlı bırakmayıp tüm mevcut `Request`, `Hash`, `Vector*`, Ağ/Dosya/Geliştirici formlarını kapsayacak şekilde genişletmek.
3. Sürüm hazırlığını `0.2.0`'a güncelleyip `release` profil doğrulaması için hazır hâle getirmek (`v0.2.0` etiketi push işlemi kullanıcı onayına bırakılacak).

## Adımlar
- [x] 1. `forms_roadmap.rs` içine `RoadmapPageData` ve `save_page` / `load_page` ekle; `app_actions.rs` içindeki `switch_page` geçişine bağla.
- [x] 2. `crates/zez-gui/src/presets.rs` modülünü oluştur (`snapshot_page_preset`, `apply_page_preset` — tüm formları kapsar) ve `ui_header.rs` içine bağla.
- [x] 3. `Cargo.toml` ve `crates/zez-gui/Cargo.toml` sürümlerini `0.2.0` yap.
- [x] 4. `cargo fmt --check`, `cargo check --workspace`, `cargo build -p zez-gui`, `cargo test -p zez`, `cargo clippy -p zez --all-targets -- -D warnings` ve wiki link kontrolü çalıştır.
- [x] 5. Wiki sayfalarını güncelle ve commit/push yap.

## Kararlar & Notlar
- 21×9 = 189 ayrı `Entity` oluşturmak yerine aktif sayfanın alanlarını `switch_page` sırasında `HashMap<Page, RoadmapPageData>` içine kaydet/yükle yaklaşımı seçildi; bellek tüketimi düşük, her sayfa %100 izole.
- `presets.rs` API anahtarlarını (`vec_qdrant_key`, `vec_embed_key`, `vec_chat_key`, `rm_password`) güvenlik gereği **asla** ön ayara yazmaz.

## Doğrulama
- [x] `cargo fmt --check` → 0 fark.
- [x] `cargo check --workspace` → 0 hata, 0 uyarı.
- [x] `cargo build -p zez-gui` → 0 hata, 0 uyarı.
- [x] `cargo test -p zez` → 49/49 geçti (31 birim + 8 CLI entegrasyon + 10 çekirdek).
- [x] `cargo clippy -p zez --all-targets -- -D warnings` → 0 hata, 0 uyarı.

## Sonuç
Backlog teknik borçları kapatıldı; sürüm `0.2.0` olarak hazırlandı. Özet kayıt [log.md](../log.md) içine eklendi.
