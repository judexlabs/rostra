//! Shared workspace loading, asset bank resolution, sandboxed IO, and frame slice parsers.

use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use rostra_geom::{
    GeomError, Puppet2dScene, ResolvedAssetBank, build_parametric_3d, build_stylized_humanoid,
    load_gltf_or_vrm_with_resolver, load_puppet_2d,
};
use rostra_ir::{
    AssetSpec, EvaluatedTimeline, GovernanceMode, ProfileId, Puppet2dAsset, RostraConfig, SceneIr,
    evaluate_timeline, load_config, parse_scene_json,
};

use crate::error::CliError;
use crate::sandbox::WorkspaceSandbox;

pub use crate::metrics_bridge::{card_only_bank, sample_rendered_metrics};

/// Fully loaded and sandbox-validated workspace ready for gating, inspection, rendering, or export.
pub struct LoadedWorkspace {
    pub sandbox: WorkspaceSandbox,
    pub scene_path: PathBuf,
    pub base_dir: PathBuf,
    pub config: RostraConfig,
    pub scene: SceneIr,
    pub bank: ResolvedAssetBank,
    pub vector_scenes: BTreeMap<String, Puppet2dScene>,
    pub timeline: EvaluatedTimeline,
}

impl LoadedWorkspace {
    /// Load `rostra.scene.json`, workspace `rostra.toml` (enforcing agent mode unless CLI passed
    /// `--mode human`), and all referenced assets strictly through [`WorkspaceSandbox`].
    pub fn load(
        scene_arg: &Path,
        config_arg: Option<&Path>,
        profile_override: Option<ProfileId>,
        cli_mode: Option<GovernanceMode>,
    ) -> Result<Self, CliError> {
        let (sandbox, scene_path) = resolve_scene_and_sandbox(scene_arg)?;
        let base_dir = scene_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| sandbox.root().to_path_buf());
        let effective_mode = Some(cli_mode.unwrap_or(GovernanceMode::Agent));

        let mut config = load_workspace_config(config_arg, &base_dir, effective_mode, &sandbox)?;
        let raw_scene = fs::read_to_string(&scene_path)
            .map_err(|e| CliError::io(scene_path.display().to_string(), e))?;
        let mut scene = parse_scene_json(&raw_scene)?;
        if let Some(p) = profile_override {
            scene.project.profile = p;
            config.default_profile = p;
        }

        validate_project_paths(&scene, &base_dir, &sandbox)?;
        let (bank, vector_scenes) = load_asset_bank(&scene, &base_dir, &sandbox)?;
        let timeline = evaluate_timeline(&scene, &bank)?;

        Ok(Self {
            sandbox,
            scene_path,
            base_dir,
            config,
            scene,
            bank,
            vector_scenes,
            timeline,
        })
    }

    /// Resolve an explicit output path strictly inside the workspace sandbox.
    pub fn resolve_output_path(&self, out_arg: &Path) -> Result<PathBuf, CliError> {
        Ok(self.sandbox.resolve_write(out_arg)?)
    }

    /// Collect resolved font directories from `rostra.toml` and `scene.project.font_dirs`.
    pub fn collect_font_dirs(&self) -> Result<Vec<PathBuf>, CliError> {
        let mut dirs = Vec::new();
        for p in self
            .scene
            .project
            .font_dirs
            .iter()
            .map(PathBuf::from)
            .chain(self.config.font_dirs.iter().cloned())
        {
            let joined = if p.is_absolute() {
                p
            } else {
                self.base_dir.join(p)
            };
            let resolved = self.sandbox.resolve_read(&joined)?;
            validate_font_dir_entries(&self.sandbox, &resolved)?;
            dirs.push(resolved);
        }
        Ok(dirs)
    }

    /// Resolve `ffmpeg_path` relative to `base_dir` if configured in `rostra.toml`.
    pub fn config_ffmpeg_path(&self) -> Option<PathBuf> {
        self.config.ffmpeg_path.as_ref().map(|p| {
            if p.is_absolute() {
                p.clone()
            } else {
                self.base_dir.join(p)
            }
        })
    }

    /// Resolve `cache_dir` relative to `base_dir` (validated inside the sandbox).
    pub fn cache_dir(&self) -> Result<PathBuf, CliError> {
        let joined = if self.config.cache_dir.is_absolute() {
            self.config.cache_dir.clone()
        } else {
            self.base_dir.join(&self.config.cache_dir)
        };
        Ok(self.sandbox.resolve_write(&joined)?)
    }
}

