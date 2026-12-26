use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::IrError;
use crate::scene::ProfileId;

/// Governance mode controlling whether `error` rules may be downgraded or exempted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GovernanceMode {
    #[default]
    Agent,
    Human,
}

/// Configurable rule severity override in `rostra.toml`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleSeverity {
    Error,
    Warn,
    Off,
}

/// Default catalog severities for all 18 Phase 1 deterministic rules.
pub const DEFAULT_RULE_SEVERITIES: [(&str, RuleSeverity); 18] = [
    ("rostra/geom/watertight-manifold", RuleSeverity::Error),
    ("rostra/geom/valid-normals", RuleSeverity::Error),
    ("rostra/geom/valid-rig-binding", RuleSeverity::Error),
    ("rostra/geom/scale-sanity", RuleSeverity::Warn),
    ("rostra/spatial/no-interpenetration", RuleSeverity::Error),
    ("rostra/spatial/grounded-contact", RuleSeverity::Error),
    ("rostra/spatial/camera-clearance", RuleSeverity::Error),
    ("rostra/spatial/pose-joint-limits", RuleSeverity::Warn),
    ("rostra/spatial/constraint-residual", RuleSeverity::Error),
    ("rostra/frame/subject-in-safe-area", RuleSeverity::Error),
    ("rostra/frame/subject-visibility", RuleSeverity::Error),
    ("rostra/frame/readability-contrast", RuleSeverity::Warn),
    ("rostra/frame/shot-scale-consistency", RuleSeverity::Warn),
    ("rostra/continuity/actor-identity-lock", RuleSeverity::Error),
    ("rostra/continuity/axis-180-rule", RuleSeverity::Warn),
    ("rostra/continuity/jump-cut-guard", RuleSeverity::Warn),
    ("rostra/continuity/teleport-velocity", RuleSeverity::Error),
    (
        "rostra/continuity/audio-lip-sync-bounds",
        RuleSeverity::Warn,
    ),
];

fn default_cache_dir() -> PathBuf {
    PathBuf::from(".rostra/cache")
}

/// Workspace environment and governance config loaded from `rostra.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RostraConfig {
    #[serde(default = "default_cache_dir")]
    pub cache_dir: PathBuf,
    #[serde(default)]
    pub ffmpeg_path: Option<PathBuf>,
    #[serde(default)]
    pub font_dirs: Vec<PathBuf>,
    #[serde(default)]
    pub default_profile: ProfileId,
    #[serde(default)]
    pub mode: GovernanceMode,
    #[serde(default)]
    pub rules: BTreeMap<String, RuleSeverity>,
    #[serde(default)]
    pub exempt_pairs: Vec<[String; 2]>,
}

impl Default for RostraConfig {
    fn default() -> Self {
        Self {
            cache_dir: default_cache_dir(),
            ffmpeg_path: None,
            font_dirs: Vec::new(),
            default_profile: ProfileId::ShortVertical,
            mode: GovernanceMode::Agent,
            rules: BTreeMap::new(),
            exempt_pairs: Vec::new(),
        }
    }
}

/// Look up the effective default severity for a rule under a given profile.
pub fn default_rule_severity(rule_id: &str, profile: ProfileId) -> Option<RuleSeverity> {
    if profile == ProfileId::ProductShowcase
        && matches!(
            rule_id,
            "rostra/continuity/axis-180-rule" | "rostra/continuity/audio-lip-sync-bounds"
        )
    {
        return Some(RuleSeverity::Off);
    }
    if profile == ProfileId::ControlPack && rule_id == "rostra/frame/readability-contrast" {
        return Some(RuleSeverity::Off);
    }
    DEFAULT_RULE_SEVERITIES
        .iter()
        .find(|(id, _)| *id == rule_id)
        .map(|(_, severity)| *severity)
}

/// Parse `rostra.toml` content and enforce governance rules for the active mode.
pub fn parse_config_toml(
    input: &str,
    cli_mode: Option<GovernanceMode>,
) -> Result<RostraConfig, IrError> {
    let mut cfg: RostraConfig = toml::from_str(input)
        .map_err(|err| IrError::config(format!("malformed rostra.toml: {err}")))?;
    let effective_mode = cli_mode.unwrap_or(cfg.mode);
    cfg.mode = effective_mode;
    validate_config_governance(&cfg)?;
    Ok(cfg)
}

/// Load `rostra.toml` from disk and enforce governance constraints.
pub fn load_config(path: &Path, cli_mode: Option<GovernanceMode>) -> Result<RostraConfig, IrError> {
    let raw = fs::read_to_string(path).map_err(|source| IrError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    parse_config_toml(&raw, cli_mode)
}

fn validate_config_governance(cfg: &RostraConfig) -> Result<(), IrError> {
    for (rule_id, override_severity) in &cfg.rules {
        let Some(base) = default_rule_severity(rule_id, cfg.default_profile) else {
            return Err(IrError::config(format!(
                "unknown rule id '{rule_id}' in rostra.toml"
            )));
        };
        let is_catalog_error = DEFAULT_RULE_SEVERITIES
            .iter()
            .any(|(id, s)| *id == rule_id && *s == RuleSeverity::Error);
        if cfg.mode == GovernanceMode::Agent
            && (base == RuleSeverity::Error || is_catalog_error)
            && *override_severity != RuleSeverity::Error
        {
            return Err(IrError::governance(format!(
                "agent mode forbids downgrading error rule '{rule_id}' to {override_severity:?}; pass --mode human"
            )));
        }
    }
    if cfg.mode == GovernanceMode::Agent && !cfg.exempt_pairs.is_empty() {
        return Err(IrError::governance(
            "agent mode forbids adding exempt_pairs in rostra.toml; pass --mode human",
        ));
    }
    Ok(())
}
