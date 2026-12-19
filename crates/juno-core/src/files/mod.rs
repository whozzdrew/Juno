use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

pub const MANAGED_SUBDIRS: &[&str] = &[
    "attachments",
    "avatars",
    "artifacts",
    "browser_profiles",
    "captures",
    "skills",
    "logs",
    "backups",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirStat {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub file_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageStats {
    pub app_data_root: String,
    pub total_bytes: u64,
    pub db_bytes: u64,
    pub directories: Vec<DirStat>,
}

/// Safe managed file storage under `$APP_DATA`, blocking path traversal and escaping symlinks.
#[derive(Clone)]
pub struct FileService {
    root: PathBuf,
}

impl FileService {
    pub fn new(root: impl Into<PathBuf>) -> AppResult<Self> {
        let root = root.into();
        std::fs::create_dir_all(&root)?;
        for sub in MANAGED_SUBDIRS {
            std::fs::create_dir_all(root.join(sub))?;
        }
        let canonical = std::fs::canonicalize(&root)?;
        Ok(Self { root: canonical })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn subdir(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// Resolves a relative path safely inside `base_dir`, rejecting absolute paths, `..`,
    /// and symlinks resolving outside `base_dir`.
    pub fn safe_join(&self, base_dir: &Path, rel_path: &str) -> AppResult<PathBuf> {
        if rel_path.contains('\0') {
            return Err(AppError::validation("Path contains null byte"));
        }
        let rel = Path::new(rel_path);
        if rel.is_absolute() {
            return Err(AppError::permission_denied(
                "Absolute paths are not permitted inside managed storage",
            ));
        }

        let canonical_base = std::fs::canonicalize(base_dir)?;
        let mut cursor = canonical_base.clone();

        for component in rel.components() {
            match component {
                Component::Normal(part) => cursor.push(part),
                Component::CurDir => continue,
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(AppError::permission_denied(
                        "Path traversal ('..') is blocked",
                    ));
                }
            }
            if cursor.exists() || cursor.symlink_metadata().is_ok() {
                let meta = std::fs::symlink_metadata(&cursor)?;
                if meta.file_type().is_symlink() {
                    let target = std::fs::canonicalize(&cursor).map_err(|_| {
                        AppError::permission_denied("Dangling or escaping symlink rejected")
                    })?;
                    if !target.starts_with(&canonical_base) {
                        return Err(AppError::permission_denied(
                            "Symlink escapes managed storage boundary",
                        ));
                    }
                    cursor = target;
                }
            }
        }

        if !cursor.starts_with(&canonical_base) {
            return Err(AppError::permission_denied(
                "Resolved path escapes managed storage boundary",
            ));
        }
        Ok(cursor)
    }

    /// Atomically writes `bytes` using a sibling temp file + fsync + rename and returns SHA-256 hex.
    pub fn write_atomic(
        &self,
        subdir: &str,
        rel_path: &str,
        bytes: &[u8],
    ) -> AppResult<(PathBuf, String)> {
        if !MANAGED_SUBDIRS.contains(&subdir) {
            return Err(AppError::validation(format!(
                "Unknown managed subdir '{subdir}'"
            )));
        }
        let trimmed_slashes = rel_path.trim_end_matches('/');
        if rel_path.trim().is_empty()
            || trimmed_slashes.is_empty()
            || rel_path.ends_with('/')
            || trimmed_slashes == "."
            || trimmed_slashes.ends_with("/.")
            || trimmed_slashes.ends_with("/..")
        {
            return Err(AppError::validation(
                "Target path must name a file, not a directory",
            ));
        }

        let base = self.subdir(subdir);
        std::fs::create_dir_all(&base)?;
        let canonical_base = std::fs::canonicalize(&base)?;
        let dest = self.safe_join(&base, rel_path)?;
        if dest == canonical_base || dest.file_name().is_none() {
            return Err(AppError::validation(
                "Target path must name a file inside the managed directory",
            ));
        }
        if dest.is_dir() {
            return Err(AppError::validation(
                "Cannot overwrite an existing directory",
            ));
        }
        let parent = dest
            .parent()
            .ok_or_else(|| AppError::validation("Target path has no parent directory"))?;
        if !parent.starts_with(&canonical_base) {
            return Err(AppError::permission_denied(
                "Target parent escapes managed storage boundary",
            ));
        }
        std::fs::create_dir_all(parent)?;

        struct TempFileGuard {
            path: PathBuf,
            armed: bool,
        }
        impl Drop for TempFileGuard {
            fn drop(&mut self) {
                if self.armed {
                    let _ = std::fs::remove_file(&self.path);
                }
            }
        }

        let temp_path = parent.join(format!(".tmp_{}", Uuid::now_v7()));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        let mut guard = TempFileGuard {
            path: temp_path,
            armed: true,
        };
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);

        std::fs::rename(&guard.path, &dest)?;
        guard.armed = false;
        #[cfg(unix)]
        if let Ok(dir) = std::fs::File::open(parent) {
            let _ = dir.sync_all();
        }
        let digest = sha256_bytes(bytes);
        Ok((dest, digest))
    }

    pub fn storage_stats(&self, db_path: &Path) -> AppResult<StorageStats> {
        let mut directories = Vec::with_capacity(MANAGED_SUBDIRS.len());
        let mut dir_total = 0u64;
        for &name in MANAGED_SUBDIRS {
            let path = self.subdir(name);
            let (size_bytes, file_count) = compute_dir_size(&path);
            dir_total = dir_total.saturating_add(size_bytes);
            directories.push(DirStat {
                name: name.to_owned(),
                path: path.to_string_lossy().into_owned(),
                size_bytes,
                file_count,
            });
        }
        let mut db_bytes = std::fs::metadata(db_path).map(|m| m.len()).unwrap_or(0);
        for suffix in ["-wal", "-shm"] {
            let sidecar = PathBuf::from(format!("{}{}", db_path.to_string_lossy(), suffix));
            db_bytes =
                db_bytes.saturating_add(std::fs::metadata(sidecar).map(|m| m.len()).unwrap_or(0));
        }

        Ok(StorageStats {
            app_data_root: self.root.to_string_lossy().into_owned(),
            total_bytes: dir_total.saturating_add(db_bytes),
            db_bytes,
            directories,
        })
    }
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn compute_dir_size(path: &Path) -> (u64, u64) {
    let mut total_bytes = 0u64;
    let mut total_files = 0u64;
    let Ok(entries) = std::fs::read_dir(path) else {
        return (0, 0);
    };
    for entry in entries.flatten() {
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let (b, f) = compute_dir_size(&entry.path());
            total_bytes = total_bytes.saturating_add(b);
            total_files = total_files.saturating_add(f);
        } else if meta.is_file() {
            total_bytes = total_bytes.saturating_add(meta.len());
            total_files = total_files.saturating_add(1);
        }
    }
    (total_bytes, total_files)
}