/// Choose the sandbox root: `cwd` for relative scene args (blocking `../` escapes),
/// or canonical parent directory for explicit absolute scene paths.
pub fn resolve_scene_and_sandbox(
    scene_arg: &Path,
) -> Result<(WorkspaceSandbox, PathBuf), CliError> {
    let root = if scene_arg.is_absolute() {
        scene_arg
            .parent()
            .ok_or_else(|| CliError::input("scene path has no parent directory"))?
            .to_path_buf()
    } else {
        std::env::current_dir().map_err(|e| CliError::io(".", e))?
    };
    let sandbox = WorkspaceSandbox::new(&root)?;
    let scene_path = sandbox.resolve_read(scene_arg)?;
    if !scene_path.is_file() {
        return Err(CliError::input(format!(
            "missing scene file '{}'",
            scene_path.display()
        )));
    }
    Ok((sandbox, scene_path))
}

fn load_workspace_config(
    config_arg: Option<&Path>,
    base_dir: &Path,
    effective_mode: Option<GovernanceMode>,
    sandbox: &WorkspaceSandbox,
) -> Result<RostraConfig, CliError> {
    if let Some(explicit) = config_arg {
        let resolved = if explicit.is_absolute() {
            explicit.to_path_buf()
        } else {
            sandbox.resolve_read(explicit)?
        };
        return Ok(load_config(&resolved, effective_mode)?);
    }
    let candidate = base_dir.join("rostra.toml");
    if candidate.exists() {
        let resolved = sandbox.resolve_read(&candidate)?;
        return Ok(load_config(&resolved, effective_mode)?);
    }
    Ok(RostraConfig {
        mode: effective_mode.unwrap_or(GovernanceMode::Agent),
        ..RostraConfig::default()
    })
}

/// Return `true` iff `scene.project.audio_track` is non-empty after trimming and not a `.wav` file
/// (pure-Rust WAV needs no external `ffmpeg` binary).
pub fn scene_requires_ffmpeg_for_audio(scene: &SceneIr) -> bool {
    let Some(raw) = scene.project.audio_track.as_deref() else {
        return false;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    !Path::new(trimmed)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
}

fn validate_project_paths(
    scene: &SceneIr,
    base_dir: &Path,
    sandbox: &WorkspaceSandbox,
) -> Result<(), CliError> {
    if let Some(audio) = scene
        .project
        .audio_track
        .as_deref()
        .filter(|s| !s.is_empty())
    {
        let resolved = sandbox.resolve_read(&resolve_asset_path(audio, base_dir))?;
        if !resolved.is_file() {
            return Err(CliError::input(format!(
                "missing audio track '{}'",
                resolved.display()
            )));
        }
    }
    Ok(())
}

/// Build `ResolvedAssetBank` and standalone `vector_scenes` enforcing sandbox containment.
pub fn load_asset_bank(
    scene: &SceneIr,
    base_dir: &Path,
    sandbox: &WorkspaceSandbox,
) -> Result<(ResolvedAssetBank, BTreeMap<String, Puppet2dScene>), CliError> {
    let mut bank = ResolvedAssetBank::default();
    let mut vector_scenes = BTreeMap::new();

    for asset in &scene.assets {
        match asset {
            AssetSpec::Parametric3d(spec) => {
                // Keep intentionally non-manifold assets omitted so `rostra-gate` reports them (exit 1).
                if let Ok(built) = build_parametric_3d(spec) {
                    bank.parametric.insert(spec.id.clone(), built);
                }
            }
            AssetSpec::StylizedHumanoid(spec) => {
                let rig = build_stylized_humanoid(spec)?;
                bank.characters.insert(spec.id.clone(), rig);
            }
            AssetSpec::GltfVrm(spec) => {
                let resolved = sandbox.resolve_read(&resolve_asset_path(&spec.path, base_dir))?;
                if !resolved.is_file() {
                    return Err(CliError::input(format!(
                        "missing glTF/VRM asset '{}' at '{}'",
                        spec.id,
                        resolved.display()
                    )));
                }
                let rig = load_gltf_or_vrm_with_resolver(
                    &resolved,
                    spec.height_meters.unwrap_or(1.65),
                    |uri_path| {
                        sandbox
                            .resolve_read(uri_path)
                            .map_err(|e| GeomError::Security {
                                code: crate::sandbox::SEC_ESCAPE_ERROR_CODE,
                                message: e.to_string(),
                            })
                    },
                )?;
                bank.characters.insert(spec.id.clone(), rig);
            }
            AssetSpec::Puppet2d(spec) => {
                let mut patched = spec.clone();
                if let Some(rel) = spec.svg_path.as_deref().filter(|s| !s.is_empty()) {
                    let resolved = sandbox.resolve_read(&resolve_asset_path(rel, base_dir))?;
                    if !resolved.is_file() {
                        return Err(CliError::input(format!(
                            "missing SVG puppet '{}' at '{}'",
                            spec.id,
                            resolved.display()
                        )));
                    }
                    patched.svg_path = Some(resolved.display().to_string());
                }
                bank.puppets
                    .insert(spec.id.clone(), load_puppet_2d(&patched, base_dir)?);
            }
            AssetSpec::Vector2d(spec) => {
                let svg_path = match spec.svg_path.as_deref().filter(|s| !s.is_empty()) {
                    Some(rel) => {
                        let resolved = sandbox.resolve_read(&resolve_asset_path(rel, base_dir))?;
                        if !resolved.is_file() {
                            return Err(CliError::input(format!(
                                "missing SVG vector asset '{}' at '{}'",
                                spec.id,
                                resolved.display()
                            )));
                        }
                        Some(resolved.display().to_string())
                    }
                    None => None,
                };
                let as_puppet = Puppet2dAsset {
                    id: spec.id.clone(),
                    svg_path,
                    inline_svg: spec.inline_svg.clone(),
                    content_hash: spec.content_hash.clone(),
                    width_px: spec.width_px,
                    height_px: spec.height_px,
                    joints: Vec::new(),
                    variants: BTreeMap::new(),
                    card_mode: spec.card_mode,
                };
                vector_scenes.insert(spec.id.clone(), load_puppet_2d(&as_puppet, base_dir)?);
            }
            AssetSpec::Typography(spec) => {
                if let Some(rel) = spec.font_path.as_deref().filter(|s| !s.is_empty()) {
                    let resolved = sandbox.resolve_read(&resolve_asset_path(rel, base_dir))?;
                    if !resolved.is_file() {
                        return Err(CliError::input(format!(
                            "missing font file '{}' for typography '{}'",
                            resolved.display(),
                            spec.id
                        )));
                    }
                }
            }
        }
    }

    Ok((bank, vector_scenes))
}

/// Refuse writing directly onto a symlink destination (in-workspace or escaping) with `RST-SEC-001`.
pub(crate) fn check_not_symlink(path: &Path) -> Result<(), CliError> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(CliError::input(format!(
            "{}: refusing to write through symlink '{}'",
            crate::sandbox::SEC_ESCAPE_ERROR_CODE,
            path.display()
        )));
    }
    Ok(())
}

