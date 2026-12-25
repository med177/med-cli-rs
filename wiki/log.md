# Değişiklik ve İlerleyiş Günlüğü (Log)

Yeni kayıtlar her zaman dosyanın **en altına** `## [YYYY-MM-DD] <tür> | <başlık>` biçiminde eklenir (türler: `plan`, `feat`, `fix`, `decision`, `docs`, `wiki`).

---

## [2026-12-24] feat | Yol haritası uygulaması tamamlandı (`92b0b25`)
- **Özet:** `crates/zez-gui/src/main.rs` ve `src/main.rs` modülerleştirildi; `reqwest` 0.11 → 0.12 yükseltildi; global `--json` / NDJSON çıktı zarfı eklendi; Ağ/Dosya/Geliştirici/RAG/Pipe/Plugin yol haritası modülleri, 21 yeni GUI sayfası (toplam 87 sayfa), sekmeli çalışma, ön ayarlar, iptal/durum çubuğu, sistem tepsisi + `Ctrl+Alt+Z` global kısayol, `ci.yml` ve Linux/macOS GUI release matrix eklendi.
- **Düzeltilen hata:** `request` alt komutundaki `-h` bayrak çakışması entegrasyon testleriyle yakalanıp `-H` olarak düzeltildi.
- **Doğrulama:** `cargo test -p zez` (46/46), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı).
- **İlgili:** [plans/2026-12-24-roadmap-completion.md](plans/2026-12-24-roadmap-completion.md)

## [2026-12-24] wiki | LLM Wiki yapısı kuruldu
- **Özet:** AI agent'ların proje bağlamını, planlarını, kararlarını ve araç haritasını düşük maliyetle takip edebilmesi için `wiki/` dizini oluşturuldu ve `AGENTS.md` iş akışına bağlandı.
- **İlgili:** [index.md](index.md), [architecture.md](architecture.md), [backlog.md](backlog.md)

## [2026-12-24] feat | Yerel RAG `local-ingest-dir` ve `cargo fmt` uyumu
- **Özet:** `local_rag_ingest_dir` / `LocalDirIngestSummary` çekirdeği, `zez vector local-ingest-dir` CLI alt komutu, GUI `LocalRag` "Klasör İndeksle" butonu ve testler eklendi; tüm workspace `cargo fmt --all` ile biçimlendirildi.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo test -p zez` (48/48), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo check --workspace` (0 uyarı).
- **İlgili:** [plans/2026-12-24-local-ingest-dir-and-fmt.md](plans/2026-12-24-local-ingest-dir-and-fmt.md), [tools/rag.md](tools/rag.md), [backlog.md](backlog.md)

## [2026-12-24] chore | İngilizce `AGENTS.md`, `forms_vector.rs` bölme, tray i18n ve wiki link CI kontrolü
- **Özet:** `AGENTS.md` AI agent'lar için İngilizceye çevrildi; `forms_vector.rs` 3 modüle (`forms_vector`, `forms_vector_chat`, `forms_vector_ingest`) bölündü; `tray.rs` canlı `TUR`/`ENG` dil güncellemesine bağlandı ve `ci.yml`'ye wiki kırık link kontrolü eklendi; `app_actions.rs` içindeki eski pencere başlığı `65` → `87` düzeltildi.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo check --workspace` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), wiki link kontrolü (0 kırık link).
- **İlgili:** [plans/2026-12-24-vector-split-tray-i18n-wiki-ci.md](plans/2026-12-24-vector-split-tray-i18n-wiki-ci.md), [backlog.md](backlog.md)

## [2026-12-24] feat | `plugin init-wasm` ve `pipe --workflow` (JSON/YAML)
- **Özet:** `create_sample_wasm_plugin` + `zez plugin init-wasm` (hazır çalışan 33 baytlık `.wasm` şablonu) ve `WorkflowSpec` / `load_workflow_file` / `run_workflow_file` + `zez pipe --workflow` eklendi; uçtan uca CLI testleri yazıldı.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo test -p zez` (49/49), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo check --workspace` (0 uyarı).
- **İlgili:** [plans/2026-12-24-init-wasm-and-pipe-workflow.md](plans/2026-12-24-init-wasm-and-pipe-workflow.md), [tools/plugins.md](tools/plugins.md), [tools/devtools.md](tools/devtools.md), [backlog.md](backlog.md)

## [2026-12-24] feat | Sayfa bazlı `RoadmapState`, tüm formlara `presets` ve `0.2.0` hazırlığı
- **Özet:** `RoadmapState` içine `HashMap<Page, RoadmapPageData>` + `save_page`/`load_page` eklenerek 21 yeni sayfa izole edildi; `crates/zez-gui/src/presets.rs` ile ön ayar kaydet/yükle tüm formlara (parola ve API anahtarları hariç) genişletildi; `Cargo.toml` ve `crates/zez-gui/Cargo.toml` sürümleri `0.2.0` yapıldı.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo check --workspace` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), `cargo test -p zez` (49/49), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı).
- **İlgili:** [plans/2026-12-24-per-page-roadmap-and-presets.md](plans/2026-12-24-per-page-roadmap-and-presets.md), [backlog.md](backlog.md)

## [2026-12-24] docs | `v0.2.0` release etiketi yayınlandı
- **Özet:** `v0.2.0` açıklamalı etiketi `f982a18` üzerinde oluşturulup `origin`'e push edildi; GitHub Actions Windows/Linux/macOS CLI + GUI release derlemeleri tetiklendi.
- **İlgili:** [backlog.md](backlog.md)

