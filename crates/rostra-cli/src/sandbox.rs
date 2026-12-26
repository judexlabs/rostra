//! Workspace path sandbox preventing `..` traversal and symlink escapes (`RST-SEC-001`).

use std::fs;
use std::path::{Component, Path, PathBuf};

use thiserror::Error;

/// Stable security error code emitted when a path escapes the workspace sandbox.
pub const SEC_ESCAPE_ERROR_CODE: &str = "RST-SEC-001";

const MAX_SYMLINK_HOPS: usize = 16;

/// Errors returned by [`WorkspaceSandbox`].
#[derive(Debug, Error)]
pub enum SandboxError {
    /// Attempted traversal, absolute escape, or symlink escape outside the workspace root.
    #[error("{code}: path '{path}' escapes workspace root '{root}' ({reason})")]
    Escape {
        code: &'static str,
        path: String,
        root: String,
        reason: String,
    },
    /// Failed to resolve or canonicalize the workspace root directory.
    #[error("{code}: invalid workspace root '{path}': {source}")]
    RootIo {
        code: &'static str,
        path: String,
        #[source]
        source: std::io::Error,
    },
    /// Filesystem IO failure while checking a path inside the sandbox.
    #[error("sandbox io error for '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

impl SandboxError {
    /// Return the stable error code (`RST-SEC-001` for escapes and invalid roots).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Escape { code, .. } | Self::RootIo { code, .. } => code,
            Self::Io { .. } => "RST-IO-001",
        }
    }
}

/// Confines all read and write operations strictly inside a canonical workspace root directory.
#[derive(Debug, Clone)]
pub struct WorkspaceSandbox {
    root: PathBuf,
}

impl WorkspaceSandbox {
    /// Create a new sandbox anchored at the canonicalized `root` directory.
    pub fn new(root: &Path) -> Result<Self, SandboxError> {
        let canon = fs::canonicalize(root).map_err(|source| SandboxError::RootIo {
            code: SEC_ESCAPE_ERROR_CODE,
            path: root.display().to_string(),
            source,
        })?;
        Ok(Self { root: canon })
    }

    /// Return the canonical workspace root path.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolve an existing or requested read path strictly within the workspace root.
    ///
    /// Rejects `..` traversal, outside absolute paths, and symlink escapes with `RST-SEC-001`.
    pub fn resolve_read(&self, p: &Path) -> Result<PathBuf, SandboxError> {
        let resolved = self.resolve_candidate(p, 0)?;
        if fs::symlink_metadata(&resolved).is_ok() {
            let canon = fs::canonicalize(&resolved).map_err(|source| SandboxError::Io {
                path: p.display().to_string(),
                source,
            })?;
            if !canon.starts_with(&self.root) {
                return Err(self.escape(p, "canonical symlink target outside workspace"));
            }
            return Ok(canon);
        }
        Ok(resolved)
    }

    /// Resolve an output write path strictly within the workspace root.
    ///
    /// Canonicalizes the deepest existing ancestor for not-yet-created output files, inspects
    /// live and dangling symlinks, and rejects traversal or symlink escapes with `RST-SEC-001`.
    pub fn resolve_write(&self, p: &Path) -> Result<PathBuf, SandboxError> {
        self.resolve_candidate(p, 0)
    }

    fn resolve_candidate(&self, p: &Path, hops: usize) -> Result<PathBuf, SandboxError> {
        if hops > MAX_SYMLINK_HOPS {
            return Err(self.escape(p, "symlink recursion limit exceeded"));
        }
        let lexical = if p.is_absolute() {
            // Do not compare against canonical `self.root` before resolving OS ancestor aliases
            // (for example `/var` -> `/private/var` on macOS); still collapse `..` cleanly.
            self.collapse_lexical(p, p)?
        } else {
            let joined = self.root.join(p);
            let norm = self.collapse_lexical(&joined, p)?;
            if !norm.starts_with(&self.root) {
                return Err(self.escape(p, "parent traversal escaped workspace"));
            }
            norm
        };

        // Follow existing or dangling symlinks along the final entry and every existing prefix.
        if let Ok(meta) = fs::symlink_metadata(&lexical) {
            if meta.file_type().is_symlink() {
                let next = self.resolve_symlink_target(&lexical, p)?;
                return self.resolve_candidate(&next, hops + 1);
            }
            let canon = fs::canonicalize(&lexical).map_err(|source| SandboxError::Io {
                path: p.display().to_string(),
                source,
            })?;
            if !canon.starts_with(&self.root) {
                return Err(self.escape(p, "canonical target outside workspace"));
            }
            return Ok(canon);
        }

        let mut existing = lexical.as_path();
        let mut tail: Vec<std::ffi::OsString> = Vec::new();
        while !existing.exists() {
            if let Ok(meta) = fs::symlink_metadata(existing)
                && meta.file_type().is_symlink()
            {
                let mut rebuilt = self.resolve_symlink_target(existing, p)?;
                for seg in tail.iter().rev() {
                    rebuilt.push(seg);
                }
                return self.resolve_candidate(&rebuilt, hops + 1);
            }
            let Some(name) = existing.file_name() else {
                return Err(self.escape(p, "no existing ancestor inside workspace"));
            };
            tail.push(name.to_os_string());
            let Some(parent) = existing.parent() else {
                return Err(self.escape(p, "no existing ancestor inside workspace"));
            };
            existing = parent;
        }

        let canon_ancestor = fs::canonicalize(existing).map_err(|source| SandboxError::Io {
            path: p.display().to_string(),
            source,
        })?;
        if !canon_ancestor.starts_with(&self.root) {
            return Err(self.escape(p, "ancestor resolves outside workspace"));
        }

        let mut out = canon_ancestor;
        for seg in tail.iter().rev() {
            out.push(seg);
        }
        if !out.starts_with(&self.root) {
            return Err(self.escape(p, "resolved path outside workspace"));
        }
        Ok(out)
    }

    fn resolve_symlink_target(
        &self,
        link_path: &Path,
        display_src: &Path,
    ) -> Result<PathBuf, SandboxError> {
        let target = fs::read_link(link_path).map_err(|source| SandboxError::Io {
            path: display_src.display().to_string(),
            source,
        })?;
        if target.is_absolute() {
            return Ok(target);
        }
        let parent = link_path.parent().unwrap_or(&self.root);
        let canon_parent = fs::canonicalize(parent).map_err(|source| SandboxError::Io {
            path: display_src.display().to_string(),
            source,
        })?;
        if !canon_parent.starts_with(&self.root) {
            return Err(self.escape(display_src, "symlink parent outside workspace"));
        }
        Ok(canon_parent.join(target))
    }

    fn collapse_lexical(&self, path: &Path, display_src: &Path) -> Result<PathBuf, SandboxError> {
        let mut acc = PathBuf::new();
        for comp in path.components() {
            match comp {
                Component::Prefix(pref) => acc.push(pref.as_os_str()),
                Component::RootDir => acc.push(comp.as_os_str()),
                Component::CurDir => {}
                Component::Normal(seg) => acc.push(seg),
                Component::ParentDir => {
                    if !acc.pop() {
                        return Err(self.escape(display_src, "parent traversal escaped root"));
                    }
                }
            }
        }
        Ok(acc)
    }

    fn escape(&self, p: &Path, reason: &str) -> SandboxError {
        SandboxError::Escape {
            code: SEC_ESCAPE_ERROR_CODE,
            path: p.display().to_string(),
            root: self.root.display().to_string(),
            reason: reason.to_owned(),
        }
    }
}