/// Refuse symlink destinations and resolve `path` strictly within `sandbox` for writing.
pub(crate) fn refuse_symlink_output(
    sandbox: &WorkspaceSandbox,
    path: &Path,
) -> Result<PathBuf, CliError> {
    let candidate = if path.is_absolute() {
        path.to_path_buf()
    } else {
        sandbox.root().join(path)
    };
    check_not_symlink(&candidate)?;
    let resolved = sandbox.resolve_write(path)?;
    check_not_symlink(&resolved)?;
    Ok(resolved)
}

/// Walk entries inside `dir` and verify none escape `sandbox` via symlinks (`RST-SEC-001`).
pub(crate) fn validate_font_dir_entries(
    sandbox: &WorkspaceSandbox,
    dir: &Path,
) -> Result<(), CliError> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut visited = std::collections::BTreeSet::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        if !visited.insert(cur.clone()) {
            continue;
        }
        let entries = match fs::read_dir(&cur) {
            Ok(it) => it,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let resolved = sandbox.resolve_read(&p)?;
            if resolved.is_dir() {
                stack.push(resolved);
            }
        }
    }
    Ok(())
}

fn resolve_asset_path(raw: &str, base_dir: &Path) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base_dir.join(p)
    }
}

/// Parse a comma-separated frame list like `"0,5,10"`.
pub fn parse_frame_list(raw: &str) -> Result<Vec<u32>, CliError> {
    let mut frames = Vec::new();
    for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let idx = part
            .parse::<u32>()
            .map_err(|_| CliError::input(format!("invalid frame index '{part}'")))?;
        frames.push(idx);
    }
    if frames.is_empty() {
        return Err(CliError::input(
            "frame list must contain at least one index",
        ));
    }
    Ok(frames)
}

/// Parse a frame slice syntax: `"a..b"` (exclusive), `"a..=b"` (inclusive), or `"a"`.
pub fn parse_frame_range(raw: &str) -> Result<Range<u32>, CliError> {
    let trimmed = raw.trim();
    if let Some((a, b)) = trimmed.split_once("..=") {
        let start = a
            .trim()
            .parse::<u32>()
            .map_err(|_| CliError::input(format!("invalid range start '{a}'")))?;
        let end = b
            .trim()
            .parse::<u32>()
            .map_err(|_| CliError::input(format!("invalid range end '{b}'")))?;
        if end < start {
            return Err(CliError::input(format!("empty frame range '{trimmed}'")));
        }
        return Ok(start..end.saturating_add(1));
    }
    if let Some((a, b)) = trimmed.split_once("..") {
        let start = a
            .trim()
            .parse::<u32>()
            .map_err(|_| CliError::input(format!("invalid range start '{a}'")))?;
        let end = b
            .trim()
            .parse::<u32>()
            .map_err(|_| CliError::input(format!("invalid range end '{b}'")))?;
        if end <= start {
            return Err(CliError::input(format!("empty frame range '{trimmed}'")));
        }
        return Ok(start..end);
    }
    let single = trimmed
        .parse::<u32>()
        .map_err(|_| CliError::input(format!("invalid frame slice '{trimmed}'")))?;
    Ok(single..single.saturating_add(1))
}
