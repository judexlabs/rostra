//! Decision 1A font resolution: explicit font -> `font_dirs` -> embedded Latin -> OS fallback.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};
use fontdb::{Database, ID, Query, Source};
use rostra_ir::TypographyAsset;
use serde::{Deserialize, Serialize};

use crate::mesh::GeomError;

/// Error code emitted when strict environment font resolution fails closed.
pub const ENV_FONT_ERROR_CODE: &str = "RST-ENV-003";

/// Family name of the embedded SIL OFL-1.1 Latin fallback font.
pub const EMBEDDED_LATIN_FONT_FAMILY: &str = "Inter";

/// Embedded compact SIL OFL-1.1 static Latin Regular font subset (`< 300KB`).
pub const EMBEDDED_LATIN_FONT_BYTES: &[u8] = include_bytes!("../assets/Inter-Regular.ttf");

/// Outcome report returned by [`FontRegistry::resolve_text`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedFontReport {
    pub resolved_family: String,
    pub font_blake3: String,
    pub fell_back_to_os: bool,
    pub missing_glyphs: usize,
}

#[derive(Debug, Clone)]
struct FaceMeta {
    family: String,
    blake3: String,
    bytes: Arc<[u8]>,
}

/// Deterministic font resolver implementing Decision 1A precedence and glyph coverage checks.
pub struct FontRegistry {
    embedded_family: String,
    embedded_blake3: String,
    embedded_db: Arc<Database>,
    font_dirs_db: Database,
    font_dir_faces: HashMap<ID, FaceMeta>,
    allow_os_fallback: bool,
    os_db: OnceLock<Arc<Database>>,
}

impl FontRegistry {
    /// Construct a font registry scanning `font_dirs` with OS fallback enabled.
    pub fn new(font_dirs: &[PathBuf]) -> Self {
        Self::with_options(font_dirs, true)
    }

    /// Construct a font registry with explicit control over OS fallback (useful for minimal envs).
    pub fn with_options(font_dirs: &[PathBuf], allow_os_fallback: bool) -> Self {
        let embedded_blake3 = blake3::hash(EMBEDDED_LATIN_FONT_BYTES).to_hex().to_string();
        let mut embedded_db = Database::new();
        embedded_db.load_font_data(EMBEDDED_LATIN_FONT_BYTES.to_vec());
        let embedded_family = embedded_db
            .faces()
            .next()
            .and_then(|f| f.families.first().map(|(name, _)| name.clone()))
            .unwrap_or_else(|| EMBEDDED_LATIN_FONT_FAMILY.to_owned());
        let mut font_dirs_db = Database::new();
        let mut font_dir_faces = HashMap::new();
        for dir in font_dirs {
            load_dir_fonts(dir, &mut font_dirs_db, &mut font_dir_faces);
        }
        Self {
            embedded_family,
            embedded_blake3,
            embedded_db: Arc::new(embedded_db),
            font_dirs_db,
            font_dir_faces,
            allow_os_fallback,
            os_db: OnceLock::new(),
        }
    }

    fn system_db(&self) -> Option<&Arc<Database>> {
        if !self.allow_os_fallback {
            return None;
        }
        Some(self.os_db.get_or_init(|| {
            let mut db = Database::new();
            db.load_system_fonts();
            Arc::new(db)
        }))
    }

