//! Sandboxed MCP workspace loader, PNG writers, error mapping, and JSON argument parsers.

use std::fs;
use std::path::{Path, PathBuf};

use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder};
use rostra_ir::{
    GovernanceMode, ProfileId, RostraConfig, SceneIr, evaluate_timeline, load_config,
    parse_scene_json,
};
use rostra_render::{ENV_FONT_ERROR_CODE, RenderError};
use serde_json::{Map, Value};

use crate::assets::{
    LoadedWorkspace, check_not_symlink, load_asset_bank, validate_font_dir_entries,
};
use crate::error::CliError;
use crate::sandbox::{SEC_ESCAPE_ERROR_CODE, WorkspaceSandbox};

/// Structured MCP tool failure carrying an optional stable error code (e.g. `RST-SEC-001`).
#[derive(Debug)]
pub struct ToolFailure {
    pub code: Option<&'static str>,
    pub message: String,
}

impl ToolFailure {
    pub(super) fn msg(message: impl Into<String>) -> Self {
        Self {
            code: None,
            message: message.into(),
        }
    }
}

impl From<CliError> for ToolFailure {
    fn from(err: CliError) -> Self {
        let code = match &err {
            CliError::Sandbox(sb) => Some(sb.code()),
            CliError::Geom(rostra_geom::GeomError::Security { code, .. }) => Some(*code),
            CliError::Render(RenderError::EnvFfmpeg { code, .. })
            | CliError::Render(RenderError::EnvGpu { code, .. }) => Some(*code),
            _ => {
                let text = err.to_string();
                if text.contains(SEC_ESCAPE_ERROR_CODE) {
                    Some(SEC_ESCAPE_ERROR_CODE)
                } else if text.contains(ENV_FONT_ERROR_CODE) {
                    Some(ENV_FONT_ERROR_CODE)
                } else {
                    None
                }
            }
        };
        Self {
            code,
            message: err.to_string(),
        }
    }
}

pub(super) struct McpWorkspace {
    pub(super) ws: LoadedWorkspace,
    pub(super) scene_file: Option<PathBuf>,
}

pub(super) fn load_mcp_workspace(
    sandbox: &WorkspaceSandbox,
    args: &Map<String, Value>,
    allow_profile: bool,
) -> Result<McpWorkspace, ToolFailure> {
    let path_arg = opt_str(args, "path")?;
    let scene_arg = args.get("scene").filter(|v| !v.is_null());
    if path_arg.is_some() && scene_arg.is_some() {
        return Err(ToolFailure::msg(
            "provide either 'path' or 'scene', not both",
        ));
    }
    if path_arg.is_none() && scene_arg.is_none() {
        return Err(ToolFailure::msg(
            "missing required 'path' or 'scene' argument",
        ));
    }

    let profile_override = if allow_profile {
        parse_profile_arg(args)?
    } else {
        None
    };
    let mode = parse_mode_arg(args)?;

    let (scene_file, base_dir, raw_scene) = if let Some(rel) = path_arg {
        let resolved = sandbox
            .resolve_read(Path::new(rel))
            .map_err(CliError::from)?;
        if !resolved.is_file() {
            return Err(
                CliError::input(format!("missing scene file '{}'", resolved.display())).into(),
            );
        }
        let base = resolved
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| sandbox.root().to_path_buf());
        let txt = fs::read_to_string(&resolved)
            .map_err(|e| CliError::io(resolved.display().to_string(), e))?;
        (Some(resolved), base, txt)
    } else {
        let txt = match scene_arg {
            Some(Value::String(s)) => s.clone(),
            Some(obj @ Value::Object(_)) => serde_json::to_string(obj).map_err(CliError::from)?,
            _ => {
                return Err(ToolFailure::msg(
                    "invalid 'scene' argument; expected JSON object or JSON string",
                ));
            }
        };
        (None, sandbox.root().to_path_buf(), txt)
    };

    let mut config = if let Some(cfg_rel) = opt_str(args, "configPath")? {
        let resolved = sandbox
            .resolve_read(Path::new(cfg_rel))
            .map_err(CliError::from)?;
        load_config(&resolved, Some(mode)).map_err(CliError::from)?
    } else {
        let candidate = base_dir.join("rostra.toml");
        if candidate.exists() {
            let resolved = sandbox.resolve_read(&candidate).map_err(CliError::from)?;
            load_config(&resolved, Some(mode)).map_err(CliError::from)?
        } else {
            RostraConfig {
                mode,
                ..RostraConfig::default()
            }
        }
    };

    let mut scene = parse_scene_json(&raw_scene).map_err(CliError::from)?;
    if config.ffmpeg_path.is_some() {
        return Err(ToolFailure {
            code: Some(SEC_ESCAPE_ERROR_CODE),
            message: format!(
                "{SEC_ESCAPE_ERROR_CODE}: workspace rostra.toml ffmpeg_path overrides are disallowed in MCP mode; use host ROSTRA_FFMPEG_PATH or PATH"
            ),
        });
    }
    if let Some(p) = profile_override {
        scene.project.profile = p;
        config.default_profile = p;
    }

    validate_scene_paths(&scene, &config, &base_dir, sandbox)?;
    let (bank, vector_scenes) = load_asset_bank(&scene, &base_dir, sandbox)?;
    let timeline = evaluate_timeline(&scene, &bank).map_err(CliError::from)?;
    let scene_path = scene_file
        .clone()
        .unwrap_or_else(|| sandbox.root().join("rostra.scene.json"));

    Ok(McpWorkspace {
        ws: LoadedWorkspace {
            sandbox: sandbox.clone(),
            scene_path,
            base_dir,
            config,
            scene,
            bank,
            vector_scenes,
            timeline,
        },
        scene_file,
    })
}

