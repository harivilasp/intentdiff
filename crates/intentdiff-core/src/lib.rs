//! Core models and deterministic analysis for `intentdiff`.
//!
//! The core crate intentionally contains no terminal formatting, no Git
//! subprocess calls, and no network or AI integration. All output formats are
//! rendered from [`DiffReport`].

use regex::Regex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use similar::{Algorithm, TextDiff};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Output schema version. It is versioned independently from the CLI.
pub const SCHEMA_VERSION: &str = "1.0.0";

/// Stable result for a comparison run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct DiffReport {
    pub schema_version: String,
    pub source: DiffSource,
    pub files: Vec<FileChange>,
    pub summary: DiffSummary,
    pub diagnostics: Vec<Diagnostic>,
    pub provenance: Provenance,
}

/// Where input data came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum DiffSource {
    Git { mode: String, args: Vec<String> },
    Files { old: PathBuf, new: PathBuf },
    Directories { old: PathBuf, new: PathBuf },
    Synthetic { name: String },
}

/// Per-file result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct FileChange {
    pub old_path: Option<PathBuf>,
    pub new_path: Option<PathBuf>,
    pub status: FileStatus,
    pub language: Option<Language>,
    pub capabilities: Vec<LanguageCapability>,
    pub parsing: ParseStatus,
    pub analysis_level: AnalysisLevel,
    pub changes: Vec<ChangeEvent>,
    pub hidden_changes: Vec<ChangeEvent>,
    pub metrics: FileMetrics,
}

/// Git/file status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    Added,
    Deleted,
    Modified,
    Renamed,
    Copied,
    ModeChanged,
    TypeChanged,
    Unmerged,
    Unknown,
}

/// Supported language identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Rust,
    Python,
    #[serde(rename = "javascript")]
    JavaScript,
    #[serde(rename = "typescript")]
    TypeScript,
    Tsx,
    Json,
    Yaml,
    Toml,
    Markdown,
    Unknown,
}

impl Language {
    #[must_use]
    pub fn detect(path: &Path, text: &str) -> Self {
        match path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "rs" => Self::Rust,
            "py" | "pyw" => Self::Python,
            "js" | "mjs" | "cjs" | "jsx" => Self::JavaScript,
            "ts" | "mts" | "cts" => Self::TypeScript,
            "tsx" => Self::Tsx,
            "json" => Self::Json,
            "yaml" | "yml" => Self::Yaml,
            "toml" => Self::Toml,
            "md" | "markdown" => Self::Markdown,
            _ if text.trim_start().starts_with('{') || text.trim_start().starts_with('[') => Self::Json,
            _ => Self::Unknown,
        }
    }

    #[must_use]
    pub fn capabilities(self) -> Vec<LanguageCapability> {
        match self {
            Self::Rust | Self::Python | Self::JavaScript | Self::TypeScript | Self::Tsx => vec![
                LanguageCapability::Tokens,
                LanguageCapability::SyntaxTree,
                LanguageCapability::Entities,
                LanguageCapability::Normalization,
                LanguageCapability::RefactorClassification,
            ],
            Self::Json | Self::Yaml | Self::Toml => vec![
                LanguageCapability::Tokens,
                LanguageCapability::SyntaxTree,
                LanguageCapability::Normalization,
            ],
            Self::Markdown => vec![
                LanguageCapability::Tokens,
                LanguageCapability::Entities,
                LanguageCapability::Normalization,
            ],
            Self::Unknown => vec![LanguageCapability::TextOnly],
        }
    }
}

/// Analysis support levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LanguageCapability {
    TextOnly,
    Tokens,
    SyntaxTree,
    Entities,
    Normalization,
    RefactorClassification,
}

/// Parser result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum ParseStatus {
    NotAttempted,
    Parsed,
    Recovered { diagnostics: Vec<Diagnostic> },
    Failed { diagnostics: Vec<Diagnostic> },
}

/// Analysis level actually used for a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnalysisLevel {
    SyntaxTree,
    Tokens,
    NormalizedText,
    RawText,
    BinarySummary,
}

/// Serializable change event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ChangeEvent {
    pub id: ChangeId,
    pub kind: ChangeKind,
    pub old_range: Option<SourceRange>,
    pub new_range: Option<SourceRange>,
    pub old_entity: Option<EntityRef>,
    pub new_entity: Option<EntityRef>,
    pub confidence: Confidence,
    pub evidence: Vec<Evidence>,
    pub children: Vec<ChangeEvent>,
}

/// Stable change identifier.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct ChangeId(pub String);

/// Change kinds known to intentdiff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    FormattingOnly,
    WhitespaceOnly,
    BlankLinesOnly,
    LineWrappingOnly,
    CommentOnly,
    DocumentationOnly,
    ImportReorder,
    ModifierReorder,
    OptionalPunctuation,
    Added,
    Deleted,
    TextualChange,
    Updated,
    MovedUnchanged,
    MovedModified,
    ProbableRename,
    SignatureChanged,
    VisibilityChanged,
    TypeChanged,
    LiteralChanged,
    OperatorChanged,
    ControlFlowChanged,
    ErrorHandlingChanged,
    DependencyChanged,
    GeneratedChange,
    BinaryChange,
    Unknown,
}

impl ChangeKind {
    #[must_use]
    pub fn is_noise(self) -> bool {
        matches!(
            self,
            Self::FormattingOnly
                | Self::WhitespaceOnly
                | Self::BlankLinesOnly
                | Self::LineWrappingOnly
                | Self::CommentOnly
                | Self::DocumentationOnly
                | Self::ImportReorder
                | Self::MovedUnchanged
        )
    }

    #[must_use]
    pub fn severity(self) -> Severity {
        match self {
            Self::OperatorChanged
            | Self::ControlFlowChanged
            | Self::ErrorHandlingChanged
            | Self::DependencyChanged
            | Self::TypeChanged
            | Self::SignatureChanged
            | Self::VisibilityChanged => Severity::High,
            Self::LiteralChanged | Self::MovedModified | Self::ProbableRename | Self::Updated => Severity::Medium,
            Self::Unknown | Self::BinaryChange | Self::GeneratedChange | Self::TextualChange => Severity::Low,
            _ => Severity::Note,
        }
    }
}

/// Source range using one-based line and column numbers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct SourceRange {
    pub path: Option<PathBuf>,
    pub start_line: usize,
    pub start_column: usize,
    pub end_line: usize,
    pub end_column: usize,
}

/// Entity reference extracted from source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct EntityRef {
    pub kind: EntityKind,
    pub name: String,
    pub signature: String,
}

/// Entity kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Function,
    Method,
    Class,
    Struct,
    Enum,
    Impl,
    ImportBlock,
    MarkdownSection,
    JsonValue,
    Unknown,
}

/// Confidence with both label and numeric score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct Confidence {
    pub label: ConfidenceLabel,
    pub score_basis_points: u16,
}

impl Confidence {
    #[must_use]
    pub const fn certain() -> Self {
        Self {
            label: ConfidenceLabel::Certain,
            score_basis_points: 10_000,
        }
    }

    #[must_use]
    pub const fn high() -> Self {
        Self {
            label: ConfidenceLabel::High,
            score_basis_points: 9_000,
        }
    }

    #[must_use]
    pub const fn medium() -> Self {
        Self {
            label: ConfidenceLabel::Medium,
            score_basis_points: 7_000,
        }
    }

    #[must_use]
    pub const fn low() -> Self {
        Self {
            label: ConfidenceLabel::Low,
            score_basis_points: 4_000,
        }
    }
}

/// Human confidence label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConfidenceLabel {
    Certain,
    High,
    Medium,
    Low,
    Unknown,
}

/// Evidence attached to a classification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct Evidence {
    pub rule_id: String,
    pub message: String,
    pub old_excerpt: Option<String>,
    pub new_excerpt: Option<String>,
}

/// Diagnostic message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct Diagnostic {
    pub severity: Severity,
    pub rule_id: String,
    pub message: String,
    pub range: Option<SourceRange>,
}

/// Diagnostic severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Note,
    Low,
    Medium,
    High,
    Error,
}

