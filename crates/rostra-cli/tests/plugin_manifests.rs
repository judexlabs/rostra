//! Contract tests for `plugins/rostra` multi-harness manifests, rules, and hygiene.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

#[test]
fn plugin_manifests_match_workspace_version_and_stay_hygienic() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cargo_toml = fs::read_to_string(repo_root.join("Cargo.toml"))
        .unwrap_or_else(|e| panic!("read Cargo.toml: {e}"));
    let version = extract_workspace_version(&cargo_toml)
        .unwrap_or_else(|| panic!("missing [workspace.package].version in Cargo.toml"));

    let plugin_dir = repo_root.join("plugins/rostra");
    for rel in [
        ".claude-plugin/plugin.json",
        ".codex-plugin/plugin.json",
        ".antigravity-plugin/plugin.json",
    ] {
        let raw =
            fs::read_to_string(plugin_dir.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let manifest: Value =
            serde_json::from_str(&raw).unwrap_or_else(|e| panic!("parse {rel}: {e}"));
        assert_eq!(manifest["name"], "rostra", "{rel} name mismatch");
        assert_eq!(manifest["version"], version, "{rel} version mismatch");
    }

    for rel in [".mcp.json", "mcp_config.json"] {
        let raw =
            fs::read_to_string(plugin_dir.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
        let cfg: Value = serde_json::from_str(&raw).unwrap_or_else(|e| panic!("parse {rel}: {e}"));
        assert_eq!(cfg["mcpServers"]["rostra"]["command"], "rostra");
        assert_eq!(cfg["mcpServers"]["rostra"]["args"], json!(["mcp"]));
    }

    let agents_md = fs::read_to_string(plugin_dir.join("rules/AGENTS.md"))
        .unwrap_or_else(|e| panic!("read rules/AGENTS.md: {e}"));
    assert!(
        agents_md.lines().count() <= 12,
        "rules/AGENTS.md must be <= 12 lines, got {}",
        agents_md.lines().count()
    );

    let skill_md = fs::read_to_string(plugin_dir.join("skills/rostra/SKILL.md"))
        .unwrap_or_else(|e| panic!("read skills/rostra/SKILL.md: {e}"));
    assert!(skill_md.starts_with("---\nname: rostra\ndescription: "));
    assert!(plugin_dir.join("skills/stage-craft/SKILL.md").is_file());

    let mut stack = vec![plugin_dir];
    let forbidden = [
        "/Users/",
        "/home/",
        "C:\\",
        "file://",
        "remand",
        "inquest-private",
        ".github-private",
        "curia",
    ];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("readdir {}: {e}", dir.display()))
        {
            let entry = entry.unwrap_or_else(|e| panic!("entry: {e}"));
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                let text =
                    fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
                for pat in forbidden {
                    assert!(
                        !text.contains(pat),
                        "forbidden pattern '{pat}' found in {}",
                        p.display()
                    );
                }
            }
        }
    }
}

fn extract_workspace_version(cargo_toml: &str) -> Option<String> {
    let mut in_section = false;
    for line in cargo_toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed == "[workspace.package]";
            continue;
        }
        if in_section && let Some(rest) = trimmed.strip_prefix("version") {
            let val = rest.trim_start().strip_prefix('=')?.trim();
            return Some(val.trim_matches('"').to_owned());
        }
    }
    None
}
