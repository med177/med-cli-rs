# zez

[Türkçe](README.tr.md) | **English**

**zez** is a multipurpose **CLI toolkit** written in Rust (Edition 2021) paired with a **`gpui-kit`**-based **desktop GUI** sharing the exact same core library.

It brings together **80+ CLI tools** (organized into **87 GUI pages**, including **Qdrant + Local SQLite Vector DB (RAG)**, **Workflow Pipelines**, and **Plugin Ecosystem with WASM sandbox**) in a single lightweight binary (`zez`) and a modern desktop interface (`zez-gui`).

> Windows x64 `release` CLI binary settings (`strip = true`, `lto = true`, `opt-level = "z"`).

---

## Key Features

- **Shared core architecture:** All business logic lives under `src/lib.rs` and `src/tools/`; both the CLI and GUI run the exact same implementations.
- **Built-in toolset:** Network & security, file & system, developer utilities, and **Qdrant Vector DB / RAG** support in one place.
- **Lightweight & cross-platform:** Built with predominantly pure-Rust dependencies targeting Windows, Linux (`musl`), and macOS (`aarch64`).
- **Modern desktop GUI (`zez-gui`):**
  - Collapsible, icon-headed sidebar groups (**Favorites**, **Network & Security**, **Files & System**, **Developer Tools**, **Vector DB (RAG)**) with live search filtering
  - **Bilingual UI (`TUR` / `ENG`)** switchable live from the sidebar footer and persisted across restarts
  - **`Ctrl+K` command palette** for fast keyboard navigation across all tools (searches both Turkish and English names/descriptions)
  - **Persistent settings:** Theme (dark/light), language, favorite tools, last 25 history entries, and Vector DB/RAG connection settings (without storing API keys on disk)
  - **Live CLI command preview:** Shows the equivalent `zez ...` command for the active form with one-click copy
  - **Native file / folder pickers** (`Browse...` and `Load from File...`)
  - **Markdown rendering** (`TextView::markdown`) in the RAG chat bubbles and toggleable `Markdown` / `Raw Text` output panel
  - Background Tokio execution so network and file operations never block the UI thread
- **Shell autocompletion:** `powershell`, `bash`, `zsh`, `fish`, and `elvish` via `clap_complete`.
- **Global `--json` output mode:** Every CLI command supports `--json` for a machine-readable JSON envelope (plus NDJSON streaming for long-running commands).
- **Automated CI & cross-platform releases:** `.github/workflows/ci.yml` validates formatting, clippy, and tests; `.github/workflows/release.yml` builds Windows, Linux, and macOS CLI and GUI artifacts.

---

## Screenshots

### Home / Workspace Launcher
![zez-gui Home Launcher](screenshots/en/home.png)

### Desktop GUI — Toolkit & Vector DB (RAG)
![zez-gui Toolkit and Vector DB](screenshots/en/toolkit.png)

### Code Editor — Material Icon Theme & Syntax Highlighting
![zez-gui Code Editor](screenshots/en/editor.png)

---

## Included Tools

### Network & Security (17)
| Command | Description |
| --- | --- |
| `request` | `GET`/`POST`/`PUT`/`DELETE` HTTP requests with custom headers and body |
| `ping` | ICMP ping with DNS resolution |
| `port` | Single port or range (`22,80,443,8000-8005`) TCP port checker |
| `download` | Download a file from a URL to disk |
| `dns` | `A`, `AAAA`, `CNAME`, `MX`, `TXT`, `NS` DNS queries (RFC 1035 UDP + system resolver) |
| `tls` | Remote SSL/TLS certificate issuer, validity dates, and remaining days |
| `headers` | HTTP redirect chain, response latency, and security headers summary |
| `ip` | Local IP, network interfaces (`sysinfo`), and optional public IP (`--public`) |
| `subnet` | IPv4 CIDR subnet calculator (network, broadcast, mask, usable host range) |
| `whois` | TCP 43 WHOIS lookup with automatic IANA referral |
| `serve` | Local static HTTP file server with path-traversal protection and MIME detection |
| `bench` | Concurrent HTTP load/benchmark test (RPS, min/avg/p95/max latency) |
| `lookup` | Offline HTTP status code and common TCP port dictionary |
| `mac` | MAC address formatter (`:`, `-`, Cisco `.`) and random local MAC generator |
| `probe` | Batch status code and latency checker for multiple URLs |
| `ws` | WebSocket (`ws://` / `wss://`) connect, send, and receive client |
| `crypto` | `HMAC-SHA256`, `PBKDF2-HMAC-SHA256`, and password entropy/strength estimator |

