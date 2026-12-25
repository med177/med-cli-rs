# Plan: Kod Editörü Kullanışlılık ve Yetenek Yol Haritası

- **Durum:** `tamamlandı`
- **Tarih:** 2026-12-25
- **Dal / Commit:** çalışma dizini
- **Etkilenen Alanlar:** `src/tools/editor*.rs`, `src/tools/config.rs`, `src/lib.rs`, `crates/zez-gui/src/{main,prelude,locales,startup,editor_view,editor_actions,editor_tree,editor_terminal,editor_launch}.rs`

## Amaç
`zez` yerleşik kod editörünü önerilen sırayla (4 paket halinde) adım adım güçlendirmek; her adımın sonunda derleme, otomatik testler, canlı GUI testi (`smoke_test.ps1` + ekran görüntüsü) yaparak bu plandaki maddeleri işaretleyerek ilerlemek.

## Kapsam & Paket Sırası

### Paket 1 — Günlük Hız
- [x] **1.1** `Ctrl+P` Hızlı Dosya Aç (fuzzy arama, klavye Enter/Escape, anlık filtreleme, dosya ikonu ve göreli yol).
- [x] **1.2** Terminal `↑` / `↓` komut geçmişi gezinme + çıktıdaki `dosya:satır[:sütun]` derleyici hata yollarına tıklayıp ilgili dosya ve satıra zıplama.
- [x] **1.3** Sekme ergonomisi: sağ tık menüsü (`Diğerlerini Kapat`, `Sağdakileri Kapat`, `Tümünü Kapat`, `Göreli Yolu Kopyala`), orta tıkla kapatma, `Ctrl+Tab` / `Ctrl+Shift+Tab` sekme geçişi.
- [x] **1.4** Breadcrumb (aktif dosya göreli yolu: `src › tools › editor.rs`).
- [x] **1.5** Paket 1 doğrulama: `cargo fmt --check`, `cargo test -p zez`, `cargo clippy -p zez --all-targets -- -D warnings`, `cargo build -p zez-gui`, canlı `smoke_test.ps1` + ekran görüntüsü kontrolü.

### Paket 2 — Arama & Güvenlik
- [x] **2.1** `Ctrl+Shift+F` Proje içi Global Arama & Değiştirme (satır önizlemesi, tıklanınca dosya:satıra atlama, toplu değiştirme).
- [x] **2.2** Diskten dış değişiklik algılama (temiz sekmeyi otomatik yenileme, kirliyse uyarı/yeniden yükle).
- [x] **2.3** `Format on Save` ve `Auto-Save` (kalıcı `GuiConfig` anahtarlarıyla).
- [x] **2.4** Paket 2 doğrulama (`fmt`, `test`, `clippy`, `build`, canlı GUI testi).

### Paket 3 — IDE Çekirdeği
- [x] **3.1** Hafif Git entegrasyonu (dosya ağacında `M`/`A`/`U` rozeti, durum çubuğunda aktif branch, diff görüntüleme).
- [x] **3.2** Bölünmüş Editör (Split Editor — yan yana iki dosya).
- [x] **3.3** Seçili metinden Araç Kutusu kısayolları (`JSON Formatla`, `Base64/JWT`, `Hash`, `Regex`, `Diff`).
- [x] **3.4** Paket 3 doğrulama (`fmt`, `test`, `clippy`, `build`, canlı GUI testi).

### Paket 4 — İleri
- [x] **4.1** Kademeli LSP desteği (`Problems`, `F12` Tanıma Git, `Hover`).
- [x] **4.2** Yerel RAG yan paneli ("Projeme Sor").
- [x] **4.3** Paket 4 doğrulama (`fmt`, `test`, `clippy`, `build`, canlı GUI testi).

## Kararlar & Notlar
- Çekirdek iş mantığı (`fuzzy` dosya arama, terminal hata yolu ayrıştırma, global arama/değiştirme, git durumu) `src/tools/` altında tutulacak ve `src/lib.rs` üzerinden dışa aktarılacak.
- Tüm kullanıcıya dönük metinler `locales.rs` ile **TUR/ENG** çift dilli olacak.
- Her paket sonunda `smoke_test.ps1` izole `%APPDATA%` ile çalıştırılıp gerçek kullanıcı `gui_state.json` dosyası korunacak.

## Doğrulama Günlüğü
- **Paket 1 (2026-12-25):** `cargo fmt --all`, `cargo test -p zez` (61/61), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), izole `smoke_test.ps1 -Clicks "Kod Editörü,Ctrl+P"` + ekran görüntüsü → **`[RESULT] PASS`**. Breadcrumb ve VS Code ikonlu Hızlı Dosya Aç modalı doğrulandı.
- **Paket 2 (2026-12-25):** `cargo fmt --all`, `cargo test -p zez` (61/61), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), izole `smoke_test.ps1 -Clicks "Kod Editörü,Ctrl+Shift+F"` + ekran görüntüsü → **`[RESULT] PASS`**. Dosyalarda Ara/Değiştir modalı, dış değişiklik algılama ve kalıcı `Format on Save`/`Auto Save` doğrulandı.
- **Paket 3 (2026-12-25):** `cargo fmt --all`, `cargo test -p zez` (62/62), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), izole `smoke_test.ps1 -Clicks "Kod Editörü,⎇ main"` + ekran görüntüsü → **`[RESULT] PASS`**. Durum çubuğunda `⎇ main` rozeti ve `Git Diff: lib.rs` modalı, ağaçta `M`/`A`/`U` rozetleri, yan yana Split Editor ve seçili metin `zez` araç kısayolları doğrulandı.
- **Paket 4 (2026-12-25):** `cargo fmt --check` (temiz), `cargo test -p zez` (63/63), `cargo clippy -p zez --all-targets -- -D warnings` (0 uyarı), `cargo build -p zez-gui` (0 uyarı), izole `smoke_test.ps1 -Clicks "Kod Editörü,Projeme Sor"` + ekran görüntüsü → **`[RESULT] PASS`**. Kademeli LSP (`F12` Tanıma Git, Hover, Durum) ve çevrimdışı yerel SQLite RAG `Projeme Sor` modalı doğrulandı.

## Sonuç
4 paketin tamamı adım adım uygulanıp canlı GUI testi ve ekran görüntüsü kontrolleriyle tamamlandı. Özet [log.md](../log.md) dosyasına eklendi.
