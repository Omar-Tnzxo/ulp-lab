<div align="center">

# ULP Lab

**Scan text corpora locally — match by domain or regex, export hits to `results/`.**

<img src="public/image.png" alt="ULP Lab — main window with scan form and log panel" width="920" />

<p>
  <a href="https://github.com/Omar-Tnzxo/ulp-lab/actions/workflows/ci.yml"><img src="https://github.com/Omar-Tnzxo/ulp-lab/actions/workflows/ci.yml/badge.svg" alt="CI status" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-3da639.svg?logo=opensourceinitiative&logoColor=white" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/Tauri-2-24c8d8?logo=tauri&logoColor=white" alt="Tauri 2" />
  <img src="https://img.shields.io/badge/React-19-149eca?logo=react&logoColor=white" alt="React 19" />
  <img src="https://img.shields.io/badge/Rust-stable-dca282?logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/TypeScript-5-3178c6?logo=typescript&logoColor=white" alt="TypeScript" />
</p>

[Quick start](#quick-start) · [Features](#capabilities) · [Architecture](#architecture) · [Build](#production-build) · [Docs](#table-of-contents)

<sub>🔒 Offline · 🌐 EN / AR · ⚡ Rust-powered core</sub>

</div>

---

<div align="center">

### ✨ At a glance

| Focus | |
|:---|:---|
| 🖥️ **Product** | Native **desktop** app — not a web service |
| 🔒 **Privacy** | **No cloud upload** — files never leave your machine unless *you* move them |
| 🎯 **Matching** | **Domains** (comma list) · **Regex** (one pattern per line) · **Extensions** filter |
| 🌐 **i18n** | **English** & **Arabic** with RTL layout |
| 📂 **Artifacts** | `results/matches_*.txt` · clipboard / file **JSON** summary |

</div>

---

## 📖 Overview

**ULP Lab** is a cross-platform **desktop** app ([Tauri 2](https://v2.tauri.app/) + [React 19](https://react.dev/) + [Rust](https://www.rust-lang.org/)) for **recursively scanning** folders of plain-text files (configurable extensions, default `.txt`), **filtering lines** by **comma-separated domains** or **per-line regex** patterns, and **writing matches** under `<folder>/results/`.

> **💡 Use case:** local review of text you are allowed to process — lab exports, logs you own, or synthetic fixtures. **You** are responsible for lawful use; see [Disclaimer](#disclaimer).

---

## 🚀 Quick start

```bash
git clone https://github.com/Omar-Tnzxo/ulp-lab.git
cd ulp-lab
npm install
npm run tauri dev
```

Release binaries: [`npm run tauri build`](#production-build). Sample files: [`sample-data/`](sample-data/README.md).

---

## 📑 Table of Contents

1. [Overview](#overview)
2. [Quick start](#quick-start)
3. [Capabilities](#capabilities)
4. [Architecture](#architecture)
5. [Technology Stack](#technology-stack)
6. [Repository Layout](#repository-layout)
7. [Prerequisites](#prerequisites)
8. [Installation](#installation)
9. [Development](#development)
10. [Production Build](#production-build)
11. [User Guide](#user-guide)
12. [Matching Semantics](#matching-semantics)
13. [IPC Reference](#ipc-reference)
14. [Persistence](#persistence)
15. [Performance Characteristics](#performance-characteristics)
16. [Testing](#testing)
17. [Continuous integration](#continuous-integration)
18. [Auto-updates](#auto-updates)
19. [Content Security Policy](#content-security-policy)
20. [Application Icons](#application-icons)
21. [Troubleshooting](#troubleshooting)
22. [License](#license)
23. [Versioning](#versioning)
24. [Disclaimer](#disclaimer)
25. [References](#references)

---

## ✨ Capabilities

### 🔎 Scan workflow

- **Recursive discovery** of text files beneath a user-selected root directory using the `walkdir` crate (configurable extensions, default `txt`).
- **Exclusion of the output tree**: any path under `<root>/results/` is skipped so previously generated outputs are not re-ingested as inputs.
- **Domain mode**: comma-separated domains are trimmed and normalized to lowercase for comparison; empty entries are ignored.
- **Regex mode**: one pattern per line, compiled with the `regex` crate; invalid patterns return an error before scanning.
- **Streaming reads**: files are processed line-by-line with `BufRead` to avoid loading entire files into memory.
- **Per-key output files**: on first match for a domain or regex label, a file such as `results/matches_example.com.txt` is created (unsafe filename characters are mapped to `_`; dots in domains are preserved).
- **Cancellation**: cooperative cancellation via an `AtomicBool` checked at file boundaries and periodically within long inner loops; partial progress is flushed where writers were opened.
- **Progress telemetry**: the backend emits `extract-progress` events; emission is **throttled in Rust** (~90 ms minimum interval) while **completion messages** (`Done…`, `Stopped…`) are always emitted immediately.
- **Performance summary**: each run reports duration, lines read, bytes read, and approximate lines per second in the JSON summary and log header.

### 🧹 Duplicate cleaner

- Operates on **all `.txt` files** directly under `<root>/results/`.
- **Order-preserving deduplication**: the first occurrence of a line is retained; subsequent identical lines are dropped. Statistics report files touched and duplicate lines removed.

### 🖥️ Desktop UX

- **Folder selection**: native directory dialog (`@tauri-apps/plugin-dialog`), manual path entry, or **drag-and-drop** of a folder or file (files resolve to their parent directory).
- **Persistent UI state**: last folder, query text, extensions, match mode, language, and option toggles are saved automatically (debounced) after initial hydration from disk.
- **Localization**: English and Arabic resources; Arabic uses RTL layout for the shell.
- **Keyboard shortcuts**: `Ctrl+Enter` / `Cmd+Enter` to start a scan when eligible; `Escape` to cancel an active scan or close the About dialog.
- **Summary export**: copy last scan summary as JSON to the system clipboard, or write JSON to a user-chosen path via the save dialog.
- **About** dialog displaying the Rust package version (`CARGO_PKG_VERSION`) and, in release builds, **Check for updates** (requires signing keys and hosted update metadata — see [Auto-updates](#auto-updates)).

---

## 🏗️ Architecture

```mermaid
flowchart LR
  subgraph frontend [Webview UI]
    React[React + TypeScript]
    Vite[Vite Dev Server]
  end
  subgraph tauri [Tauri Shell]
    IPC[IPC Bridge]
  end
  subgraph rust [Rust Backend]
    Lib[lib.rs Commands]
    Extract[extract.rs Scan + Dedupe]
    Settings[settings.json I/O]
  end
  FS[(Local filesystem)]
  React --> IPC
  IPC --> Lib
  Lib --> Extract
  Lib --> Settings
  Extract --> FS
```

- **Frontend** runs inside a **WebView2** (on Windows) Webview; in development it loads from `http://localhost:1420` (Vite). In production it loads static assets from `dist/`.
- **Backend** runs native Rust code in the same process as the shell; there is no separate HTTP server in release builds for the UI.
- **Heavy work** (`run_extraction`, `dedupe_results`) executes inside **`tokio::task::spawn_blocking`** to avoid blocking the async runtime used by Tauri.

---

## 🧩 Technology stack

| Layer | Technology | Notes |
|:------|:-----------|:------|
| 🎨 **UI** | React 19, TypeScript 5.8 | Functional components, hooks |
| ⚡ **Bundler** | Vite 7 | HMR in development |
| 🖼️ **Shell** | Tauri 2 | Webview + Rust |
| 🦀 **Systems** | Rust 2021 edition | `rust-toolchain.toml` (stable) |
| ⏱️ **Async** | Tokio (`rt-multi-thread`) | `spawn_blocking` for heavy work |
| 📁 **Traversal** | `walkdir` | Recursive, configurable |
| 📦 **Serde** | `serde`, `serde_json` | Settings + IPC payloads |
| 🔌 **Plugins** | dialog, opener, updater, process | Native dialogs, paths, updates, relaunch |
| 🌐 **i18n** | `i18next`, `react-i18next` | EN + AR (RTL) |
| 🔤 **Regex** | `regex` crate | Optional line matching |

---

## 📂 Repository layout

```
ulp-lab/
├── package.json              # npm package name: ulp-lab
├── public/
│   └── image.png             # README screenshot (repo asset)
├── rust-toolchain.toml       # Pins stable toolchain (optional)
├── src/
│   ├── App.tsx               # Main UI, shortcuts, IPC, settings hydration
│   ├── App.css
│   ├── i18n.ts               # i18next setup (en / ar)
│   ├── locales/
│   │   ├── en.json
│   │   └── ar.json
│   ├── main.tsx
│   └── vite-env.d.ts
├── .github/
│   └── workflows/
│       └── ci.yml            # Frontend build + cargo test (Windows + Ubuntu)
├── src-tauri/
│   ├── Cargo.toml            # Rust crate: tauri-app
│   ├── tauri.conf.json       # Window, bundle, build hooks
│   ├── capabilities/
│   │   └── default.json      # ACL: core, dialog, opener, updater, process
│   ├── icons/                # Generated platform icons
│   ├── app-icon.svg          # Source artwork for icon generation
│   ├── tests/
│   │   └── integration_scan.rs
│   └── src/
│       ├── lib.rs            # Tauri commands, validation, progress throttle
│       ├── extract.rs        # Scan, dedupe, unit tests
│       ├── settings.rs       # Settings path, load/save, helpers
│       └── main.rs           # Windows subsystem entry
└── README.md
```

---

## ✅ Prerequisites

- **Node.js** (LTS recommended) and **npm**
- **Rust** via [rustup](https://rustup.rs/)
- **Windows**: **Visual Studio Build Tools** with the **MSVC** toolchain and Windows SDK (required for `webview2` and native linking). If linking fails, install the “Desktop development with C++” workload or equivalent.

---

## 📦 Installation

Clone or navigate to the project root:

```bash
cd ulp-lab
npm install
```

This installs frontend dependencies and the Tauri CLI as a dev dependency.

---

## 🛠️ Development

Start the application in development mode (Vite + Tauri with hot reload for the frontend):

```bash
npm run tauri dev
```

Behaviors:

- Vite serves the UI at **`http://localhost:1420`** (see `src-tauri/tauri.conf.json` → `build.devUrl`).
- The Tauri window loads that URL and enables **`dragDropEnabled`** for OS-level file/folder drops.

### Cargo-only build (Rust)

From the crate directory:

```bash
cd src-tauri
cargo build
cargo test
```

From the repository root without changing directory:

```bash
cargo build --manifest-path src-tauri/Cargo.toml
```

---

## 📤 Production build

```bash
npm run tauri build
```

Typical outputs:

- **Windows**: installer and/or portable artifacts under `src-tauri/target/release/bundle/`
- The **WebView** loads static files from `../dist` after `npm run build` runs as a `beforeBuildCommand`

---

## 📘 User guide

| # | Step | What to do |
|---|------|------------|
| 1 | **Folder** | Choose a root folder (Browse, paste path, or drag-and-drop). |
| 2 | **Extensions** | Set comma-separated extensions (default `txt`). |
| 3 | **Mode** | **Domains** (comma list) or **Regex** (one pattern per line). |
| 4 | **Options** | Tweak strict boundary & `www.` (domain mode only) — see [Matching semantics](#matching-semantics). |
| 5 | **Run** | **Start scan** or `Ctrl+Enter` / `Cmd+Enter`. |
| 6 | **Review** | Watch **Log**, stats, and **Per domain** / per-pattern counts. |
| 7 | **Output** | **Open results folder** or copy/export **JSON** summary. |
| 8 | **Cleanup** | Optional **Duplicate cleaner** on `results/*.txt`. |

---

## 🎯 Matching semantics

### Substring vs strict boundary

- **Without strict domain boundary**: a line matches if the **lowercase line text** contains the **lowercase domain string** as a substring.
- **With strict domain boundary** (default in UI): for each occurrence of the domain in the lowercase line, the characters **immediately before and after** the match must **not** be ASCII alphanumeric. This reduces false positives where the domain appears inside a longer host-like token.

### `www.` stripping

- When **Ignore www. when matching** is enabled, a **separate lowercase copy** of the line is used for matching, with all `www.` substrings removed. The **original line** is still written to output files.

### Deduplication while writing

- When enabled, a **per-domain in-memory `HashSet`** stores lines already written for that domain. Duplicate lines are not written again for that domain.

### Regex mode

- Each **non-empty line** in the query field is compiled as a Rust `regex::Regex`. Each input file line is tested with `Regex::is_match` against that pattern (standard Rust regex semantics).
- Very large or pathological patterns can be slow; treat regex mode as a power-user feature.

---

## 🔌 IPC reference

### Commands (`invoke`)

| Command | Arguments | Returns | Description |
|---------|-----------|---------|-------------|
| `run_extraction` | `folder: string`, `domains: string`, `options: ScanOptions` | `ExtractionSummary` | Starts scan; runs on blocking thread pool. |
| `cancel_scan` | — | `()` | Sets global cancel flag; scan cooperatively stops. |
| `dedupe_results` | `folder: string` | `DedupeSummary` | Dedupes `.txt` files under `<folder>/results/`. |
| `load_settings` | — | `UiSettings` | Reads JSON from app data directory. |
| `save_settings` | `settings: UiSettings` | `()` | Writes JSON (pretty-printed). |
| `app_version` | — | `string` | Rust package version from `Cargo.toml`. |
| `normalize_drop_path` | `path: string` | `string` | Directory path, or parent if a file was dropped. |
| `write_text_file` | `path: string`, `contents: string` | `()` | Writes UTF-8 text (used for export). |

**`ScanOptions` (JSON, camelCase)**

| Field | Type | Meaning |
|-------|------|---------|
| `strictDomain` | `boolean` | Enable strict boundary matching (domain mode). |
| `stripWww` | `boolean` | Strip `www.` for matching only (domain mode). |
| `dedupeLines` | `boolean` | Deduplicate lines per domain while writing. |
| `fileExtensions` | `string[]` | Extensions to scan (no leading dot), e.g. `["txt","log"]`. |
| `matchMode` | `"domains"` \| `"regex"` | Domain list vs regex patterns. |

**`ExtractionSummary` (JSON)**

| Field | Type | Meaning |
|-------|------|---------|
| `filesProcessed` | `number` | TXT files fully processed before stop (if stopped mid-file, last file may be partial). |
| `filesTotalTxt` | `number` | Count of discovered files matching configured extensions (excluding `results/`). |
| `totalMatches` | `number` | Sum of per-domain match counts (a single line can increment multiple domains). |
| `perDomain` | `Record<string, number>` | Match counts per domain key. |
| `resultsDir` | `string` | Absolute path to `results/`. |
| `log` | `string[]` | Server-side log lines (capped in Rust; UI may also truncate display). |
| `cancelled` | `boolean` | Whether the run ended due to cancellation. |
| `durationMs` | `number` | Wall-clock duration of the scan. |
| `linesRead` | `number` | Lines iterated from input files. |
| `bytesRead` | `number` | Total UTF-8 byte length of lines (approximate text volume). |
| `linesPerSec` | `number` | `linesRead / duration` (approximate throughput). |

### Events (`listen`)

| Event | Payload | Description |
|-------|---------|-------------|
| `extract-progress` | `string` | Human-readable progress line; throttled in Rust except completion. |

---

## 💾 Persistence

- **Location**: `settings.json` inside the application data directory resolved by Tauri for the bundle identifier **`com.ulplab.app`** (path varies by OS; on Windows typically under `%APPDATA%` in a vendor-specific subfolder).
- **Format**: JSON with **camelCase** keys (`folder`, `domains`, `strictDomain`, `stripWww`, `dedupeLines`, `fileExtensions`, `matchMode`, `language`).
- **Lifecycle**: The UI loads settings on mount; after hydration, changes are **auto-saved** with a **~500 ms debounce**.

---

## ⚡ Performance characteristics

- **Memory**: Line-by-line reading keeps resident memory roughly proportional to buffers and deduplication sets (if dedupe is enabled, memory grows with unique lines per domain).
- **Disk**: Writers are opened lazily per domain; `BufWriter` is flushed at end of scan or on cancellation.
- **UI**: Progress updates are throttled to avoid flooding the WebView with events on very large corpora.

---

## 🧪 Testing

```bash
cd src-tauri
cargo test
```

Unit tests in `extract.rs` cover strict-domain matching, `www.` stripping, extension filtering, and sample domain/regex scans. Integration tests in `src-tauri/tests/integration_scan.rs` exercise `run_scan` and `dedupe_txt_files_in_dir` on temporary directories (no full WebView).

---

## 🔄 Continuous integration

The workflow [`.github/workflows/ci.yml`](.github/workflows/ci.yml) runs on **every push** and on **every pull request** (all branches):

- **windows-latest**: `npm ci`, `npm run build`, `cargo test`, `cargo build` (manifest `src-tauri/Cargo.toml`).
- **ubuntu-latest**: `npm ci`, `npm run build`, `cargo test` (Rust tests only).

Full `tauri build` installers are intentionally omitted from the default pipeline to keep CI fast; run `npm run tauri build` locally or in a separate release workflow when needed.

---

## ⬆️ Auto-updates

The app bundles **`tauri-plugin-updater`** (see [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json) → `plugins.updater` and `bundle.createUpdaterArtifacts`). Updates are **signed**; you must replace the placeholder **`pubkey`** and **`endpoints`** with your own values before shipping.

1. Generate a key pair: `npm run tauri signer generate -- -w ~/.tauri/ulp-lab.key` (path is an example).
2. Set the **public** key string in `tauri.conf.json` under `plugins.updater.pubkey`.
3. Keep **`TAURI_SIGNING_PRIVATE_KEY`** (and optional password) in your CI or local environment when building release artifacts — **never** commit private keys. See the [Tauri updater documentation](https://v2.tauri.app/plugin/updater/).
4. Host a static `latest.json` (or dynamic server) at the URL configured in `endpoints`, as described in the same docs.

Until endpoints and keys are configured, **Check for updates** in the About dialog may fail at runtime; that is expected for local development.

---

## 🛡️ Content Security Policy

[`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json) sets a **production** `app.security.csp` with `default-src 'self'`, `connect-src` including `ipc:` / `ipc.localhost`, and `https:` so HTTPS update checks can run. **Development** uses `devCsp`, which additionally allows `http://localhost:1420` and `ws:` for the Vite dev server and HMR.

Google Fonts used by `App.css` are allowed via `style-src` / `font-src`. If you add other external scripts or APIs, extend the CSP accordingly.

---

## 🎨 Application icons

Source vector: `src-tauri/app-icon.svg`

Regenerate rasterized assets:

```bash
npx tauri icon src-tauri/app-icon.svg
```

Output defaults to `src-tauri/icons/` (and may generate additional platform assets depending on CLI version).

---

## 🔧 Troubleshooting

| Symptom | Likely cause | Mitigation |
|---------|--------------|------------|
| `could not find Cargo.toml` in repo root | Cargo was run from the wrong directory | Run from `src-tauri/` or pass `--manifest-path src-tauri/Cargo.toml` |
| `Access is denied` replacing `tauri-app.exe` on Windows | The running app locks the binary | Close the dev app window, then rebuild |
| Linker errors mentioning `link.exe` or MSVC | Missing C++ build tools | Install Visual Studio Build Tools with MSVC + Windows SDK |
| Drag-and-drop has no effect | OS or WebView restrictions | Ensure `dragDropEnabled` is true in `tauri.conf.json` (default in this project) |
| Settings not persisting | App data directory not writable | Check permissions; verify no antivirus blocking writes |

---

## 📜 License

This project is licensed under the **MIT License** — see the [LICENSE](LICENSE) file in the repository root.

## 🔖 Versioning

- **Rust crate version** is defined in `src-tauri/Cargo.toml` and exposed at runtime via `app_version`.
- **npm package version** is defined in `package.json`.
- **Tauri bundle version** is mirrored in `src-tauri/tauri.conf.json`.

Keep all three aligned when releasing. From the repository root:

```bash
npm run version:sync -- 0.2.0
```

This updates `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json` to the same semver. You can also run `node scripts/sync-version.mjs 0.2.0` directly.

---

## ⚠️ Disclaimer

This software is provided **as-is**. You are solely responsible for ensuring that your use complies with applicable laws, contracts, and third-party terms of service. **Do not** use this tool to process or exploit data you are not authorized to handle.

---

## 📚 References

| Resource | Link |
|:---------|:-----|
| Tauri 2 | [v2.tauri.app](https://v2.tauri.app/) |
| Rust | [doc.rust-lang.org/book](https://doc.rust-lang.org/book/) |
| Vite | [vite.dev](https://vite.dev/) |
| React | [react.dev](https://react.dev/) |
