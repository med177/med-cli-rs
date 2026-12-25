# Plan: VS Code Activity Bar, Commit Geçmişi ve Yan Yana Renkli Diff

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-25
- **Dal / Commit:** çalışma dizini
- **Etkilenen Alanlar:** `src/tools/editor_git.rs`, `src/lib.rs`, `crates/zez-gui/src/{locales,editor_view,editor_tree,editor_git_ui,editor_actions}.rs`

## Amaç
Kod editörü görsel yerleşimini kullanıcının alışık olduğu VS Code düzenine hizalamak:
1. En solda yukarıdan aşağıya ikonlu Activity Bar (`Dosyalar`, `Ara`, `Kaynak Kontrol` + değişiklik rozeti).
2. Kaynak Kontrol panelinde üstte depo/branch/commit/sync, ortada `Aşamalı` / `Değişiklikler`, en altta son commit listesi (`Geçmiş`).
3. Editör içi Git Diff görünümünün varsayılan olarak **yan yana (side-by-side)**, eklenen/silinen satır ve satır içi değişiklik vurgulu (renkli/formatlı) açılması.

## Adımlar
- [x] 1. `src/tools/editor_git.rs`: `GitCommitSummary`, `fetch_editor_git_log`, `parse_git_log`, `SideBySideDiffRow` ve `build_side_by_side_diff` (satır içi prefix/suffix vurgu aralığı dahil) + birim testleri.
- [x] 2. `editor_view.rs` / `editor_tree.rs`: En sola 44px dikey Activity Bar (`Files`, `Search`, `GitBranch` + sayı rozeti); yatay `DOSYALAR | Git` şeridini kaldırma.
- [x] 3. `editor_git_ui.rs`: Source Control paneline alt **Son Commitler** listesi (`git log` arka planda yüklenir) + varsayılan **Yan Yana** renkli Diff görünümü (`Yan Yana` / `Birleşik` geçişiyle).
- [x] 4. `fmt`, `test`, `clippy`, `build` ve canlı GUI ekran görüntüsü doğrulaması + wiki kapanışı.

## Doğrulama
- [x] `cargo fmt --check` (temiz)
- [x] `cargo test -p zez` (66/66 geçti — `test_build_side_by_side_diff_and_git_log` dahil)
- [x] `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı)
- [x] `cargo build -p zez-gui` (0 uyarı)
- [x] Canlı GUI ekran görüntüsü (`smoke_test.ps1` → **`[RESULT] PASS`**, `StyledText` satır içi vurgu ve taşma düzeltmesi görsel olarak doğrulandı).
