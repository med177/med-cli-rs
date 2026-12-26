# Plan: Uygulama Geneli Performans İyileştirme Yol Haritası

- **Durum:** `tamamlandı` (Faz 1–5 tamamlandı)
- **Tarih:** 2026-12-26
- **Dal / Commit:** `main` (`943ad42`)
- **Etkilenen Alanlar:** `crates/zez-gui/src/*`, `src/tools/*`, `Cargo.toml`, `.github/workflows/*`

## Amaç
`zez` çekirdek kütüphanesi, CLI ve `zez-gui` (Araç Kutusu + Kod Editörü) masaüstü uygulamasında tespit edilen UI donmaları, her karede (render) tekrarlanan ağır hesaplamalar, senkron disk/süreç çağrıları, yerel RAG darboğazları ve derleme/çalışma zamanı profil eksiklerini 5 kademeli bir planla gidermek.

## Kapsam
- **Dahil:**
  - Kod Editörü ve Araç Kutusu UI thread blokajlarının kaldırılması (ikon keşfi, dizin/dosya açma, format-on-save, global replace, dosya değişikliği kontrolü).
  - Render yolu önbelleklemesi ve büyük liste sanallaştırması (`uniform_list` / önbellekli tablo, Markdown/HTML/SVG önizleme, dosya ağacı, terminal).
  - Kalıcı yapılandırma (`GuiConfig`) yazımının debounce + tek sıralı yazıcı ile güvenli hale getirilmesi ve Araç Kutusu lazy entity başlatma.
  - Çekirdek hızlandırmaları: paylaşılan `reqwest::Client`, `LocalVectorDb` (WAL + FTS5 + sıfır-tahsis cosine + batch embedding), paralel port/probe tarama, akışlı indirme, kısmi hash'li `dedup`, kalıcı LSP oturumu ve `wasmi` modül önbelleği.
  - Derleme ve çalışma zamanı iyileştirmeleri (root `zez` release profili korunarak GUI `opt-level = 3`, daraltılmış `tokio` özellikleri, CI `rust-cache`).
- **Hariç:**
  - Yeni ürün özellikleri eklemek veya mevcut CLI bayrak/JSON çıktılarında geriye dönük uyumsuz değişiklik yapmak.
  - Root `zez` paketi için `[profile.release]` (`strip = true`, `lto = true`, `opt-level = "z"`) kuralını bozmak.

## Tespit Edilen Temel Darboğazlar

### A. UI Thread Blokajları (Kritik)
1. **VS Code ikon teması keşfi:** `crates/zez-gui/src/editor_view.rs` (`CodeEditorView::new`, `reload_icon_theme`) içinde `discover_vscode_icon_theme()` UI thread'inde senkron çalışıyor; `src/tools/editor_icons.rs` tüm kurulu eklentilerin `package.json` dosyalarını hızlı alt-metin elemesi (`"iconThemes"`) olmadan `serde_json::Value` olarak ayrıştırıyor.
2. **Proje dizini açma (`set_root_dir`):** `crates/zez-gui/src/editor_actions.rs` içinde dizin listeleme, açık sekmeleri diskten okuma + `tree-sitter` başlatma, 4.000 dosyaya kadar `refresh_quick_open_cache()` taraması ve `discover_github_workflows()` UI thread'inde senkron çalışıyor.
3. **Kayıtta harici formatter (`format_on_save` / `auto_save`):** `crates/zez-gui/src/editor_actions.rs` (`save_tab`) → `src/tools/editor.rs` (`try_external_formatter`), `rustfmt`/`prettier`/`ruff`/`gofmt` süreçlerini UI thread'inde bloklayarak bekliyor (`wait_with_output`).
4. **Global arama/değiştirme & LSP durum kontrolü:** `run_global_replace` ve `show_lsp_status_modal` (`editor_actions.rs`) UI thread'inde senkron disk yazımı ve ardışık `where` süreç çağrıları yapıyor.
5. **2.5s polling döngüsü:** `editor_view.rs` / `check_external_file_changes`, her 2.5 saniyede bir UI thread'inde `fs::metadata` çağırıyor ve dosya değişmemiş ya da pencere arka planda olsa bile koşulsuz yeni `git status` (+ Source Control açıksa `git log`) süreci başlatıyor.

