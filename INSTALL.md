# Installing Rostra

> **Pre-release status (`0.1.0`):** Rostra `0.1.0` is currently source-only. Prebuilt GitHub Release archives, crates.io packages, and npm packages (`@judexlabs/rostra`) are not yet published. Use **Build from Source** below today; `scripts/install.sh` targets tagged `rostra@<version>` GitHub Releases once published.

## Prerequisites

| Requirement | Notes |
| :--- | :--- |
| Rust `>= 1.88` (edition 2024) | Required to build `rostra` from source (`cargo install --path crates/rostra-cli`) |
| `ffmpeg` (optional) | Required to encode `.mp4`, `.mkv`, `.mov`, or `.webm` video; without it, non-strict renders fall back to lossless PNG frames, while `--strict-env` fails with `RST-ENV-001` (exit `2`) |
| GPU / software Vulkan (optional) | Headless `wgpu` uses a hardware GPU when available and falls back to a CPU software adapter + `vello_cpu` otherwise; pass `--strict-gpu` to reject software adapters (`RST-ENV-002`, exit `2`) |
| Node.js `>= 24` & `pnpm@12.30.1` | Required only for `scripts/build-specs.mjs`, `tools/release/verify.mjs`, and `packages/rostra-sdk` |

## Build from Source

```bash
git clone https://github.com/judexlabs/rostra.git
cd rostra
cargo install --path crates/rostra-cli
rostra --version
```

To build a release binary inside the checkout without installing globally:

```bash
cargo build --release --bin rostra
./target/release/rostra --version
```

### TypeScript Builder SDK (`packages/rostra-sdk`)

The `@judexlabs/rostra` package lives inside this repository at `packages/rostra-sdk` (not yet published to npm):

```bash
pnpm --dir packages/rostra-sdk install --frozen-lockfile
pnpm --dir packages/rostra-sdk check
pnpm --dir packages/rostra-sdk test
```

## Installing Tagged Releases (`scripts/install.sh`)

Once a `rostra@<version>` release is published on [GitHub Releases](https://github.com/judexlabs/rostra/releases), `scripts/install.sh` downloads the archive for your POSIX platform, mandatorily verifies its SHA-256 checksum against `SHA256SUMS.txt` (failing closed on missing tools, missing entries, or mismatched digests), inspects archive entry types with `tar -tvzf` to reject symlinks, hardlinks, special files, and traversal paths before extraction, extracts only the regular binary, and installs it into `ROSTRA_INSTALL_DIR`.

Preview the resolved target, tag, URLs, and destination without downloading:

```bash
ROSTRA_VERSION=0.1.0 ./scripts/install.sh --dry-run
```

Install a specific tagged release:

```bash
ROSTRA_VERSION=0.1.0 ./scripts/install.sh
```

Supported POSIX targets:

- `aarch64-apple-darwin` (macOS Apple Silicon)
- `x86_64-apple-darwin` (macOS Intel)
- `x86_64-unknown-linux-gnu` (Linux x86_64)
- `aarch64-unknown-linux-gnu` (Linux ARM64)

Environment variables:

| Variable | Default | Description |
| :--- | :--- | :--- |
| `ROSTRA_VERSION` | Latest `rostra@*` release tag | Explicit semver version (optional `rostra@` prefix stripped) |
| `ROSTRA_INSTALL_DIR` | `$HOME/.local/bin` | Absolute destination directory (no `..` traversal segments) |
| `ROSTRA_RELEASE_BASE_URL` | `https://github.com/judexlabs/rostra/releases/download` | HTTPS release mirror base URL |

Run `./scripts/install.sh --help` for usage details.

## Headless Linux CI Setup

On Linux runners without a hardware GPU, install `ffmpeg` and Mesa's Vulkan software rasterizer (Lavapipe) so `wgpu` software fallback works cleanly:

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends ffmpeg libvulkan1 mesa-vulkan-drivers
```

## Configuring `ffmpeg`

`rostra` resolves `ffmpeg` in order:

1. Explicit `ffmpeg_path` in `rostra.toml` (CLI only; `rostra mcp` rejects workspace `rostra.toml` / `configPath` `ffmpeg_path` overrides with `RST-SEC-001`).
2. Host environment variable `ROSTRA_FFMPEG_PATH`.
3. `ffmpeg` on `PATH`.

If an explicit `ffmpeg_path` or `ROSTRA_FFMPEG_PATH` points to a missing or unusable binary, Rostra does **not** silently fall back to `PATH`.

## Wiring `rostra mcp` into Agent Harnesses

The multi-harness plugin under `plugins/rostra/` includes:

- `.claude-plugin/plugin.json` (Claude Code)
- `.codex-plugin/plugin.json` (Codex)
- `.antigravity-plugin/plugin.json` (Antigravity)
- `.mcp.json` and `mcp_config.json` (launching `rostra mcp`)
- `rules/AGENTS.md` (concise end-user rule)
- `skills/rostra/SKILL.md` and generated `skills/stage-craft/`

To run the MCP server manually against a specific workspace directory:

```bash
rostra mcp --workspace /path/to/your/project
```

Every MCP file read/write argument, referenced asset (including external `.gltf` buffer/image URIs and fonts), and symlinked output destination is confined strictly inside that workspace root (`RST-SEC-001`).

## Troubleshooting Exit & Environment Codes

- **Exit `0`:** Gate passed and command succeeded.
- **Exit `1`:** Deterministic gate failure, `--max-warnings` threshold exceeded, or watertight manifold export rejection.
- **Exit `2`:** Parse/input error, missing asset, governance violation, sandbox escape (`RST-SEC-001`), or strict environment error:
  - `RST-ENV-001`: `ffmpeg` unavailable or invalid under `--strict-env` / `strictEnv: true`.
  - `RST-ENV-002`: No hardware GPU adapter available under `--strict-gpu` / `strictGpu: true`.
  - `RST-ENV-003`: Strict font fallback or missing glyph under `--strict-env` / `strictEnv: true`.