### Files & System (16)
| Command | Description |
| --- | --- |
| `copy` | Copy a file or directory (`--recursive`) |
| `hash` | `SHA-256` and `MD5` checksum calculation and verification (`--expected`) |
| `search` | File name and/or content search (skips `.git`, `target`, `node_modules`) |
| `du` | List directory/file sizes in descending order |
| `archive` | Create and extract `.zip` and `.tar.gz` archives |
| `dedup` | Group duplicate files by SHA-256 hash and report reclaimable space |
| `rename` | Batch rename with prefix, suffix, find/replace, and numbering (dry-run by default) |
| `watch` | Cross-platform polling file/directory watcher |
| `sysinfo` | OS, CPU, memory, and disk usage summary |
| `env` | `.env` validator and `.env.example` diff (missing, extra, empty, duplicate keys) |
| `eol` | `CRLF` (Windows) ↔ `LF` (Unix/macOS) line-ending detection and conversion |
| `loc` | File, code, comment, and blank line counter by language |
| `split` | Split large files into parts (`split`) and join them back (`join`) |
| `ps` | List, filter, and sort running processes by memory usage |
| `clean` | Scan/remove `target`, `node_modules`, `__pycache__`, `dist`, `build`, `.next`, `.cache` (dry-run by default) |
| `clip` | Read from and write text to the system clipboard (`arboard`) |

### Developer Tools (26)
| Command | Description |
| --- | --- |
| `json` | JSON pretty-print, minify, and validate |
| `encode` | `Base64`, `Base64URL`, and `URL` encode/decode |
| `jwt` | Local JWT header/payload decoding and `iat`/`nbf`/`exp` inspection (no signature verification) |
| `jwt-sign` | Sign and constant-time verify `HS256` JWT tokens for testing |
| `gen` | Cryptographically random UUID v4 and secure password generator |
| `time` | Unix timestamp (s/ms) ↔ UTC date-time converter |
| `regex` | Regular expression tester (matches, line/offset, capture groups) |
| `diff` | LCS-based line diff for two texts or files |
| `convert` | Number base (`BIN`/`OCT`/`DEC`/`HEX`) and color (`HEX`/`RGB`/`HSL`) converter |
| `cron` | 5-field cron expression explainer and upcoming UTC run times |
| `format` | `JSON` ↔ `TOML` ↔ `YAML` ↔ `CSV` data format converter |
| `qr` | Unicode terminal QR code generator (optional SVG file export) |
| `mock` | Lorem ipsum, fake user JSON, email, and IPv4 generator |
| `jq` | JSON path queries (`users[0].email`, `items.*.id`, `length`) |
| `sql` | SQL formatter and single-line minifier |
| `curl` | Parse `curl` commands into `zez request` equivalents |
| `escape` | JSON, HTML entity, and Unicode (`\uXXXX`) escape/unescape |
| `text` | Stats, sort, uniq, reverse, trim, and `camel`/`snake`/`kebab`/`Pascal` case conversions |
| `md` | Markdown → HTML converter |
| `chmod` | Numeric (`755`) ↔ symbolic (`rwxr-xr-x`) Unix permission calculator |
| `semver` | SemVer comparison and `^`, `~`, `>=`, `<=`, `>`, `<`, `*` range checking |
| `hexdump` | Byte-level offset + HEX + ASCII viewer for files |
| `url` | URL parser (`scheme`, `host`, `port`, `path`, `fragment`, `query`) |
| `cert` | Offline inspection for local `.pem`/`.crt`/`.cer`/`.der` X.509 certificates |
| `unit` | Data size, duration, length, and temperature unit converter |
| `gitignore` | Ready-to-use `.gitignore` template combiner (`rust`, `node`, `python`, `go`, `csharp`, OS/IDE) |