## [2026-12-24] feat | İlk açılış yükleme ekranı (`AppShell` loader) ve asenkron `persist_config`
- **Özet:** `crates/zez-gui/src/startup.rs` eklendi; pencere açılır açılmaz `Spinner` + `Progress` + aşama metni gösteren yükleme ekranı çiziliyor, `tokio::runtime`, `load_gui_config()` ve `discover_plugins()` arka planda yükleniyor, hazır olunca `MedCliApp::from_startup_data` ve `tray::init_tray_and_hotkey` devreye giriyor. `persist_config` disk yazması `runtime.spawn_blocking`'e taşındı.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo check --workspace` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), wiki link kontrolü (0 kırık link).
- **İlgili:** [plans/2026-12-24-startup-loader.md](plans/2026-12-24-startup-loader.md), [architecture.md](architecture.md)

## [2026-12-24] feat | Yerleşik `tree-sitter` Kod Editörü ve Seçim Splash Ekranı
- **Özet:** `src/tools/editor.rs` (dizin ağacı, arama, dil tespiti, binary/boyut korumalı okuma, atomik kaydetme, oluştur/yeniden adlandır/sil) ve `tests/editor_core.rs` eklendi; `GuiConfig`'e `recent_editor_dirs` eklendi; `crates/zez-gui/Cargo.toml`'da 16 `tree-sitter` dil feature'ı açıldı; `AppShell` `Loading → Launcher → (Toolkit | Editor)` akışına geçirildi; bağımsız `CodeEditorView` (`editor_view.rs`, `editor_tree.rs`, `editor_actions.rs`), `Ctrl+S` / `Ctrl+W` kısayolları, onay diyalogları ve modlar arası geçiş butonları (`ui_header.rs`, `tray.rs`, `Lang::badge`/`toggle`) eklendi.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo check --workspace`, `cargo test -p zez` (53/53), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı).
- **İlgili:** [plans/2026-12-24-code-editor-and-launcher.md](plans/2026-12-24-code-editor-and-launcher.md), [architecture.md](architecture.md)

## [2026-12-24] fix | `AppShell` başlatma sırasında `tray.rs` çift ödünç alma panic'i giderildi
- **Özet:** `AppShell::new` içindeki `update_in` bloğundan `tray::init_tray_and_hotkey` çağrıldığında oluşan `cannot read AppShell while it is already being updated` (`0xc0000409`) panic'i, `initial_lang: Lang` doğrudan parametre geçilerek giderildi.
- **Doğrulama:** `cargo build -p zez-gui` (0 uyarı) ve canlı açılış testi (`STDERR EMPTY`, panic yok).

## [2026-12-24] feat | Kod editörü sekme yerleşimi düzeltmesi, formatlama, encoding ve EOL
- **Özet:** `render_tabs_bar()` sabit `38px` dış kapsayıcı içine alınarak sekmelerin en üstte kalması ve editörün tam alanı doldurması sağlandı; `src/tools/editor.rs`'e `EditorEncoding` (`UTF-8`, `UTF-8 BOM`, `UTF-16 LE`, `Windows-1254`), `LineEnding` (`LF`/`CRLF`), `write_editor_file_with_options` ve `format_editor_content` (JSON/TOML/YAML/SQL/HTML + genel boşluk normalizasyonu) eklendi; GUI'ye `Formatla` (`Alt+Shift+F`), `Satıra Git` (`Ctrl+G`), `Tümünü Kaydet` (`Ctrl+Shift+S`), tıklanabilir durum çubuğu kontrolleri (`Sığdır`/Word Wrap, `#`/Satır No, `LF`/`CRLF`, Encoding/EOL modalı) ve modal input otomatik fokus eklendi.
- **Doğrulama:** `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo test -p zez --test editor_core` (6/6), `cargo build -p zez-gui` (0 uyarı).

## [2026-12-24] feat | Kod editörü harici formatter, zoom ve oturum geri yükleme
- **Özet:** `format_editor_content_ex` (`rustfmt`, `gofmt`, `ruff`/`black`, `prettier`, yoksa yerleşik/boşluk normalizasyonu fallback) eklendi (`CREATE_NO_WINDOW` ile); `GuiConfig`'e `last_editor_dir`, `last_editor_files` ve `editor_font_size` eklenerek son klasör/açık sekmeler/font boyutu hatırlanır hale getirildi; durum çubuğuna `A-` / `13px` / `A+` ve `Ctrl+-` / `Ctrl+0` / `Ctrl+=` yakınlaştırma kontrolleri eklendi.
- **Doğrulama:** `cargo test -p zez` (55/55), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı).

## [2026-12-24] fix | Slim dev PDB (`169 MB`) ve `open_editor` re-entrant `0xc000041d` düzeltmesi
- **Özet:** `Cargo.toml` `[profile.dev.package."*"] debug = false` ile `zez_gui.pdb` boyutu **721,5 MB → 169,4 MB** seviyesine düşürülerek `codelldb` `0xC0000005` çökmesi giderildi; `AppShell::open_editor` içinde mevcut editöre `ed.set_root_dir(dir, true, cx)` çağrıldığında oluşan re-entrant `EditorShellEvent::ConfigChanged` (`0xc000041d`) panic'i `persist = false` ve dışarıda snapshot kaydıyla düzeltildi.
- **Doğrulama:** `cargo build -p zez-gui` (0 uyarı) ve canlı açılış testi (`RUNNING OK`, `STDERR EMPTY`).

