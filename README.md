## 2. Cross-Compilation (Farklı OS'lar için)

Rust'ta güzel bir haber var: **cross-compilation yerleşik olarak çok iyi destekleniyor**,
ama target her zaman "oynanabilir" olmak zorunda değil.

### Önce target ekle:
```bash
# Linux (GNU) için
rustup target add x86_64-unknown-linux-gnu
rustup target add x86_64-unknown-linux-musl   # en uyumlu, statik

# macOS için
rustup target add x86_64-apple-darwin
rustup target add aarch64-apple-darwin        # Apple Silicon (M1/M2)
```

### Linux için en kolay yol — `cross` aracı (Docker kullanır):
```bash
cargo install cross
cross build --release --target x86_64-unknown-linux-musl
```
Bu, Docker ile gerçek bir Linux ortamında derler — `musl` target'ı statik binary üretir,
hiçbir dependency gerekmez. **En güvenli yol bu.**

### macOS için:
macOS target'ı cross-compilation için Apple'ın SDK'sına ihtiyaç duyar (Xcode lisansı
gereği). Pratikte iki seçenek:
- **Gerçek bir Mac'te** derlemek (enkol veya kiralık Mac)
- **CI/CD ile** derlemek (aşağıda)

## 3. En Profesyonel Yol: GitHub Actions ile Otomatik Derleme 🚀

Bir `.github/workflows/release.yml` dosyası oluşturursan, her push'ta Windows + Linux +
macOS için **otomatik olarak 3 binary üretir**.

```yaml
name: Release

on:
  push:
    tags:
      - "v*"

jobs:
  build:
    strategy:
      matrix:
        include:
          - os: windows-latest
            target: x86_64-pc-windows-msvc
            name: med-cli-rs-win.exe
          - os: ubuntu-latest
            target: x86_64-unknown-linux-musl
            name: med-cli-rs-linux
          - os: macos-latest
            target: aarch64-apple-darwin
            name: med-cli-rs-macos

    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4

      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}

      - name: Install musl (Linux için)
        if: matrix.target == 'x86_64-unknown-linux-musl'
        run: sudo apt-get update && sudo apt-get install -y musl-tools

      - name: Build
        run: cargo build --release --target ${{ matrix.target }}

      - name: Upload artifact
        uses: actions/upload-artifact@v4
        with:
          name: ${{ matrix.name }}
          path: target/${{ matrix.target }}/release/${{ matrix.name }}
```

GitHub repo'na pushlayınca Actions sekmesinden 3 farklı OS'un hazır binary'sini
indiriyorsun.