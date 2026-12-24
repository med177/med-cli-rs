# Plan: `forms_vector.rs` Bölünmesi, Tray i18n (`TUR`/`ENG`) ve Wiki Link CI Kontrolü

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-24
- **Dal / Commit:** `main` (devam eden çalışma)
- **Etkilenen Alanlar:** `AGENTS.md`, `crates/zez-gui/src/forms_vector*.rs`, `crates/zez-gui/src/tray.rs`, `crates/zez-gui/src/app_actions.rs`, `crates/zez-gui/src/main.rs`, `.github/workflows/ci.yml`

## Amaç
`AGENTS.md` dosyasını AI agent verimliliği için İngilizceye çevirdikten sonra `wiki/backlog.md` içindeki sıradaki bakım maddelerini kapatmak:
1. ~2.100 satırlık `crates/zez-gui/src/forms_vector.rs` dosyasını okunabilir 3+ modüle bölmek.
2. `crates/zez-gui/src/tray.rs` menü metinlerini `Lang` (`TUR`/`ENG`) ayarına göre canlı güncellemek.
3. `.github/workflows/ci.yml` içine `wiki/` kırık göreli Markdown linklerini yakalayan hafif Python kontrol adımı eklemek.

## Adımlar
- [x] 1. `AGENTS.md` içeriğini İngilizceye çevir (kullanıcıya dönük çıktı/yorum kuralı Türkçe kalacak).
- [x] 2. `forms_vector.rs` dosyasını mantıksal parçalara böl (`forms_vector.rs` ortak yardımcılar + yönetim, `forms_vector_chat.rs` sohbet, `forms_vector_ingest.rs` ingest).
- [x] 3. `tray.rs` içine `TrayMenuItems` / dil güncellemesi (`set_language` çağrısında güncellensin) ekle.
- [x] 4. `.github/workflows/ci.yml` içine wiki link doğrulama adımı ekle.
- [x] 5. `cargo fmt --check`, `cargo check --workspace`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo test -p zez` ve wiki link kontrolü çalıştır.
- [x] 6. Wiki sayfalarını güncelle ve commit/push yap.

## Doğrulama
- [x] `cargo fmt --check` → 0 fark.
- [x] `cargo check --workspace` → 0 hata, 0 uyarı.
- [x] `cargo build -p zez-gui` → 0 hata, 0 uyarı.
- [x] Wiki kırık link kontrolü → 0 kırık link.

## Sonuç
`AGENTS.md` İngilizceye çevrildi ve 3 backlog maddesi kapatıldı; özet kayıt [log.md](../log.md) içine eklendi.