    /// Resolve a [`TypographyAsset`] against `base_dir` using [`Self::resolve_text`].
    pub fn resolve_typography(
        &self,
        asset: &TypographyAsset,
        base_dir: &Path,
        strict_env: bool,
    ) -> Result<ResolvedFontReport, GeomError> {
        let explicit_path = asset
            .font_path
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|p| {
                let candidate = Path::new(p);
                if candidate.is_absolute() {
                    candidate.to_path_buf()
                } else {
                    base_dir.join(candidate)
                }
            });
        self.resolve_text(
            &asset.text,
            asset.font_family.as_deref(),
            explicit_path.as_deref(),
            strict_env,
        )
    }

    /// Resolve font family, `BLAKE3` content hash, OS fallback flag, and missing glyph count.
    pub fn resolve_text(
        &self,
        text: &str,
        requested_family: Option<&str>,
        explicit_font_path: Option<&Path>,
        strict_env: bool,
    ) -> Result<ResolvedFontReport, GeomError> {
        if let Some(path) = explicit_font_path {
            return self.resolve_explicit(text, requested_family, path, strict_env);
        }
        let required_chars = collect_required_chars(text);
        let requested = requested_family.filter(|s| !s.trim().is_empty());
        let report = if let Some(family) = requested {
            self.resolve_with_requested_family(family, &required_chars, text)
        } else {
            self.resolve_without_requested_family(&required_chars, text)
        };
        if strict_env && (report.fell_back_to_os || report.missing_glyphs > 0) {
            return Err(GeomError::EnvFont {
                code: ENV_FONT_ERROR_CODE,
                message: format!(
                    "strict font resolution failed for '{}' (requested={requested:?}, os_fallback={}, missing={})",
                    report.resolved_family, report.fell_back_to_os, report.missing_glyphs
                ),
            });
        }
        Ok(report)
    }

    fn resolve_explicit(
        &self,
        text: &str,
        requested_family: Option<&str>,
        path: &Path,
        strict_env: bool,
    ) -> Result<ResolvedFontReport, GeomError> {
        let bytes = fs::read(path).map_err(|err| GeomError::EnvFont {
            code: ENV_FONT_ERROR_CODE,
            message: format!("failed to read explicit font '{}': {err}", path.display()),
        })?;
        let font_blake3 = blake3::hash(&bytes).to_hex().to_string();
        let mut db = Database::new();
        db.load_font_data(bytes);
        let Some(face_id) = select_face_id(&db, requested_family) else {
            return Err(GeomError::EnvFont {
                code: ENV_FONT_ERROR_CODE,
                message: format!("explicit font '{}' has no valid font faces", path.display()),
            });
        };
        let resolved_family = db
            .face(face_id)
            .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
            .unwrap_or_else(|| "Unknown".to_owned());
        let required_chars = collect_required_chars(text);
        let missing_glyphs =
            count_missing_glyphs_with_db(db, &resolved_family, text, &required_chars);
        let base = ResolvedFontReport {
            resolved_family,
            font_blake3,
            fell_back_to_os: false,
            missing_glyphs,
        };
        let report = if strict_env {
            base
        } else {
            self.maybe_os_fallback(base, &required_chars, false)
        };
        if strict_env && (report.fell_back_to_os || report.missing_glyphs > 0) {
            return Err(GeomError::EnvFont {
                code: ENV_FONT_ERROR_CODE,
                message: format!(
                    "explicit font '{}' ('{}') misses {} glyph(s)",
                    path.display(),
                    report.resolved_family,
                    report.missing_glyphs
                ),
            });
        }
        Ok(report)
    }

    fn resolve_with_requested_family(
        &self,
        family: &str,
        required_chars: &[char],
        text: &str,
    ) -> ResolvedFontReport {
        if let Some(id) = query_family_id(&self.font_dirs_db, family)
            && let Some(meta) = self.font_dir_faces.get(&id)
        {
            let missing =
                count_missing_in_single_bytes(&meta.bytes, &meta.family, text, required_chars);
            let base = ResolvedFontReport {
                resolved_family: meta.family.clone(),
                font_blake3: meta.blake3.clone(),
                fell_back_to_os: false,
                missing_glyphs: missing,
            };
            return self.maybe_os_fallback(base, required_chars, false);
        }
        if family.eq_ignore_ascii_case(&self.embedded_family) {
            let missing = count_missing_in_single_bytes(
                EMBEDDED_LATIN_FONT_BYTES,
                &self.embedded_family,
                text,
                required_chars,
            );
            let base = ResolvedFontReport {
                resolved_family: self.embedded_family.clone(),
                font_blake3: self.embedded_blake3.clone(),
                fell_back_to_os: false,
                missing_glyphs: missing,
            };
            return self.maybe_os_fallback(base, required_chars, false);
        }
        if let Some(os_db) = self.system_db()
            && let Some(id) = query_family_id(os_db, family)
        {
            let (os_family, os_hash) = describe_db_face(os_db, id);
            let base = ResolvedFontReport {
                resolved_family: os_family,
                font_blake3: os_hash,
                fell_back_to_os: true,
                missing_glyphs: count_missing_in_db_face(os_db, id, required_chars),
            };
            return self.maybe_os_fallback(base, required_chars, true);
        }
        let missing = count_missing_in_single_bytes(
            EMBEDDED_LATIN_FONT_BYTES,
            &self.embedded_family,
            text,
            required_chars,
        );
        let base = ResolvedFontReport {
            resolved_family: self.embedded_family.clone(),
            font_blake3: self.embedded_blake3.clone(),
            fell_back_to_os: true,
            missing_glyphs: missing,
        };
        self.maybe_os_fallback(base, required_chars, true)
    }

    fn resolve_without_requested_family(
        &self,
        required_chars: &[char],
        text: &str,
    ) -> ResolvedFontReport {
        if !self.font_dir_faces.is_empty()
            && let Some((id, 0)) = find_best_coverage_face(&self.font_dirs_db, required_chars)
            && let Some(meta) = self.font_dir_faces.get(&id)
            && count_missing_in_single_bytes(&meta.bytes, &meta.family, text, required_chars) == 0
        {
            return ResolvedFontReport {
                resolved_family: meta.family.clone(),
                font_blake3: meta.blake3.clone(),
                fell_back_to_os: false,
                missing_glyphs: 0,
            };
        }
        let embedded_missing = count_missing_glyphs_with_db(
            (*self.embedded_db).clone(),
            &self.embedded_family,
            text,
            required_chars,
        );
        let base = ResolvedFontReport {
            resolved_family: self.embedded_family.clone(),
            font_blake3: self.embedded_blake3.clone(),
            fell_back_to_os: false,
            missing_glyphs: embedded_missing,
        };
        if embedded_missing == 0 {
            return base;
        }
        self.maybe_os_fallback(base, required_chars, false)
    }

    fn maybe_os_fallback(
        &self,
        base: ResolvedFontReport,
        required_chars: &[char],
        already_os: bool,
    ) -> ResolvedFontReport {
        if base.missing_glyphs == 0 {
            return base;
        }
        let Some(os_db) = self.system_db() else {
            return base;
        };
        let Some((best_id, os_missing)) = find_best_coverage_face(os_db, required_chars) else {
            return base;
        };
        if os_missing < base.missing_glyphs {
            let (resolved_family, font_blake3) = describe_db_face(os_db, best_id);
            ResolvedFontReport {
                resolved_family,
                font_blake3,
                fell_back_to_os: true,
                missing_glyphs: os_missing,
            }
        } else {
            ResolvedFontReport {
                fell_back_to_os: already_os,
                ..base
            }
        }
    }
}