/// File metrics.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct FileMetrics {
    pub old_bytes: usize,
    pub new_bytes: usize,
    pub raw_changed_lines: usize,
    pub structural_events: usize,
    pub hidden_events: usize,
}

/// Aggregate summary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct DiffSummary {
    pub files_changed: usize,
    pub meaningful_events: usize,
    pub formatting_only_events: usize,
    pub comment_only_events: usize,
    pub import_reorder_events: usize,
    pub moved_unchanged_events: usize,
    pub moved_modified_events: usize,
    pub probable_rename_events: usize,
    pub binary_events: usize,
    pub generated_file_events: usize,
    pub unknown_events: usize,
    pub hidden_events: usize,
}

/// Engine provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct Provenance {
    pub engine: String,
    pub external_tools: Vec<ExternalToolProvenance>,
}

/// External tool provenance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ExternalToolProvenance {
    pub name: String,
    pub version: Option<String>,
    pub purpose: String,
}

/// Raw file pair acquired by Git or filesystem code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawFileChange {
    pub old_path: Option<PathBuf>,
    pub new_path: Option<PathBuf>,
    pub old_content: Option<Vec<u8>>,
    pub new_content: Option<Vec<u8>>,
    pub status: FileStatus,
    pub git_similarity: Option<u8>,
}

/// Analysis options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisOptions {
    pub meaningful_only: bool,
    pub show_noise: bool,
    pub ignore_comments: bool,
    pub ignore_docs: bool,
    pub collapse_moves: bool,
    pub explain_hidden: bool,
    pub max_file_size: usize,
    pub move_minimum_tokens: usize,
    pub move_minimum_similarity_basis_points: u16,
}

impl Default for AnalysisOptions {
    fn default() -> Self {
        Self {
            meaningful_only: false,
            show_noise: false,
            ignore_comments: false,
            ignore_docs: false,
            collapse_moves: true,
            explain_hidden: false,
            max_file_size: 2 * 1024 * 1024,
            move_minimum_tokens: 8,
            move_minimum_similarity_basis_points: 8_200,
        }
    }
}

/// Analysis error.
#[derive(Debug, Error)]
pub enum IntentDiffError {
    #[error("input exceeds configured size limit: {0} bytes")]
    TooLarge(usize),
    #[error("input is not valid UTF-8")]
    Utf8,
}

/// Analyze raw file changes into a stable report.
///
/// # Errors
///
/// Returns an error only for global failures. Per-file parse and size failures
/// are represented as diagnostics so callers do not lose changes.
pub fn analyze_changes(source: DiffSource, raw: Vec<RawFileChange>, options: &AnalysisOptions) -> Result<DiffReport, IntentDiffError> {
    let mut files = Vec::with_capacity(raw.len());
    let mut diagnostics = Vec::new();
    for change in raw {
        files.push(analyze_file(change, options, &mut diagnostics));
    }
    apply_cross_file_moves(&mut files, options);
    for file in &mut files {
        partition_hidden(file, options);
        file.metrics.structural_events = file.changes.len();
        file.metrics.hidden_events = file.hidden_changes.len();
    }
    files.sort_by_key(display_path);
    let summary = summarize(&files);
    Ok(DiffReport {
        schema_version: SCHEMA_VERSION.to_string(),
        source,
        files,
        summary,
        diagnostics,
        provenance: Provenance {
            engine: "intentdiff-internal-v0.1".to_string(),
            external_tools: Vec::new(),
        },
    })
}

