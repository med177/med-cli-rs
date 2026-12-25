# Plan: Kod Editörü Dosya Önizleme (Markdown, HTML, SVG, Görsel, PDF)

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-26
- **Dal / Commit:** `main`
- **Etkilenen Alanlar:** `Cargo.toml`, `src/tools/editor_preview.rs`, `src/tools/mod.rs`, `src/lib.rs`, `crates/zez-gui/src/{main,locales,editor_view,editor_actions,editor_preview_ui}.rs`

## Amaç
Kod editöründe `.md`, `.html`, `.svg` gibi dosyalar açıldığında üst sağda beliren bir önizleme tuşuyla (tekil veya yan yana canlı önizleme) zengin görünüm sunmak; ayrıca görsel (`.png`, `.jpg`, `.webp`, `.gif`, `.bmp`, `.ico` vb.) ve `.pdf` dosyalarını ikili dosya hatası vermeden doğrudan editör içinde temiz, yakınlaştırmalı ve sayfalı olarak görüntülemek.

## Kapsam
- **Dahil:**
  - Çekirdekte `src/tools/editor_preview.rs`: önizleme türü algılama (`Markdown`, `Html`, `Svg`, `Image`, `Pdf`), PDF meta bilgisi, tek sayfa metin çıkarma (`lopdf`) ve Windows yerel WinRT `Windows.Data.Pdf` ile PDF sayfa görseli (PNG) oluşturma, yerel dosya/uygulama ile açma yardımcısı.
  - Editör breadcrumb/başlık çubuğunun sağ tarafında dosya türüne göre beliren kontroller:
    - Markdown / HTML / SVG: `Önizle` / `Düzenle` ve `Yan Yana` (canlı güncellenen split önizleme); HTML için ek `Tarayıcıda Aç`.
    - Görsel: boyut/format bilgisi, yakınlaştırma (`-`, `%`, `+`, `Sığdır`), EXIF bilgisi paneli, `Dışarıda Aç`.
    - PDF: sayfa gezinme (`◀`, `1 / N`, `▶`), yakınlaştırma (`-`, `%`, `+`), `Sayfa` / `Metin` görünümü, `Dışarıda Aç`.
  - Markdown ve HTML önizlemelerinde yerel göreli görsel yollarını dosya klasörüne göre çözümleme ve dış bağlantıları tarayıcıda / göreli dosyaları editörde açma.
  - İkili önizleme sekmelerinde kaydetme/formatlama/EOL/encoding/go-to-line/LSP koruma kontrolleri ve uygun durum çubuğu bilgileri.
  - TUR/ENG yerelleştirme anahtarları (`locales.rs`).
- **Hariç:**
  - HTML için tam gömülü WebView motoru (Chromium/WebView2) — `gpui-kit` yerleşik `TextView::html` kullanılır ve tam CSS/JS için tek tıkla varsayılan tarayıcıda açma sunulur.
  - PDF düzenleme / anotasyon / şifre sorma diyaloğu.

## Adımlar
- [x] 1. Mevcut editör yapısı ve `gpui-kit` / `windows` API yeteneklerini incele.
- [x] 2. `src/tools/editor_preview.rs` çekirdek modülünü oluştur ve `src/tools/mod.rs`, `src/lib.rs`, `Cargo.toml` dosyalarına bağla.
- [x] 3. `crates/zez-gui/src/editor_preview_ui.rs` modülünü oluştur (Markdown, HTML, SVG, Görsel ve PDF görünümleri + üst sağ araç çubuğu kontrolleri).
- [x] 4. `editor_view.rs`, `editor_actions.rs`, `main.rs` ve `locales.rs` dosyalarını entegre et.
- [x] 5. `cargo check --workspace`, `cargo test -p zez`, `cargo test -p zez-gui`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo fmt --check` doğrula ve canlı GUI smoke-test yap.
- [x] 6. Planı kapat, `wiki/log.md` ve `wiki/index.md` dosyalarını güncelle.

## Kararlar & Notlar
- PDF sayfa görselleştirme için ek harici binary veya DLL paketlemek yerine Windows 10/11 yerleşik `Windows.Data.Pdf` WinRT API'si (`windows` 0.62.2, `Cargo.lock` içinde zaten mevcut) seçildi; platform dışı ortamlarda net Türkçe mesaj ve `lopdf` tabanlı metin görünümü sunulur.
- `RenderImage` piksel düzeni GPUI'de BGRA olduğundan PNG çözülürken `R` ve `B` kanalları değiştirilir.
- Önizleme butonları yatay kaydırılan sekme çubuğuna değil, tam genişlikli breadcrumb/başlık çubuğunun sağ ucuna yerleştirildi; böylece sekmeler kalabalık olsa bile her zaman üst sağda görünür kalır.

## Doğrulama
- [x] `cargo check --workspace` (0 hata, 0 uyarı)
- [x] `cargo test -p zez` (51 unit + 8 cli_integration + 8 editor_core + 10 roadmap_core = 77/77, Windows `Windows.Data.Pdf` gerçek PNG uçtan uca testi dahil)
- [x] `cargo test -p zez-gui` (3/3, tüm `locales.rs` anahtarları doğrulandı)
- [x] `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı)
- [x] `cargo fmt --check` (0 fark)
- [x] Canlı GUI kontrolü (`smoke_test.ps1` ile `zez → AGENTS.md → Preview / Side by Side` ve `Edit` butonu doğrulandı; `EXITED=False`, `ERR_LEN=0`)

## Sonuç
Kod editöründe Markdown, HTML, SVG, görsel ve PDF dosyaları için üst sağda beliren bağlamsal önizleme araç çubuğu ve yerleşik görüntüleyiciler eklendi. Özet kayıt [../log.md](../log.md) dosyasına işlendi.
