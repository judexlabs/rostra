# Changelog

All notable changes to Rostra are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-27

Initial public `0.1.0` release: Rust crates (`rostra-ir`, `rostra-geom`, `rostra-gate`, `rostra-render`, `rostra-cli`) on crates.io, prebuilt 5-platform CLI binaries on GitHub Releases, and the `@judexlabs/rostra` TypeScript Scene IR v1 builder SDK on npm.

### Added

- **`rostra-ir`:** Scene IR v1 JSON schema validation, 4 delivery/gate profiles (`short-vertical`, `cinematic-16x9`, `product-showcase`, `control-pack`), kinematic constraint solving, and `BLAKE3` frame hashing.
- **`rostra-geom`:** Parametric 3D CSG primitives, watertight manifold checks, stylized humanoid rig, glTF/VRM and SVG 2D puppet import, bundled `Inter-Regular.ttf` subset (`SIL OFL-1.1`), and `.glb`/`.stl`/`.obj` export.
- **`rostra-gate`:** 18 deterministic rules across `geom`, `spatial`, `frame`, and `continuity` categories, 4 conservative autofixers (`valid-normals`, `grounded-contact`, `pose-joint-limits`, `audio-lip-sync-bounds`), and `compact`, `json`, and `sarif` formatters.
- **`rostra-render`:** Headless `wgpu` G-Buffer and beauty rendering with automatic software fallback (`vello_cpu`), `vello_hybrid` hardware 2D compositing, OpenPose `BODY_18` projection, `BLAKE3` incremental frame cache, streaming 5-channel Control Pack writer (`manifest.json`, `beauty/`, `depth/`, `normal/`, `mask/`, `pose_img/`, `pose.jsonl`, `camera.jsonl`), and optional `ffmpeg` stdin RGBA pipe.
- **`rostra-cli`:** 10 CLI subcommands (`init`, `check`, `fix`, `inspect`, `render`, `export-model`, `export-scene`, `explain`, `bench`, `mcp`) with deterministic exit codes (`0`/`1`/`2`) and an 8-tool workspace-sandboxed `stdio` MCP server.
- **Specs & Craft Skill:** Single-source rule Markdown under `specs/rules/`, multi-file fixtures under `specs/fixtures/`, zero-dependency compiler `scripts/build-specs.mjs` (`--check`), compiled `specs/dist/catalog.json`, and generated `plugins/rostra/skills/stage-craft/`.
- **Multi-harness plugin (`plugins/rostra`):** Manifests for Claude Code, Codex, and Antigravity, MCP configs (`.mcp.json`, `mcp_config.json`), concise `rules/AGENTS.md`, and `skills/rostra/SKILL.md`.
- **TypeScript SDK (`packages/rostra-sdk`):** `@judexlabs/rostra` thin Scene IR v1 builder (`createScene`, `serializeScene`, `parametric3d`, `puppet2d`, `stylizedHumanoid`, `shot`).
- **Offline benchmark (`benchmarks/`):** 12-task L1–L4 suite (`suite.json`) and optional BYO-Agent ablation scorer via `rostra bench`.
- **Interactive showcase & docs site (`examples/`, `apps/site`):** 5 curated 2D/3D/hybrid runnable examples with offline showcase compiler (`scripts/build-examples.mjs`) and standalone bilingual (`en` + `zh-cn`) product/docs site for `rostra.judexlabs.com`.
- **Release & packaging pipeline:** `.github/workflows/release.yml` with OIDC Trusted Publishing for crates.io and npm (`@judexlabs/rostra`), 5-target GitHub Release binary archives with `SHA256SUMS.txt` and `scripts/install.sh`, `tools/release/verify-tag.mjs`, `tools/release/smoke-pack-sdk.mjs`, crate-local embedded `catalog.json`, and root plugin marketplace manifests.
- **Tooling & docs:** `scripts/install.sh` (POSIX `sh`, mandatory SHA-256 verification), `tools/release/verify.mjs` (version, manifest, spec, license, and public-hygiene checks), `.github/workflows/ci.yml`, `README.md`, and `INSTALL.md`.

### Security

- Confined all MCP tool paths, referenced assets (including external `.gltf` buffer/image URIs and font directories), and symlinked output destinations inside the bound workspace root (`RST-SEC-001`).
- Rejected workspace `rostra.toml` / `configPath` `ffmpeg_path` overrides in MCP mode with `RST-SEC-001` so only host `ROSTRA_FFMPEG_PATH` or `PATH` is accepted.
