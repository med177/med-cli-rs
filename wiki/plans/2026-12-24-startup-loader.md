# Plan: İlk Açılış Yükleme Ekranı (Startup Loader) ve Arka Plan Başlatma

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-24
- **Dal / Commit:** `main` (devam eden çalışma)
- **Etkilenen Alanlar:** `crates/zez-gui/src/main.rs`, `crates/zez-gui/src/app.rs`, `crates/zez-gui/src/tray.rs`, `crates/zez-gui/src/startup.rs` (yeni modül)

## Amaç
İlk açılışta `tokio::runtime` kurulumu, `load_gui_config()` (disk JSON okuma) ve `discover_plugins()` (eklenti klasörü tarama) işlemlerinin UI thread'ini bloklayarak donma hissi yaratmasını önlemek; pencere açılır açılmaz kullanıcıya **"Sistem hazırlanıyor..."** yükleme ekranı (loader) göstermek ve config yazmalarını (`persist_config`) UI thread'ini bloklamayacak şekilde arka plana almak.

## Adımlar
- [x] 1. `crates/zez-gui/src/startup.rs` oluştur (`StartupData`, `AppShell` view: ilk karede loader ekranını çizer, arka planda config + eklentiler + Tokio runtime yükler, hazır olduğunda `MedCliApp`'e geçer).
- [x] 2. `crates/zez-gui/src/app.rs` içine `MedCliApp::from_startup_data(data, window, cx)` ekle (`new` çağrısı da onu kullanır) ve `persist_config` disk yazmasını arka plan `spawn_blocking` görevine taşı.
- [x] 3. `crates/zez-gui/src/main.rs` ve `crates/zez-gui/src/tray.rs` bağlantısını `AppShell` ile uyumlu hâle getir (`Ctrl+Alt+Z` ve tepsi menüsü `MedCliApp` hazır olduğunda çalışsın).
- [x] 4. `cargo fmt --check`, `cargo check --workspace`, `cargo build -p zez-gui`, `cargo test -p zez` ve wiki link kontrolü çalıştır.
- [x] 5. Wiki sayfalarını güncelle ve commit/push yap.

## Kararlar & Notlar
- `AppShell` ilk açılışta yalnızca ikon, başlık, durum mesajı ve sade bir yükleme göstergesi çizer — hiçbir disk G/Ç'si ilk `render()`'dan önce yapılmaz.
- `persist_config` JSON serileştirmesini ana thread'de yapıp dosya yazmasını `runtime.spawn_blocking` ile diske gönderir; UI hiçbir zaman JSON yazması sırasında donmaz.

## Doğrulama
- [x] `cargo fmt --check` → 0 fark.
- [x] `cargo check --workspace` → 0 hata, 0 uyarı.
- [x] `cargo build -p zez-gui` → 0 hata, 0 uyarı.
- [x] Wiki kırık link kontrolü → 0 kırık link.

## Sonuç
İlk açılışta `AppShell` yükleme ekranı (ikon + `Spinner` + `Progress` + aşama metni) anında çiziliyor; config okuma, eklenti tarama, Tokio runtime ve sonraki JSON yazmaları UI thread'ini bloklamıyor. Özet kayıt [log.md](../log.md) içine eklendi.