## [2026-12-24] fix | Windows 8 MB main-thread stack ve canlı UI Automation doğrulaması
- **Özet:** Canlı UI Automation tıklama testiyle `Editörü Aç` ve `minierp-restapi-go` butonlarında `thread 'main' has overflowed its stack` (`0xc000041d`) yakalandı; `crates/zez-gui/build.rs` içinde Windows main-thread stack boyutu `/STACK:8388608` (8 MB) olarak ayarlandı.
- **Doğrulama:** `cargo build -p zez-gui` (0 uyarı); canlı UI Automation testi (`minierp-restapi-go` ilk açılış → `Ana Ekran` → `minierp-restapi-go` tekrar açılış): `EXITED=False`, `ERR_LEN=0`. (Ayrı gözlem: `Araç Kutusunu Aç` sırasında mevcut `gpui_component::label::Label` içinde `Duplicate a11y node id` debug panic'i tespit edildi.)

## [2026-12-24] fix | `Duplicate a11y node id` panic'i ve ağaç satırı erişilebilirliği
- **Özet:** `ui_fields.rs` (`form_field`, `textarea_with_file`, `path_field`) ve `forms_plugins.rs` içindeki `Label::new` çağrılarına benzersiz `.id(...)` eklendi; `editor_tree.rs` ağaç düğmelerine `.accessibility_label(...)` eklendi.
- **Doğrulama:** `cargo build -p zez-gui` (0 uyarı); 10 adımlı canlı UI Automation testi (`Araç Kutusunu Aç` → `Kod Editörü` → `AGENTS.md` → `Formatla` → `A+` → `LF` → `UTF-8` → `Kapat` → `Ana Ekran` → `minierp-restapi-go`): **10/10 OK**, `EXITED=False`, `ERR_LEN=0`.

## [2026-12-24] feat | Kod editörü altı entegre terminal paneli (`editor_terminal.rs`)
- **Özet:** `src/tools/editor_terminal.rs` (otomatik shell algılama, `cd` çözümleme, canlı `stdout`/`stderr` akışı, iptal/kill, harici terminal başlatma) ve `crates/zez-gui/src/editor_terminal.rs` (`v_resizable` alt panel, shell seçici butonlar, `Dışarıda Aç`, komut geçmişi çipleri, `Durdur`/`Temizle`, `Ctrl+\`` / `Ctrl+J` kısayolları) eklendi.
- **Doğrulama:** `cargo test -p zez --test editor_core` (7/7), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), canlı UI Automation testi (`minierp-restapi-go` → `Terminal` → `CMD` → `PowerShell` → `Temizle`): `EXITED=False`, `ERR_LEN=0`.

## [2026-12-24] docs | `zez-gui-test` workspace skill'i oluşturuldu
- **Özet:** `.agents/skills/zez-gui-test/SKILL.md` (agent verimliliği için İngilizce) ve parametreli `.agents/skills/zez-gui-test/scripts/smoke_test.ps1` (AccessKit/UI Automation buton tıklama, `RUST_BACKTRACE=1` stderr denetimi ve DPI-farkındalıklı ekran görüntüsü alma) projeye eklendi.
- **Doğrulama:** `smoke_test.ps1 -ListButtons -Clicks "minierp-restapi-go,Terminal,CMD,PowerShell,Temizle" -ScreenshotPath ...` → **`[RESULT] PASS`** (`1882x1346` tam pencere görüntüsü `read_file` ile doğrulandı, geçici dosya temizlendi).

## [2026-12-24] feat | Terminal çıktı panelinde otomatik en alta kaydırma
- **Özet:** `CodeEditorView`'a `terminal_scroll: ScrollHandle` ve `terminal_autoscroll: bool` eklendi; `editor_terminal.rs` çıktı alanı `overflow_y_scroll().track_scroll(...)` + `Scrollbar::vertical` ile bağlandı ve her yeni satır / panel açılışında `window.on_next_frame` ile `scroll_to_bottom()` tetiklendi.
- **Doğrulama:** `cargo build -p zez-gui` (0 uyarı) ve `smoke_test.ps1` → **`[RESULT] PASS`**.

## [2026-12-25] feat | Terminal çıktısında fareyle seçme, `Ctrl+C`/`Ctrl+A` ve `Kopyala` butonu
- **Özet:** Terminal çıktı alanı salt okunur `Textarea` (`terminal_output_state`) bileşenine taşındı; `stderr` satırlarına `[ERR]` ön eki eklendi, yeni çıktıda komut girişi odağını koruyarak en alta kaydırılır (`sync_terminal_output_view`), üst çubuğa tek tıkla **`Kopyala`** butonu eklendi.
- **Doğrulama:** `cargo build -p zez-gui` (0 uyarı) ve `smoke_test.ps1 -Clicks "minierp-restapi-go,Terminal,Kopyala,CMD,PowerShell,Temizle"` → **`[RESULT] PASS`** (görsel kontrol tamamlandı, geçici dosya temizlendi).

## [2026-12-25] feat | VS Code `.vscode/launch.json` okuyucu ve `F5` / `Run` / `Build` / `Test`
- **Özet:** `src/tools/editor_launch.rs` (yorum/trailing-comma destekli `strip_jsonc`, `load_vscode_launch_configs`, `detect_default_launch_configs`, `resolve_launch_plan`: `go`, `rust`/`lldb`/`cargo`, `node`, `python`) ve `crates/zez-gui/src/editor_launch.rs` (üst çubukta `Launch Package ▾`, `▶ Çalıştır`, `Build`, `F5` / `Ctrl+Shift+B`, yapılandırma modalı ve `launch.json` kaydedilince otomatik yenileme) eklendi.
- **Doğrulama:** `cargo test -p zez --test editor_core` (8/8), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), `smoke_test.ps1 -Clicks "minierp-restapi-go,Launch Package ▾,Build,Kapat"` → **`[RESULT] PASS`**.