fn analyze_file(change: RawFileChange, options: &AnalysisOptions, diagnostics: &mut Vec<Diagnostic>) -> FileChange {
    let old_len = change.old_content.as_ref().map_or(0, Vec::len);
    let new_len = change.new_content.as_ref().map_or(0, Vec::len);
    let path = change.new_path.as_ref().or(change.old_path.as_ref()).cloned();
    if old_len > options.max_file_size || new_len > options.max_file_size {
        let event = event(
            ChangeKind::Unknown,
            path.clone(),
            None,
            None,
            Confidence::low(),
            "file.size_limit",
            "file exceeds configured max-file-size; raw content summarized",
        );
        return FileChange {
            old_path: change.old_path,
            new_path: change.new_path,
            status: change.status,
            language: None,
            capabilities: vec![LanguageCapability::TextOnly],
            parsing: ParseStatus::NotAttempted,
            analysis_level: AnalysisLevel::RawText,
            changes: vec![event],
            hidden_changes: Vec::new(),
            metrics: FileMetrics {
                old_bytes: old_len,
                new_bytes: new_len,
                raw_changed_lines: 0,
                structural_events: 1,
                hidden_events: 0,
            },
        };
    }
    if change.old_content == change.new_content && change.status == FileStatus::Modified {
        return FileChange {
            old_path: change.old_path,
            new_path: change.new_path,
            status: change.status,
            language: None,
            capabilities: vec![LanguageCapability::TextOnly],
            parsing: ParseStatus::NotAttempted,
            analysis_level: AnalysisLevel::RawText,
            changes: Vec::new(),
            hidden_changes: Vec::new(),
            metrics: FileMetrics {
                old_bytes: old_len,
                new_bytes: new_len,
                raw_changed_lines: 0,
                structural_events: 0,
                hidden_events: 0,
            },
        };
    }
    if is_binary(change.old_content.as_deref()) || is_binary(change.new_content.as_deref()) {
        return FileChange {
            old_path: change.old_path,
            new_path: change.new_path,
            status: change.status,
            language: None,
            capabilities: vec![LanguageCapability::TextOnly],
            parsing: ParseStatus::NotAttempted,
            analysis_level: AnalysisLevel::BinarySummary,
            changes: vec![event(
                ChangeKind::BinaryChange,
                path,
                None,
                None,
                Confidence::certain(),
                "file.binary",
                "binary file changed; content not inspected",
            )],
            hidden_changes: Vec::new(),
            metrics: FileMetrics {
                old_bytes: old_len,
                new_bytes: new_len,
                raw_changed_lines: 0,
                structural_events: 1,
                hidden_events: 0,
            },
        };
    }

    let old_text = String::from_utf8_lossy(change.old_content.as_deref().unwrap_or_default()).into_owned();
    let new_text = String::from_utf8_lossy(change.new_content.as_deref().unwrap_or_default()).into_owned();
    let lang = path.as_ref().map_or(Language::Unknown, |p| Language::detect(p, &new_text));
    if path.as_ref().is_some_and(|p| is_generated_or_lockfile(p, &old_text, &new_text)) && old_text != new_text {
        return FileChange {
            old_path: change.old_path,
            new_path: change.new_path,
            status: change.status,
            language: Some(lang),
            capabilities: lang.capabilities(),
            parsing: ParseStatus::NotAttempted,
            analysis_level: AnalysisLevel::NormalizedText,
            changes: vec![event(
                ChangeKind::GeneratedChange,
                path.clone(),
                None,
                None,
                Confidence::medium(),
                "file.generated_or_lock",
                "generated or lock file summarized; behavioral significance unknown",
            )],
            hidden_changes: Vec::new(),
            metrics: FileMetrics {
                old_bytes: old_len,
                new_bytes: new_len,
                raw_changed_lines: raw_changed_lines(&old_text, &new_text),
                structural_events: 1,
                hidden_events: 0,
            },
        };
    }
    let parse_status = parse_status(lang, &old_text, &new_text, path.as_ref(), diagnostics);
    let raw_changed = raw_changed_lines(&old_text, &new_text);
    let old_norm = normalize_text(lang, &old_text, NormalizationMode::Formatting);
    let new_norm = normalize_text(lang, &new_text, NormalizationMode::Formatting);
    let old_tokens = tokenize(lang, &old_text, TokenMode::Code);
    let new_tokens = tokenize(lang, &new_text, TokenMode::Code);
    let old_comments = comment_tokens(lang, &old_text);
    let new_comments = comment_tokens(lang, &new_text);
    let old_entities = extract_entities(lang, path.as_ref(), &old_text);
    let new_entities = extract_entities(lang, path.as_ref(), &new_text);
    let mut changes = Vec::new();

    if old_text == new_text && change.status == FileStatus::Modified {
        return FileChange {
            old_path: change.old_path,
            new_path: change.new_path,
            status: change.status,
            language: Some(lang),
            capabilities: lang.capabilities(),
            parsing: parse_status,
            analysis_level: AnalysisLevel::RawText,
            changes,
            hidden_changes: Vec::new(),
            metrics: FileMetrics {
                old_bytes: old_len,
                new_bytes: new_len,
                raw_changed_lines: raw_changed,
                structural_events: 0,
                hidden_events: 0,
            },
        };
    }

    if change.status == FileStatus::Added {
        changes.push(event(
            ChangeKind::Added,
            path.clone(),
            None,
            full_range(path.clone(), &new_text),
            Confidence::certain(),
            "file.added",
            "file added",
        ));
        changes.extend(
            new_entities
                .iter()
                .enumerate()
                .map(|(index, entity)| entity_change_event(ChangeKind::Added, path.clone(), entity, index)),
        );
    } else if change.status == FileStatus::Deleted {
        changes.push(event(
            ChangeKind::Deleted,
            path.clone(),
            full_range(path.clone(), &old_text),
            None,
            Confidence::certain(),
            "file.deleted",
            "file deleted",
        ));
        changes.extend(
            old_entities
                .iter()
                .enumerate()
                .map(|(index, entity)| entity_change_event(ChangeKind::Deleted, path.clone(), entity, index)),
        );
    } else if old_text.replace("\r\n", "\n") != new_text.replace("\r\n", "\n") && strip_all_space(&old_text) == strip_all_space(&new_text) {
        changes.push(event(
            ChangeKind::WhitespaceOnly,
            path.clone(),
            None,
            None,
            Confidence::certain(),
            "normalize.whitespace",
            "only whitespace changed after removing all Unicode whitespace",
        ));
    } else if old_norm.rendered == new_norm.rendered {
        let kind = if old_norm.rules.iter().any(|r| r == "normalize.blank_lines") {
            ChangeKind::BlankLinesOnly
        } else {
            ChangeKind::FormattingOnly
        };
        changes.push(event(
            kind,
            path.clone(),
            None,
            None,
            Confidence::high(),
            "normalize.formatting",
            "normalized text is identical under selected language rules",
        ));
    } else if old_tokens == new_tokens && !old_tokens.is_empty() {
        changes.push(event(
            ChangeKind::FormattingOnly,
            path.clone(),
            None,
            None,
            Confidence::high(),
            "tokens.equivalent",
            "semantic token sequence is unchanged",
        ));
    } else if import_reorder_only(lang, &old_text, &new_text) {
        changes.push(event(
            ChangeKind::ImportReorder,
            path.clone(),
            None,
            None,
            Confidence::high(),
            "imports.reordered",
            import_reorder_message(lang),
        ));
    } else if comments_changed_only(lang, &old_text, &new_text, &old_comments, &new_comments) {
        let kind = if docs_changed(lang, &old_comments, &new_comments) {
            ChangeKind::DocumentationOnly
        } else {
            ChangeKind::CommentOnly
        };
        changes.push(event(
            kind,
            path.clone(),
            None,
            None,
            Confidence::medium(),
            "comments.changed_only",
            "code tokens are unchanged; only non-directive comments changed",
        ));
    } else if normalized_lines_reordered_only(lang, &old_text, &new_text) {
        changes.push(event(
            ChangeKind::MovedUnchanged,
            path.clone(),
            None,
            None,
            Confidence::medium(),
            "moves.normalized_lines_reordered",
            "same normalized code lines appear in a different order; likely statement or block movement",
        ));
    } else {
        changes.extend(match_entities_within_file(
            lang,
            path.clone(),
            &old_text,
            &new_text,
            &old_entities,
            &new_entities,
            options,
        ));
        changes.extend(classify_token_edits(lang, path.clone(), &old_tokens, &new_tokens));
        if changes.is_empty() {
            changes.push(event(
                ChangeKind::TextualChange,
                path.clone(),
                None,
                None,
                Confidence::low(),
                "text.changed",
                "text changed; behavioral significance unknown",
            ));
        }
    }

    let analysis_level = analysis_level_for(lang, &parse_status);
    FileChange {
        old_path: change.old_path,
        new_path: change.new_path,
        status: change.status,
        language: Some(lang),
        capabilities: lang.capabilities(),
        parsing: parse_status,
        analysis_level,
        changes,
        hidden_changes: Vec::new(),
        metrics: FileMetrics {
            old_bytes: old_len,
            new_bytes: new_len,
            raw_changed_lines: raw_changed,
            structural_events: 0,
            hidden_events: 0,
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedText {
    pub rendered: String,
    pub rules: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizationMode {
    Formatting,
    CommentsRemoved,
}

/// Normalize source text with explicit, inspectable rules.
#[must_use]
pub fn normalize_text(lang: Language, text: &str, mode: NormalizationMode) -> NormalizedText {
    let mut rules = vec!["normalize.line_endings".to_string(), "normalize.trailing_whitespace".to_string()];
    let line_normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut lines = Vec::new();
    for line in line_normalized.lines() {
        let trimmed = line.trim_end();
        if !trimmed.trim().is_empty() {
            lines.push(trimmed.trim().to_string());
        }
    }
    rules.push("normalize.indentation".to_string());
    rules.push("normalize.blank_lines".to_string());
    let mut rendered = lines.join("\n");
    if matches!(
        lang,
        Language::Python | Language::JavaScript | Language::TypeScript | Language::Tsx | Language::Json
    ) {
        rendered = rendered
            .replace(",]", "]")
            .replace(",}", "}")
            .replace(",\n)", "\n)")
            .replace(",\n]", "\n]")
            .replace(",\n}", "\n}");
        rules.push("normalize.optional_trailing_comma".to_string());
    }
    if lang == Language::Json {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&rendered) {
            rendered = stable_json(&value);
            rules.push("normalize.json_key_order".to_string());
        }
    }
    if matches!(lang, Language::JavaScript | Language::TypeScript | Language::Tsx) {
        rendered = rendered.replace(";\n", "\n");
        if rendered.ends_with(';') {
            rendered.pop();
        }
        rules.push("normalize.optional_semicolon".to_string());
    }
    if mode == NormalizationMode::CommentsRemoved {
        rendered = remove_comments(lang, &rendered);
        rules.push("normalize.comments_removed".to_string());
    }
    NormalizedText { rendered, rules }
}

fn stable_json(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Object(map) => {
            let mut fields = map
                .iter()
                .map(|(key, value)| {
                    format!(
                        "{}:{}",
                        serde_json::to_string(key).unwrap_or_else(|_| "\"\"".to_string()),
                        stable_json(value)
                    )
                })
                .collect::<Vec<_>>();
            fields.sort();
            format!("{{{}}}", fields.join(","))
        }
        serde_json::Value::Array(values) => format!("[{}]", values.iter().map(stable_json).collect::<Vec<_>>().join(",")),
        _ => value.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenMode {
    Code,
    WithComments,
}

/// Produce deterministic, conservative tokens.
#[must_use]
pub fn tokenize(lang: Language, text: &str, mode: TokenMode) -> Vec<String> {
    let source = if mode == TokenMode::Code {
        remove_comments(lang, text)
    } else {
        text.to_string()
    };
    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in source.chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            current.push(ch);
        } else {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            if !ch.is_whitespace() {
                tokens.push(ch.to_string());
            }
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    if matches!(
        lang,
        Language::Python | Language::JavaScript | Language::TypeScript | Language::Tsx | Language::Json
    ) {
        remove_optional_trailing_comma_tokens(tokens)
    } else {
        tokens
    }
}

fn remove_optional_trailing_comma_tokens(tokens: Vec<String>) -> Vec<String> {
    let mut cleaned = Vec::with_capacity(tokens.len());
    for (index, token) in tokens.iter().enumerate() {
        if token == "," && tokens.get(index + 1).is_some_and(|next| matches!(next.as_str(), ")" | "]" | "}")) {
            continue;
        }
        cleaned.push(token.clone());
    }
    cleaned
}

/// Extract high-level entities using language-specific deterministic heuristics.
#[must_use]
pub fn extract_entities(lang: Language, path: Option<&PathBuf>, text: &str) -> Vec<Entity> {
    let mut entities = match lang {
        Language::Rust => extract_with_regex(
            text,
            &[
                (
                    EntityKind::Function,
                    r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(",
                ),
                (EntityKind::Struct, r"(?m)^\s*(?:pub\s+)?struct\s+([A-Za-z_][A-Za-z0-9_]*)"),
                (EntityKind::Enum, r"(?m)^\s*(?:pub\s+)?enum\s+([A-Za-z_][A-Za-z0-9_]*)"),
                (EntityKind::Impl, r"(?m)^\s*impl(?:<[^>]+>)?\s+([A-Za-z_][A-Za-z0-9_:<>]*)"),
            ],
        ),
        Language::Python => extract_with_regex(
            text,
            &[
                (EntityKind::Function, r"(?m)^\s*def\s+([A-Za-z_][A-Za-z0-9_]*)\s*\("),
                (EntityKind::Function, r"(?m)^\s*async\s+def\s+([A-Za-z_][A-Za-z0-9_]*)\s*\("),
                (EntityKind::Class, r"(?m)^\s*class\s+([A-Za-z_][A-Za-z0-9_]*)"),
            ],
        ),
        Language::JavaScript | Language::TypeScript | Language::Tsx => extract_with_regex(
            text,
            &[
                (
                    EntityKind::Function,
                    r"(?m)^\s*(?:export\s+)?(?:async\s+)?function\s+([A-Za-z_$][A-Za-z0-9_$]*)\s*\(",
                ),
                (
                    EntityKind::Function,
                    r"(?m)^\s*(?:export\s+)?(?:const|let|var)\s+([A-Za-z_$][A-Za-z0-9_$]*)\s*=\s*(?:async\s*)?\(",
                ),
                (EntityKind::Class, r"(?m)^\s*(?:export\s+)?class\s+([A-Za-z_$][A-Za-z0-9_$]*)"),
            ],
        ),
        Language::Markdown => extract_with_regex(text, &[(EntityKind::MarkdownSection, r"(?m)^(#{1,6})\s+(.+)$")]),
        _ => Vec::new(),
    };
    if let Some(path) = path {
        for entity in &mut entities {
            entity.range.path = Some(path.clone());
        }
    }
    entities
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entity {
    pub reference: EntityRef,
    pub range: SourceRange,
    pub body: String,
    pub normalized_body: String,
    pub token_hash: String,
    pub tokens: Vec<String>,
}

fn extract_with_regex(text: &str, patterns: &[(EntityKind, &str)]) -> Vec<Entity> {
    let mut starts = Vec::new();
    for (kind, pattern) in patterns {
        if let Ok(re) = Regex::new(pattern) {
            for captures in re.captures_iter(text) {
                if let Some(m) = captures.get(0) {
                    let name = captures
                        .get(1)
                        .or_else(|| captures.get(2))
                        .map_or("unknown", |value| value.as_str())
                        .to_string();
                    starts.push((m.start(), *kind, name));
                }
            }
        }
    }
    starts.sort_by_key(|(start, _, _)| *start);
    starts.dedup_by_key(|(start, _, _)| *start);
    let mut entities = Vec::with_capacity(starts.len());
    for (index, (start, kind, name)) in starts.iter().enumerate() {
        let end = starts.get(index + 1).map_or(text.len(), |next| next.0);
        let body = text.get(*start..end).unwrap_or_default().to_string();
        let tokens = tokenize(Language::Unknown, &body, TokenMode::Code);
        let normalized_body = normalize_text(Language::Unknown, &body, NormalizationMode::Formatting).rendered;
        let (line, col) = line_col(text, *start);
        let (end_line, end_col) = line_col(text, end);
        let signature = tokens.iter().take(24).cloned().collect::<Vec<_>>().join(" ");
        entities.push(Entity {
            reference: EntityRef {
                kind: *kind,
                name: name.clone(),
                signature,
            },
            range: SourceRange {
                path: None,
                start_line: line,
                start_column: col,
                end_line,
                end_column: end_col,
            },
            token_hash: hash_tokens(&tokens),
            tokens,
            normalized_body,
            body,
        });
    }
    entities
}

fn match_entities_within_file(
    lang: Language,
    path: Option<PathBuf>,
    old_text: &str,
    new_text: &str,
    old_entities: &[Entity],
    new_entities: &[Entity],
    options: &AnalysisOptions,
) -> Vec<ChangeEvent> {
    let mut events = Vec::new();
    let mut matched_new = BTreeSet::new();
    for (old_index, old) in old_entities.iter().enumerate() {
        let Some((new_index, new, similarity)) = best_entity_match(old, new_entities, &matched_new) else {
            continue;
        };
        if old.tokens.len() < options.move_minimum_tokens && new.tokens.len() < options.move_minimum_tokens {
            continue;
        }
        if similarity < options.move_minimum_similarity_basis_points {
            continue;
        }
        matched_new.insert(new_index);
        if old.range.start_line != new.range.start_line || old.reference.name != new.reference.name {
            let rename = probable_rename(lang, old, new);
            let kind = if old.token_hash == new.token_hash || strip_identifier_names(&old.tokens) == strip_identifier_names(&new.tokens) {
                ChangeKind::MovedUnchanged
            } else {
                ChangeKind::MovedModified
            };
            let mut move_event = ChangeEvent {
                id: make_id(&path, kind, old_index),
                kind,
                old_range: Some(old.range.clone()),
                new_range: Some(new.range.clone()),
                old_entity: Some(old.reference.clone()),
                new_entity: Some(new.reference.clone()),
                confidence: if similarity >= 9_500 {
                    Confidence::high()
                } else {
                    Confidence::medium()
                },
                evidence: vec![Evidence {
                    rule_id: "moves.entity_match".to_string(),
                    message: format!("entity matched with {:.2} similarity", f32::from(similarity) / 10_000.0),
                    old_excerpt: Some(first_line(&old.body)),
                    new_excerpt: Some(first_line(&new.body)),
                }],
                children: classify_token_edits(lang, path.clone(), &old.tokens, &new.tokens),
            };
            if let Some(rename_event) = rename {
                move_event.children.push(rename_event);
            }
            events.push(move_event);
        }
    }
    if events.is_empty()
        && !old_entities.is_empty()
        && !new_entities.is_empty()
        && normalize_text(lang, old_text, NormalizationMode::CommentsRemoved).rendered
            != normalize_text(lang, new_text, NormalizationMode::CommentsRemoved).rendered
    {
        events.extend(detect_probable_renames(lang, path, old_entities, new_entities));
    }
    events
}

fn best_entity_match<'a>(old: &Entity, new_entities: &'a [Entity], matched_new: &BTreeSet<usize>) -> Option<(usize, &'a Entity, u16)> {
    let mut candidates = Vec::new();
    for (index, new) in new_entities.iter().enumerate() {
        if matched_new.contains(&index) || old.reference.kind != new.reference.kind {
            continue;
        }
        let similarity = if old.token_hash == new.token_hash {
            10_000
        } else if strip_identifier_names(&old.tokens) == strip_identifier_names(&new.tokens) {
            9_100
        } else {
            token_similarity(&old.tokens, &new.tokens)
        };
        candidates.push((index, new, similarity));
    }
    candidates.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    candidates.into_iter().next()
}

fn detect_probable_renames(lang: Language, path: Option<PathBuf>, old_entities: &[Entity], new_entities: &[Entity]) -> Vec<ChangeEvent> {
    let mut events = Vec::new();
    for (idx, old) in old_entities.iter().enumerate() {
        for new in new_entities {
            if old.reference.kind == new.reference.kind
                && old.reference.name != new.reference.name
                && strip_identifier_names(&old.tokens) == strip_identifier_names(&new.tokens)
            {
                if let Some(rename) = probable_rename(lang, old, new) {
                    let mut rename = rename;
                    rename.id = make_id(&path, ChangeKind::ProbableRename, idx);
                    events.push(rename);
                }
                break;
            }
        }
    }
    events
}

fn probable_rename(lang: Language, old: &Entity, new: &Entity) -> Option<ChangeEvent> {
    if old.reference.name == new.reference.name {
        return None;
    }
    let old_identifier_count = old.tokens.iter().filter(|token| *token == &old.reference.name).count();
    let new_identifier_count = new.tokens.iter().filter(|token| *token == &new.reference.name).count();
    if old_identifier_count == 0 || old_identifier_count != new_identifier_count {
        return None;
    }
    Some(ChangeEvent {
        id: ChangeId("rename.pending".to_string()),
        kind: ChangeKind::ProbableRename,
        old_range: Some(old.range.clone()),
        new_range: Some(new.range.clone()),
        old_entity: Some(old.reference.clone()),
        new_entity: Some(new.reference.clone()),
        confidence: Confidence::high(),
        evidence: vec![Evidence {
            rule_id: format!("rename.{}.consistent_identifier", language_slug(lang)),
            message: format!(
                "`{}` → `{}` appears consistently in matched {}",
                old.reference.name,
                new.reference.name,
                entity_kind_name(old.reference.kind)
            ),
            old_excerpt: Some(old.reference.name.clone()),
            new_excerpt: Some(new.reference.name.clone()),
        }],
        children: Vec::new(),
    })
}

fn classify_token_edits(lang: Language, path: Option<PathBuf>, old_tokens: &[String], new_tokens: &[String]) -> Vec<ChangeEvent> {
    if old_tokens == new_tokens {
        return Vec::new();
    }
    let mut events = Vec::new();
    let old_set: BTreeSet<&String> = old_tokens.iter().collect();
    let new_set: BTreeSet<&String> = new_tokens.iter().collect();
    let operators = [
        "==",
        "!=",
        "<",
        ">",
        "<=",
        ">=",
        "&&",
        "||",
        "?",
        "unwrap",
        "unwrap_or",
        "unwrap_or_default",
        "raise",
        "throw",
    ];
    for operator in operators {
        let old_has = old_set.contains(&operator.to_string());
        let new_has = new_set.contains(&operator.to_string());
        if old_has != new_has {
            let kind = if matches!(operator, "?" | "unwrap" | "unwrap_or" | "unwrap_or_default" | "raise" | "throw") {
                ChangeKind::ErrorHandlingChanged
            } else {
                ChangeKind::OperatorChanged
            };
            events.push(event(
                kind,
                path.clone(),
                None,
                None,
                Confidence::medium(),
                "review.token.changed",
                format!("operator or error-handling token `{operator}` changed"),
            ));
        }
    }
    let number_re = Regex::new(r"^\d+(?:\.\d+)?$").expect("valid numeric literal regex");
    let old_numbers: BTreeSet<&String> = old_tokens.iter().filter(|token| number_re.is_match(token)).collect();
    let new_numbers: BTreeSet<&String> = new_tokens.iter().filter(|token| number_re.is_match(token)).collect();
    if old_numbers != new_numbers {
        events.push(event(
            ChangeKind::LiteralChanged,
            path.clone(),
            None,
            None,
            Confidence::medium(),
            "review.literal.changed",
            "numeric literal set changed",
        ));
    }
    let old_strings = string_literal_tokens(old_tokens);
    let new_strings = string_literal_tokens(new_tokens);
    if old_strings != new_strings {
        events.push(event(
            ChangeKind::LiteralChanged,
            path.clone(),
            None,
            None,
            Confidence::medium(),
            "review.string_literal.changed",
            "string literal set changed",
        ));
    }
    let control = ["if", "else", "match", "for", "while", "loop", "try", "catch"];
    for keyword in control {
        if old_set.contains(&keyword.to_string()) != new_set.contains(&keyword.to_string()) {
            events.push(event(
                ChangeKind::ControlFlowChanged,
                path.clone(),
                None,
                None,
                Confidence::medium(),
                "review.control_flow.changed",
                format!("control-flow token `{keyword}` changed"),
            ));
        }
    }
    if events.is_empty() {
        events.push(event(
            ChangeKind::Updated,
            path,
            None,
            None,
            Confidence::low(),
            "textual.tokens.changed",
            format!("token sequence changed for {}", language_slug(lang)),
        ));
    }
    events
}

fn string_literal_tokens(tokens: &[String]) -> BTreeSet<String> {
    let mut strings = BTreeSet::new();
    let mut index = 0usize;
    while index + 2 < tokens.len() {
        let quote = tokens[index].as_str();
        if matches!(quote, "\"" | "'") {
            let mut value = String::new();
            let mut end = index + 1;
            while end < tokens.len() && tokens[end] != quote {
                value.push_str(&tokens[end]);
                end += 1;
            }
            if end < tokens.len() {
                strings.insert(format!("{quote}{value}{quote}"));
                index = end + 1;
                continue;
            }
        }
        index += 1;
    }
    strings
}

fn apply_cross_file_moves(files: &mut [FileChange], options: &AnalysisOptions) {
    let mut deleted = Vec::new();
    let mut added = Vec::new();
    for (file_index, file) in files.iter().enumerate() {
        let path = display_path(file);
        for event in &file.changes {
            match event.kind {
                ChangeKind::Deleted => deleted.push((file_index, path.clone(), event.clone())),
                ChangeKind::Added => added.push((file_index, path.clone(), event.clone())),
                _ => {}
            }
        }
    }
    for (old_file, old_path, old_event) in deleted {
        let Some(old_entity) = old_event.old_entity.clone() else { continue };
        let mut best: Option<(usize, String, ChangeEvent, u16)> = None;
        for (new_file, new_path, new_event) in &added {
            let Some(new_entity) = new_event.new_entity.clone() else { continue };
            if old_entity.kind != new_entity.kind {
                continue;
            }
            let score = if old_entity.signature == new_entity.signature { 10_000 } else { 0 };
            if score >= options.move_minimum_similarity_basis_points {
                best = Some((*new_file, new_path.clone(), new_event.clone(), score));
                break;
            }
        }
        if let Some((new_file, new_path, new_event, score)) = best {
            let move_event = ChangeEvent {
                id: make_id(
                    &Some(PathBuf::from(format!("{old_path}->{new_path}"))),
                    ChangeKind::MovedUnchanged,
                    0,
                ),
                kind: ChangeKind::MovedUnchanged,
                old_range: old_event.old_range,
                new_range: new_event.new_range,
                old_entity: old_event.old_entity,
                new_entity: new_event.new_entity,
                confidence: if score == 10_000 {
                    Confidence::high()
                } else {
                    Confidence::medium()
                },
                evidence: vec![Evidence {
                    rule_id: "moves.cross_file.entity_signature".to_string(),
                    message: format!("entity moved from {old_path} to {new_path}"),
                    old_excerpt: None,
                    new_excerpt: None,
                }],
                children: Vec::new(),
            };
            files[old_file].changes.push(move_event.clone());
            files[new_file].changes.push(move_event);
        }
    }
}

fn partition_hidden(file: &mut FileChange, options: &AnalysisOptions) {
    if options.show_noise {
        return;
    }
    let mut visible = Vec::new();
    let mut hidden = Vec::new();
    for change in std::mem::take(&mut file.changes) {
        let should_hide = change.kind.is_noise()
            && (options.meaningful_only
                || matches!(
                    change.kind,
                    ChangeKind::FormattingOnly
                        | ChangeKind::WhitespaceOnly
                        | ChangeKind::BlankLinesOnly
                        | ChangeKind::LineWrappingOnly
                        | ChangeKind::MovedUnchanged
                        | ChangeKind::ImportReorder
                )
                || (options.ignore_comments && change.kind == ChangeKind::CommentOnly)
                || (options.ignore_docs && change.kind == ChangeKind::DocumentationOnly));
        if should_hide {
            hidden.push(change);
        } else {
            visible.push(change);
        }
    }
    file.changes = visible;
    file.hidden_changes = hidden;
}

fn summarize(files: &[FileChange]) -> DiffSummary {
    let mut summary = DiffSummary {
        files_changed: files.len(),
        ..DiffSummary::default()
    };
    for file in files {
        for event in file.changes.iter().chain(file.hidden_changes.iter()) {
            match event.kind {
                ChangeKind::FormattingOnly | ChangeKind::WhitespaceOnly | ChangeKind::BlankLinesOnly | ChangeKind::LineWrappingOnly => {
                    summary.formatting_only_events += 1
                }
                ChangeKind::CommentOnly | ChangeKind::DocumentationOnly => summary.comment_only_events += 1,
                ChangeKind::ImportReorder => summary.import_reorder_events += 1,
                ChangeKind::MovedUnchanged => summary.moved_unchanged_events += 1,
                ChangeKind::MovedModified => summary.moved_modified_events += 1,
                ChangeKind::ProbableRename => summary.probable_rename_events += 1,
                ChangeKind::BinaryChange => summary.binary_events += 1,
                ChangeKind::GeneratedChange => summary.generated_file_events += 1,
                ChangeKind::Unknown => summary.unknown_events += 1,
                _ if !event.kind.is_noise() => summary.meaningful_events += 1,
                _ => {}
            }
        }
        summary.hidden_events += file.hidden_changes.len();
    }
    summary
}

fn is_binary(content: Option<&[u8]>) -> bool {
    content.is_some_and(|bytes| bytes.iter().take(8192).any(|byte| *byte == 0))
}

fn is_generated_or_lockfile(path: &Path, old_text: &str, new_text: &str) -> bool {
    let file_name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    matches!(
        file_name,
        "Cargo.lock" | "package-lock.json" | "pnpm-lock.yaml" | "yarn.lock" | "poetry.lock" | "uv.lock"
    ) || old_text.lines().take(5).chain(new_text.lines().take(5)).any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.contains("generated by") || lower.contains("this file is generated") || lower.contains("@generated")
    })
}

fn raw_changed_lines(old: &str, new: &str) -> usize {
    TextDiff::configure()
        .algorithm(Algorithm::Patience)
        .diff_lines(old, new)
        .ops()
        .iter()
        .filter(|op| !matches!(op.tag(), similar::DiffTag::Equal))
        .map(|op| op.old_range().len().max(op.new_range().len()))
        .sum()
}

fn remove_comments(lang: Language, text: &str) -> String {
    let mut output = String::new();
    let mut in_block = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if matches!(lang, Language::Python | Language::Yaml | Language::Toml) && trimmed.starts_with('#') {
            continue;
        }
        if matches!(
            lang,
            Language::JavaScript | Language::TypeScript | Language::Tsx | Language::Rust | Language::Json
        ) {
            if in_block {
                if trimmed.contains("*/") {
                    in_block = false;
                }
                continue;
            }
            if trimmed.starts_with("/*") {
                in_block = !trimmed.contains("*/");
                continue;
            }
            if trimmed.starts_with("//") {
                continue;
            }
        }
        output.push_str(line);
        output.push('\n');
    }
    output
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentToken {
    pub text: String,
    pub directive: bool,
    pub documentation: bool,
}

#[must_use]
pub fn comment_tokens(lang: Language, text: &str) -> Vec<CommentToken> {
    let mut comments = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let marker = if matches!(lang, Language::Python | Language::Yaml | Language::Toml) && trimmed.starts_with('#') {
            Some("#")
        } else if matches!(lang, Language::Rust | Language::JavaScript | Language::TypeScript | Language::Tsx) && trimmed.starts_with("//")
        {
            Some("//")
        } else {
            None
        };
        if let Some(marker) = marker {
            let content = trimmed.trim_start_matches(marker).trim().to_string();
            comments.push(CommentToken {
                directive: is_comment_directive(&content),
                documentation: trimmed.starts_with("///")
                    || trimmed.starts_with("//!")
                    || trimmed.starts_with("##")
                    || content.starts_with("!")
                    || content.to_ascii_lowercase().starts_with("doc:"),
                text: content,
            });
        }
    }
    comments
}

fn is_comment_directive(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "noqa",
        "type: ignore",
        "eslint-disable",
        "safety:",
        "cargo:",
        "go:build",
        "fmt:",
        "rustfmt",
        "prettier-ignore",
        "allow(",
        "deny(",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn comments_changed_only(lang: Language, old: &str, new: &str, old_comments: &[CommentToken], new_comments: &[CommentToken]) -> bool {
    if old_comments.iter().chain(new_comments.iter()).any(|comment| comment.directive) {
        return false;
    }
    normalize_text(lang, old, NormalizationMode::CommentsRemoved).rendered
        == normalize_text(lang, new, NormalizationMode::CommentsRemoved).rendered
        && old_comments != new_comments
}

fn docs_changed(_lang: Language, old_comments: &[CommentToken], new_comments: &[CommentToken]) -> bool {
    old_comments.iter().chain(new_comments.iter()).any(|comment| comment.documentation)
}

fn import_reorder_only(lang: Language, old: &str, new: &str) -> bool {
    let old_imports = import_lines(lang, old);
    let new_imports = import_lines(lang, new);
    !old_imports.is_empty()
        && old_imports.len() == new_imports.len()
        && old_imports != new_imports
        && sorted(old_imports.clone()) == sorted(new_imports.clone())
        && non_import_lines(lang, old) == non_import_lines(lang, new)
}

fn import_lines(lang: Language, text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let is_import = match lang {
                Language::Python => trimmed.starts_with("import ") || trimmed.starts_with("from "),
                Language::JavaScript | Language::TypeScript | Language::Tsx => {
                    trimmed.starts_with("import ") || trimmed.starts_with("export ")
                }
                Language::Rust => trimmed.starts_with("use "),
                _ => false,
            };
            is_import.then(|| trimmed.trim_end_matches(';').to_string())
        })
        .collect()
}

fn non_import_lines(lang: Language, text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let is_import = import_lines(lang, line).len() == 1 && !trimmed.contains('{') && !trimmed.contains('}');
            (!is_import && !trimmed.is_empty()).then(|| trimmed.to_string())
        })
        .collect()
}

