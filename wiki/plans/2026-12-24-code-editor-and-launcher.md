# Plan: Yerleşik Kod Editörü (`tree-sitter`) ve Başlangıç Seçim Ekranı

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-24
- **Dal / Commit:** `main`
- **Etkilenen Alanlar:** `Cargo.toml`, `crates/zez-gui/Cargo.toml`, `src/lib.rs`, `src/tools/{mod,config,editor}.rs`, `crates/zez-gui/src/{startup,editor_view,editor_actions,editor_tree,ui_header,tray,prelude}.rs`, `tests/editor_core.rs`

## Amaç
`zez` içine Notepad++ / Sublime Text düzeyinde temel bir yerleşik kod editörü (dizin ağacı, çoklu sekme, `tree-sitter` sözdizimi renklendirme, düzenleme, kaydetme, yeni dosya/klasör, yeniden adlandırma ve onaylı silme) eklemek. Mevcut 87 araçlı ağaç menülü Araç Kutusu ile Kod Editörünü birbirinden ayrı iki arayüz (mod) olarak kurgulayıp açılışta bir seçim splash ekranı (launcher) sunmak.

## Kapsam
- **Dahil:**
  - Çekirdek dosya/ağaç iş mantığı (`src/tools/editor.rs`): dizin listeleme (`.git`, `target`, `node_modules` gibi gürültüleri atlama), güvenli dosya okuma (UTF-8, boyut sınırı, binary tespiti), atomik kaydetme, yeni dosya/klasör, yeniden adlandırma, silme.
  - `GuiConfig` içinde son açılan editör dizinleri (`recent_editor_dirs`) ve isteğe bağlı son açık mod bilgisi.
  - `gpui-kit` `tree-sitter` desteği ile ayrıntılı sözdizimi renklendirme (Rust, TOML, JSON, YAML, JavaScript, TypeScript/TSX, Python, Go, C/C++, HTML, CSS, SQL, Markdown, Bash, Diff).
  - `AppShell` (`startup.rs`) içinde açılış yükleme ekranının ardından **Seçim Splash Ekranı** (**Araç Kutusu** / **Kod Editörü** + editör için son açılan dizin kısayolları).
  - Bağımsız **Kod Editörü GUI'si** (`CodeEditorView`): sol tarafta dizin ağacı + arama/filtre + dosya işlemleri, üstte açık sekmeler (`*` kaydedilmemiş göstergesi, kapatma, `Ctrl+S` kaydet, `Ctrl+W` sekme kapat), sağda `gpui-kit` `Editor` alanı (satır numaraları, `tree-sitter` renklendirme), altta durum çubuğu (yol, dil, satır/karakter, kodlama, Araç Kutusu'na/Splash'e geçiş).
  - İki arayüz arasında tek tıkla geçiş (**Araç Kutusu ↔ Kod Editörü ↔ Seçim Ekranı**).
  - Çevrimdışı birim testleri ve doğrulama.
- **Hariç (sonraki sürüme bırakılabilir):**
  - LSP / otomatik tamamlama, entegre terminal, Git diff/blame paneli, çoklu pencere, harici formatter/linter eklenti köprüsü.

## Adımlar
- [x] **1. Çekirdek dosya & ağaç modülü (`src/tools/editor.rs`):** Dizin ağacı tarama (`ignore` uyumlu/filtreli), güvenli okuma (boyut sınırı + binary koruması), atomik kaydetme, yeni dosya/klasör, yeniden adlandırma, silme, dil tespiti (uzantı → `tree-sitter` dili) ve `src/lib.rs` re-export'ları. `tests/editor_core.rs` birim testleri.
- [x] **2. Yapılandırma ve `tree-sitter` bağımlılıkları:** `src/tools/config.rs`'e `recent_editor_dirs` (varsayılan boş, geriye dönük uyumlu) eklenmesi; `crates/zez-gui/Cargo.toml`'da `gpui-kit` `tree-sitter` ve seçili dil feature'larının açılması ve derleme doğrulaması.
- [x] **3. Açılış Seçim Splash Ekranı (`startup.rs`):** `AppShell` akışını `Loader → Launcher (Araç Kutusu | Kod Editörü) → Aktif Mod` şeklinde güncellemek; tema/dil uyumunu ve son açılan dizin kısayollarını eklemek.
- [x] **4. Bağımsız Kod Editörü GUI iskeleti (`editor_view.rs`, `editor_tree.rs`):** Sol panelde klasör seçme, daralt/genişlet dizin ağacı ve dosya adı filtresi; üstte çoklu sekme çubuğu; merkezde `gpui-kit` `Editor` (`EditorState`) ve durum çubuğu.
- [x] **5. Editör etkileşimleri & dosya işlemleri (`editor_actions.rs`):** Dosya açma, düzenleme/kirli (`*`) durumu, kaydetme (`Ctrl+S`), sekme kapatma (`Ctrl+W`, kaydedilmemiş uyarı onayı), yeni dosya/klasör oluşturma, yeniden adlandırma ve onaylı silme.
- [x] **6. Modlar arası geçiş, kısayollar ve i18n:** Araç Kutusu başlığından (`ui_header.rs`) Kod Editörü'ne/Launcher'a tek tıkla geçiş; Kod Editörü'nden Araç Kutusu'na/Launcher'a dönüş; TUR/ENG metinler ve `tray` uyumu.
- [x] **7. Doğrulama & wiki kapanışı:** `cargo fmt --check`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo test -p zez`, `cargo check --workspace`, `cargo build -p zez-gui`; planı `tamamlandı` yapma ve `wiki/log.md` güncellemesi.

## Kararlar & Notlar
- `zez plugin` (WASM/exec) yerine yerleşik modül seçildi; dosya sistemi ve GPUI etkileşimleri doğrudan çekirdek + `gpui-kit` üzerinden yürütülür.
- `syntect` yerine `tree-sitter` seçildi; `gpui-kit`'in seçili dil feature'ları kullanılacak (`tree-sitter-languages` yerine gerekli diller seçilerek derleme süresi/boyut dengede tutulacak).
- Araç Kutusu (`MedCliApp`) ile Kod Editörü (`CodeEditorView`) ayrı kök görünümler olarak `AppShell` altında yönetilecek; böylece editör açıldığında 87 araçlı ağır kenar menüsü ve araç state'leri gereksiz yer kaplamaz.

## Doğrulama
- [x] `cargo fmt --check`
- [x] `cargo check --workspace`
- [x] `cargo test -p zez` (31 lib + 8 CLI + 4 editor_core + 10 roadmap_core = 53/53)
- [x] `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı)
- [x] `cargo build -p zez-gui` (0 uyarı)
- [ ] Manuel kontrol: kullanıcı tarafından GUI çalıştırılarak doğrulanacak (splash ekranı, dizin seçme, ağaçtan çoklu sekme açma, `tree-sitter` renklendirme, düzenleme + kaydetme, yeni dosya/klasör, yeniden adlandırma, onaylı silme, modlar arası geçiş).

## Sonuç
Yerleşik `tree-sitter` destekli Kod Editörü ve açılış Seçim Splash Ekranı (`Loading → Launcher → Toolkit | Editor`) tamamlandı. Tüm otomatik derleme, biçimlendirme, clippy ve test kontrolleri geçti. Bkz. [log.md](../log.md).