## [2026-12-25] refactor | Launch seçici modalı sadeleştirildi
- **Özet:** Her satırdaki 3 aksiyon butonu kaldırılarak modalda üstte **`Run (Çalıştır) | Build | Test`** mod seçici ve altında tek tıklanabilir yapılandırma kartları (canlı `$ komut` önizlemesi ve `✓` seçili göstergesi) kullanıldı; üst araç çubuğu seçili moda göre çalışan tek **`▶ Çalıştır` / `▶ Build` / `▶ Test`** düğmesine indirildi.
- **Doğrulama:** `cargo build -p zez-gui` (0 uyarı) ve `smoke_test.ps1` → **`[RESULT] PASS`** (görsel kontrol tamamlandı, geçici dosya temizlendi).

## [2026-12-25] refactor | Ortak sol üst 3'lü mod sekme çubuğu (`AppShell`)
- **Özet:** `AppShell` (`startup.rs`) üstüne sabit 40px ortak navigasyon çubuğu eklendi: sol üstte **`[ Ana Ekran | Araç Kutusu | Kod Editörü ]`** sekme grubu, sağda ortak `TUR`/`ENG` ve tema anahtarları. `ui_header.rs` ve `editor_view.rs` içindeki yinelenen geçiş butonları ile artık kullanılmayan `ToolkitShellEvent` ve `EditorShellEvent::{OpenToolkit, OpenLauncher}` varyantları kaldırıldı.
- **Doğrulama:** `cargo check -p zez-gui` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), `smoke_test.ps1` (`Araç Kutusu`, `Kod Editörü → Ana Ekran → Kod Editörü`) → **`[RESULT] PASS`** (iki ekran görüntüsü de doğrulandı, geçici dosyalar temizlendi).

## [2026-12-25] feat | Klasik üst menü çubuğu (`Dosya`, `Düzen`, `Görünüm`, `Çalıştır`)
- **Özet:** 3'lü ana sekme grubunun hemen sağına `gpui-component` `DropdownMenu` / `PopupMenuItem` tabanlı klasik menü çubuğu eklendi (`Dosya` her modda, `Düzen` / `Görünüm` / `Çalıştır` Kod Editörü modunda); `editor_view.rs` araç çubuğundaki `Klasör Aç`, `Yeni Dosya`, `Yeni Klasör`, `Formatla`, `Satıra Git` ve sabit `Kaydet` düğmeleri menüye taşınarak sadeleştirildi. `smoke_test.ps1` içine `ExpandCollapsePattern` desteği eklendi.
- **Doğrulama:** `cargo build -p zez-gui` (0 uyarı) ve canlı tıklama + açık `Dosya` menüsü ekran görüntüsü testi (`EXITED=False`, `ERR_LEN=0`, geçici dosyalar temizlendi).
- **2026-12-25:** [plans/2026-12-25-vscode-file-icons.md](plans/2026-12-25-vscode-file-icons.md) — Kod editörü dosya ağacına `src/tools/editor_icons.rs` (`VsCodeIconTheme`) ile doğrudan VS Code eklentisi (`pkief.material-icon-theme` öncelikli) SVG ikon desteği eklendi; `cargo test -p zez editor_icons` (1/1) ve `cargo check -p zez-gui` geçti. Açık `zez-gui.exe` (PID 18396) nedeniyle `cargo build -p zez-gui` canlı ekran görüntüsü kontrolü bekleniyor.

## [2026-12-25] fix | Kalıcı görünüm ayarları, pencere/panel yerleşimi ve Araç Kutusu durumu
- **Özet:** `GuiConfig` şeması (`src/tools/config.rs`) geriye dönük uyumlu `SavedWindowBounds`, `SavedEditorWorkspace`, Araç Kutusu (`toolkit_active_page`, `toolkit_collapsed_groups`, `toolkit_sidebar_collapsed`, `toolkit_split_layout`, `toolkit_main_split_width`) ve Kod Editörü (`editor_word_wrap`, `editor_show_line_numbers`, `editor_show_hidden`, `editor_ignore_noisy_dirs`, `editor_tree_width`, `editor_terminal_open`, `editor_terminal_height`, `editor_terminal_shell`, `editor_launch_action`, `last_editor_active_file`, `editor_workspaces`) alanlarıyla genişletildi; `save_gui_config_to` süreç içi mutex + geçici dosya + `rename` ile atomik hale getirildi. `AppShell` (`startup.rs`) `ToolkitShellEvent` ve `EditorShellEvent` anlık görüntüleriyle tek doğruluk kaynağı yapıldı; `editor-split`, `editor-term-split` ve `main-split` kalıcı `Entity<ResizableState>` ile mod geçişlerinde sıfırlanmayacak şekilde bağlandı; pencere boyut/konum/tam ekran (`WindowBounds`) ve `MedCliApp::from_startup_data` tema tercihi korundu. Ayrıca `main.rs` içine `Ctrl++` ve `Ctrl+Shift+=` yakınlaştırma kısayolları eklendi.
- **Doğrulama:** `cargo fmt --all`, `cargo check --workspace`, `cargo test -p zez` (60/60), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı) ve izole `smoke_test.ps1` çift açılış + ekran görüntüsü doğrulaması → **`[RESULT] PASS`** (geçici dosyalar temizlendi). Plan: [plans/2026-12-25-persistent-ui-state.md](plans/2026-12-25-persistent-ui-state.md).