fn sorted(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values
}

fn normalized_lines_reordered_only(lang: Language, old: &str, new: &str) -> bool {
    if lang == Language::Unknown {
        return false;
    }
    let old_lines = normalized_code_lines(lang, old);
    let new_lines = normalized_code_lines(lang, new);
    old_lines.len() >= 3 && old_lines != new_lines && sorted(old_lines.clone()) == sorted(new_lines)
}

fn normalized_code_lines(lang: Language, text: &str) -> Vec<String> {
    normalize_text(lang, text, NormalizationMode::CommentsRemoved)
        .rendered
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && import_lines(lang, line).is_empty())
        .map(ToOwned::to_owned)
        .collect()
}

fn import_reorder_message(lang: Language) -> &'static str {
    match lang {
        Language::Python | Language::Rust => "imports reordered only under language rules marked safe for top-level imports",
        Language::JavaScript | Language::TypeScript | Language::Tsx => {
            "imports reordered only; side-effect import ordering is treated conservatively"
        }
        _ => "imports reordered only",
    }
}

fn parse_status(lang: Language, old: &str, new: &str, path: Option<&PathBuf>, diagnostics: &mut Vec<Diagnostic>) -> ParseStatus {
    if lang == Language::Unknown {
        return ParseStatus::NotAttempted;
    }
    let mut local = Vec::new();
    for (label, text) in [("old", old), ("new", new)] {
        match parse_with_tree_sitter(lang, text) {
            Ok(has_error) if has_error => local.push(parser_diagnostic(
                path,
                "parser.recovered",
                format!("{label} content parsed with tree-sitter errors; token/text fallback remains enabled"),
            )),
            Ok(_) => {}
            Err(message) if likely_malformed(lang, text) => local.push(parser_diagnostic(
                path,
                "parser.recovered",
                format!("{label} content appears malformed ({message}); token/text fallback remains enabled"),
            )),
            Err(message) => local.push(parser_diagnostic(
                path,
                "parser.unavailable",
                format!("{label} syntax parser unavailable ({message}); token/text fallback remains enabled"),
            )),
        }
    }
    if local.is_empty() {
        ParseStatus::Parsed
    } else {
        diagnostics.extend(local.clone());
        ParseStatus::Recovered { diagnostics: local }
    }
}

