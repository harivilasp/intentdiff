//! Git and filesystem acquisition for intentdiff.

use intentdiff_core::{DiffSource, FileStatus, RawFileChange};
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AcquireError {
    #[error("git command failed: {0}")]
    Git(String),
    #[error("I/O error for {path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("invalid direct comparison arguments")]
    InvalidDirectComparison,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitMode {
    WorkingTree,
    Staged,
    Commit(String),
    Range { old: String, new: String, merge_base: bool },
}

/// Acquire changes from Git.
///
/// # Errors
///
/// Returns errors when Git is unavailable or command output cannot be loaded.
pub fn acquire_git(repo: &Path, mode: GitMode) -> Result<(DiffSource, Vec<RawFileChange>), AcquireError> {
    let top = git_output(repo, ["rev-parse", "--show-toplevel"])?;
    let repo_root = PathBuf::from(top.trim());
    let (source, names_args, old_spec, new_spec, worktree_new) = match mode {
        GitMode::WorkingTree => (
            DiffSource::Git {
                mode: "working_tree".to_string(),
                args: Vec::new(),
            },
            vec![
                "diff".to_string(),
                "--name-status".to_string(),
                "-z".to_string(),
                "--find-renames".to_string(),
                "--find-copies".to_string(),
            ],
            Some("HEAD".to_string()),
            None,
            true,
        ),
        GitMode::Staged => (
            DiffSource::Git {
                mode: "staged".to_string(),
                args: vec!["--staged".to_string()],
            },
            vec![
                "diff".to_string(),
                "--cached".to_string(),
                "--name-status".to_string(),
                "-z".to_string(),
                "--find-renames".to_string(),
                "--find-copies".to_string(),
            ],
            Some("HEAD".to_string()),
            Some(":".to_string()),
            false,
        ),
        GitMode::Commit(commit) => (
            DiffSource::Git {
                mode: "commit".to_string(),
                args: vec![commit.clone()],
            },
            vec![
                "diff".to_string(),
                "--name-status".to_string(),
                "-z".to_string(),
                "--find-renames".to_string(),
                format!("{commit}^"),
                commit.clone(),
            ],
            Some(format!("{commit}^")),
            Some(commit),
            false,
        ),
        GitMode::Range { old, new, merge_base } => {
            let resolved_old = if merge_base {
                git_output(repo, ["merge-base", old.as_str(), new.as_str()])?.trim().to_string()
            } else {
                old
            };
            (
                DiffSource::Git {
                    mode: if merge_base {
                        "merge_base".to_string()
                    } else {
                        "range".to_string()
                    },
                    args: vec![resolved_old.clone(), new.clone()],
                },
                vec![
                    "diff".to_string(),
                    "--name-status".to_string(),
                    "-z".to_string(),
                    "--find-renames".to_string(),
                    "--find-copies".to_string(),
                    resolved_old.clone(),
                    new.clone(),
                ],
                Some(resolved_old),
                Some(new),
                false,
            )
        }
    };
    let args = names_args.iter().map(String::as_str).collect::<Vec<_>>();
    let names = git_bytes(repo, &args)?;
    let statuses = parse_name_status(&names);
    let mut changes = Vec::with_capacity(statuses.len());
    for status in statuses {
        let old_content = match (&old_spec, status.old_path.as_ref()) {
            (Some(spec), Some(path)) => git_blob(&repo_root, spec, path).ok(),
            _ => None,
        };
        let new_content = if worktree_new {
            status.new_path.as_ref().and_then(|path| fs::read(repo_root.join(path)).ok())
        } else {
            match (&new_spec, status.new_path.as_ref()) {
                (Some(spec), Some(path)) if spec == ":" => git_blob(&repo_root, spec, path).ok(),
                (Some(spec), Some(path)) => git_blob(&repo_root, spec, path).ok(),
                _ => None,
            }
        };
        changes.push(RawFileChange {
            old_path: status.old_path,
            new_path: status.new_path,
            old_content,
            new_content,
            status: status.status,
            git_similarity: status.similarity,
        });
    }
    Ok((source, changes))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StatusRecord {
    old_path: Option<PathBuf>,
    new_path: Option<PathBuf>,
    status: FileStatus,
    similarity: Option<u8>,
}

fn parse_name_status(bytes: &[u8]) -> Vec<StatusRecord> {
    let fields = bytes.split(|byte| *byte == 0).filter(|field| !field.is_empty()).collect::<Vec<_>>();
    let mut records = Vec::new();
    let mut index = 0;
    while index < fields.len() {
        let status_text = String::from_utf8_lossy(fields[index]);
        index += 1;
        let code = status_text.chars().next().unwrap_or('U');
        let similarity = status_text.get(1..).and_then(|tail| tail.parse::<u8>().ok());
        let status = match code {
            'A' => FileStatus::Added,
            'D' => FileStatus::Deleted,
            'M' => FileStatus::Modified,
            'R' => FileStatus::Renamed,
            'C' => FileStatus::Copied,
            'T' => FileStatus::TypeChanged,
            'U' => FileStatus::Unmerged,
            _ => FileStatus::Unknown,
        };
        if matches!(status, FileStatus::Renamed | FileStatus::Copied) && index + 1 < fields.len() {
            let old = path_from_git_field(fields[index]);
            let new = path_from_git_field(fields[index + 1]);
            index += 2;
            records.push(StatusRecord {
                old_path: Some(old),
                new_path: Some(new),
                status,
                similarity,
            });
        } else if index < fields.len() {
            let path = path_from_git_field(fields[index]);
            index += 1;
            records.push(StatusRecord {
                old_path: (!matches!(status, FileStatus::Added)).then(|| path.clone()),
                new_path: (!matches!(status, FileStatus::Deleted)).then_some(path),
                status,
                similarity,
            });
        }
    }
    records
}

fn path_from_git_field(field: &[u8]) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(field).into_owned())
}