fn validate_scene_paths(
    scene: &SceneIr,
    config: &RostraConfig,
    base_dir: &Path,
    sandbox: &WorkspaceSandbox,
) -> Result<(), CliError> {
    let join_base = |raw: &str| {
        let p = Path::new(raw);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            base_dir.join(p)
        }
    };
    if let Some(audio) = scene
        .project
        .audio_track
        .as_deref()
        .filter(|s| !s.is_empty())
    {
        let resolved = sandbox.resolve_read(&join_base(audio))?;
        if !resolved.is_file() {
            return Err(CliError::input(format!(
                "missing audio track '{}'",
                resolved.display()
            )));
        }
    }
    for dir in scene
        .project
        .font_dirs
        .iter()
        .map(PathBuf::from)
        .chain(config.font_dirs.iter().cloned())
    {
        let candidate = if dir.is_absolute() {
            dir
        } else {
            base_dir.join(dir)
        };
        let resolved_dir = sandbox.resolve_read(&candidate)?;
        validate_font_dir_entries(sandbox, &resolved_dir)?;
    }
    let cache = if config.cache_dir.is_absolute() {
        config.cache_dir.clone()
    } else {
        base_dir.join(&config.cache_dir)
    };
    let _ = sandbox.resolve_write(&cache)?;
    let _ = sandbox.resolve_write(&join_base(&scene.outputs.beauty.path))?;
    if scene.outputs.control_pack.enabled {
        let _ = sandbox.resolve_write(&join_base(&scene.outputs.control_pack.dir))?;
    }
    Ok(())
}

pub(super) fn write_rgb_png(path: &Path, w: u32, h: u32, rgb: &[u8]) -> Result<(), CliError> {
    check_not_symlink(path)?;
    let file = fs::File::create(path).map_err(|e| CliError::io(path.display().to_string(), e))?;
    PngEncoder::new(file)
        .write_image(rgb, w, h, ColorType::Rgb8.into())
        .map_err(|e| CliError::input(format!("failed to encode '{}': {e}", path.display())))
}