fn parser_diagnostic(path: Option<&PathBuf>, rule_id: &str, message: String) -> Diagnostic {
    Diagnostic {
        severity: Severity::Low,
        rule_id: rule_id.to_string(),
        message,
        range: path.map(|p| SourceRange {
            path: Some(p.clone()),
            start_line: 1,
            start_column: 1,
            end_line: 1,
            end_column: 1,
        }),
    }
}

fn parse_with_tree_sitter(lang: Language, text: &str) -> Result<bool, String> {
    let tree_sitter_language = match lang {
        Language::Rust => tree_sitter_rust::LANGUAGE.into(),
        Language::Python => tree_sitter_python::LANGUAGE.into(),
        Language::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
        Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        Language::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
        Language::Json | Language::Yaml | Language::Toml | Language::Markdown => return Ok(likely_malformed(lang, text)),
        Language::Unknown => return Err("unsupported language".to_string()),
    };
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&tree_sitter_language).map_err(|error| error.to_string())?;
    let tree = parser.parse(text, None).ok_or_else(|| "tree-sitter produced no tree".to_string())?;
    Ok(tree.root_node().has_error())
}

fn analysis_level_for(lang: Language, parse_status: &ParseStatus) -> AnalysisLevel {
    match (lang, parse_status) {
        (Language::Unknown, _) => AnalysisLevel::NormalizedText,
        (_, ParseStatus::Parsed | ParseStatus::Recovered { .. }) if lang.capabilities().contains(&LanguageCapability::SyntaxTree) => {
            AnalysisLevel::SyntaxTree
        }
        _ => AnalysisLevel::Tokens,
    }
}

