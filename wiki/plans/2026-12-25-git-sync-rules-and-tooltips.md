# Plan: Git Sync Kuralları, Buton Aktif/Pasif Mantığı ve Tooltip İpuçları

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-25
- **İstek özeti:** Git panelindeki `Sync` tuşunun commit sonrasında sorunsuz çalışması, tüm Git butonlarının standart Git kurallarına göre aktif/pasif edilmesi ve panel/editör genelindeki butonların üzerine gelindiğinde açıklayıcı ipucu (tooltip) gösterilmesi.

## Kapsam
1. `src/tools/editor_git.rs`:
   - `GitRepoStatus` alanları: `has_remote`, `default_remote`, `is_detached`, `has_commits` ve yardımcı metotlar (`has_tracked_changes`, `can_pull`, `can_push`, `can_sync`).
   - `parse_branch_header`: `[gone]` uzak dal durumunu `upstream = None` + `default_remote` olarak ele alma.
   - `git_sync` ve `git_push`: upstream olmayan yeni dallarda `git push -u <remote> <branch>` desteği; `ahead == 0` iken gereksiz push atlanması; izlenen dosya kirli ise net hata mesajı.
   - Çevrimdışı bare-repo birim testi + tüm aktif/pasif kural testleri.
2. `crates/zez-gui/src/{editor_view,editor_actions}.rs`:
   - `git_refresh_pending` bayrağı ile işlem sonrası yarış durumunu (yutulan yenilemeyi) önleme.
   - `git_commit_input` `InputEvent::Change` aboneliği ile Commit butonunun canlı aktif/pasif güncellenmesi.
3. `crates/zez-gui/src/{editor_git_ui,editor_tree,editor_view,locales}.rs`:
   - Activity Bar butonları `Button::on_click` + AccessKit uyumlu hale getirildi (`on_mouse_down` kaldırıldı).
   - Sync butonuna ayırt edici `IconName::ArrowUpDown` ikonu.
   - Standart Git kurallarına göre Commit, Sync, Pull, Push, Stage/Unstage, Discard ve Refresh aktif/pasif durumları.
   - Activity Bar, Git paneli, Diff araç çubuğu, Explorer başlık ve Editör üst çubuk butonlarına TR/EN `tooltip` ipuçları.
   - `locales.rs` içindeki önceden kalma `"discard"` ve `"open_file"` yinelenen anahtarları temizlendi (`git_discard`).

## Doğrulama Sonuçları
- `cargo fmt --check`: geçti (0 fark).
- `cargo test -p zez`: **68 geçti, 0 hata** (`test_git_action_enable_rules`, `test_git_sync_after_commit_with_local_bare_remote` dahil).
- `cargo test -p zez-gui`: **3 geçti, 0 hata** (tüm `locales` testleri yeşil).
- `cargo clippy -p zez --all-targets -- -D warnings`: geçti (0 uyarı).
- `cargo build -p zez-gui`: geçti (0 uyarı).
- İzole `smoke_test.ps1` canlı Git testi (commit sonrası `↓0 ↑1` → **`Eşitle`** tıklaması → bare remote'a push + Push pasifleşti): **`[RESULT] PASS`**, ekran görüntüleri incelendi ve geçici dosyalar temizlendi.
