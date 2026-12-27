<a href="https://rostra.judexlabs.com">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/judexlabs/rostra/release/.github/assets/hero-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/judexlabs/rostra/release/.github/assets/hero-light.svg" />
    <img alt="Rostra — Deterministic 2D/3D video compiler, continuity gate, and Control Pack exporter" src="https://raw.githubusercontent.com/judexlabs/rostra/release/.github/assets/hero-light.svg" width="100%" />
  </picture>
</a>

<p align="center">
  <a href="https://rostra.judexlabs.com">Overview</a> &#183;
  <a href="https://rostra.judexlabs.com/showcase">Showcase</a> &#183;
  <a href="https://rostra.judexlabs.com/docs">Docs</a> &#183;
  <a href="./INSTALL.md">Install</a> &#183;
  <a href="https://rostra.judexlabs.com/docs/rules">Rules</a> &#183;
  <a href="https://github.com/judexlabs/rostra/releases">Releases</a>
</p>

## Quick Start

```bash
# Prebuilt POSIX binary (macOS / Linux) with mandatory SHA-256 verification
curl -fsSL https://github.com/judexlabs/rostra/releases/latest/download/install.sh | sh

# Or install via Cargo (Rust >= 1.88, edition 2024)
cargo install rostra-cli

rostra init --template hybrid --profile cinematic-16x9 --out ./demo
rostra check ./demo/rostra.scene.json
rostra render ./demo/rostra.scene.json --out ./demo/out.mp4 --control-pack ./demo/cp
```

TypeScript Scene IR v1 builder SDK:

```bash
pnpm add @judexlabs/rostra
```

`ffmpeg` is optional (falls back to lossless PNG frames), and `wgpu` falls back to software rendering unless `--strict-gpu` is passed. See [`INSTALL.md`](./INSTALL.md) for Windows archives, pinned versions, Linux Vulkan setup, building from source, and MCP harness wiring.

## Core Capabilities

- **Scene IR v1 & rigs:** Parametric 3D CSG modeling, watertight manifold validation, stylized humanoid rig, glTF/VRM & SVG puppet import, plus `.glb`/`.stl`/`.obj` export.
- **18-rule continuity gate:** Checks geometry, spatial contact, framing, and cross-cut continuity across 4 profiles (`short-vertical`, `cinematic-16x9`, `product-showcase`, `control-pack`) with 4 conservative autofixes.
- **Headless `wgpu`/`vello` & Control Packs:** Incremental `BLAKE3` frame caching with streaming 5-channel outputs (`beauty`, `depth`, `normal`, `mask`, `pose_img`), `pose.jsonl`, and `camera.jsonl`.
- **CLI, MCP & TypeScript SDK:** 10 `rostra` subcommands, 8 workspace-sandboxed `rostra mcp` stdio tools (`RST-SEC-001`), multi-harness plugins, and `@judexlabs/rostra`.

## Documentation

| Topic | Link |
| :--- | :--- |
| Quick start | [rostra.judexlabs.com/docs/quick-start](https://rostra.judexlabs.com/docs/quick-start) |
| Interactive showcase & `examples/` | [rostra.judexlabs.com/showcase](https://rostra.judexlabs.com/showcase) |
| Scene IR v1 schema | [rostra.judexlabs.com/docs/scene-ir](https://rostra.judexlabs.com/docs/scene-ir) |
| Rules & continuity gate (18 rules) | [rostra.judexlabs.com/docs/rules](https://rostra.judexlabs.com/docs/rules) |
| Rendering & 5-channel Control Packs | [rostra.judexlabs.com/docs/rendering-and-control-packs](https://rostra.judexlabs.com/docs/rendering-and-control-packs) |
| CLI subcommands & benchmarks | [rostra.judexlabs.com/docs/cli-and-benchmarks](https://rostra.judexlabs.com/docs/cli-and-benchmarks) |
| MCP server & harness plugins | [rostra.judexlabs.com/docs/mcp-and-plugins](https://rostra.judexlabs.com/docs/mcp-and-plugins) |

## License

Source code, WGSL shaders, schemas, and tooling are **MIT** ([LICENSE](./LICENSE)). Specs, guides, and benchmark tasks are **CC BY 4.0** ([LICENSE-DOCS](./LICENSE-DOCS)). Trademarks and bundled SIL OFL-1.1 `Inter` subset are covered in [NOTICE](./NOTICE).

---

<p align="center">
  Part of <a href="https://judexlabs.com"><strong>Judex Labs</strong></a> &#183;
  <a href="https://github.com/judexlabs">All Projects</a> &#183;
  <a href="https://judexlabs.com/docs">Docs</a> &#183;
  <a href="https://github.com/orgs/judexlabs/discussions">Discussions</a>
</p>