fn likely_malformed(lang: Language, text: &str) -> bool {
    if matches!(lang, Language::Json) {
        return serde_json::from_str::<serde_json::Value>(text).is_err();
    }
    let mut stack = Vec::new();
    for ch in text.chars() {
        match ch {
            '(' | '[' | '{' => stack.push(ch),
            ')' => {
                if stack.pop() != Some('(') {
                    return true;
                }
            }
            ']' => {
                if stack.pop() != Some('[') {
                    return true;
                }
            }
            '}' if stack.pop() != Some('{') => return true,
            '}' => {}
            _ => {}
        }
    }
    !stack.is_empty()
}

fn strip_all_space(text: &str) -> String {
    text.chars().filter(|ch| !ch.is_whitespace()).collect()
}

fn strip_identifier_names(tokens: &[String]) -> Vec<String> {
    tokens
        .iter()
        .map(|token| {
            if is_identifier(token) && !is_keyword(token) {
                "$id".to_string()
            } else {
                token.clone()
            }
        })
        .collect()
}

fn is_identifier(token: &str) -> bool {
    let mut chars = token.chars();
    chars.next().is_some_and(|ch| ch.is_alphabetic() || ch == '_' || ch == '$')
        && chars.all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '$')
}

fn is_keyword(token: &str) -> bool {
    matches!(
        token,
        "fn" | "def"
            | "function"
            | "class"
            | "struct"
            | "enum"
            | "impl"
            | "return"
            | "if"
            | "else"
            | "for"
            | "while"
            | "match"
            | "let"
            | "const"
            | "var"
            | "pub"
            | "async"
    )
}

