# Plan: Kod Editörü Ctrl+Scroll Zoom ve Orta Tuş Otomatik Kaydırma

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-26
- **Dal / Commit:** `main`
- **Etkilenen Alanlar:** `crates/zez-gui/src/{editor_view,editor_actions,editor_preview_ui,editor_git_ui}.rs`, `wiki/{index,log}.md`

## Amaç
Kod editörünün orta alanındaki açık dosya ve önizleme görünümlerinde (kod, Git diff, Markdown, HTML, SVG, görsel ve PDF) `Ctrl+MouseScroll` ileri/geri ile yakınlaştırma/uzaklaştırma desteği sunmak ve kod ekranında orta fare tuşuna tıklayarak (veya basılı sürükleyerek) hızlı aşağı/yukarı kaydırma için otomatik kaydırma kilidi (auto-scroll lock) eklemek.

## Kapsam
- **Dahil:**
  - `DispatchPhase::Capture` üzerinden orta editör alanında `Ctrl+MouseScroll` yakalama (`ScrollDelta::Lines` ve `ScrollDelta::Pixels` eşik birikimi); split görünümde imlecin bulunduğu panele göre (sol kod / sağ önizleme veya ikinci kod sekmesi) hedefli zoom.
  - Tüm görünümlerde zoom desteği:
    - Kod editörü (`Editor`) ve Git diff görünümü: `font_size` (`10–28px`, kalıcı).
    - Markdown ve HTML önizleme: `preview_zoom` (`50%–250%`, metin ve başlıklar birlikte ölçeklenir, üst sağda `%` sıfırlama düğmesi).
    - SVG önizleme: `image_zoom` tabanlı `Fit` / `%` yakınlaştırma ve kaydırılabilir tuval (`-`, `%`, `+`, `Sığdır`).
    - Görsel görüntüleyici: oransal fare tekeri zoom (`25%–400%`).
    - PDF görüntüleyici: hem sayfa görseli hem metin modunda `pdf.zoom` (`50%–300%`); hızlı kaydırmada anında ölçekleme ve 140ms gecikmeli (debounced) WinRT yüksek çözünürlüklü yeniden render.
  - Orta fare tuşu otomatik kaydırma kilidi (Windows/Chrome hibrit davranış):
    - Hızlı tıkla-bırak → kilidi açar; hareket mesafesine göre pürüzsüz hızlanan kaydırma (ölü bölge + karesel hız eğrisi, ~60 FPS).
    - Basılı tut-sürükle → bırakınca otomatik kapanır.
    - Herhangi bir tıklama, `Escape`, modal açılması veya sekme değişimi kilidi kapatır.
    - Orta alanda görsel çapa göstergesi (`▲ • ▼`) ve `ResizeUpDown` imleci.
    - Hem `EditorState::scroll_by_y_f64` (kod) hem açık `ScrollHandle` (Markdown, HTML, PDF, Görsel, SVG, Diff) ile çalışır; sekme çubuğundaki orta-tıkla-kapat davranışını bozmaz.
- **Hariç:**
  - Sol ağaç paneli, sekme çubuğu veya terminal alanında otomatik kaydırma kilidi.
  - Çekirdek kütüphane (`src/tools/`) veya CLI değişikliği.

## Adımlar
- [x] 1. Planı oluştur ve `wiki/index.md` dosyasına bağla.
- [x] 2. `EditorTab` / `CodeEditorView` içine `preview_zoom`, `ScrollHandle` ve `AutoScrollState` alanlarını ekle.
- [x] 3. `DispatchPhase::Capture` ile `Ctrl+MouseScroll` zoom mantığını tüm görünümlere (kod, diff, md, html, svg, görsel, pdf) bağla.
- [x] 4. Orta tuş otomatik kaydırma kilidi (başlatma, hibrit bırakma, hız döngüsü, iptal ve görsel çapa) ekle.
- [x] 5. `cargo check --workspace`, `cargo test -p zez`, `cargo test -p zez-gui`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo fmt --check` ve canlı GUI kontrolünü çalıştır.
- [x] 6. Planı `tamamlandı` yap, `wiki/log.md` ve `wiki/index.md` kayıtlarını güncelle.

## Kararlar & Notlar
- `gpui-0.3.0`'da `div().on_scroll(...)` bubble aşamasında çalıştığı ve `Editor` (`InputBaseState::on_scroll_wheel`) `modifiers.control` kontrol etmeden `cx.stop_propagation()` çağırdığı için, `canvas` paint aşamasında `window.on_mouse_event::<ScrollEvent>` (`DispatchPhase::Capture`) kullanıldı.
- Aynı orta-alan `canvas` kancası `MouseDownEvent`, `MouseMoveEvent` ve `MouseUpEvent` olaylarını yalnızca `editor_area` sınırları içinde yakaladığından sekme çubuğundaki orta-tıkla-kapat (`ed-tab-wrap-*`) etkilenmez.
- PDF zoom sırasında WinRT render'ı her tekerlek çentiğinde başlatmamak için `pdf.zoom` hemen güncellenir ve `render_gen` token'ı ile 140ms gecikmeli (debounce) yüksek çözünürlüklü render tetiklenir.

## Doğrulama
- [x] `cargo check --workspace` (0 hata, 0 uyarı)
- [x] `cargo test -p zez` (51 unit + 8 cli_integration + 8 editor_core + 10 roadmap_core = 77/77)
- [x] `cargo test -p zez-gui` (3/3)
- [x] `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı)
- [x] `cargo fmt --check` (0 fark)
- [x] Canlı GUI smoke-test + gerçek `Ctrl+MouseScroll` ve orta tuş otomatik kaydırma doğrulaması (`EXITED=False`, `ERR_LEN=0`, `test_code_zoom.png`, `test_autoscroll.png`, `test_md_zoom.png` incelendi ve temizlendi)

## Sonuç
Kod editörünün orta alanında `Ctrl+MouseScroll` ile tüm dosya ve önizleme türlerinde (kod, Git diff, Markdown, HTML, SVG, Görsel, PDF) yakınlaştırma/uzaklaştırma ve orta fare tuşu ile hibrit otomatik kaydırma kilidi (tık-kilit + basılı sürükle, görsel çapa göstergesi, Esc/tıkla iptal) eklendi. Özet kayıt [../log.md](../log.md) dosyasına işlendi.