### Vector DB & RAG (`vector`)
Zero extra dependencies — built directly on the existing `reqwest` + `serde_json` stack:

| Subcommand | Description |
| --- | --- |
| `collections` / `info` / `create` / `delete-collection` | Manage Qdrant collections over REST (`http://localhost:6333` by default, optional `api-key`) |
| `upsert` / `get` / `scroll` / `delete-points` | Batch read/write/delete vector points (JSON/JSONL with UTF-8 BOM tolerance) |
| `chunk` | Offline structure-aware Markdown/paragraph chunking with deterministic UUIDs |
| `embed` | Generate vectors using any OpenAI-compatible `/v1/embeddings` API (Ollama, LM Studio, vLLM, OpenAI) |
| `ingest` / `ingest-dir` | End-to-end file or folder indexing with optional `--auto-create` and `--replace-source` |
| `sources` / `delete-source` | List indexed sources with chunk counts and remove a source by payload filter |
| `models` | List available models from `/v1/models` (populates the GUI dropdowns) |
| `search` | Similarity search by raw vector or `--text` with optional JSON filter |
| `ask` | Cited RAG Q&A via `/v1/chat/completions` (or `--context-only` prompt generation for external AI tools) |

In the GUI, **Vector DB (RAG)** appears as its own top-level sidebar group with three pages (**RAG Chat**, **Ingest**, and **Collections & Sources**), auto-fetching Ollama models and Qdrant collections, smart defaults (`qwen2.5:7b` for chat and `bge-m3:latest` for embeddings when installed), and Markdown repair for chunked code blocks and pasted escaped Markdown.

---

## Requirements & Setup

- **Rust (stable):** Building both the CLI and GUI requires a recent stable toolchain (`gpui-kit` requires current Rust; verified with **1.100.1**):
  ```bash
  rustup update stable
  ```

### Build & Run the CLI
```bash
# Size-optimized release build
cargo build -p zez --release

# Run directly from source
cargo run -p zez -- --help
```

### Run the Desktop GUI
```bash
cargo run -p zez-gui
```

### Shell Autocompletion (Optional)
```powershell
# PowerShell
zez completions powershell | Out-String | Invoke-Expression
```
Supported shells: `bash`, `elvish`, `fish`, `powershell`, `zsh`.

---

## Usage Examples

```bash
# Network & Security
zez request --method get --url https://httpbin.org/get
zez port 127.0.0.1 --ports 80,443,8000-8002
zez tls example.com --port 443
zez subnet 192.168.1.0/24
zez bench https://httpbin.org/get -n 20 -c 5
zez serve --dir . --port 8080

# Files & System
zez hash --file Cargo.toml --algorithm sha256
zez archive create --source src --destination src.zip
zez dedup .
zez rename --dir ./files --prefix new_ --numbered
zez env .env --example .env.example
zez loc .
zez clean . # preview only; add --apply to delete

# Developer Tools
zez json '{"a":1,"b":2}' --action format
zez jq '{"users":[{"email":"a@b.com"}]}' 'users[0].email'
zez convert color "#3b82f6"
zez cron "*/15 9-17 * * 1-5" --next 5
zez gen uuid --count 3
zez time 1700000000
zez url "https://example.com:8443/api?a=1#top"
zez unit 1 GiB MiB
zez gitignore rust,vscode,windows

# Vector DB (Qdrant) & RAG (Ollama / OpenAI-compatible)
zez vector collections
zez vector models
zez vector ingest-dir docs ./notes --extensions md,txt --auto-create --replace-source
zez vector sources docs
zez vector ask docs "What is the restart order?" --limit 5 --chat-model qwen2.5:7b
zez vector ask docs "What is the restart order?" --context-only
```

---

## Project Structure