fn token_similarity(old: &[String], new: &[String]) -> u16 {
    if old.is_empty() && new.is_empty() {
        return 10_000;
    }
    let old_counts = counts(old);
    let new_counts = counts(new);
    let mut intersection = 0usize;
    let mut union = 0usize;
    for key in old_counts.keys().chain(new_counts.keys()).collect::<BTreeSet<_>>() {
        let a = old_counts.get(key).copied().unwrap_or(0);
        let b = new_counts.get(key).copied().unwrap_or(0);
        intersection += a.min(b);
        union += a.max(b);
    }
    intersection
        .checked_mul(10_000)
        .and_then(|scaled| scaled.checked_div(union))
        .and_then(|score| score.try_into().ok())
        .unwrap_or(0)
}

fn counts(tokens: &[String]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for token in tokens {
        *counts.entry(token.clone()).or_insert(0) += 1;
    }
    counts
}

fn hash_tokens(tokens: &[String]) -> String {
    let mut hasher = Sha256::new();
    for token in tokens {
        hasher.update(token.as_bytes());
        hasher.update([0]);
    }
    format!("{:x}", hasher.finalize())
}

fn line_col(text: &str, byte_index: usize) -> (usize, usize) {
    let mut line = 1usize;
    let mut col = 1usize;
    for (idx, ch) in text.char_indices() {
        if idx >= byte_index {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

fn full_range(path: Option<PathBuf>, text: &str) -> Option<SourceRange> {
    let line_count = text.lines().count().max(1);
    Some(SourceRange {
        path,
        start_line: 1,
        start_column: 1,
        end_line: line_count,
        end_column: 1,
    })
}

fn event(
    kind: ChangeKind,
    path: Option<PathBuf>,
    old_range: Option<SourceRange>,
    new_range: Option<SourceRange>,
    confidence: Confidence,
    rule_id: impl Into<String>,
    message: impl Into<String>,
) -> ChangeEvent {
    let message = message.into();
    ChangeEvent {
        id: make_id(&path, kind, stable_index(&message)),
        kind,
        old_range,
        new_range,
        old_entity: None,
        new_entity: None,
        confidence,
        evidence: vec![Evidence {
            rule_id: rule_id.into(),
            message,
            old_excerpt: None,
            new_excerpt: None,
        }],
        children: Vec::new(),
    }
}

fn entity_change_event(kind: ChangeKind, path: Option<PathBuf>, entity: &Entity, index: usize) -> ChangeEvent {
    let (old_range, new_range, old_entity, new_entity, rule_id, message) = match kind {
        ChangeKind::Added => (
            None,
            Some(entity.range.clone()),
            None,
            Some(entity.reference.clone()),
            "entity.added",
            format!("{} `{}` added", entity_kind_name(entity.reference.kind), entity.reference.name),
        ),
        ChangeKind::Deleted => (
            Some(entity.range.clone()),
            None,
            Some(entity.reference.clone()),
            None,
            "entity.deleted",
            format!("{} `{}` deleted", entity_kind_name(entity.reference.kind), entity.reference.name),
        ),
        _ => (
            None,
            None,
            None,
            None,
            "entity.changed",
            format!("{} `{}` changed", entity_kind_name(entity.reference.kind), entity.reference.name),
        ),
    };
    ChangeEvent {
        id: make_id(&path, kind, index),
        kind,
        old_range,
        new_range,
        old_entity,
        new_entity,
        confidence: Confidence::certain(),
        evidence: vec![Evidence {
            rule_id: rule_id.to_string(),
            message,
            old_excerpt: None,
            new_excerpt: None,
        }],
        children: Vec::new(),
    }
}

fn make_id(path: &Option<PathBuf>, kind: ChangeKind, index: usize) -> ChangeId {
    let mut hasher = Sha256::new();
    hasher.update(path.as_ref().map_or_else(String::new, |p| p.display().to_string()).as_bytes());
    hasher.update(format!("{kind:?}:{index}").as_bytes());
    let digest = format!("{:x}", hasher.finalize());
    ChangeId(format!("c{}", &digest[..12]))
}

fn stable_index(text: &str) -> usize {
    text.bytes()
        .fold(0usize, |acc, byte| acc.wrapping_mul(31).wrapping_add(usize::from(byte)))
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().trim().chars().take(120).collect()
}

fn display_path(file: &FileChange) -> String {
    file.new_path
        .as_ref()
        .or(file.old_path.as_ref())
        .map_or_else(|| "<unknown>".to_string(), |p| p.display().to_string())
}

fn language_slug(lang: Language) -> &'static str {
    match lang {
        Language::Rust => "rust",
        Language::Python => "python",
        Language::JavaScript => "javascript",
        Language::TypeScript => "typescript",
        Language::Tsx => "tsx",
        Language::Json => "json",
        Language::Yaml => "yaml",
        Language::Toml => "toml",
        Language::Markdown => "markdown",
        Language::Unknown => "unknown",
    }
}

fn entity_kind_name(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::Function => "function",
        EntityKind::Method => "method",
        EntityKind::Class => "class",
        EntityKind::Struct => "struct",
        EntityKind::Enum => "enum",
        EntityKind::Impl => "impl",
        EntityKind::ImportBlock => "import block",
        EntityKind::MarkdownSection => "markdown section",
        EntityKind::JsonValue => "json value",
        EntityKind::Unknown => "entity",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn raw(old: &str, new: &str, path: &str) -> RawFileChange {
        RawFileChange {
            old_path: Some(PathBuf::from(path)),
            new_path: Some(PathBuf::from(path)),
            old_content: Some(old.as_bytes().to_vec()),
            new_content: Some(new.as_bytes().to_vec()),
            status: FileStatus::Modified,
            git_similarity: None,
        }
    }

    #[test]
    fn classifies_python_wrapped_function_as_formatting() {
        let report = analyze_changes(
            DiffSource::Synthetic { name: "test".to_string() },
            vec![raw(
                "def add(a, b):\n    return a + b\n",
                "def add(\n    a,\n    b,\n):\n    return a + b\n",
                "x.py",
            )],
            &AnalysisOptions {
                show_noise: true,
                ..AnalysisOptions::default()
            },
        )
        .expect("analysis succeeds");
        assert!(matches!(
            report.files[0].changes[0].kind,
            ChangeKind::FormattingOnly | ChangeKind::WhitespaceOnly | ChangeKind::BlankLinesOnly
        ));
    }

    #[test]
    fn classifies_import_reorder() {
        let report = analyze_changes(
            DiffSource::Synthetic { name: "test".to_string() },
            vec![raw("import b\nimport a\n\nprint(a)\n", "import a\nimport b\n\nprint(a)\n", "x.py")],
            &AnalysisOptions {
                show_noise: true,
                ..AnalysisOptions::default()
            },
        )
        .expect("analysis succeeds");
        assert_eq!(report.files[0].changes[0].kind, ChangeKind::ImportReorder);
    }

    #[test]
    fn detects_probable_function_rename() {
        let report = analyze_changes(
            DiffSource::Synthetic { name: "test".to_string() },
            vec![raw(
                "fn parse(x: i32) -> i32 { x + 1 }\n",
                "fn parse_config(result: i32) -> i32 { result + 1 }\n",
                "x.rs",
            )],
            &AnalysisOptions {
                show_noise: true,
                ..AnalysisOptions::default()
            },
        )
        .expect("analysis succeeds");
        assert!(report.files[0]
            .changes
            .iter()
            .any(|event| event.kind == ChangeKind::ProbableRename
                || event.children.iter().any(|child| child.kind == ChangeKind::ProbableRename)));
    }

    #[test]
    fn detects_function_moved_across_added_and_deleted_files() {
        let function = "pub fn validate_token(token: &str) -> bool {\n    token.len() > 8\n}\n";
        let report = analyze_changes(
            DiffSource::Synthetic { name: "test".to_string() },
            vec![
                RawFileChange {
                    old_path: Some(PathBuf::from("src/auth.rs")),
                    new_path: None,
                    old_content: Some(function.as_bytes().to_vec()),
                    new_content: None,
                    status: FileStatus::Deleted,
                    git_similarity: None,
                },
                RawFileChange {
                    old_path: None,
                    new_path: Some(PathBuf::from("src/token.rs")),
                    old_content: None,
                    new_content: Some(function.as_bytes().to_vec()),
                    status: FileStatus::Added,
                    git_similarity: None,
                },
            ],
            &AnalysisOptions {
                show_noise: true,
                ..AnalysisOptions::default()
            },
        )
        .expect("analysis succeeds");

        assert!(report
            .files
            .iter()
            .flat_map(|file| file.changes.iter())
            .any(|event| event.kind == ChangeKind::MovedUnchanged));
    }

    #[test]
    fn classifies_json_key_reorder_as_formatting() {
        let report = analyze_changes(
            DiffSource::Synthetic { name: "test".to_string() },
            vec![raw(
                "{\n  \"b\": 2,\n  \"a\": { \"y\": true, \"x\": false }\n}\n",
                "{\n  \"a\": { \"x\": false, \"y\": true },\n  \"b\": 2\n}\n",
                "config.json",
            )],
            &AnalysisOptions {
                show_noise: true,
                ..AnalysisOptions::default()
            },
        )
        .expect("analysis succeeds");

        assert!(matches!(
            report.files[0].changes[0].kind,
            ChangeKind::FormattingOnly | ChangeKind::BlankLinesOnly | ChangeKind::WhitespaceOnly
        ));
    }

    #[test]
    fn classifies_reordered_statements_as_move() {
        let report = analyze_changes(
            DiffSource::Synthetic { name: "test".to_string() },
            vec![raw(
                "fn send() {\n    prepare();\n    validate();\n    commit();\n}\n",
                "fn send() {\n    validate();\n    prepare();\n    commit();\n}\n",
                "src/lib.rs",
            )],
            &AnalysisOptions {
                show_noise: true,
                ..AnalysisOptions::default()
            },
        )
        .expect("analysis succeeds");

        assert!(report.files[0].changes.iter().any(|event| event.kind == ChangeKind::MovedUnchanged));
    }

    #[test]
    fn classifies_string_literal_change() {
        let report = analyze_changes(
            DiffSource::Synthetic { name: "test".to_string() },
            vec![raw(
                "fn endpoint() -> &'static str { \"https://old.example\" }\n",
                "fn endpoint() -> &'static str { \"https://new.example\" }\n",
                "src/lib.rs",
            )],
            &AnalysisOptions {
                show_noise: true,
                ..AnalysisOptions::default()
            },
        )
        .expect("analysis succeeds");

        assert!(report.files[0]
            .changes
            .iter()
            .any(|event| event.kind == ChangeKind::LiteralChanged && event.evidence[0].rule_id == "review.string_literal.changed"));
    }

    #[test]
    fn parsed_code_reports_syntax_tree_analysis_level() {
        let report = analyze_changes(
            DiffSource::Synthetic { name: "test".to_string() },
            vec![raw(
                "fn add(a: i32, b: i32) -> i32 { a + b }\n",
                "fn add(a: i32, b: i32) -> i32 { a - b }\n",
                "src/lib.rs",
            )],
            &AnalysisOptions::default(),
        )
        .expect("analysis succeeds");
        assert_eq!(report.files[0].parsing, ParseStatus::Parsed);
        assert_eq!(report.files[0].analysis_level, AnalysisLevel::SyntaxTree);
    }

    #[test]
    fn malformed_code_reports_parser_recovery() {
        let report = analyze_changes(
            DiffSource::Synthetic { name: "test".to_string() },
            vec![raw("def broken(:\n", "def broken(x):\n    return x\n", "broken.py")],
            &AnalysisOptions::default(),
        )
        .expect("analysis succeeds");
        assert!(matches!(report.files[0].parsing, ParseStatus::Recovered { .. }));
        assert_eq!(report.files[0].analysis_level, AnalysisLevel::SyntaxTree);
    }

    proptest! {
        #[test]
        fn formatting_normalization_is_idempotent(input in ".*") {
            let once = normalize_text(Language::Rust, &input, NormalizationMode::Formatting);
            let twice = normalize_text(Language::Rust, &once.rendered, NormalizationMode::Formatting);
            prop_assert_eq!(once.rendered, twice.rendered);
        }

        #[test]
        fn self_compare_has_no_visible_changes(input in ".*") {
            let report = analyze_changes(
                DiffSource::Synthetic { name: "prop".to_string() },
                vec![raw(&input, &input, "x.rs")],
                &AnalysisOptions::default(),
            ).expect("analysis succeeds");
            prop_assert!(report.files[0].changes.is_empty());
        }
    }
}