pub(super) fn write_l16_png(path: &Path, w: u32, h: u32, gray: &[u16]) -> Result<(), CliError> {
    check_not_symlink(path)?;
    let mut bytes = Vec::with_capacity(gray.len() * 2);
    for &px in gray {
        bytes.extend_from_slice(&px.to_be_bytes());
    }
    let file = fs::File::create(path).map_err(|e| CliError::io(path.display().to_string(), e))?;
    PngEncoder::new(file)
        .write_image(&bytes, w, h, ColorType::L16.into())
        .map_err(|e| CliError::input(format!("failed to encode '{}': {e}", path.display())))
}

pub(super) fn reject_unknown(
    args: &Map<String, Value>,
    allowed: &[&str],
) -> Result<(), ToolFailure> {
    for key in args.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(ToolFailure::msg(format!("unexpected argument `{key}`")));
        }
    }
    Ok(())
}

pub(super) fn req_str<'a>(args: &'a Map<String, Value>, key: &str) -> Result<&'a str, ToolFailure> {
    opt_str(args, key)?
        .ok_or_else(|| ToolFailure::msg(format!("missing required string argument '{key}'")))
}

pub(super) fn opt_str<'a>(
    args: &'a Map<String, Value>,
    key: &str,
) -> Result<Option<&'a str>, ToolFailure> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(s.as_str())),
        Some(Value::String(_)) => Err(ToolFailure::msg(format!(
            "argument '{key}' must not be empty"
        ))),
        Some(_) => Err(ToolFailure::msg(format!(
            "invalid argument '{key}'; expected string"
        ))),
    }
}

pub(super) fn opt_bool(
    args: &Map<String, Value>,
    key: &str,
    default: bool,
) -> Result<bool, ToolFailure> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(ToolFailure::msg(format!(
            "invalid argument '{key}'; expected boolean"
        ))),
    }
}

pub(super) fn opt_u32(
    args: &Map<String, Value>,
    key: &str,
    default: u32,
) -> Result<u32, ToolFailure> {
    Ok(opt_u32_opt(args, key)?.unwrap_or(default))
}

pub(super) fn opt_u32_opt(
    args: &Map<String, Value>,
    key: &str,
) -> Result<Option<u32>, ToolFailure> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => n
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .map(Some)
            .ok_or_else(|| {
                ToolFailure::msg(format!(
                    "invalid argument '{key}'; expected non-negative integer"
                ))
            }),
        Some(_) => Err(ToolFailure::msg(format!(
            "invalid argument '{key}'; expected integer"
        ))),
    }
}

pub(super) fn parse_frames_array(args: &Map<String, Value>) -> Result<Vec<u32>, ToolFailure> {
    match args.get("frames") {
        None | Some(Value::Null) => Ok(vec![0]),
        Some(Value::Array(items)) => {
            if items.is_empty() {
                return Err(ToolFailure::msg("frames array must not be empty"));
            }
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let idx = item
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| {
                        ToolFailure::msg("frames entries must be non-negative integers")
                    })?;
                out.push(idx);
            }
            Ok(out)
        }
        Some(_) => Err(ToolFailure::msg(
            "invalid argument 'frames'; expected array of integers",
        )),
    }
}

pub(super) fn parse_profile_arg(
    args: &Map<String, Value>,
) -> Result<Option<ProfileId>, ToolFailure> {
    match opt_str(args, "profile")? {
        None => Ok(None),
        Some("short-vertical") => Ok(Some(ProfileId::ShortVertical)),
        Some("cinematic-16x9") => Ok(Some(ProfileId::Cinematic16x9)),
        Some("product-showcase") => Ok(Some(ProfileId::ProductShowcase)),
        Some("control-pack") => Ok(Some(ProfileId::ControlPack)),
        Some(other) => Err(ToolFailure::msg(format!("invalid profile '{other}'"))),
    }
}

pub(super) fn parse_mode_arg(args: &Map<String, Value>) -> Result<GovernanceMode, ToolFailure> {
    match opt_str(args, "mode")? {
        None | Some("agent") => Ok(GovernanceMode::Agent),
        Some("human") => Ok(GovernanceMode::Human),
        Some(other) => Err(ToolFailure::msg(format!(
            "invalid mode '{other}'; expected agent or human"
        ))),
    }
}
