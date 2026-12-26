//! Embedded rule catalog compiled from `specs/dist/catalog.json`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const EMBEDDED_CATALOG_JSON: &str = include_str!("../../../specs/dist/catalog.json");

/// Fixture file paths registered for a rule in `specs/dist/catalog.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleFixtures {
    #[serde(default)]
    pub pass: Vec<String>,
    #[serde(default)]
    pub fail: Vec<String>,
}

/// Single deterministic rule entry from `specs/dist/catalog.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleCatalogEntry {
    pub id: String,
    pub slug: String,
    pub category: String,
    pub layer: String,
    #[serde(default)]
    pub profiles: Vec<String>,
    pub severity: String,
    #[serde(default)]
    pub profile_severities: BTreeMap<String, String>,
    pub autofixable: bool,
    pub status: String,
    #[serde(default)]
    pub standards: Vec<String>,
    pub summary: String,
    pub why: String,
    pub implement_and_fix: String,
    pub do_not: String,
    #[serde(default)]
    pub fixtures: RuleFixtures,
}

/// Top-level compiled rule catalog embedded at build time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleCatalog {
    pub schema_version: u32,
    pub rule_count: usize,
    pub rules: Vec<RuleCatalogEntry>,
}

static CATALOG: OnceLock<RuleCatalog> = OnceLock::new();

/// Access the embedded rule catalog parsed once from `specs/dist/catalog.json`.
pub fn rule_catalog() -> &'static RuleCatalog {
    CATALOG.get_or_init(|| serde_json::from_str(EMBEDDED_CATALOG_JSON).unwrap_or_default())
}

/// Look up a rule entry by canonical ID (for example `rostra/spatial/no-interpenetration`).
pub fn lookup_rule(rule_id: &str) -> Option<&'static RuleCatalogEntry> {
    rule_catalog().rules.iter().find(|r| r.id == rule_id)
}