```text
zez/
├── Cargo.toml                  # Workspace + root package (CLI & core)
├── src/
│   ├── lib.rs                  # Shared exports and 27 offline unit tests
│   ├── main.rs                 # CLI entry point (clap + clap_complete)
│   └── tools/
│       ├── config.rs           # Persistent GUI config (theme, language, favorites, history, vector)
│       ├── network*.rs         # Network & security tools (17)
│       ├── files*.rs           # File & system tools (16)
│       ├── devtools*.rs        # Developer tools (26)
│       └── vector.rs           # Qdrant REST, OpenAI-compatible embeddings/chat, RAG & chunking
├── crates/
│   └── zez-gui/
│       ├── Cargo.toml          # gpui-kit = "1.1.0"
│       └── src/                # Sidebar GUI, TUR/ENG i18n, Ctrl+K palette, Markdown viewer, CLI preview
├── .github/workflows/
│   └── release.yml             # Windows / Linux (musl) / macOS release builds
├── .vscode/                    # Shared build & codelldb debug profiles
├── AGENTS.md                   # Repository guide for coding agents
├── README.md                   # English README
└── README.tr.md                # Turkish README
```

---

## Development & Verification

```bash
# Check entire workspace
cargo check --workspace

# Run offline unit tests (27 tests)
cargo test -p zez

# Lint check
cargo clippy --workspace --all-targets

# Formatting check
cargo fmt --check
```

---

## Cross-Compilation & Automated Releases

See [**DEPLOY.md**](DEPLOY.md) for detailed local build, `cross` / `musl` cross-compilation, macOS notes, and tagging/release steps.

[`.github/workflows/release.yml`](.github/workflows/release.yml) automatically builds and uploads CLI binaries for 3 platforms whenever a `v*` tag is pushed (or when triggered manually):

- `zez-windows-x64.exe` (`x86_64-pc-windows-msvc`)
- `zez-linux-x64` (`x86_64-unknown-linux-musl`)
- `zez-macos-arm64` (`aarch64-apple-darwin`)

---

## Notes

- `ping` may require raw socket privileges on some operating systems (Administrator/root or `CAP_NET_RAW`).
- `jwt` performs local decoding only without verifying signatures; use `jwt-sign` for `HS256` signing and verification.
- `rename` and `clean` run in **dry-run** preview mode by default; pass `--apply` to modify or delete files.
- `request`, `download`, `headers`, `tls`, `whois`, `bench`, `probe`, `ws`, `vector` (except offline `chunk`), `ip --public`, and `dns` with external servers make outbound network calls.
- Environment variables supported by `vector`: `QDRANT_URL`, `QDRANT_API_KEY`, `EMBEDDING_URL`, `EMBEDDING_MODEL`, `EMBEDDING_API_KEY`, `CHAT_URL`, `CHAT_MODEL`, `CHAT_API_KEY`, `OPENAI_API_KEY`.

---

## Newly Added Tools & Capabilities

- **Network & Security:** `traceroute`, `scan` (CIDR host+port), `speedtest`, `mail-check` (MX/SPF/DMARC/DKIM), `proxy` (local logging HTTP proxy), `graphql`, `port-proc`
- **Files & System:** `sync` (dry-run SHA-256 sync), `encrypt` / `decrypt` (AES-256-GCM + Argon2id), `image` (EXIF/resize/convert/strip), `pdf` (info/text/merge/split), `tree` (`.gitignore`-aware), `replace` (regex bulk replace), `secrets`, `tail`
- **Developer Tools & Automation:** `csv`, `bits`, `fake` (Turkish test data), `snippet` (cURL to Rust/Python/JS/Go), `git`, `env-diff`, `docker`, `pipe` (workflow chaining)
- **RAG & Vector DB:** Local serverless SQLite backend (`LocalVectorDb`), hybrid BM25 + vector search (RRF fusion), reranker, PDF/DOCX/HTML text extraction, conversation history, streaming (`local-ingest`, `local-ask`, `local-sources`, `local-delete-source`)
- **Plugin Ecosystem:** `plugin install <git-url>`, `plugin validate` (`schemas/plugin.schema.json`), permission declarations & approval (`--allow-perms`), and fuel-limited `wasmi` WASM sandbox (`plugin run-wasm`)
- **GUI UX:** Tabbed workspace, saved presets, running task cancel/status bar, extended drag-and-drop, table view, and Linux/macOS GUI release builds