### B. Render Karesi Yükü & Sanallaştırma Eksikliği (Yüksek)
6. **Her karede tablo ayrıştırma:** `crates/zez-gui/src/ui_output.rs` (`render_output_panel`), görünüm `Raw` veya `Markdown` olsa bile her `render()` çağrısında tüm çıktı metnini `String` olarak klonlayıp `parse_output_table()` çalıştırıyor.
7. **Önizleme yeniden üretimi:** `crates/zez-gui/src/editor_preview_ui.rs` içinde `render_svg_preview` her karede yeni `Arc<Image>` üretip SVG önbelleğini boşa düşürüyor; `render_markdown_preview`, `render_html_preview` ve `ui_output.rs` (Markdown) her karede tüm metni klonlayıp yeniden ayrıştırıyor.
8. **Sanallaştırmasız uzun listeler:** Workspace genelinde `uniform_list` / sanal liste yok. `editor_tree.rs` her karede tüm açık ağaç düğümlerini klonlayıp (`entry.clone()`, 7+ `PathBuf::clone()`, `to_lowercase()`, sağ tık closure'ları) `div` olarak üretiyor; `table_view.rs` her karede tüm satırları filtreleyip sıralayıp DOM oluşturuyor.
9. **Terminal akışında tam tampon yeniden inşası:** `crates/zez-gui/src/editor_terminal.rs` (`sync_terminal_output_view`), komut akarken her 45ms'de tüm `terminal_output` satırlarını klonlayıp `.join("\n")` yaparak `TextareaState::set_value` ile baştan yüklüyor.
10. **Splitter sürüklerken debounce'suz `GuiConfig` yazımı:** `editor_view.rs` ve `ui_root.rs` içindeki `on_resize` geri çağrıları her `> 0.5px` hareketinde tüm `GuiConfig` yapısını klonlayıp yarışan `spawn_blocking(save_gui_config)` görevleri başlatıyor (`startup.rs`).

### C. Açılış & Boşta Kaynak Kullanımı (Orta-Yüksek)
11. **87 sayfa için 180+ peşin (eager) GPUI entity:** `crates/zez-gui/src/app.rs` (`from_startup_data`), Araç Kutusu ilk açıldığında tüm sayfaların `InputState`/`TextareaState` entity'lerini tek seferde oluşturuyor; dil değişiminde tümünü dolaşıyor.
12. **Tray 80ms sabit polling & yapay açılış gecikmesi:** `tray.rs` boşta saniyede 12.5 kez uyanıyor; `startup.rs` üzerinde 24ms + 16ms sabit yapay gecikme bulunuyor.

### D. Çekirdek Kütüphane & Araç Performansı (Yüksek)
13. **Yerel SQLite RAG (`src/tools/vector_roadmap.rs`):**
    - `LocalVectorDb::open` içinde WAL/cache PRAGMA'ları yok ve her işlemde yeni bağlantı açılıyor.
    - `search_hybrid` tüm koleksiyon satırlarını + metinlerini RAM'e çekip her embedding için `Vec<f32>` tahsis ediyor; BM25 her sorguda Rust'ta sıfırdan tüm belgeleri tokenize ediyor (SQLite FTS5 kullanılmıyor).
    - `upsert_chunks` döngüsünde `prepare_cached` yok; `local_rag_ingest_dir` dosya başına sıralı `embed_texts` HTTP isteği ve ayrı transaction açıyor.
    - `strip_html_to_text` her çağrıda `Regex::new` derliyor.
14. **Paylaşılan `reqwest::Client` eksikliği:** `network.rs`, `network_extra.rs`, `network_more.rs`, `network_roadmap.rs`, `vector.rs` her çağrıda yeni `Client` oluşturduğu için TCP keep-alive / TLS oturum havuzu kullanılamıyor. `forms_vector.rs` model + koleksiyon sorgularını sıralı `block_on` ile yapıyor.
15. **Ağ & Dosya araçlarında sıralı çalışma / küçük tampon:**
    - `network.rs` (`run_port_check`) ve `network_more.rs` (`run_probe`) tamamen sıralı; `run_download` tüm dosyayı önce RAM'e (`response.bytes()`) alıyor.
    - `files.rs` (`run_hash_file`) 8 KiB tampon kullanıyor; `files_extra.rs` (`run_dedup`) kısmi ön-hash olmadan tüm eş-boyutlu dosyaları tam SHA-256 hashliyor.
    - `files.rs` (`run_search`) ve `editor.rs` (`list_editor_files_recursive`, global search) tek iş parçacıklı; halihazırda bağımlılıkta olan `ignore::WalkParallel` kullanılabilir.
16. **LSP soğuk başlangıç & WASM yeniden derleme:** `editor_lsp.rs` her F12/Hover sorgusunda LSP sunucusunu sıfırdan başlatıp öldürüyor; `plugins_extra.rs` her `run_wasm_plugin` çağrısında `wasmi::Engine` ve `Module` yeniden derliyor.

### E. Derleme, İkili Profili ve CI (Orta)
17. **GUI release optimizasyonu:** Root `[profile.release]` (`opt-level = "z"`) `zez-gui` ve sıcak bağımlılıklarına (`gpui-kit`, `tree-sitter`, `image`, `rusqlite`) da uygulanarak çalışma zamanı hızını düşürüyor.
18. **Gereksiz `tokio` `full` özelliği & CI önbellek eksikliği:** `Cargo.toml` içinde `tokio = { features = ["full"] }` derleme süresini büyütüyor; `.github/workflows/ci.yml` ve `release.yml` içinde `Swatinem/rust-cache@v2` eksik.

---

## Adımlar (5 Fazlı Uygulama Planı)

### Faz 1 — Hızlı Kazanımlar ve UI Donmalarının Kaldırılması (En Yüksek Etki / En Düşük Risk)
- [x] 1.1. `editor_icons.rs`: `discover_vscode_icon_theme()` içinde JSON ayrıştırmadan önce `pkg_raw.contains("iconThemes")` ön filtresi ekle; `editor_view.rs` (`CodeEditorView::new` ve `reload_icon_theme`) içinde keşfi `background_executor` üzerine taşı. *(UI blokajı: `112.67 ms → 0 ms`, tarama: `112.67 ms → 11.54 ms`, **9.8×**)*
- [x] 1.2. `editor_actions.rs`: `save_tab` / `format_on_save` + dosya yazımını (`edit_gen` korumalı `save_tab_async` + `save_tab_and_close`), `refresh_quick_open_cache()` (`quick_open_gen`), `run_global_replace()` ve `show_lsp_status_modal()` çağrılarını (ek olarak `set_root_dir` içindeki `discover_github_workflows`) `background_executor` görevlerine taşı. *(UI blokajı: `rustfmt` `63.84 ms → 0 ms`, 4× `where.exe` `183.60 ms → 0 ms`)*
- [x] 1.3. `startup.rs` + `editor_view.rs` + `ui_root.rs`: `persist_shell_config()` için 250ms debounce ve tek sıralı (`mpsc` kuyruk birleştirmeli `zez-cfg-writer` thread) arka plan yazıcısı ekle (`schedule_persist_shell_config` + `Drop` flush); `on_resize` kaynaklı yarışan disk yazımlarını ortadan kaldır. *(60 karelik sürükleme: `60 → 1` sıralı disk yazımı)*
- [x] 1.4. `editor_view.rs` + `editor_actions.rs` + `editor_git_ui.rs`: Polling döngüsünde `fs::metadata` kontrolünü arka plana al (`ext_check_in_flight`), pencere etkin değilken aralığı gevşet (`3s` aktif / `10s` pasif) ve `git status` yenilemesini yalnızca dosya değişimi veya seyrek periyotla (`10s` Source Control / `15s` aktif / `30s` pasif) tetikle. *(60s boşta `git`: `24 → 2–6` çalıştırma, **4×–12×** azalma)*
- [x] 1.5. `ui_output.rs` + `app.rs` + `app_actions.rs` + `forms_vector_chat.rs`: `parse_output_table` (`Arc<ParsedTable>`) ve `normalize_markdown_display` (`SharedString`) çıktısını `output_revision: u64` + `RefCell<OutputDerivedCache>` anahtarıyla önbellekle; `output_state.read(cx).value()` ile kopyasız `SharedString` kullan. *(10.000 satır, 60 kare: `185.02 ms → 2.37 ms`, **78.2×**)*

### Faz 2 — Editör & Araç Kutusu Render Hızı ve Sanallaştırma
- [x] 2.1. `editor_preview_ui.rs`: Sekme başına `preview_revision` + 120ms debounce (`PREVIEW_CONTENT_DEBOUNCE_MS`) ve `PreviewRenderCache` önbelleği eklendi (`SVG` `Arc<Image>`, `Markdown` normalize `SharedString`, `HTML` `SharedString`); `editor_actions.rs` üzerinde `InputEvent::Change`, `reload`, `save_tab_async`, `format_active_tab`, `set_active_line_ending` ve `Rename` geçersizleştirme kancaları bağlandı. *(60 kare: `16.31 ms → 0.27 ms`, **60.3×**)*
- [x] 2.2. `editor_tree.rs`: Düzleştirilmiş `FlatTreeRow` listesi, `SharedString` etiket/git rozeti ve çözümlenmiş ikon yolları (`Arc<Path>`) `FlatTreeCache` ile önbelleklendi; `uniform_list` + `UniformListScrollHandle` (`vertical_scrollbar`) ile görünür satır sanallaştırmasına geçildi. *(2.000 düğüm, 60 kare: `62.59 ms → 0.57 ms`, **109.0×**)*
- [x] 2.3. `table_view.rs`: Tek geçişli ASCII-hızlı filtreleme ve ön-hesaplanmış `SortKey` ile `compute_table_indices` yazıldı; indeksler `OutputDerivedCache.table_view` (`TableViewCache`) üzerinde önbelleklendi ve `uniform_list` + `vertical_scrollbar` ile görünür satır sanallaştırması uygulandı. *(10.000 satır × 5 sütun, 60 kare: `184.12 ms → 0.43 ms`, **427.2×**)*
- [x] 2.4. `editor_terminal.rs`: `TerminalBuffer` (`String` + `VecDeque<usize>` byte uzunlukları + 1.500+128 satır / 512+64 KiB hysteresis kırpma + UTF-16 `Position` takibi) eklendi; kırpma olmadığında `TextareaState::insert()` ile yalnızca son parça aktarılır, `copy_terminal_output` doğrudan tamponu kopyalar. *(2.500 satır / 250 batch: `11.08 ms [16.49 MB] → 0.17 ms [0.82 MB]`, **65.2×**)*
- [x] 2.5. `form_states.rs` + `app.rs` + `forms_*.rs` + `startup.rs` + `tray.rs`: 139 form entity'si 6 lazy `Option<Box<...>>` grubuna taşındı (`NetworkFormState`, `FilesFormState`, `DevtoolsFormState`, `VectorFormState`, `PluginFormState`, `RoadmapState`; açılışta `147 → 9–43` entity, **%70.7–%93.9** azalma); `startup.rs` içindeki `24ms + 16ms = 40ms` yapay gecikme kaldırıldı; `tray.rs` `set_event_handler` + `tokio::sync::mpsc::unbounded_channel` ile olay güdümlü yapıldı (`12.5 → 0` boşta uyanma/sn).

### Faz 3 — Çekirdek Kütüphane ve Yerel RAG Hızlandırması
- [x] 3.1. `src/tools/network*.rs` ve `src/tools/vector.rs`: `(follow_redirects, runtime_id)` anahtarlı `OnceLock` `shared_http_client` havuzu eklendi (istek bazlı `.timeout()` ile tek bağlantı havuzu paylaşımı); `forms_vector.rs` içindeki sıralı model+koleksiyon çağrıları `tokio::join!` ile paralelleştirildi. *(100 yerel GET: `28.15 ms → 7.30 ms`, **3.9×**)*
- [x] 3.2. `src/tools/vector_roadmap.rs`:
  - `LocalVectorDb::open` için `PRAGMA journal_mode = WAL; synchronous = NORMAL; temp_store = MEMORY; cache_size = -16000;` uygulandı.
  - `chunks_fts` (SQLite FTS5, `unicode61`) sanal tablosu, `AFTER INSERT/DELETE/UPDATE` trigger'ları ve eski DB migrasyonu (`rebuild`) eklendi; `blob_to_vec` tahsisi kaldırılıp `ValueRef::Blob` üzerinden `cosine_similarity_le_bytes` ile sıfır-tahsis taramaya ve geç `text` yüklemeye geçildi. *(5.000 chunk BM25: `41.58 → 4.95 ms` [**8.4×**], hibrit: `45.36 → 7.58 ms` [**6.0×**])*
  - `upsert_chunks` içinde `prepare_cached` + yeniden kullanılabilir `blob_buf` kullanıldı; `local_rag_ingest_dir` içinde chunk'lar dosyalar arası `48`'lik batch halinde embed edilip tek toplu transaction ile yazıldı. *(60 dosya / 360 chunk: `899.25 → 88.22 ms`, **10.2×**)*
  - `strip_html_to_text` içindeki regex `OnceLock<Option<Regex>>` + `Cow` yapıldı. *(200 HTML: `47.20 → 4.11 ms`, **11.5×**)*
  - ADR açıldı: [0004-sqlite-fts5-and-wal.md](../decisions/0004-sqlite-fts5-and-wal.md).
- [x] 3.3. `src/tools/network.rs` ve `network_more.rs`: `run_port_check` (`run_port_check_async` + `Semaphore(64)`) ve `run_probe` (`Semaphore(16)`) eşzamanlı hale getirildi; `run_download` `bytes_stream()` + `128 KiB` `tokio::io::BufWriter` akışlı dosya yazımına geçirildi. *(100 port: `20.36 s → 433.48 ms` [**47.0×**], 32 URL probe: `1.63 s → 103.06 ms` [**15.8×**], 16 MiB download: `36.24 → 22.97 ms` [**1.6×**])*
- [x] 3.4. `src/tools/files.rs`, `files_extra.rs`, `editor.rs`: `run_hash_file` tamponu `128 KiB` yapıldı; `run_dedup` içine ilk `4 KiB` kısmi SHA-256 ön-hash aşaması eklendi; `run_search`, `list_editor_files_recursive` ve `search_editor_content_ex` `ignore::WalkParallel` çok çekirdekli taramaya geçirildi. *(64 MiB hash: `80.29 → 70.36 ms`, dedup: `66.88 → 45.51 ms` [**1.5×**], `run_search`: `398.75 → 133.21 ms` [**3.0×**], editör arama: `119.33 → 24.20 ms` [**4.9×**])*

### Faz 4 — LSP Kalıcı Oturum ve WASM Modül Önbelleği
- [x] 4.1. `src/tools/editor_lsp.rs`: Tek seferlik soğuk başlatma yerine `(root_dir, language)` anahtarlı uzun ömürlü arka plan LSP oturumu (`LspSessionManager`, `Condvar` zamanlayıcı thread'i, `didOpen`, 120ms debounce'lu `didChange`, `didSave`, `didClose`, sunucu→istemci isteğine `null` yanıtı, çöken oturumda otomatik tek yeniden başlatma, 300s boşta zaman aşımı ile temiz kapanma) kuruldu; `editor_actions.rs` ve `startup.rs` içine ince yaşam döngüsü kancaları (`has_active_lsp_session`, `notify_lsp_did_change/save/close`, `shutdown_all_lsp_sessions`) bağlandı. *(gerçek `gopls` ardışık 4 `Hover`: `2.089,96 ms → 1,13 ms`, **1.849,5×**)*
- [x] 4.2. `src/tools/plugins_extra.rs`: Paylaşılan `wasmi::Engine` (`OnceLock`, `consume_fuel(true)`, `CompilationMode::Eager`) ve `(PathBuf, SystemTime)` anahtarlı, `path_aliases` ile önbellek isabetinde `fs::canonicalize` atlayan 32 kapasiteli `wasmi::Module` LRU önbelleği eklendi. *(120 fonksiyonlu WASM, 100 çağrı: `17,933 → 4,352 ms`, **4,12×**; küçük `41 B`: `4,582 → 2,867 ms`, **1,60×**)*

### Faz 5 — Derleme, Çalışma Zamanı Profili ve CI Hızlandırması
- [x] 5.1. `Cargo.toml`: Root `[profile.release]` (`strip = true`, `lto = true`, `opt-level = "z"`) aynen korunarak GUI çalışma zamanı için `[profile.release-gui]` (`inherits = "release"`, `opt-level = 3`, `lto = "thin"`, `strip = true`) eklendi, `release.yml` `build-gui` işi `--profile release-gui` kullanacak şekilde güncellendi ve ADR açıldı: [0005-release-gui-profile.md](../decisions/0005-release-gui-profile.md). *(Temiz `zez-gui`: `322,72 s → 195,65 s`, **1,65× hızlı**; `zez.exe` `release`: `11,87 MB` korundu; SHA-256 64 MiB: `78,97 → 52,86 ms`, **1,49× hızlı**)*
- [x] 5.2. `Cargo.toml`: `tokio` özellikleri `"full"` (12 özellik) yerine yalnızca kullanılan 9 özellik ile (`fs`, `io-util`, `macros`, `net`, `rt`, `rt-multi-thread`, `signal`, `sync`, `time`) sınırlandı (`io-std`, `parking_lot`, `process` kaldırıldı). *(`zez` paket sayısı: `330 → 327`, temiz `zez --release`: `122,56 → 110,59 s`, **-%9,8**)*
- [x] 5.3. `.github/workflows/ci.yml` ve `release.yml`: `Swatinem/rust-cache@v2` eklendi (`release.yml`'de `prefix-key: cli` ve `prefix-key: gui` ile ayrılmış önbellekler). *(Yerel temiz bağımlılık tabanı: `zez` `110,59 s`, `zez-gui` `195,65 s`; CI isabet oranı ilk push sonrası ölçülecek)*

## Kararlar & Notlar
- Faz 3.2 (SQLite FTS5 şema güncellemesi) ve Faz 5.1 (`release-gui` / `opt-level = 3` profili) uygulamaya geçildiğinde `wiki/decisions/` altında kısa ADR'ler açılacaktır.
- Her faz bağımsız PR/commit olarak test edilip doğrulanabilir; öncelik sırası kullanıcıya en görünür etkiyi veren Faz 1 → Faz 2 → Faz 3 → Faz 4 → Faz 5 şeklindedir.

## Ölçüm Sonuçları

### Faz 1 (2026-12-26, Windows, `d:\zez`)
| Adım | Ölçüm Senaryosu | Önce | Sonra | İyileşme |
| --- | --- | ---: | ---: | ---: |
| 1.1 | VS Code ikon keşfi (52 eklenti, 2.05 MB `package.json`, 1 isabet) | `112.67 ms` (UI bloke) | `11.54 ms` arka plan (**`0 ms`** UI) | **9.8× hızlı** tarama, **UI blokajı yok** |
| 1.2a | `format_on_save` (`rustfmt --edition 2021`, 63.7 KB dosya) | `63.84 ms` (UI bloke) | `0 ms` UI bloke (arka plan, `edit_gen` korumalı) | **UI blokajı kaldırıldı** |
| 1.2b | `show_lsp_status_modal` (4× `where.exe`) | `183.60 ms` (UI bloke) | `0 ms` UI bloke (arka plan) | **UI blokajı kaldırıldı** |
| 1.3 | Splitter sürükleme (60 karelik `on_resize`) | `60` yarışan `spawn_blocking` yazımı | `1` sıralı yazım (250ms debounce + coalescing) | **60× daha az disk yazımı** |
| 1.4 | 60s boşta polling (`git status` `26.38 ms`, `git log` `25.37 ms`, 10 sekme `metadata` `0.071 ms`) | `24× git` (`~633–1.242 ms` CPU) + UI `metadata` | `4×` aktif / `6×` SC / `2×` pasif (`~53–310 ms`), `0 ms` UI `metadata` | **4×–12× daha az `git` süreci** |
| 1.5 | 10.000 satır pipe tablosu (315.6 KB, 60 kare, `rustc -O`) | `185.02 ms` (`3.08 ms/kare`) | `2.37 ms` (`0.039 ms/kare`, `Arc<ParsedTable>`) | **78.2× daha hızlı** |

*(Doğrulama — Faz 1: `cargo fmt --all`, `cargo check --workspace`, `cargo test -p zez` [51+8+8+10 = 77/77 ok], `cargo clippy -p zez --all-targets -- -D warnings`, `cargo build -p zez-gui` [0 hata, 0 uyarı].)*

### Faz 2 (2026-12-26, Windows, `d:\zez`)
| Adım | Ölçüm Senaryosu | Önce | Sonra | İyileşme |
| --- | --- | ---: | ---: | ---: |
| 2.1 | Önizleme önbelleği (60 kare: MD `61.3 KB` + HTML `64.3 KB` + SVG `53.3 KB`, `rustc -O`) | `16.307 ms` (her karede yeniden üretim) | `0.270 ms` (`Arc`/`SharedString` önbellek + 120ms debounce) | **60.3× daha hızlı** |
| 2.2 | Dosya ağacı (2.000 düğüm, 60 kare, 30 görünür satır, `rustc -O`) | `62.59 ms` (`120.000` satır, her karede klon + ikon çözüm) | `0.574 ms` (`1.800` satır, `FlatTreeCache` + `uniform_list`) | **109.0× daha hızlı** |
| 2.3 | Tablo görünümü (10.000 satır × 5 sütun, 60 kare, filtre+sıralama, 25 görünür, `rustc -O`) | `184.12 ms` (`66.660` satır, her karede filtre+sıralama) | `0.431 ms` (`1.500` satır, `TableViewCache` + `uniform_list`) | **427.2× daha hızlı** |
| 2.4 | Terminal tamponu (2.500 satır, 250 batch tick, `rustc -O`) | `11.08 ms` (`16.49 MB` tam `.join("\n")`) | `0.17 ms` (`0.82 MB` artımlı `insert()`, `7` tam resync) | **65.2× daha hızlı**, **20.1× az kopya** |
| 2.5a | Açılışta oluşturulan GPUI form entity sayısı (`MedCliApp::from_startup_data`) | `147` peşin entity (`141` `MedCliApp` + `6` `Roadmap`) | `9–43` entity (8 çekirdek + yalnızca aktif grup; `Request`: `43`) | **%70.7–%93.9 daha az** |
| 2.5b | `startup.rs` yapay açılış gecikmesi | `24 ms + 16 ms = 40 ms` | `0 ms` | **40 ms doğrudan kazanç** |
| 2.5c | `tray.rs` boşta executor uyanma sıklığı | `12.5 uyanma/sn` (`80ms` timer polling) | `0 uyanma/sn` (`set_event_handler` + `mpsc`) | **Boşta %100 polling kaldırıldı** |

*(Doğrulama — Faz 2: `cargo fmt --all`, `cargo check --workspace` [0 uyarı], `cargo test -p zez` [51+8+8+10 = 77/77 ok], `cargo clippy -p zez --all-targets -- -D warnings` [0 uyarı], `cargo build -p zez-gui` [0 uyarı]; `smoke_test.ps1` canlı Windows GUI duman testi: Launcher, Toolkit `HTTP İsteği`, Editor `uniform_list` ağacı, `README.md` Markdown önizleme, Terminal `CMD`/`PowerShell`/`Temizle`/`Terminal` → **`[RESULT] PASS`**, `ERR_LEN=0`, görseller doğrulandı ve geçici PNG'ler temizlendi.)*

### Faz 3 (2026-12-26, Windows, `d:\zez`, `--release` profili)
| Adım | Ölçüm Senaryosu | Önce | Sonra | İyileşme |
| --- | --- | ---: | ---: | ---: |
| 3.1 | `run_request` (100 ardışık yerel keep-alive GET) | `28.15 ms` | `7.30 ms` | **3.9× daha hızlı** |
| 3.2a | `LocalVectorDb` BM25 (5.000 chunk, 5 sorgu ort.) | `41.58 ms` | `4.95 ms` | **8.4× daha hızlı** |
| 3.2b | `LocalVectorDb` hibrit BM25+vektör (5.000 chunk × 384-dim, ort.) | `45.36 ms` | `7.58 ms` | **6.0× daha hızlı** (vektör/BLOB geçici tahsisi `~15.4 MB → 0 B`) |
| 3.2c | `local_rag_ingest_dir` (60 dosya, 360 chunk, yerel mock `/v1/embeddings`) | `899.25 ms` | `88.22 ms` | **10.2× daha hızlı** |
| 3.2d | `strip_html_to_text` (200 HTML belge) | `47.20 ms` | `4.11 ms` | **11.5× daha hızlı** |
| 3.2e | `upsert_chunks` (5.000 chunk, FTS5 trigger indeks yazımı dahil) | `114.62 ms` | `197.05 ms` | +82.4 ms tek seferlik indeksleme (~3 sorguda amorti) |
| 3.3a | `run_port_check` (100 port, `127.0.0.1`, 200ms timeout) | `20.361,89 ms` | `433.48 ms` | **47.0× daha hızlı** |
| 3.3b | `run_probe` (32 URL, 50ms gecikmeli yerel sunucu) | `1.633,10 ms` | `103.06 ms` | **15.8× daha hızlı** |
| 3.3c | `run_download` (16 MiB dosya, yerel `run_serve`) | `36.24 ms` | `22.97 ms` | **1.6× daha hızlı** (`16 MiB → 128 KiB` tampon) |
| 3.4a | `run_hash_file` (64 MiB SHA-256) | `80.29 ms` | `70.36 ms` | **1.14× daha hızlı** (`128 KiB` tampon) |
| 3.4b | `run_dedup` (120 dosya / 30 MiB: 100 farklı + 10 çift) | `66.88 ms` | `45.51 ms` | **1.5× daha hızlı** (`4 KiB` kısmi ön-hash) |
| 3.4c | `run_search` (2.000 `.rs` dosya, içerik araması) | `398.75 ms` | `133.21 ms` | **3.0× daha hızlı** |
| 3.4d | `list_editor_files_recursive` (2.000 dosya) | `26.25 ms` | `21.16 ms` | **1.24× daha hızlı** |
| 3.4e | `search_editor_content_ex` (2.000 `.rs` dosya, içerik araması) | `119.33 ms` | `24.20 ms` | **4.9× daha hızlı** |

*(Doğrulama — Faz 3: `cargo fmt --all`, `cargo fmt --check`, `cargo check --workspace` [0 uyarı], `cargo test -p zez` [51+8+8+12 = 79/79 ok; eski DB→FTS5 migrasyonu, sıfır-tahsis cosine, runtime içi `run_port_check`, `tokio::join!`, `run_probe` ve iki runtime arası `shared_http_client` testleri dahil], `cargo clippy -p zez --all-targets -- -D warnings` [0 uyarı], `cargo build -p zez-gui` [0 uyarı]; `smoke_test.ps1` canlı Windows GUI duman testi: `Araç Kutusunu Aç` ve `zez,Terminal,CMD,PowerShell,Temizle` → **`[RESULT] PASS`**, `ERR_LEN=0`, görseller doğrulandı ve geçici PNG'ler temizlendi. Toplam benchmark çalışma süresi `25.76 s → 2.21 s` [**11.7×**].)*

### Faz 4 (2026-12-26, Windows, `d:\zez`, `--release` profili)
| Adım | Ölçüm Senaryosu | Önce | Sonra | İyileşme |
| --- | --- | ---: | ---: | ---: |
| 4.1a | `run_lsp_query` — gerçek `gopls` ilk soğuk sorgu (`Hover`) | `4.133,06 ms` | `558,30 ms` *(Go/OS önbelleği sıcak)* | Soğuk açılış |
| 4.1b | `run_lsp_query` — gerçek `gopls` ardışık 4 `Hover` sorgusu | `2.089,96 ms` (`522,49 ms/sorgu`) | `1,13 ms` (`0,28 ms/sorgu`) | **1.849,5× daha hızlı** (`shutdown` sonrası aktif `0`) |
| 4.2a | `run_wasm_plugin` — küçük modül (`41 B`, 100 ardışık çağrı) | `4,582 ms` (`0,0458 ms/çağrı`) | `2,867 ms` (`0,0287 ms/çağrı`) | **1,60× daha hızlı** (`path_aliases` sonrası) |
| 4.2b | `run_wasm_plugin` — orta-büyük modül (`7.986 B`, 120 fonk., 100 çağrı) | `17,933 ms` (`0,1793 ms/çağrı`; ilk `5,407 ms`) | `4,352 ms` (`0,0435 ms/çağrı`; ilk `1,087 ms`) | **4,12× daha hızlı** (ilk çağrı **5,0×**) |

*(Not: İlk `path_aliases` öncesi WASM ara ölçümünde Windows `fs::canonicalize` maliyeti nedeniyle `41 B` `5,422 ms` ve `7.986 B` `7,259 ms` ölçülmüş, isabet yolundan `canonicalize` kaldırılınca `2,867 ms` / `4,352 ms` düzeyine inmiştir. `rust-analyzer.exe` sistemde rustup proxy olarak bulunsa da bileşen kurulu olmadığından gerçek LSP ölçümü `gopls` ile yapılmış; ayrıca `editor_lsp.rs` birim testi `rustc` ile derlenen saf sahte JSON-RPC sunucusuyla tam oturum yaşam döngüsünü doğrular.)*

*(Doğrulama — Faz 4: `cargo fmt --all`, `cargo fmt --check`, `cargo check --workspace` [0 uyarı], `cargo test -p zez` [54+8+8+12 = 82/82 ok; `test_lsp_persistent_session_lifecycle_and_idle_timeout`, `wasm_lru_cache_eviction_and_mtime_invalidation` ve `run_wasm_plugin_reuses_cache_and_isolates_store` dahil], `cargo clippy -p zez --all-targets -- -D warnings` [0 uyarı], `cargo build -p zez-gui` [0 uyarı], wiki kırık link kontrolü [33 dosya, 0 kırık]; `smoke_test.ps1` canlı Windows GUI duman testi: `zez,Terminal,CMD,PowerShell,Temizle,Araç Kutusu` → **`[RESULT] PASS`**, `ERR_LEN=0`, görseller doğrulandı ve geçici PNG'ler temizlendi.)*

### Faz 5 (2026-12-26, Windows, `d:\zez`, 20 mantıksal CPU / 31.8 GB RAM, `rustc 1.100.1`)
| Adım | Ölçüm Senaryosu | Önce | Sonra | İyileşme |
| --- | --- | ---: | ---: | ---: |
| 5.1a | Temiz `zez-gui` derleme süresi (`release` vs `release-gui`) | `322,72 s` (`opt-level="z"`, `lto=true`) | `195,65 s` (`opt-level=3`, `lto="thin"`) | **1,65× daha hızlı** (`-%39,4`) |
| 5.1b | `zez-gui.exe` ikili boyutu (`release` vs `release-gui`) | `58.371.072 B` (`55,67 MB`) | `83.614.208 B` (`79,74 MB`) | `+24,07 MB` (hız takası) |
| 5.1c | Temiz `zez` CLI derleme süresi (`release` vs `release-gui`, daraltılmış `tokio`) | `110,59 s` (`opt-level="z"`, `lto=true`) | `66,82 s` (`opt-level=3`, `lto="thin"`) | **1,65× daha hızlı** (`-%39,6`) |
| 5.1d | `zez.exe` boyutu (`release` korundu vs `release-gui`) | `12.444.160 B` (`11,87 MB`, `release`) | `19.757.568 B` (`18,84 MB`, `release-gui`) | CLI **`release`'te korundu** (`-%37,0` küçük) |
| 5.1e | Çekirdek CPU çalışma zamanı (`zez.exe`, 5 çalıştırma medyanı: `hash` 64 MiB SHA-256) | `78,97 ms` | `52,86 ms` | **1,49× daha hızlı** (`-%33,1`) |
| 5.1f | Çekirdek CPU çalışma zamanı (`jq` 2,25 MB / `loc` `src/` / `search` `src/` / `local-ask`) | `48,36` / `14,67` / `16,32` / `14,78 ms` | `45,59` / `13,91` / `15,92` / `14,71 ms` | **1,03×–1,06×** (`local-ask` I/O baskın) |
| 5.2a | `tokio` özellik sayısı & `zez` bağımlılık grafiği | `full` (12 özellik), `330` paket (`parking_lot` var) | `9` özellik, `327` paket (`parking_lot` yok) | **-3 özellik / -3 paket** |
| 5.2b | Temiz `cargo build -p zez --release` (`tokio` daraltma öncesi → sonrası) | `122,56 s` / `12.460.544 B` (`11,88 MB`) | `110,59 s` / `12.444.160 B` (`11,87 MB`) | **-%9,8** (`-11,97 s`), `-16 KB` |
| 5.3 | `ci.yml` / `release.yml` `Swatinem/rust-cache@v2` | Önbellek yok (her koşuda temiz derleme) | `ci.yml` + `release.yml` (`prefix-key: cli` / `gui`) | CI'da ilk push sonrası ölçülecek *(yerel temiz taban: `zez` `110,59 s`, `zez-gui` `195,65 s`)* |

*(Doğrulama — Faz 5: `cargo fmt --all`, `cargo fmt --check`, `cargo check --workspace` [0 uyarı], `cargo test -p zez` [54+8+8+12 = 82/82 ok], `cargo clippy -p zez --all-targets -- -D warnings` [0 uyarı], `cargo build -p zez --release` [`12.444.160 B` / `11,87 MB`, root profil korundu], `cargo build -p zez-gui` [0 uyarı], `cargo build -p zez-gui --profile release-gui` [0 uyarı]; `smoke_test.ps1` canlı Windows GUI duman testi [`release-gui` ve `debug`] → **`[RESULT] PASS`**, `ERR_LEN=0`, görseller doğrulandı ve geçici PNG'ler temizlendi.)*

## Doğrulama
- [x] `cargo fmt --check` *(0 fark)*
- [x] `cargo check --workspace` *(0 uyarı)*
- [x] `cargo test -p zez` *(82/82 ok: 54 birim + 8 CLI + 8 editör + 12 roadmap)*
- [x] `cargo clippy -p zez --all-targets -- -D warnings` *(0 uyarı)*
- [x] Performans ölçümleri (öncesi/sonrası):
  - Editör ikon/açılış ve `2.000` dosyalı ağaç/arama süresi *(Faz 1.1: `112,67 → 11,54 ms` / `0 ms` UI; Faz 2.2: `62,59 → 0,57 ms` [**109,0×**]; Faz 3.4e: `119,33 → 24,20 ms` [**4,9×**])*
  - `format_on_save` sırasında UI blokaj süresi *(Faz 1.2a: `63,84 ms → 0 ms`)*
  - Büyük çıktıda (10.000 satır) Araç Kutusu render/tablo tepkiselliği *(Faz 1.5: `185,02 → 2,37 ms` [**78,2×**]; Faz 2.3: `184,12 → 0,43 ms` [**427,2×**])*
  - 5.000 chunk'lık `LocalVectorDb` hibrit arama süresi ve geçici bellek tahsisi *(Faz 3.2b: `45,36 → 7,58 ms` [**6,0×**], `~15,4 MB → 0 B`)*
  - `run_port_check` (100 port) ve `run_dedup` yürütme süresi *(Faz 3.3a: `20.361,89 → 433,48 ms` [**47,0×**]; Faz 3.4b: `66,88 → 45,51 ms` [**1,5×**])*
  - `release` vs `release-gui`, `tokio` daraltma ve CLI boyutu korunumu *(Faz 5: `zez-gui` temiz derleme `322,72 → 195,65 s` [**1,65×**], `zez.exe` `release` `11,87 MB` korundu, `tokio` `12 → 9` özellik / `330 → 327` paket)*
- [x] `crates/zez-gui/src/` değişiklikleri ve bağımlılık/profil güncellemesi sonrası `.agents/skills/zez-gui-test/SKILL.md` ile canlı Windows GUI duman testi (`release-gui` ve `debug` → `[RESULT] PASS`, `ERR_LEN=0`).

## Sonuç
5 fazlık uygulama geneli performans iyileştirme yol haritası eksiksiz tamamlandı ve doğrulandı:
- **Faz 1 (UI blokajları & çıktı önbelleği):** İkon keşfi, `format_on_save`, `where.exe` LSP kontrolleri, `quick_open`, global replace ve `git status` UI thread'inden kaldırıldı; `GuiConfig` yazımı 250ms debounce + tek sıralı yazıcıya alındı (`60 → 1`); pipe tablosu önbelleklendi (**78,2×**).
- **Faz 2 (Render & sanallaştırma):** Önizleme (**60,3×**), dosya ağacı (**109,0×**), tablo görünümü (**427,2×**) ve terminal tamponu (**65,2×**, **20,1×** az kopya) hızlandırıldı; lazy form gruplarıyla açılış entity sayısı `147 → 9–43` seviyesine indi; `40 ms` yapay gecikme ve `tray.rs` boşta polling'i (`12,5 → 0 uyanma/sn`) kaldırıldı.
- **Faz 3 (Çekirdek, ağ & yerel SQLite RAG):** Paylaşılan `reqwest::Client` (**3,9×**), SQLite `WAL` + `FTS5` + sıfır-tahsis cosine (**6,0×–8,4×**), batch ingest (**10,2×**), `OnceLock<Regex>` (**11,5×**), paralel port/probe (**47,0×** / **15,8×**), akışlı download, kısmi hash'li `dedup` ve `ignore::WalkParallel` arama (**3,0×–4,9×**) uygulandı ([0004-sqlite-fts5-and-wal.md](../decisions/0004-sqlite-fts5-and-wal.md)).
- **Faz 4 (LSP & WASM):** Kalıcı `LspSessionManager` (gerçek `gopls` ardışık 4 `Hover`: **1.849,5×**) ve `wasmi` `Engine`/`Module` LRU önbelleği (120 fonk. modül: **4,12×**) devreye alındı.
- **Faz 5 (Profil, `tokio` & CI):** Root `[profile.release]` (`opt-level = "z"`, `lto = true`, `strip = true`) korunarak `[profile.release-gui]` (`opt-level = 3`, `lto = "thin"`) eklendi (**1,65×** hızlı GUI temiz derleme, `hash` 64 MiB **1,49×**, `zez.exe` `11,87 MB` korundu; [0005-release-gui-profile.md](../decisions/0005-release-gui-profile.md)); `tokio` `full` → 9 özellik (`330 → 327` paket, temiz derleme **-%9,8**); `ci.yml` ve `release.yml` içine `Swatinem/rust-cache@v2` eklendi.

Özet kayıt [log.md](../log.md) ve [index.md](../index.md) dosyalarına eklendi.
