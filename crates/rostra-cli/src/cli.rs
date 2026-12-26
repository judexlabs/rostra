//! Clap CLI definitions for all 10 `rostra` subcommands (Spec §8.2).

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use rostra_gate::ReportFormat;
use rostra_ir::{GovernanceMode, ProfileId};
use rostra_render::InspectViewMode;

/// Rostra: deterministic 2D/2.5D/3D video compiler and continuity gate.
#[derive(Debug, Parser)]
#[command(
    name = "rostra",
    version,
    about = "Deterministic 2D/2.5D/3D video compiler, continuity gate, and Control Pack exporter"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

/// All 10 CLI subcommands defined in Spec §8.2.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Initialize `rostra.toml`, `rostra.scene.json`, and template assets.
    Init(InitArgs),
    /// Run the 18 deterministic geometry, spatial, framing, and continuity gates.
    Check(CheckArgs),
    /// Apply conservative deterministic fixes (dry-run by default; pass `--write` to save).
    Fix(FixArgs),
    /// Render keyframe camera or 4-view snapshots and emit entity bounds/visibility JSON.
    Inspect(InspectArgs),
    /// Incrementally render beauty video/frames and optional 5-channel Control Pack.
    Render(RenderArgs),
    /// Validate watertight manifold and export a parametric 3D asset (`.glb`/`.stl`/`.obj`).
    ExportModel(ExportModelArgs),
    /// Export the full animated 3D scene (`.glb`).
    ExportScene(ExportSceneArgs),
    /// Print canonical `Why / Implement & Fix / Do NOT` guidance for one rule ID.
    Explain(ExplainArgs),
    /// Run deterministic offline benchmark scoring and optional ablation evaluation.
    Bench(BenchArgs),
    /// Start the workspace-sandboxed local stdio MCP server (8 tools).
    Mcp(McpArgs),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TemplateArg {
    #[value(name = "2d")]
    TwoD,
    #[value(name = "3d")]
    ThreeD,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ProfileArg {
    ShortVertical,
    #[value(name = "cinematic-16x9")]
    Cinematic16x9,
    ProductShowcase,
    ControlPack,
}

impl From<ProfileArg> for ProfileId {
    fn from(value: ProfileArg) -> Self {
        match value {
            ProfileArg::ShortVertical => Self::ShortVertical,
            ProfileArg::Cinematic16x9 => Self::Cinematic16x9,
            ProfileArg::ProductShowcase => Self::ProductShowcase,
            ProfileArg::ControlPack => Self::ControlPack,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FormatArg {
    Compact,
    Json,
    Sarif,
}

impl From<FormatArg> for ReportFormat {
    fn from(value: FormatArg) -> Self {
        match value {
            FormatArg::Compact => Self::Compact,
            FormatArg::Json => Self::Json,
            FormatArg::Sarif => Self::Sarif,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ModeArg {
    Agent,
    Human,
}

impl From<ModeArg> for GovernanceMode {
    fn from(value: ModeArg) -> Self {
        match value {
            ModeArg::Agent => Self::Agent,
            ModeArg::Human => Self::Human,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ViewModeArg {
    #[value(name = "4view")]
    FourView,
    Camera,
}

impl From<ViewModeArg> for InspectViewMode {
    fn from(value: ViewModeArg) -> Self {
        match value {
            ViewModeArg::FourView => Self::FourView,
            ViewModeArg::Camera => Self::Camera,
        }
    }
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// Default delivery and gate profile.
    #[arg(long, value_enum, default_value_t = ProfileArg::Cinematic16x9)]
    pub profile: ProfileArg,
    /// Starter template kind (`2d`, `3d`, or `hybrid`).
    #[arg(long, value_enum, default_value_t = TemplateArg::Hybrid)]
    pub template: TemplateArg,
    /// Target directory to initialize (defaults to `.`).
    #[arg(long, default_value = ".")]
    pub out: PathBuf,
}

#[derive(Debug, Args)]
pub struct CheckArgs {
    /// Path to `rostra.scene.json`.
    pub scene: PathBuf,
    /// Optional explicit path to `rostra.toml`.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Override active delivery/gate profile.
    #[arg(long, value_enum)]
    pub profile: Option<ProfileArg>,
    /// Diagnostic output format.
    #[arg(long, value_enum, default_value_t = FormatArg::Compact)]
    pub format: FormatArg,
    /// Render every Nth frame for rendered-layer visibility and contrast sampling.
    #[arg(long, default_value_t = 1)]
    pub sample_step: u32,
    /// Fail with exit code `1` if warnings exceed this threshold.
    #[arg(long)]
    pub max_warnings: Option<usize>,
    /// Governance mode (`agent` by default; `human` required to allow rule downgrades).
    #[arg(long, value_enum)]
    pub mode: Option<ModeArg>,
    /// Skip GPU/software rendered-layer sampling and run static/kinematic checks only.
    #[arg(long)]
    pub static_only: bool,
    /// Fail with exit code `2` (`RST-ENV-002`) if no hardware GPU adapter is available.
    #[arg(long)]
    pub strict_gpu: bool,
    /// Fail with exit code `2` on missing strict fonts (`RST-ENV-003`) or `ffmpeg` (`RST-ENV-001`).
    #[arg(long)]
    pub strict_env: bool,
}

#[derive(Debug, Args)]
pub struct FixArgs {
    /// Path to `rostra.scene.json`.
    pub scene: PathBuf,
    /// Optional explicit path to `rostra.toml`.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Override active delivery/gate profile.
    #[arg(long, value_enum)]
    pub profile: Option<ProfileArg>,
    /// Overwrite `<scene>` in place (default is dry-run preview only).
    #[arg(long, conflicts_with = "dry_run")]
    pub write: bool,
    /// Explicit dry-run preview (default behavior).
    #[arg(long)]
    pub dry_run: bool,
    /// Diagnostic output format.
    #[arg(long, value_enum, default_value_t = FormatArg::Compact)]
    pub format: FormatArg,
    /// Governance mode (`agent` by default).
    #[arg(long, value_enum)]
    pub mode: Option<ModeArg>,
    /// Skip rendered-layer sampling during re-check.
    #[arg(long)]
    pub static_only: bool,
    /// Fail with exit code `2` if no hardware GPU adapter is available.
    #[arg(long)]
    pub strict_gpu: bool,
    /// Fail with exit code `2` on strict font/environment issues.
    #[arg(long)]
    pub strict_env: bool,
}

#[derive(Debug, Args)]
pub struct InspectArgs {
    /// Path to `rostra.scene.json`.
    pub scene: PathBuf,
    /// Optional explicit path to `rostra.toml`.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Comma-separated integer frame indices to snapshot (e.g. `0,10,20`).
    #[arg(long, default_value = "0")]
    pub frames: String,
    /// View mode (`4view` or `camera`).
    #[arg(long, value_enum, default_value_t = ViewModeArg::FourView)]
    pub views: ViewModeArg,
    /// Output directory for snapshot PNGs and `inspect-report.json`.
    #[arg(long)]
    pub out_dir: Option<PathBuf>,
    /// Print structured JSON report to stdout.
    #[arg(long)]
    pub json: bool,
    /// Governance mode (`agent` by default).
    #[arg(long, value_enum)]
    pub mode: Option<ModeArg>,
    /// Fail with exit code `2` if no hardware GPU adapter is available.
    #[arg(long)]
    pub strict_gpu: bool,
}

#[derive(Debug, Args)]
pub struct RenderArgs {
    /// Path to `rostra.scene.json`.
    pub scene: PathBuf,
    /// Optional explicit path to `rostra.toml`.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Output video file (`.mp4`/`.mkv`/`.mov`/`.webm`) or frame directory.
    #[arg(long)]
    pub out: Option<PathBuf>,
    /// Optional directory for the 5-channel Control Pack export.
    #[arg(long)]
    pub control_pack: Option<PathBuf>,
    /// Optional frame slice (`a..b`, `a..=b`, or single frame `a`).
    #[arg(long)]
    pub only_frames: Option<String>,
    /// Bypass the `BLAKE3` incremental frame cache.
    #[arg(long)]
    pub no_cache: bool,
    /// Fail with exit code `2` when `ffmpeg` (`RST-ENV-001`) or strict fonts (`RST-ENV-003`) fail.
    #[arg(long)]
    pub strict_env: bool,
    /// Fail with exit code `2` (`RST-ENV-002`) when no hardware GPU adapter is available.
    #[arg(long)]
    pub strict_gpu: bool,
    /// Governance mode (`agent` by default).
    #[arg(long, value_enum)]
    pub mode: Option<ModeArg>,
}

#[derive(Debug, Args)]
pub struct ExportModelArgs {
    /// Path to `rostra.scene.json`.
    pub scene: PathBuf,
    /// Parametric 3D asset ID to export.
    #[arg(long)]
    pub asset: String,
    /// Destination file (`.glb`, `.stl`, or `.obj`).
    #[arg(long)]
    pub out: PathBuf,
    /// Optional explicit path to `rostra.toml`.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Governance mode (`agent` by default).
    #[arg(long, value_enum)]
    pub mode: Option<ModeArg>,
}

#[derive(Debug, Args)]
pub struct ExportSceneArgs {
    /// Path to `rostra.scene.json`.
    pub scene: PathBuf,
    /// Destination `.glb` file path.
    #[arg(long)]
    pub out: PathBuf,
    /// Optional explicit path to `rostra.toml`.
    #[arg(long)]
    pub config: Option<PathBuf>,
    /// Governance mode (`agent` by default).
    #[arg(long, value_enum)]
    pub mode: Option<ModeArg>,
}

#[derive(Debug, Args)]
pub struct ExplainArgs {
    /// Canonical rule ID (e.g. `rostra/continuity/actor-identity-lock`).
    pub rule_id: String,
    /// Output format (`compact` or `json`).
    #[arg(long, value_enum, default_value_t = FormatArg::Compact)]
    pub format: FormatArg,
}

#[derive(Debug, Args)]
pub struct BenchArgs {
    /// Path to benchmark suite JSON manifest (e.g. `benchmarks/suite.json`).
    pub suite: PathBuf,
    /// Optional path to recorded BYO-Agent ablation JSONL trace file.
    #[arg(long)]
    pub ablation: Option<PathBuf>,
    /// Optional JSON output path for the benchmark report.
    #[arg(long)]
    pub out: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct McpArgs {
    /// Optional workspace root directory bound for the stdio MCP session.
    #[arg(long)]
    pub workspace: Option<PathBuf>,
}
