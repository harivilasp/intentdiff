//! Matching facade.
//!
//! The production matching implementation lives in `intentdiff-core` for v0.1 so
//! every renderer uses the exact same model. This crate provides the workspace
//! seam for future AST differencer adapters.

pub use intentdiff_core::{analyze_changes, AnalysisOptions, ChangeEvent, ChangeKind, Confidence, EntityRef};
