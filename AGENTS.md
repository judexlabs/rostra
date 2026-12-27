# AGENTS.md — Rostra

## Visibility & Dual Licensing

`github.com/judexlabs/rostra` is a **PUBLIC**, dual-licensed repository. Every tracked file, comment, fixture, and commit message is publicly visible.

- **Source code, WGSL shaders, schemas, build scripts, and tooling:** MIT License (`LICENSE`).
- **Specification documents and public benchmark tasks:** Creative Commons Attribution 4.0 International (`LICENSE-DOCS`, CC BY 4.0).
- **Trademarks & brand assets:** All Rights Reserved (`NOTICE`).

## Repository Layout

- `crates/rostra-ir` — scene IR schema, validation, kinematic constraint solver, and `BLAKE3` frame hashing.
- `crates/rostra-geom` — parametric 3D modeling, watertight checks, stylized humanoid rig, glTF/VRM & 2D SVG puppet import, and `.glb`/`.stl`/`.obj` export.
- `crates/rostra-gate` — deterministic geometry, spatial, framing, and continuity rules (18 rules) and conservative `--fix`.
- `crates/rostra-render` — headless `wgpu` 3D rendering, `vello_hybrid` / `vello_cpu` 2D compositing, Control Pack export, and optional `ffmpeg` pipe.
- `crates/rostra-cli` — `rostra` binary and local `stdio` MCP server.
- `packages/rostra-sdk` (`@judexlabs/rostra`) — thin immutable TypeScript Scene IR v1 builder SDK.
- `apps/site` (`@judexlabs/rostra-site`, `"private": true`) — standalone bilingual (`en` + `zh-cn`) product and docs site deployed to `rostra.judexlabs.com` (Cloudflare Worker `judexlabs-rostra`).
- `specs/` — single-source rule Markdown (`rules/`), multi-file fixtures (`fixtures/`), and compiled catalog (`dist/catalog.json`).
- `plugins/rostra/skills/stage-craft/` — compiled Craft Skill generated from `specs/rules/` (do not hand-edit).
- `examples/` — 5 curated, zero-warning 2D/3D/Hybrid runnable example workspaces (`rostra.toml`, `scene.ts`, `rostra.scene.json`, and optional SVGs).
- `scripts/build-specs.mjs` — zero-dependency Node 24+ spec validator and compiler (`--check` enforces zero drift).
- `scripts/build-examples.mjs` — offline showcase compiler (`pnpm examples:build` via native `rostra` + `ffmpeg` + `cwebp`) and Node 24-only drift/budget verifier (`pnpm examples:check`).

## Public Hygiene & Engineering Rules

- **Strictly self-contained:** never add sibling `file:` dependencies, private repository references, internal domains, secrets, or local absolute filesystem paths.
- **No shortcuts in Rust:** keep modules focused and under 500 lines; workspace Clippy denies `unwrap_used`, `expect_used`, `todo`, `unimplemented`, `dbg_macro`, and `let_underscore_must_use`.
- **Generated artifacts:** edit `specs/rules/**` and re-run `node scripts/build-specs.mjs` rather than hand-editing `specs/dist/catalog.json` or `plugins/rostra/skills/stage-craft/**`.
- **Pre-commit check:** inspect `git status` and `git diff` before committing or pushing.

## Verification Commands

Prerequisites: Rust (`rustc` >= 1.88, edition 2024), Node.js `>= 24`, and `pnpm@12.30.1`.

```bash
node scripts/build-specs.mjs --check
node --test scripts/build-specs.test.mjs
node tools/release/verify.mjs
node --test tools/release/verify.test.mjs
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm install --frozen-lockfile
pnpm sdk:check
pnpm sdk:test
pnpm examples:check
node --test scripts/build-examples.test.mjs
pnpm site:dev
pnpm site:build
pnpm site:check
pnpm site:test
pnpm site:preview
```

### Release & Trusted Publishing (OIDC)

- Pushing `rostra@<semver>` triggers `.github/workflows/release.yml` to verify the tag and Rust workspace, publish `rostra-ir`, `rostra-geom`, `rostra-gate`, `rostra-render`, and `rostra-cli` in topological order to crates.io via OIDC (`rust-lang/crates-io-auth-action@v1`), build 5-target release archives (`SHA256SUMS.txt` + `scripts/install.sh`), and create/update the GitHub Release (marking stable `rostra@*` tags as `--latest`).
- Pushing `@judexlabs/rostra@<semver>` triggers `.github/workflows/release.yml` to verify the tag, build/check/smoke-pack `packages/rostra-sdk`, publish `@judexlabs/rostra` to npm with `--provenance` via OIDC (`NODE_AUTH_TOKEN: ''`), and create/update the GitHub Release with `--latest=false` (so `/releases/latest` stays pinned to `rostra@*` for `scripts/install.sh`).
- Verify locally before tagging:
  - `node tools/release/verify.mjs`
  - `node tools/release/verify-tag.mjs --tag rostra@<semver>`
  - `node tools/release/verify-tag.mjs --tag @judexlabs/rostra@<semver>`
  - `pnpm sdk:build && pnpm sdk:check && pnpm sdk:smoke-pack`
- **crates.io Trusted Publisher settings** (configure on all 5 crates after initial manual `cargo publish` bootstrap): GitHub owner `judexlabs`, repository `rostra`, workflow filename `release.yml`, blank environment name.
- **npmjs.com Trusted Publisher settings** (configure on `@judexlabs/rostra`): Publisher `GitHub Actions`, owner `judexlabs`, repository `rostra`, workflow filename `release.yml`, blank environment name.

### Cloudflare Workers Git Build Settings (`judexlabs-rostra`)

- Root directory: `/`
- Build command: `pnpm site:build`
- Deploy command: `pnpm --filter @judexlabs/rostra-site exec wrangler deploy`
- Custom domain: `rostra.judexlabs.com`
- Watch paths: `apps/site/*`, `specs/dist/catalog.json`, `Cargo.toml`, `packages/rostra-sdk/package.json`, `benchmarks/suite.json`, `pnpm-lock.yaml`
