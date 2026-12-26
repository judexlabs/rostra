//! Built-in delivery profiles, safe-area margins, and rule severity resolution.

use rostra_ir::{
    ProfileId, RostraConfig, RuleSeverity, SafeMargins, SceneIr, default_rule_severity,
};

/// Required control-pack channels for the `control-pack` profile.
pub const REQUIRED_CONTROL_CHANNELS: [&str; 5] = ["depth", "normal", "mask", "pose", "camera"];

/// Effective profile policy derived from Spec §6.1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfilePolicy {
    pub id: ProfileId,
    pub default_resolution: [u32; 2],
    pub default_fps: u32,
    pub action_safe_margins: SafeMargins,
    pub title_safe_margins: SafeMargins,
    pub require_all_control_channels: bool,
}

/// Return the canonical Spec §6.1 policy for a built-in profile.
pub fn profile_policy(id: ProfileId) -> ProfilePolicy {
    let action_safe_margins = id.safe_margins();
    let title_safe_margins = match id {
        ProfileId::Cinematic16x9 => SafeMargins {
            top: 0.10,
            left: 0.10,
            right: 0.10,
            bottom: 0.10,
        },
        _ => action_safe_margins,
    };
    ProfilePolicy {
        id,
        default_resolution: id.default_resolution(),
        default_fps: id.default_fps(),
        action_safe_margins,
        title_safe_margins,
        require_all_control_channels: id == ProfileId::ControlPack,
    }
}

/// Resolve effective rule severity after applying profile defaults and `rostra.toml` overrides.
pub fn effective_severity(
    rule_id: &str,
    profile: ProfileId,
    config: &RostraConfig,
) -> Option<RuleSeverity> {
    if let Some(&override_sev) = config.rules.get(rule_id) {
        return Some(override_sev);
    }
    default_rule_severity(rule_id, profile)
}

/// Check whether a rule is active (not `off`) under the given profile and config.
pub fn is_rule_enabled(rule_id: &str, profile: ProfileId, config: &RostraConfig) -> bool {
    matches!(
        effective_severity(rule_id, profile, config),
        Some(RuleSeverity::Error | RuleSeverity::Warn)
    )
}

/// Return any required Control Pack channels missing from `scene.outputs.control_pack`.
pub fn missing_control_channels(scene: &SceneIr) -> Vec<&'static str> {
    if scene.project.profile != ProfileId::ControlPack {
        return Vec::new();
    }
    REQUIRED_CONTROL_CHANNELS
        .iter()
        .copied()
        .filter(|req| {
            !scene
                .outputs
                .control_pack
                .channels
                .iter()
                .any(|c| c.eq_ignore_ascii_case(req))
        })
        .collect()
}
