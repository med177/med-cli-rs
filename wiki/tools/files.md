# Dosya & Sistem Araçları (24 araç)

**Kaynaklar:** `src/tools/{files,files_extra,files_more,extras,files_roadmap}.rs` | **CLI:** `src/main.rs`, `src/cli/files.rs` | **GUI:** `forms_files*`, `forms_extras`, `forms_roadmap`.

`run_hash_file` `128 KiB` okuma tamponu, `run_dedup` ilk `4 KiB` kısmi SHA-256 ön-hash aşaması ve `run_search` (`editor.rs` ile birlikte) `ignore::WalkParallel` çok çekirdekli tarama kullanır.

| Araç | Kısa Açıklama |
| --- | --- |
| `copy` | Dosya/dizin kopyalama (`--recursive`) |
| `hash` | `SHA-256` / `MD5` hesaplama ve doğrulama |
| `search` | Dosya adı ve içerik arama |
| `du` | Boyut sıralı dizin analizi |
| `archive` | `.zip` / `.tar.gz` oluşturma ve çıkarma |
| `dedup` | SHA-256 tekrarlayan dosya bulucu |
| `rename` | Toplu yeniden adlandırma (varsayılan dry-run) |
| `watch` | Polling dosya/dizin izleyici |
| `sysinfo` | OS, CPU, RAM ve disk özeti |
| `env` | `.env` doğrulama ve `.env.example` farkı |
| `eol` | `CRLF` ↔ `LF` dönüşümü |
| `loc` | Kod/yorum/boş satır sayacı |
| `split` | Büyük dosya bölme ve birleştirme |
| `ps` | Süreç listeleme ve filtreleme |
| `clean` | Derleme artığı temizleme (dry-run) |
| `clip` | Sistem panosu okuma/yazma |
| `secrets` | Maskeli API anahtarı / token / private key tarayıcı |
| `tail` | Son N satır okuma, filtreleme ve canlı takip (`-f`) |
| `sync` | SHA-256 tek yönlü dizin senkronizasyonu (dry-run/`--apply`) |
| `encrypt` / `decrypt` | `AES-256-GCM` + `Argon2id` dosya şifreleme/çözme (`ZEZ1`) |
| `image` | EXIF okuma, yeniden boyutlandırma, dönüştürme ve EXIF temizleme |
| `pdf` | Bilgi, metin çıkarma, birleştirme ve sayfalara bölme |
| `tree` | `.gitignore` uyumlu dizin ağacı |
| `replace` | Dizin geneli regex arama-değiştirme (dry-run/`--apply`) |