## [2026-12-25] feat | Kod editörü 4 paketlik kullanışlılık & yetenek yol haritası (Paket 1–4)
- **Özet:**
  - **Paket 1:** `Ctrl+P` Hızlı Dosya Aç (`list_editor_files_recursive`, `fuzzy_match_score`, `fuzzy_search_editor_files`), terminal `↑`/`↓` geçmişi ve tıklanabilir `dosya:satır[:sütun]` hata linkleri (`extract_terminal_file_locations`), sekme sağ tık/orta tık/`Ctrl+Tab`/`Ctrl+Shift+Tab`, ve breadcrumb çubuğu.
  - **Paket 2:** `Ctrl+Shift+F` proje içi Global Arama & Değiştirme (`search_editor_content`, `replace_in_editor_files`), diskten dış değişiklik algılama/otomatik yenileme ve uyarı bandı, kalıcı `Format on Save` ve `Auto Save`.
  - **Paket 3:** Hafif Git entegrasyonu (`src/tools/editor_git.rs` — branch rozeti, ağaçta `M`/`A`/`D`/`R`/`U` rozeti, `Git Diff` modalı), yan yana Split Editor (`h_resizable("editor-code-split")`), seçili metin sağ tık `zez` araç kısayolları (`JSON`, `Base64`, `JWT`, `SHA-256`).
  - **Paket 4:** Kademeli LSP istemci yardımcıları (`src/tools/editor_lsp.rs` — `F12` Tanıma Git, Hover Bilgi, Sunucu Durumu) ve çevrimdışı yerel SQLite RAG `Projeme Sor` paneli (`LocalVectorDb` BM25 hibrit).
- **Doğrulama:** Her paket sonrasında `cargo fmt`, `cargo test -p zez` (63/63), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı) ve izole `smoke_test.ps1` + ekran görüntüsü kontrolleri → **`[RESULT] PASS`**. Plan: [plans/2026-12-25-editor-productivity-roadmap.md](plans/2026-12-25-editor-productivity-roadmap.md).

