# ADR 0005: GUI Çalışma Zamanı için Ayrı `[profile.release-gui]` Profili

- **Durum:** Kabul edildi
- **Tarih:** 2026-12-26

## Bağlam
Root `Cargo.toml` içindeki `[profile.release]` (`strip = true`, `lto = true`, `opt-level = "z"`) tek ikili dağıtılan `zez` CLI boyutunu küçük tutmak için zorunludur. Ancak bu profil `zez-gui` ve sıcak bağımlılıklarına (`gpui-kit`, 16 `tree-sitter` grameri, `resvg`, `image`, `rusqlite`, `sha2`, `serde_json`, `wasmi`) da uygulandığında hem temiz derleme süresini uzatıyor hem de yoğun CPU döngülerinde çalışma zamanı hızını düşürüyordu.

## Değerlendirilen Seçenekler
1. **`[profile.release]` profilini değiştirmek:** Root `zez` CLI boyut optimizasyonunu (`opt-level = "z"`) bozacağı için reddedildi.
2. **`[profile.release.package.zez-gui] opt-level = 3`:** Yalnızca ince GUI arayüz kabuğunu hızlandırır; asıl sıcak kod barındıran bağımlılıklar (`gpui-kit`, `tree-sitter`, `image`, `rusqlite`) `opt-level = "z"` olarak kaldığı için yeterli etki sağlamaz.
3. **Ayrı `[profile.release-gui]` (`inherits = "release"`, `opt-level = 3`, `lto = "thin"`, `strip = true`):** Root `[profile.release]` ayarlarını hiç bozmadan tüm GUI ve bağımlılık grafiğini hız için derler, `thin` LTO ile derleme süresini belirgin şekilde kısaltır.

## Karar
- Root `[profile.release]` (`strip = true`, `lto = true`, `opt-level = "z"`) **aynen korunur** (`cargo build -p zez --release`).
- `Cargo.toml` içine `[profile.release-gui]` (`inherits = "release"`, `opt-level = 3`, `lto = "thin"`, `strip = true`) eklenir.
- `.github/workflows/release.yml` içindeki `build-gui` işi `--profile release-gui` ile derlenir ve `target/<target>/release-gui/<bin>` dosyasını paketler; `build-cli` işi `--release` kullanmaya devam eder.

## Sonuçlar (Ölçülen)
- **CLI boyutu korundu:** `zez.exe` (`release`) `11,87 MB` (`12.444.160 B`) kaldı; `release-gui` ile derlenseydi `18,84 MB` (`19.757.568 B`) olacaktı (`+58,8%`).
- **GUI derleme hızı:** Temiz `zez-gui` derlemesi `322,72 s` (`release`) → **`195,65 s`** (`release-gui`) (**1,65× daha hızlı**, `-%39,4`).
- **GUI ikili boyutu:** `zez-gui.exe` `55,67 MB` → `79,74 MB` (`+24,07 MB`, `opt-level = 3` + `thin` LTO beklenen takası).
- **Çekirdek CPU hızı (`zez.exe`, 5 çalıştırma medyanı):** 64 MiB SHA-256 `78,97 ms → 52,86 ms` (**1,49×**), 2,25 MB `jq` `48,36 → 45,59 ms` (**1,06×**), `loc` `14,67 → 13,91 ms` (**1,05×**), `search` `16,32 → 15,92 ms` (**1,03×**).
