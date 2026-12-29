---
title: Installation & Environment
description: Install Rostra via prebuilt GitHub Release binaries, Cargo (crates.io), npm, or source, and configure optional ffmpeg and headless Vulkan software adapters.
---

## Prerequisites

| Requirement | Notes |
| --- | --- |
| Rust `>= 1.88` (edition 2024) | Required only when installing via `cargo install rostra-cli` or building from source |
| `ffmpeg` (optional) | Required to encode `.mp4`, `.mkv`, `.mov`, or `.webm` video and probe compressed audio (`mp3`, `flac`, `ogg`, `m4a`). Without it, non-strict renders emit lossless PNG frames; `--strict-env` fails with `RST-ENV-001` (exit `2`) |
| GPU / software Vulkan (optional) | Headless `wgpu` uses a hardware GPU when present and falls back automatically to a CPU software adapter + `vello_cpu`. Pass `--strict-gpu` to reject software adapters (`RST-ENV-002`, exit `2`) |
| Node.js `>= 24` & `pnpm@12.30.1` | Required for `@judexlabs/rostra`, `scripts/build-specs.mjs`, `tools/release/verify.mjs`, and `apps/site` |

## Prebuilt Binaries (GitHub Releases)

Install the latest tagged `rostra@<version>` archive on macOS or Linux with mandatory SHA-256 verification against `SHA256SUMS.txt` and `tar -tvzf` entry-type validation:

```bash
curl -fsSL https://github.com/judexlabs/rostra/releases/latest/download/install.sh | sh
```

Pin a version or dry-run without downloading:

```bash
ROSTRA_VERSION=0.1.0 ./scripts/install.sh --dry-run
ROSTRA_VERSION=0.1.0 ./scripts/install.sh
```

Supported targets: `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, and `x86_64-pc-windows-msvc` (`.zip` on GitHub Releases).

| Environment Variable | Default | Purpose |
| --- | --- | --- |
| `ROSTRA_VERSION` | Latest `rostra@*` release tag | Explicit semver version (optional `rostra@` prefix stripped) |
| `ROSTRA_INSTALL_DIR` | `$HOME/.local/bin` | Absolute destination directory (no `..` segments) |
| `ROSTRA_RELEASE_BASE_URL` | `https://github.com/judexlabs/rostra/releases/download` | HTTPS release mirror base URL |

## Install via Cargo (crates.io)

```bash
cargo install rostra-cli
rostra --version
```

## TypeScript Builder SDK (`@judexlabs/rostra`)

```bash
pnpm add @judexlabs/rostra
# or
npm install @judexlabs/rostra
```

To verify the SDK inside a local checkout:

```bash
pnpm install --frozen-lockfile
cargo build --bin rostra
pnpm sdk:build
pnpm sdk:check
pnpm sdk:test
```

## Build from Source

Install the `rostra` binary globally from a local clone:

```bash
git clone https://github.com/judexlabs/rostra.git
cd rostra
cargo install --path crates/rostra-cli
rostra --version
```

Or build inside the checkout without modifying `~/.cargo/bin`:

```bash
cargo build --release --bin rostra
./target/release/rostra --version
```

## Headless Linux Setup (Lavapipe)

On Linux servers or CI runners without a hardware GPU, install `ffmpeg` and Mesa's Vulkan software rasterizer so `wgpu`'s automatic software fallback works cleanly:

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends ffmpeg libvulkan1 mesa-vulkan-drivers
```

## `ffmpeg` Resolution Order

`rostra` resolves `ffmpeg` strictly in this order:

1. Explicit `ffmpeg_path` in `rostra.toml` (CLI mode only).
2. Host environment variable `ROSTRA_FFMPEG_PATH`.
3. `ffmpeg` on `PATH`.

::: warning No silent fallback & MCP security boundary
If an explicit `ffmpeg_path` or `ROSTRA_FFMPEG_PATH` points to a missing or unusable binary, Rostra does **not** fall back silently to `PATH`. In `rostra mcp` mode, workspace `rostra.toml` / `configPath` `ffmpeg_path` overrides are rejected with `RST-SEC-001` so only host `ROSTRA_FFMPEG_PATH` or `PATH` is accepted.
:::

## Strict Environment & Exit Codes

| Code | Exit | Meaning |
| --- | --- | --- |
| `RST-SEC-001` | `2` | Path, symlink, external glTF URI, font dir, cache dir, or MCP `ffmpeg_path` override escaped the workspace root |
| `RST-ENV-001` | `2` | `ffmpeg` missing or unusable under `--strict-env` / `strictEnv: true` |
| `RST-ENV-002` | `2` | No hardware GPU adapter available under `--strict-gpu` / `strictGpu: true` |
| `RST-ENV-003` | `2` | Strict font fallback or missing glyph under `--strict-env` / `strictEnv: true` |
