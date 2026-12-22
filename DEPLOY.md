# Derleme, Cross-Compilation ve Sürüm (Deploy) Rehberi

Bu rehber, `med-cli-rs` CLI ve `med-cli-gui` masaüstü uygulamalarını farklı işletim sistemleri için derlemek ve GitHub Actions ile otomatik sürüm (release) üretmek için başvuru dokümanıdır.

---

## 1. Yerel Release Derlemesi

### CLI (`med-cli-rs`)
Kök `Cargo.toml` içindeki `[profile.release]` ayarları (`strip = true`, `lto = true`, `opt-level = "z"`) boyut optimizasyonu için yapılandırılmıştır:

```bash
cargo build -p med-cli-rs --release
```

Çıktı konumu:
- Windows: `target/release/med-cli-rs.exe`
- Linux / macOS: `target/release/med-cli-rs`

### Masaüstü GUI (`med-cli-gui`)
```bash
cargo build -p med-cli-gui --release
```

> Not: `gpui-kit` güncel kararlı Rust sürümünü (`rustup update stable`) gerektirir.

---

## 2. Cross-Compilation (Farklı İşletim Sistemleri İçin)

Rust'ta cross-compilation yerleşik olarak desteklenir; ancak hedef platformun SDK ve bağlayıcı (linker) gereksinimleri farklılık gösterir.

### Önce Hedef (Target) Ekle

```bash
# Linux (GNU) için
rustup target add x86_64-unknown-linux-gnu

# Linux (MUSL) için — en uyumlu, statik binary üretir
rustup target add x86_64-unknown-linux-musl

# macOS için
rustup target add x86_64-apple-darwin
rustup target add aarch64-apple-darwin   # Apple Silicon (M1/M2/M3/M4)
```

### Linux İçin En Kolay Yol: `cross` (Docker kullanır)

```bash
cargo install cross
cross build -p med-cli-rs --release --target x86_64-unknown-linux-musl
```

`cross`, Docker ile gerçek bir Linux ortamında derleme yapar. `musl` hedefi statik binary ürettiği için hedef makinede ekstra sistem kütüphanesi gerekmez.

> Not: Projede `native-tls` (`openssl` Linux tarafında) kullanıldığı için yerel `cargo build --target x86_64-unknown-linux-musl` yerine Docker tabanlı `cross` veya GitHub Actions (`ubuntu-latest`) kullanmak çok daha sorunsuzdur.

### macOS İçin

macOS hedefleri cross-compilation sırasında Apple'ın SDK'sına ihtiyaç duyar (Xcode lisansı gereği). Pratikte iki seçenek vardır:
- **Gerçek bir Mac üzerinde** derlemek
- **GitHub Actions (CI/CD)** üzerinde `macos-latest` runner ile derlemek (aşağıda)

---

## 3. GitHub Actions ile Otomatik Derleme ve Release

Bu depodaki aktif workflow dosyası: [`.github/workflows/release.yml`](.github/workflows/release.yml)

Her `v*` etiketi pushlandığında (veya GitHub Actions sekmesinden elle `workflow_dispatch` ile tetiklendiğinde) 3 platform için otomatik CLI binary'si üretilir:

- `med-cli-rs-windows-x64.exe` (`x86_64-pc-windows-msvc`)
- `med-cli-rs-linux-x64` (`x86_64-unknown-linux-musl`)
- `med-cli-rs-macos-arm64` (`aarch64-apple-darwin`)

### Yeni Sürüm (Tag) Yayınlama

```bash
git tag v0.1.0
git push origin v0.1.0
```

Push sonrası GitHub deposunun **Actions** sekmesinden 3 işletim sistemine ait hazır artifact'leri indirebilirsin.

### Referans Workflow Yapısı

```yaml
name: Release

on:
  push:
    tags:
      - "v*"
  workflow_dispatch:

jobs:
  build-cli:
    strategy:
      matrix:
        include:
          - os: windows-latest
            target: x86_64-pc-windows-msvc
            bin: med-cli-rs.exe
            artifact: med-cli-rs-windows-x64.exe
          - os: ubuntu-latest
            target: x86_64-unknown-linux-musl
            bin: med-cli-rs
            artifact: med-cli-rs-linux-x64
          - os: macos-latest
            target: aarch64-apple-darwin
            bin: med-cli-rs
            artifact: med-cli-rs-macos-arm64

    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4

      - name: Rust kurulumu
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}

      - name: musl-tools kurulumu (Linux)
        if: matrix.target == 'x86_64-unknown-linux-musl'
        run: sudo apt-get update && sudo apt-get install -y musl-tools

      - name: Testler
        if: matrix.os != 'ubuntu-latest'
        run: cargo test -p med-cli-rs

      - name: CLI Release derlemesi
        run: cargo build -p med-cli-rs --release --target ${{ matrix.target }}

      - name: Çıktıyı yeniden adlandır
        shell: bash
        run: cp "target/${{ matrix.target }}/release/${{ matrix.bin }}" "${{ matrix.artifact }}"

      - name: Artifact yükle
        uses: actions/upload-artifact@v4
        with:
          name: ${{ matrix.artifact }}
          path: ${{ matrix.artifact }}
```

### İpucu: Doğrudan GitHub Releases Sayfasına Eklemek
Artifact yerine doğrudan GitHub **Releases** sayfasına yüklemek istersen workflow'un son adımına `softprops/action-gh-release@v2` eklenebilir (tag push event'i ile tetiklendiğinde çalışır ve repoda `permissions: contents: write` gerekir).

---

## 4. Kontrol Listesi (Sürüm Öncesi)

1. `Cargo.toml` içindeki `version` alanını güncelle.
2. Doğrulama komutlarını çalıştır:
   - `cargo check --workspace`
   - `cargo test -p med-cli-rs`
   - `cargo clippy --workspace --all-targets`
   - `cargo fmt --check`
3. Değişiklikleri commit ve push et, ardından `vX.Y.Z` tag'ini pushla.