/// Return sorted font files inside `dir`, skipping symlinks whose canonical target escapes `dir`.
pub fn safe_font_files_in_dir(dir: &Path) -> Vec<PathBuf> {
    let (Ok(canon_dir), Ok(entries)) = (fs::canonicalize(dir), fs::read_dir(dir)) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let p = e.path();
            let meta = fs::symlink_metadata(&p).ok()?;
            let resolved = if meta.file_type().is_symlink() {
                let target = fs::canonicalize(&p).ok()?;
                target.starts_with(&canon_dir).then_some(target)?
            } else {
                p
            };
            let ok_ext = resolved
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| {
                    matches!(
                        ext.to_ascii_lowercase().as_str(),
                        "ttf" | "otf" | "ttc" | "otc"
                    )
                });
            (resolved.is_file() && ok_ext).then_some(resolved)
        })
        .collect();
    paths.sort();
    paths
}

fn load_dir_fonts(dir: &Path, db: &mut Database, faces: &mut HashMap<ID, FaceMeta>) {
    for path in safe_font_files_in_dir(dir) {
        let Ok(raw) = fs::read(&path) else { continue };
        let hash = blake3::hash(&raw).to_hex().to_string();
        let bytes: Arc<[u8]> = Arc::from(raw.as_slice());
        for id in db.load_font_source(Source::Binary(Arc::new(raw))) {
            let family = db
                .face(id)
                .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
                .unwrap_or_else(|| "Unknown".to_owned());
            faces.insert(
                id,
                FaceMeta {
                    family,
                    blake3: hash.clone(),
                    bytes: Arc::clone(&bytes),
                },
            );
        }
    }
}

