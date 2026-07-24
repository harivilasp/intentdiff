//! Shared test helpers.

use intentdiff_core::{FileStatus, RawFileChange};
use std::path::PathBuf;

#[must_use]
pub fn raw_change(path: &str, old: &str, new: &str) -> RawFileChange {
    RawFileChange {
        old_path: Some(PathBuf::from(path)),
        new_path: Some(PathBuf::from(path)),
        old_content: Some(old.as_bytes().to_vec()),
        new_content: Some(new.as_bytes().to_vec()),
        status: FileStatus::Modified,
        git_similarity: None,
    }
}
