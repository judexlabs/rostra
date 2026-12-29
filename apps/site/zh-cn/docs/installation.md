---
title: 安装与环境配置
description: 通过 GitHub Releases 预编译包、Cargo（crates.io）、npm 或源码安装 Rostra，并配置可选的 ffmpeg 与无头 Vulkan 软件渲染适配器。
---

## 环境要求

| 依赖项 | 说明 |
| --- | --- |
| Rust `>= 1.88`（edition 2024） | 仅在通过 `cargo install rostra-cli` 或源码构建时需要 |
| `ffmpeg`（可选） | 编码 `.mp4`、`.mkv`、`.mov` 或 `.webm` 视频及探测压缩音频（`mp3`、`flac`、`ogg`、`m4a`）所需。缺失时非严格模式会输出无损 PNG 序列帧；`--strict-env` 则报 `RST-ENV-001`（退出码 `2`） |
| GPU / 软件 Vulkan（可选） | 无头 `wgpu` 优先使用硬件 GPU，缺失时自动回退至 CPU 软件适配器 + `vello_cpu`。传入 `--strict-gpu` 可拒绝软件适配器（`RST-ENV-002`，退出码 `2`） |
| Node.js `>= 24` 与 `pnpm@12.30.1` | 使用 `@judexlabs/rostra`、`scripts/build-specs.mjs`、`tools/release/verify.mjs` 与 `apps/site` 时需要 |

## 预编译二进制（GitHub Releases）

在 macOS 或 Linux 上通过 `install.sh` 安装最新 `rostra@<version>` 发布包，强制对照 `SHA256SUMS.txt` 校验 SHA-256 摘要，并在解包前用 `tar -tvzf` 拒绝软链接、硬链接、特殊文件与路径穿越条目：

```bash
curl -fsSL https://github.com/judexlabs/rostra/releases/latest/download/install.sh | sh
```

指定版本号或零下载预览：

```bash
ROSTRA_VERSION=0.1.0 ./scripts/install.sh --dry-run
ROSTRA_VERSION=0.1.0 ./scripts/install.sh
```

支持目标：`aarch64-apple-darwin`、`x86_64-apple-darwin`、`x86_64-unknown-linux-gnu`、`aarch64-unknown-linux-gnu` 与 `x86_64-pc-windows-msvc`（GitHub Releases `.zip`）。

| 环境变量 | 默认值 | 说明 |
| --- | --- | --- |
| `ROSTRA_VERSION` | 最新 `rostra@*` 标签 | 指定语义化版本号（自动去除 `rostra@` 前缀） |
| `ROSTRA_INSTALL_DIR` | `$HOME/.local/bin` | 绝对安装目录（禁止包含 `..` 路径段） |
| `ROSTRA_RELEASE_BASE_URL` | `https://github.com/judexlabs/rostra/releases/download` | HTTPS 发布镜像前缀 |

## 通过 Cargo 安装（crates.io）

```bash
cargo install rostra-cli
rostra --version
```

## TypeScript 构造器 SDK（`@judexlabs/rostra`）

```bash
pnpm add @judexlabs/rostra
# or
npm install @judexlabs/rostra
```

在仓库根工作区校验本地 `@judexlabs/rostra` SDK：

```bash
pnpm install --frozen-lockfile
cargo build --bin rostra
pnpm sdk:build
pnpm sdk:check
pnpm sdk:test
```

## 从源码构建

从本地克隆全局安装 `rostra` 二进制：

```bash
git clone https://github.com/judexlabs/rostra.git
cd rostra
cargo install --path crates/rostra-cli
rostra --version
```

也可以只在仓库内编译 release 二进制而不写入 `~/.cargo/bin`：

```bash
cargo build --release --bin rostra
./target/release/rostra --version
```

## 无头 Linux 环境配置（Lavapipe）

在没有硬件 GPU 的 Linux 服务器或 CI 节点上，安装 `ffmpeg` 与 Mesa 的 Vulkan 软件光栅器即可让 `wgpu` 自动回退正常运行：

```bash
sudo apt-get update
sudo apt-get install -y --no-install-recommends ffmpeg libvulkan1 mesa-vulkan-drivers
```

## `ffmpeg` 解析优先级

`rostra` 严格按以下顺序查找 `ffmpeg`：

1. `rostra.toml` 中显式配置的 `ffmpeg_path`（仅限 CLI 模式）。
2. 宿主机环境变量 `ROSTRA_FFMPEG_PATH`。
3. `PATH` 中的 `ffmpeg`。

::: warning 禁止静默回退与 MCP 安全边界
若显式配置的 `ffmpeg_path` 或 `ROSTRA_FFMPEG_PATH` 指向不存在或不可用的二进制，Rostra **不会**静默回退到 `PATH`。在 `rostra mcp` 模式下，工作区 `rostra.toml` / `configPath` 中的 `ffmpeg_path` 覆盖会被直接拒绝（`RST-SEC-001`），仅接受宿主机 `ROSTRA_FFMPEG_PATH` 或 `PATH`。
:::

## 严格环境错误码与退出码

| 代码 | 退出码 | 含义 |
| --- | --- | --- |
| `RST-SEC-001` | `2` | 路径、软链接、外部 glTF URI、字体目录、缓存目录或 MCP `ffmpeg_path` 覆盖越界 |
| `RST-ENV-001` | `2` | `--strict-env` / `strictEnv: true` 下 `ffmpeg` 缺失或不可用 |
| `RST-ENV-002` | `2` | `--strict-gpu` / `strictGpu: true` 下无可用硬件 GPU 适配器 |
| `RST-ENV-003` | `2` | `--strict-env` / `strictEnv: true` 下触发字体回退或缺少字形 |
