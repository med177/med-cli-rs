# Plan: VS Code Tarzı GitHub Actions Paneli (Ağaç Yapısı + Settings)

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-25
- **Dal / Commit:** `main`
- **Etkilenen Alanlar:** `src/tools/editor_github.rs`, `src/lib.rs`, `crates/zez-gui/src/editor_github_ui.rs`, `crates/zez-gui/src/editor_view.rs`, `crates/zez-gui/src/editor_actions.rs`, `crates/zez-gui/src/locales.rs`

## Amaç
Kod editöründeki GitHub Actions sol panelini VS Code GitHub Actions eklentisinin yerleşimi ve yetenekleriyle eşleştirmek: üstte `Current Branch` altında açılabilir `Workflow #N → job → step` ağacı, ortada açılabilir `Workflows` listesi ve altta `Settings` (`Environments`, `Secrets`, `Variables`) yönetimi.

## Kapsam
- **Dahil:**
  - `src/tools/editor_github.rs`: `run.number` desteği, `fetch_github_run_jobs` (job ve step listesi), `cancel_github_workflow_run`, `rerun_github_job`, `list/set/delete` helpers (`environments`, `secrets`, `variables`), stdin üzerinden güvenli secret/variable yazma ve çevrimdışı birim testleri.
  - `crates/zez-gui/src/editor_github_ui.rs`:
    - Daraltılabilir `Current Branch` bölümü (aktif git dalı çalıştırmaları, `CI #21 → verify → Set up job / ...` ağacı, adım tıklayınca ilgili job/step logu, iptal / yeniden çalıştırma / tarayıcıda açma).
    - Daraltılabilir `Workflows` bölümü (alta taşındı; her workflow açılınca ilgili son çalıştırmalar ağacı, YAML açma, manuel tetikleme).
    - Daraltılabilir `Settings` bölümü (`Environments`, `Secrets`, `Variables` alt ağaçları, ekleme/düzenleme ve onaylı silme modalları).
    - Actions Log modalında job/step filtre çipi ve filtre temizleme.
  - `crates/zez-gui/src/locales.rs`: Yeni TR/EN etiketler ve tooltip ipuçları.
- **Hariç:**
  - Gerçek GitHub repository ayarlarına otomatik testten yazma/silme.
  - YAML workflow düzenleyici / şema doğrulayıcı.

## Adımlar
- [x] 1. Çekirdek `src/tools/editor_github.rs` ve `src/lib.rs` re-export'larını genişlet, çevrimdışı birim testleri ekle.
- [x] 2. `locales.rs`, `editor_view.rs` ve `editor_actions.rs` üzerinde gerekli durum alanlarını, modalları ve çevirileri ekle.
- [x] 3. `editor_github_ui.rs` içinde `Current Branch`, `Workflows` ve `Settings` bölümlerini VS Code ağacı olarak uygula.
- [x] 4. `cargo fmt --check`, `cargo test -p zez`, `cargo test -p zez-gui`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo build -p zez-gui` ve izole canlı GUI smoke-test/screenshot ile doğrula.
- [x] 5. Planı `tamamlandı` yap, `wiki/log.md` ve `wiki/index.md` dosyalarını güncelle.

## Kararlar & Notlar
- Tek `gh run list --limit 30` çağrısıyla hem `Current Branch` hem `Workflows` alt çalıştırmaları beslenir.
- `jobs` / `steps` bilgileri yalnızca kullanıcı ilgili çalıştırmayı açtığında (lazy) `gh run view <id> --json jobs` ile alınır ve önbelleğe konur.
- Secret değerleri CLI argümanına verilmez; `gh secret set <NAME>` komutuna `stdin` üzerinden aktarılır ve işlem sonrası form alanları temizlenir.

## Doğrulama
- [x] `cargo fmt --check`
- [x] `cargo test -p zez` (73/73)
- [x] `cargo test -p zez-gui` (3/3)
- [x] `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı)
- [x] `cargo build -p zez-gui` (0 uyarı)
- [x] Canlı GUI smoke test (`zez`, `GitHub Actions`, `CI #21`, `verify`, `CI`, `Environments`, `Secrets`, `Variables`) ve ekran görüntüsü incelemesi (`[RESULT] PASS`)

## Sonuç
VS Code GitHub Actions yerleşimi ve yetenekleri tamamlandı (`wiki/log.md`).
