# Plan: VS Code Tarzı Sol Arama Paneli ve GitHub Actions Paneli

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-25
- **İstek özeti:** Dosya arama/değiştirme kısmının modal yerine sol kenar çubuğunda VS Code tarzı bir panel olarak çalışması ve Activity Bar'daki robot kafası (`Projeme Sor`) ikonunun yerine GitHub Actions tetikleme/izleme panelinin eklenmesi.

## Kapsam
1. **Çekirdek (`src/tools/editor_github.rs`, `src/tools/mod.rs`, `src/lib.rs`):**
   - `.github/workflows/*.yml|*.yaml` ayrıştırma (`serde_yaml_ng`), `workflow_dispatch` ve `inputs` desteği.
   - `gh` CLI üzerinden çalıştırma listesi (`fetch_github_workflow_runs`), tetikleme (`trigger_github_workflow`), yeniden çalıştırma (`rerun_github_workflow`), log okuma (`fetch_github_run_log`) ve güvenli tarayıcı açma.
   - Çevrimdışı birim testleri.
2. **Sol Arama & Değiştirme Paneli (`crates/zez-gui/src/editor_search_ui.rs`):**
   - `EditorSidebarMode::Search`: arama/değiştirme girdileri, `Aa` büyük/küçük harf, dosya bazlı gruplanmış ve açılır/kapanır sonuç listesi, satır tıklayınca editörde doğrudan ilgili konuma atlama.
   - Arka plan (`cx.background_executor()`) asenkron arama ve yarış önleme sayacı.
3. **GitHub Actions Paneli (`crates/zez-gui/src/editor_github_ui.rs`):**
   - `EditorSidebarMode::GitHubActions`: Activity Bar'da `IconName::Workflow` ikonu (robot kafası kaldırıldı).
   - Yerel workflow listesi (YAML açma, `workflow_dispatch` tetikleme modalı: branch + varsa input alanları).
   - Son çalıştırmalar listesi (`gh` varsa): durum ikonu, log görüntüleme, yeniden çalıştırma, tarayıcıda açma.
4. **Bağlantı & Temizlik:**
   - `EditorModal::GlobalSearch` kaldırılıp `Ctrl+Shift+F`, menü ve üst çubuk araması sol panele yönlendirildi.
   - Üst araç çubuğundaki robot kafası (`ed-ask-project-btn`) kaldırıldı.
   - Tüm yeni butonlara TR/EN tooltip eklendi.

## Doğrulama Sonuçları
- `cargo fmt --check`: geçti (0 fark).
- `cargo test -p zez`: **70 geçti, 0 hata** (`test_parse_workflow_yaml_triggers_and_inputs`, `test_parse_gh_runs_json_and_dispatch_args` dahil).
- `cargo test -p zez-gui`: **3 geçti, 0 hata**.
- `cargo clippy -p zez --all-targets -- -D warnings`: geçti (0 uyarı).
- `cargo build -p zez-gui`: geçti (0 uyarı).
- İzole canlı `smoke_test.ps1` (`ARAMA` paneli, `GITHUB ACTIONS` paneli ve `Release Çalıştır` modalı): **`[RESULT] PASS`**, ekran görüntüleri incelendi (`CI` pasif, `Release` aktif, robot ikonu yok), geçici dosyalar temizlendi.