## [2026-12-25] fix | Linux CI `test_vscode_launch_jsonc_and_plans` hatası
- **Kök neden:** `tests/editor_core.rs` içindeki sabit `Path::new("D:/demo")` yolu Linux (`ubuntu-latest`) CI runner'ında `is_absolute() == false` döndüğü için `resolve_launch_plan` `cwd` değerini `D:/demo/D:/demo` olarak iki kez birleştiriyordu (ayrıca önceki bir koşuda `editor_terminal.rs` içinde `cargo fmt` farkı vardı).
- **Çözüm:** `src/tools/editor_launch.rs` içinde `p.is_absolute() || p.starts_with(project_root)` kontrolü eklendi; `tests/editor_core.rs` içinde platforma uygun `root` ve göreli `${workspaceFolder}` doğrulaması eklendi.
- **Doğrulama:** `cargo fmt --check`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo test -p zez` (63/63), wiki kırık link kontrolü (24 dosya, 0 kırık) ve `cargo check --workspace` geçti.

## [2026-12-25] feat | VS Code tarzı Git Kaynak Kontrol paneli ve editör içi renkli Diff
- **Özet:** `src/tools/editor_git.rs` çekirdeği `staged`/`unstaged`/`ahead`/`behind`/`upstream`, `git_stage_*`, `git_unstage_*`, `git_discard_file`, `git_commit`, `git_pull`, `git_push`, `git_sync`, izlenmeyen dosyalar için sentetik diff (`get_editor_git_diff_scoped`) ve çift satır numaralı `parse_unified_diff` ile genişletildi. `crates/zez-gui/src/editor_git_ui.rs` eklendi: sol panelde **`Dosyalar | Git (N)`** geçişi, `Aşamalı Değişiklikler` / `Değişiklikler` bölümleri, commit mesajı + **`Commit`**, arka planda çalışan **`Eşitle` (Sync) / `Pull` / `Push`**, onay modalıyla güvenli **`Geri Al` (Discard)**, ve sekme çubuğunda **`⇄ dosya`** olarak açılan editör içi renkli/çift satır numaralı formatlı Diff görünümü (`+N -M` özeti, tam genişlik hunk/meta başlıkları, `Dosyayı Aç` / `Geri Al` / `Ekle-Çıkar`).
- **Doğrulama:** `cargo fmt --check`, `cargo test -p zez` (65/65), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), izole `smoke_test.ps1 -Clicks "Kod Editörü,⎇ main,src/lib.rs"` + ekran görüntüsü → **`[RESULT] PASS`**. Plan: [plans/2026-12-25-vscode-git-panel.md](plans/2026-12-25-vscode-git-panel.md).

## [2026-12-25] perf | Git Kaynak Kontrol ve Diff hızlandırması
- **Özet:** Tüm `git` alt süreçleri ve diff ayrıştırma işlemleri (`refresh_git_status_async`, `open_git_diff_in_editor`, `refresh_active_diff_async`, `git_run_action_async`, `confirm_git_discard`, `git_commit_staged`) UI thread'inden `cx.background_executor()` üzerine taşındı. `git_command` içine `GIT_OPTIONAL_LOCKS=0`, `git status` için `--untracked-files=normal`, `git diff` için `--no-ext-diff` eklendi. `git_diff_cache` (`(PathBuf, bool) -> ActiveGitDiff`) ve `git_refresh_in_flight` koruması ile değişmeyen `status` yanıtlarında gereksiz yeniden çizim engellendi; `stage`/`unstage`/`commit` sonrası gereksiz `refresh_tree` (4.000 dosyalık tarama) kaldırıldı; dev diff'ler için `MAX_RENDERED_DIFF_LINES = 800` sınırı eklendi.
- **Doğrulama:** `cargo fmt --all`, `cargo test -p zez` (65/65), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı) ve izole `smoke_test.ps1 -StepWaitMs 400` + ekran görüntüsü → **`[RESULT] PASS`**.

## [2026-12-25] feat | VS Code Activity Bar, alt commit geçmişi ve yan yana renkli Diff
- **Özet:** En sola 44px dikey **Activity Bar** (`Dosyalar`, `Ara`, `Kaynak Kontrolü` + değişiklik rozeti, `Projeme Sor`) eklendi ve yatay `DOSYALAR | Git` şeridi kaldırıldı. Kaynak Kontrol panelinin altına arka planda yüklenen **`Son Commitler`** listesi (`fetch_editor_git_log`, HEAD branch rozeti) eklendi. Editör içi Git Diff görünümü varsayılan olarak **Yan Yana (Side-by-Side)** moduna geçirildi (`build_side_by_side_diff`, `StyledText::with_highlights` ile satır içi eklenen/silinen kelime vurgusu, eşleşen filler satırlar ve `Yan Yana` / `Birleşik` geçişi).
- **Doğrulama:** `cargo fmt --all`, `cargo test -p zez` (66/66), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı) ve izole `smoke_test.ps1` + ekran görüntüsü doğrulaması → **`[RESULT] PASS`**. Plan: [plans/2026-12-25-vscode-activity-bar-and-sbs-diff.md](plans/2026-12-25-vscode-activity-bar-and-sbs-diff.md).

## [2026-12-25] feat | Git Sync kuralları, buton aktif/pasif mantığı ve tooltip ipuçları
- **Özet:** `GitRepoStatus` (`src/tools/editor_git.rs`) `has_remote`, `default_remote`, `is_detached`, `has_commits` alanları ve `has_tracked_changes`, `can_pull`, `can_push`, `can_sync` kurallarıyla genişletildi; `parse_branch_header` içinde `[gone]` durumu `upstream = None` + `default_remote` olarak ele alındı; `git_sync`/`git_push` upstream'siz yeni dallarda `git push -u` desteği kazandı ve `ahead == 0` iken gereksiz push atlanır hale geldi. `editor_actions.rs` içine `git_refresh_pending` kuyruğu ve `editor_view.rs` içine `git_commit_input` `InputEvent::Change` aboneliği eklendi. `editor_git_ui.rs` içinde Sync ikonu `IconName::ArrowUpDown` yapıldı, Activity Bar butonları `Button::on_click` ile AccessKit uyumlu hale getirildi, Commit/Sync/Pull/Push/Stage/Unstage/Discard/Refresh butonları standart Git kurallarına göre aktif/pasif yapıldı ve Git paneli, Activity Bar, Diff araç çubuğu, Explorer ve Editör üst çubuk butonlarına TR/EN `.tooltip(...)` ipuçları eklendi. `locales.rs` içindeki önceden kalma `"discard"` / `"open_file"` yinelenen anahtarları temizlendi (`git_discard`).
- **Doğrulama:** `cargo fmt --check`, `cargo test -p zez` (68/68), `cargo test -p zez-gui` (3/3), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı) ve izole bare-remote canlı `smoke_test.ps1` (`Kod Editörü` → `Kaynak Kontrolü` → `Eşitle`) → **`[RESULT] PASS`** (görseller doğrulandı, geçici dosyalar temizlendi). Plan: [plans/2026-12-25-git-sync-rules-and-tooltips.md](plans/2026-12-25-git-sync-rules-and-tooltips.md).

## [2026-12-25] feat | VS Code tarzı Smart Commit (stage etmeden doğrudan commit)
- **Özet:** `git_smart_commit` (`src/tools/editor_git.rs`, `src/lib.rs`) eklendi: aşamalandırılmış dosya varsa yalnızca onlar commit edilir; hiç aşamalı dosya yoksa ve çalışma ağacında değişiklik varsa tüm değişiklikler (`git add -A`) otomatik eklenip commit edilir. `editor_git_ui.rs` içinde `Commit` butonu artık `staged + unstaged > 0 && !msg.is_empty()` olduğunda aktif olur ve Smart Commit tooltip'ini gösterir.

## [2026-12-25] feat | VS Code tarzı sol Arama paneli ve GitHub Actions paneli
- **Özet:** `EditorSidebarMode` içine `Search` ve `GitHubActions` eklendi. `editor_search_ui.rs` ile dosya arama/değiştirme modal yerine sol panele taşındı (dosya bazlı gruplanmış, açılır/kapanır, asenkron arama, satır/sütuna atlama; `Ctrl+Shift+F` sol paneli açar). Activity Bar'daki ve üst araç çubuğundaki robot kafası (`Projeme Sor`) kaldırıldı; yerine `IconName::Workflow` ikonlu GitHub Actions paneli (`src/tools/editor_github.rs`, `editor_github_ui.rs`) eklendi: yerel `.github/workflows/*.yml` keşfi, `workflow_dispatch` branch + girdi modalı ve `gh` CLI üzerinden son çalıştırmalar/log görüntüleme/yeniden çalıştırma/tarayıcıda açma.
- **Doğrulama:** `cargo fmt --check`, `cargo test -p zez` (70/70), `cargo test -p zez-gui` (3/3), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı) ve izole `smoke_test.ps1` (`ARAMA`, `GITHUB ACTIONS`, `Release Çalıştır` modalı) → **`[RESULT] PASS`** (görseller doğrulandı, geçici dosyalar temizlendi). Plan: [plans/2026-12-25-search-sidebar-and-github-actions.md](plans/2026-12-25-search-sidebar-and-github-actions.md).

## [2026-12-25] fix | Yeni dizin açıldığında önceki çalışma alanı sekmeleri kapatılıyor
- **Özet:** `CodeEditorView::set_root_dir` (`editor_actions.rs`) içinde `dir_changed` olduğunda önceki çalışma alanının durumu kaydedilip tüm açık sekmeler (`tabs`, `active_tab`, `split_tab`), diff, git durumu, arama sonuçları ve açık modal temizleniyor; yeni dizinin kendi kayıtlı `open_files`/`active_file` sekmeleri (varsa ve o dizin altındaysa) geri yükleniyor.
- **Doğrulama:** `cargo fmt --all`, `cargo test -p zez-gui` (3/3), `cargo build -p zez-gui` (0 uyarı) ve izole `smoke_test.ps1` (`proj_a` `alpha.txt` → `Ana Ekran` → `proj_b`) → **`[RESULT] PASS`** (`alpha.txt` kapandı, `proj_a` kaydı korundu, `proj_b` `open_files: []` olarak temiz açıldı; geçici dosyalar temizlendi).

## [2026-12-25] feat | Geniş/renkli GitHub Actions log görünümü ve modal başlık taşma düzeltmesi
- **Özet:** `ToolResult` ve yeni `ActionsLog` modal başlıklarında `gap_2().w_full().min_w_0()`, başlıkta `flex_1().min_w_0().truncate()`, butonlarda `flex_none()` ve kart üzerinde `overflow_hidden()` eklenerek uzun başlıkların modal dışına taşması giderildi. `src/tools/editor_github.rs` içine `LogLineKind`, `ParsedActionsLogLine` ve `parse_github_actions_log` eklendi; `editor_github_ui.rs` içinde geniş (`1080px` / `%94`, `640px` / `%86`), renk kodlu (`Group`/`Command`/`Error`/`Warning`/`Notice`/`Success`), `Tümü` / `Hatalar` filtreli, özet sayaçlı, kopyalama ve `GitHub`'da aç butonlu `ActionsLog` modalı eklendi.
- **Doğrulama:** `cargo fmt --all`, `cargo test -p zez` (71/71), `cargo test -p zez-gui` (3/3), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı); açık `zez-gui.exe` nedeniyle final exe yazımı (`os error 5`) kullanıcının uygulamayı kapatmasını bekliyor.

## [2026-12-25] ui | Activity Bar ve yan panel ikon/font boyutları VS Code ile eşlendi
- **Özet:** `editor_git_ui.rs` içinde Activity Bar `44px → 48px`, ikonlar `20px → 24px`, buton kutuları `36px → 44px` ve rozet `16px → 18px` yapıldı. `editor_tree.rs` içinde Material SVG ikonları `16px → 19px`, fallback ikonlar `15px → 18px`, oklar `12px → 15px`, satır yazısı `12px → 13.5px` ve satır yüksekliği `26px` olarak ayarlandı; Git, Arama ve GitHub Actions yan panel satır ikon/font boyutları da (`16–17px` / `13px`) hizalandı.
- **Doğrulama:** `cargo fmt --all`, `cargo check -p zez-gui`, `cargo build -p zez-gui` (0 uyarı — `ActionsLog` derlemesi de dahil tamamlandı) ve izole `smoke_test.ps1` ekran görüntüsü → **`[RESULT] PASS`** (geçici dosyalar temizlendi).

## [2026-12-25] feat | VS Code uyumlu canlı Arama & Değiştirme paneli
- **Özet:** `src/tools/editor.rs` (`src/lib.rs`) içine `EditorSearchOptions`, `search_editor_content_ex`, `replace_in_editor_files_ex`, `apply_preserve_case` ve `GlobalSearchHit::match_ranges` (UTF-8 byte aralıkları, uzun satırlarda eşleşme merkezli önizleme) eklendi. `editor_search_ui.rs` içinde yazarken **160ms debounced canlı arama** (arama butonu kaldırıldı), açılır/kapanır Replace oku (`▾`/`▸`), `CaseSensitive` (`Aa`), `WholeWord` (`ab`), `Regex` (`.*`), `CaseUpper` (`AB` büyük/küçük harf koru) ve `ReplaceAll` ikon butonları, sağa yaslı mavi sayaç rozetleri, eşleşen alt metin vurgusu (`StyledText::with_highlights`) ve çift dilli (`TUR`/`ENG`) özet satırı eklendi.
- **Doğrulama:** `cargo fmt --all`, `cargo test -p zez` (72/72), `cargo test -p zez-gui` (3/3), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı) ve izole canlı `SendKeys("regu")` testi (Enter/buton tıklamadan) → **`[RESULT] PASS`** (görselde canlı sonuçlar, sağa yaslı rozetler, tüm ikonlar ve mavi eşleşme vurguları doğrulandı; geçici dosyalar temizlendi).

## [2026-12-25] feat | VS Code tarzı GitHub Actions paneli (`Current Branch → job → step`, `Workflows`, `Settings`)
- **Özet:** `src/tools/editor_github.rs` (`src/lib.rs`) içine `GitHubWorkflowRun::number`, `GitHubWorkflowJob`, `GitHubWorkflowStep`, `GitHubEnvironment`, `GitHubSecret`, `GitHubVariable`, JSON ayrıştırıcıları, `format_gh_duration`, `validate_gh_setting_name`, `fetch_github_run_jobs`, `cancel_github_workflow_run`, `rerun_github_job` ve `environments`/`secrets`/`variables` CRUD (`stdin` ile güvenli secret/variable yazma) yardımcıları eklendi. `crates/zez-gui/src/editor_github_ui.rs` VS Code yerleşimine göre yeniden düzenlendi: üstte daraltılabilir `Current Branch` (`CI #21 → verify → adımlar`, süreler, adım tıklayınca job/step filtreli log, iptal/yeniden çalıştırma/tarayıcı), ortada açılabilir `Workflows` (`YAML` açma, manuel tetikleme, iş akışı bazlı çalıştırmalar), altta `Settings` (`Environments`, `Secrets`, `Variables` alt ağaçları, maskeli secret ekleme/güncelleme ve onaylı silme modalları). `locales.rs` içine TR/EN anahtarlar eklendi.
- **Doğrulama:** `cargo fmt --check`, `cargo test -p zez` (73/73), `cargo test -p zez-gui` (3/3), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı) ve canlı `smoke_test.ps1` (`CI #21 → verify` adımları ve `Workflows`/`Settings` görünümleri) → **`[RESULT] PASS`** (ekran görüntüleri incelendi, geçici PNG'ler temizlendi). Plan: [plans/2026-12-25-vscode-github-actions-parity.md](plans/2026-12-25-vscode-github-actions-parity.md).

## [2026-12-26] feat | Kaynak Kontrol panelinde VS Code tarzı `Sync Changes` / `Publish Branch` ana butonu
- **Özet:** `crates/zez-gui/src/editor_git_ui.rs` içinde çalışma ağacı temizken (`staged + unstaged == 0`) commit mesaj kutusunun altındaki ana buton VS Code ile aynı kurala geçirildi: `upstream` tanımlı ve `ahead > 0 || behind > 0` ise `Sync Changes {behind}↓ {ahead}↑` (`IconName::RefreshCw`), `upstream` yoksa ve `can_sync()` ise `Publish Branch` (`IconName::Upload`), aksi halde mevcut `Commit` butonu gösteriliyor. `locales.rs` içine `sync_changes` ve `publish_branch` (EN/TR) eklendi.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo test -p zez-gui` (3/3), `cargo check -p zez-gui` (0 uyarı); açık `zez-gui.exe` (PID `24916`) nedeniyle final exe yazımı (`os error 5`) kullanıcının uygulamayı kapatmasını bekliyor.

## [2026-12-26] feat | Kod editörü dosya önizleme (Markdown, HTML, SVG, Görsel, PDF)
- **Özet:** `src/tools/editor_preview.rs` (`src/lib.rs`) eklendi: `EditorPreviewKind`, `detect_editor_preview_kind`, `inspect_pdf_meta`, `extract_pdf_page_text` (`lopdf`), Windows yerleşik WinRT `Windows.Data.Pdf` ile `render_pdf_page_png` (`windows` 0.62), `resolve_preview_relative_path` ve `open_path_with_default_app`. `crates/zez-gui/src/editor_preview_ui.rs` eklendi ve `editor_view.rs` / `editor_actions.rs` / `locales.rs` entegre edildi: üst sağda (breadcrumb çubuğu sağ ucu) Markdown/HTML/SVG için `Önizle` / `Düzenle`, `Yan Yana` canlı split önizleme ve `Tarayıcıda Aç` / `Dışarıda Aç`; Görsel dosyalar için yakınlaştırma, `Sığdır`, boyut/format rozeti ve `EXIF` paneli; PDF dosyalar için sayfalı WinRT görsel render (BGRA `RenderImage` + 6 sayfalık önbellek), yakınlaştırma ve `Sayfa`/`Metin` görünümü. İkili sekmelerde kaydetme/formatlama/EOL/encoding/go-to-line/LSP koruma kontrolleri ve `render_status_bar` bilgileri eklendi.
- **Doğrulama:** `cargo fmt --check`, `cargo check --workspace` (0 uyarı), `cargo test -p zez` (77/77, gerçek PDF→PNG WinRT testi dahil), `cargo test -p zez-gui` (3/3), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı) ve canlı `smoke_test.ps1` (`zez → AGENTS.md → Preview / Side by Side`, `Edit` butonu doğrulandı; `EXITED=False`, `ERR_LEN=0`). Plan: [plans/2026-12-26-editor-file-previews.md](plans/2026-12-26-editor-file-previews.md).

## [2026-12-26] feat | Kod editörü `Ctrl+MouseScroll` zoom ve orta tuş otomatik kaydırma kilidi
- **Özet:** `crates/zez-gui/src/editor_view.rs` içinde orta editör/önizleme alanına `DispatchPhase::Capture` kullanan `render_editor_pointer_overlay` eklendi. `Ctrl+MouseScroll` ileri/geri artık kod (`font_size`, kalıcı), Git diff, Markdown/HTML (`preview_zoom`, başlık+metin birlikte ölçeklenir, `%` sıfırlama çipi), SVG (`Fit`/`%` + kaydırılabilir tuval), Görsel (oransal `%25–%400`) ve PDF (hem sayfa görseli hem metin modunda `%50–%300`, 140ms gecikmeli WinRT yeniden render) üzerinde çalışıyor; bölünmüş ekranda (`Split`) imlecin bulunduğu panele göre hedefli zoom yapılıyor. Ayrıca orta fare tuşuyla hibrit otomatik kaydırma kilidi (kısa tık→kilit açık, basılı sürükle→bırakınca kapalı, ölü bölge + karesel hız eğrisi, `▲ • ▼` çapa göstergesi, `ResizeUpDown` imleç, tıklama/`Escape` ile iptal) hem `EditorState::scroll_by_y_f64` hem de açık `ScrollHandle` (önizlemeler ve diff) ile çalışacak şekilde eklendi; sekme çubuğundaki orta-tıkla-kapat etkilenmiyor.
- **Doğrulama:** `cargo fmt --check` (0 fark), `cargo check --workspace` (0 uyarı), `cargo test -p zez` (77/77), `cargo test -p zez-gui` (3/3), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı) ve canlı Win32 fare/klavye testi (`AGENTS.md` kod `16px → 20px → 16px`, orta tıkla-bırak kaydırma + `▲ • ▼` çapa görseli ve Markdown önizleme `157%` zoom doğrulandı; `EXITED=False`, `ERR_LEN=0`, geçici PNG'ler temizlendi). Plan: [plans/2026-12-26-editor-zoom-and-autoscroll.md](plans/2026-12-26-editor-zoom-and-autoscroll.md).
