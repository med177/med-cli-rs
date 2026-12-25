# Plan: VS Code Tarzı Git Kaynak Kontrol Paneli ve Editör İçi Renkli Diff

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-25
- **Dal / Commit:** çalışma dizini
- **Etkilenen Alanlar:** `src/tools/editor_git.rs`, `src/lib.rs`, `crates/zez-gui/src/{main,locales,editor_view,editor_actions,editor_tree,editor_git_ui}.rs`

## Amaç
Kod editöründeki basit `Git Diff` modalını ve salt salt-okunur rozetleri, VS Code Source Control deneyimine yaklaştırmak: sol kenar çubuğunda `Dosyalar | Git` geçişli Kaynak Kontrol paneli, `Stage`/`Unstage`, güvenli `Discard (Geri Al)`, `Commit`, `Pull`/`Push`/`Sync`, ve değişiklikleri doğrudan editör alanında satır numaralı, renkli ve formatlı gösteren entegre Diff görünümü.

## Kapsam
- **Dahil:**
  - `src/tools/editor_git.rs`: `staged`/`unstaged`/`ahead`/`behind`/`upstream` ayrıştırma, `git_stage_*`, `git_unstage_*`, `git_discard_file`, `git_commit`, `git_pull`, `git_push`, `git_sync`, `get_editor_git_diff_scoped` (untracked sentetik diff dahil) ve `parse_unified_diff` (eski/yeni satır numaralı renkli diff satırları).
  - `crates/zez-gui/src/editor_git_ui.rs`: Sol panelde `Git` Kaynak Kontrol görünümü (`Aşamalı Değişiklikler`, `Değişiklikler`, mesaj kutusu, `Commit`, `Sync`/`Pull`/`Push`, `Stage`/`Unstage`/`Discard` + onay modalı) ve editör içi renkli/çift satır numaralı Diff sekmesi (`+N -M` özeti, `Dosyayı Aç`, `Stage`/`Unstage`/`Geri Al`).
  - Durum çubuğunda `⎇ main ↓N ↑M` göstergesi (tıklanınca Git panelini açar).
  - `cargo fmt`, `cargo test -p zez`, `cargo clippy`, `cargo build -p zez-gui` ve canlı `smoke_test.ps1` + ekran görüntüsü doğrulaması.
- **Hariç:**
  - İnteraktif rebase, merge conflict 3-way çözücü ve branch graph grafiği (gerekirse sonraki adımda planlanır).

## Adımlar
- [x] 1. `wiki/plans/` planını oluştur ve `src/tools/editor_git.rs` çekirdeğini + testlerini genişlet.
- [x] 2. `crates/zez-gui/src/editor_git_ui.rs` modülünü ekle ve sol panelde `Dosyalar | Git` geçişini kur.
- [x] 3. Editör içi formatlı/renkli Diff sekmesini, `ConfirmGitDiscard` onayını ve arka plan `Sync`/`Pull`/`Push`/`Commit` akışını bağla.
- [x] 4. `fmt`, `test`, `clippy`, `build` ve canlı GUI testi (Kaynak Kontrol + renkli Diff ekran görüntüleri) ile doğrula ve wiki'yi kapat.

## Kararlar & Notlar
- Ağ kullanan `git pull`, `git push`, `git sync` işlemleri `cx.background_executor()` üzerinde `git_busy` bayrağı ile çalışır; arayüz donmaz.
- Geri alma (`Discard`) işlemi her zaman `EditorModal::ConfirmGitDiscard` onayı ister; izlenmeyen (`U`) dosyalarda depo kökü sınır kontrolü (`starts_with(root)`) uygulanır.
- Diff görünümü mevcut `render_editor_body` içinde `active_diff` olarak açılır; normal dosya sekmeleriyle birlikte sekme çubuğunda **`⇄ dosya.rs`** sekmesi olarak görünür.

## Doğrulama
- [x] `cargo fmt --check` (temiz)
- [x] `cargo test -p zez` (65/65 geçti — `test_parse_git_porcelain_extended`, `test_parse_unified_diff_line_numbers`, `test_git_stage_unstage_discard_commit_lifecycle` dahil)
- [x] `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı)
- [x] `cargo build -p zez-gui` (0 uyarı)
- [x] İzole `smoke_test.ps1 -Clicks "Kod Editörü,⎇ main,src/lib.rs"` + 2 ekran görüntüsü doğrulaması (`[RESULT] PASS`, `ERR_LEN=0`, tam genişlik diff başlık/hunk hizalaması doğrulandı).

## Sonuç
VS Code tarzı Git Kaynak Kontrol paneli ve editör içi renkli Diff görünümü tamamlandı. Özet [log.md](../log.md) dosyasına eklendi.