fn git_output<const N: usize>(repo: &Path, args: [&str; N]) -> Result<String, AcquireError> {
    let bytes = git_bytes(repo, &args)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn git_bytes(repo: &Path, args: &[&str]) -> Result<Vec<u8>, AcquireError> {
    let output = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .map_err(|source| AcquireError::Io {
            path: repo.to_path_buf(),
            source,
        })?;
    if !output.status.success() {
        return Err(AcquireError::Git(String::from_utf8_lossy(&output.stderr).trim().to_string()));
    }
    Ok(output.stdout)
}

fn git_blob(repo: &Path, spec: &str, path: &Path) -> Result<Vec<u8>, AcquireError> {
    let object = if spec == ":" {
        format!(":{}", path.display())
    } else {
        format!("{spec}:{}", path.display())
    };
    git_bytes(repo, &["show", "--no-ext-diff", &object])
}

/// Acquire direct file or directory comparison.
///
/// # Errors
///
/// Returns I/O errors for unreadable files.
pub fn acquire_direct(old: &Path, new: &Path) -> Result<(DiffSource, Vec<RawFileChange>), AcquireError> {
    if old.is_file() && new.is_file() {
        return Ok((
            DiffSource::Files {
                old: old.to_path_buf(),
                new: new.to_path_buf(),
            },
            vec![RawFileChange {
                old_path: Some(old.to_path_buf()),
                new_path: Some(new.to_path_buf()),
                old_content: Some(read_file(old)?),
                new_content: Some(read_file(new)?),
                status: FileStatus::Modified,
                git_similarity: None,
            }],
        ));
    }
    if old.is_dir() && new.is_dir() {
        let mut paths = BTreeSet::new();
        for path in collect_files(old)? {
            if let Ok(relative) = path.strip_prefix(old) {
                paths.insert(relative.to_path_buf());
            }
        }
        for path in collect_files(new)? {
            if let Ok(relative) = path.strip_prefix(new) {
                paths.insert(relative.to_path_buf());
            }
        }
        let mut changes = Vec::new();
        for relative in paths {
            let old_path = old.join(&relative);
            let new_path = new.join(&relative);
            let old_exists = old_path.exists();
            let new_exists = new_path.exists();
            changes.push(RawFileChange {
                old_path: old_exists.then(|| old_path.clone()),
                new_path: new_exists.then(|| new_path.clone()),
                old_content: old_exists.then(|| read_file(&old_path)).transpose()?,
                new_content: new_exists.then(|| read_file(&new_path)).transpose()?,
                status: match (old_exists, new_exists) {
                    (true, true) => FileStatus::Modified,
                    (true, false) => FileStatus::Deleted,
                    (false, true) => FileStatus::Added,
                    (false, false) => FileStatus::Unknown,
                },
                git_similarity: None,
            });
        }
        return Ok((
            DiffSource::Directories {
                old: old.to_path_buf(),
                new: new.to_path_buf(),
            },
            changes,
        ));
    }
    Err(AcquireError::InvalidDirectComparison)
}

fn collect_files(root: &Path) -> Result<Vec<PathBuf>, AcquireError> {
    let mut files = Vec::new();
    for entry in ignore::WalkBuilder::new(root).hidden(false).parents(true).build() {
        let entry = entry.map_err(|source| AcquireError::Io {
            path: root.to_path_buf(),
            source: std::io::Error::other(source),
        })?;
        if entry.file_type().is_some_and(|kind| kind.is_file()) {
            files.push(entry.into_path());
        }
    }
    Ok(files)
}

fn read_file(path: &Path) -> Result<Vec<u8>, AcquireError> {
    fs::read(path).map_err(|source| AcquireError::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[must_use]
pub fn looks_like_revision_arg(arg: &OsStr) -> bool {
    let value = arg.to_string_lossy();
    value.contains("..")
        || value.starts_with("HEAD")
        || value.starts_with('@')
        || value.chars().all(|ch| ch.is_ascii_hexdigit()) && value.len() >= 7
}

#[must_use]
pub fn parse_revision_args(args: &[String], merge_base: bool) -> Option<GitMode> {
    match args {
        [] => Some(GitMode::WorkingTree),
        [one] if one.contains("...") => {
            let parts = one.split("...").collect::<Vec<_>>();
            (parts.len() == 2).then(|| GitMode::Range {
                old: parts[0].to_string(),
                new: parts[1].to_string(),
                merge_base: true,
            })
        }
        [one] if one.contains("..") => {
            let parts = one.split("..").collect::<Vec<_>>();
            (parts.len() == 2).then(|| GitMode::Range {
                old: parts[0].to_string(),
                new: parts[1].to_string(),
                merge_base,
            })
        }
        [one] if looks_like_revision_arg(OsStr::new(one)) => Some(GitMode::Commit(one.clone())),
        [old, new] if looks_like_revision_arg(OsStr::new(old)) || merge_base => Some(GitMode::Range {
            old: old.clone(),
            new: new.clone(),
            merge_base,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_name_status_with_rename() {
        let records = parse_name_status(b"R091\0old path.rs\0new path.rs\0");
        assert_eq!(records[0].status, FileStatus::Renamed);
        assert_eq!(records[0].similarity, Some(91));
        assert_eq!(records[0].old_path.as_ref().expect("old"), Path::new("old path.rs"));
    }
}