fn collect_required_chars(text: &str) -> Vec<char> {
    text.chars()
        .filter(|ch| !ch.is_whitespace() && !ch.is_control())
        .collect()
}

fn query_family_id(db: &Database, family: &str) -> Option<ID> {
    db.query(&Query {
        families: &[fontdb::Family::Name(family)],
        ..Query::default()
    })
}

fn count_missing_in_single_bytes(
    bytes: &[u8],
    family: &str,
    text: &str,
    required_chars: &[char],
) -> usize {
    let mut db = Database::new();
    db.load_font_data(bytes.to_vec());
    count_missing_glyphs_with_db(db, family, text, required_chars)
}

fn select_face_id(db: &Database, requested_family: Option<&str>) -> Option<ID> {
    requested_family
        .filter(|s| !s.trim().is_empty())
        .and_then(|fam| query_family_id(db, fam))
        .or_else(|| db.faces().next().map(|f| f.id))
}

fn count_missing_glyphs_with_db(
    db: Database,
    family: &str,
    text: &str,
    required_chars: &[char],
) -> usize {
    if required_chars.is_empty() {
        return 0;
    }
    let cmap_missing = select_face_id(&db, Some(family))
        .map(|id| count_missing_in_db_face(&db, id, required_chars))
        .unwrap_or(required_chars.len());
    let mut font_system = FontSystem::new_with_locale_and_db("en-US".to_owned(), db);
    let mut buffer = Buffer::new(&mut font_system, Metrics::new(24.0, 30.0));
    buffer.set_text(
        &mut font_system,
        text,
        &Attrs::new().family(Family::Name(family)),
        Shaping::Advanced,
        None,
    );
    buffer.shape_until_scroll(&mut font_system, false);
    let shaped_notdef = buffer
        .layout_runs()
        .flat_map(|run| run.glyphs.iter())
        .filter(|glyph| glyph.glyph_id == 0)
        .count();
    cmap_missing.max(shaped_notdef)
}

fn count_missing_in_db_face(db: &Database, id: ID, required_chars: &[char]) -> usize {
    let mut missing = 0usize;
    db.with_face_data(id, |data, face_index| {
        if let Ok(face) = ttf_parser::Face::parse(data, face_index) {
            for &ch in required_chars {
                if face.glyph_index(ch).is_none() {
                    missing += 1;
                }
            }
        } else {
            missing = required_chars.len();
        }
    });
    missing
}

fn find_best_coverage_face(db: &Database, required_chars: &[char]) -> Option<(ID, usize)> {
    let mut best: Option<(ID, usize)> = None;
    for face in db.faces() {
        let missing = count_missing_in_db_face(db, face.id, required_chars);
        if best.is_none_or(|(_, prev)| missing < prev) {
            best = Some((face.id, missing));
            if missing == 0 {
                break;
            }
        }
    }
    best
}

fn describe_db_face(db: &Database, id: ID) -> (String, String) {
    let family = db
        .face(id)
        .and_then(|f| f.families.first().map(|(n, _)| n.clone()))
        .unwrap_or_else(|| "Unknown".to_owned());
    let mut hash = String::new();
    db.with_face_data(id, |data, _| {
        hash = blake3::hash(data).to_hex().to_string();
    });
    (family, hash)
}
