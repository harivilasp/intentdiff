//! Renderers for intentdiff reports.

use intentdiff_core::{ChangeEvent, ChangeKind, DiffReport, FileChange, Severity};
use std::fmt::Write as _;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Terminal,
    Json,
    Sarif,
    Html,
    Summary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderOptions {
    pub ascii: bool,
    pub explain_hidden: bool,
    pub width: usize,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            ascii: false,
            explain_hidden: false,
            width: 100,
        }
    }
}

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("failed to serialize output: {0}")]
    Serialize(serde_json::Error),
}

/// Render report using the selected format.
///
/// # Errors
///
/// Returns serialization errors for machine-readable formats.
pub fn render(report: &DiffReport, format: OutputFormat, options: &RenderOptions) -> Result<String, RenderError> {
    match format {
        OutputFormat::Terminal => Ok(render_terminal(report, options)),
        OutputFormat::Summary => Ok(render_summary(report)),
        OutputFormat::Json => serde_json::to_string_pretty(report).map_err(RenderError::Serialize),
        OutputFormat::Sarif => render_sarif(report),
        OutputFormat::Html => Ok(render_html(report, options)),
    }
}

#[must_use]
pub fn render_terminal(report: &DiffReport, options: &RenderOptions) -> String {
    let mut out = String::new();
    if report.summary.meaningful_events == 0
        && (report.summary.formatting_only_events > 0
            || report.summary.import_reorder_events > 0
            || report.summary.moved_unchanged_events > 0)
    {
        let _ = writeln!(out, "No meaningful syntax-level changes detected.\n");
    }
    let _ = writeln!(out, "Summary");
    let _ = writeln!(out, "  {} files changed", report.summary.files_changed);
    let _ = writeln!(out, "  {} meaningful edits", report.summary.meaningful_events);
    let _ = writeln!(out, "  {} formatting-only changes", report.summary.formatting_only_events);
    let _ = writeln!(out, "  {} unchanged code moves", report.summary.moved_unchanged_events);
    let _ = writeln!(out, "  {} import reorders", report.summary.import_reorder_events);
    if report.summary.hidden_events > 0 {
        let _ = writeln!(out, "  {} hidden noise events", report.summary.hidden_events);
    }
    let _ = writeln!(out);
    render_review_first(report, &mut out);
    let _ = writeln!(out, "Files");
    for file in &report.files {
        render_file(file, &mut out, options);
    }
    if report.summary.hidden_events > 0 {
        let _ = writeln!(out, "Hidden noise");
        let raw_lines: usize = report.files.iter().map(|file| file.metrics.raw_changed_lines).sum();
        let visible_events: usize = report.files.iter().map(|file| file.changes.len()).sum();
        let _ = writeln!(
            out,
            "  {raw_lines} changed text lines collapsed into {visible_events} visible structural events"
        );
    }
    let _ = writeln!(out, "\nConfidence");
    let _ = writeln!(
        out,
        "  Move detection: {}",
        confidence_label(report.summary.moved_unchanged_events + report.summary.moved_modified_events)
    );
    let _ = writeln!(
        out,
        "  Formatting classification: {}",
        confidence_label(report.summary.formatting_only_events)
    );
    let _ = writeln!(
        out,
        "  Rename classification: {}",
        confidence_label(report.summary.probable_rename_events)
    );
    out
}

fn render_review_first(report: &DiffReport, out: &mut String) {
    let mut events = Vec::new();
    for file in &report.files {
        for event in &file.changes {
            if event.kind.severity() >= Severity::Medium {
                events.push((file, event));
            }
            for child in &event.children {
                if child.kind.severity() >= Severity::Medium {
                    events.push((file, child));
                }
            }
        }
    }
    events.sort_by_key(|(_, event)| std::cmp::Reverse(event.kind.severity()));
    if events.is_empty() {
        return;
    }
    let _ = writeln!(out, "Review first");
    for (file, event) in events.into_iter().take(8) {
        let path = display_path(file);
        let line = event
            .new_range
            .as_ref()
            .or(event.old_range.as_ref())
            .map_or(1, |range| range.start_line);
        let message = event
            .evidence
            .first()
            .map_or("review this change", |evidence| evidence.message.as_str());
        let _ = writeln!(out, "  {:?}  {path}:{line}", event.kind.severity());
        let _ = writeln!(out, "        {message}");
    }
    let _ = writeln!(out);
}

fn render_file(file: &FileChange, out: &mut String, options: &RenderOptions) {
    let path = display_path(file);
    let _ = writeln!(out, "  {path}");
    if let Some(language) = file.language {
        let _ = writeln!(out, "    analysis: {:?} / {:?}", file.analysis_level, language);
    }
    if file.changes.is_empty() && !file.hidden_changes.is_empty() {
        let _ = writeln!(out, "    {} all visible edits collapsed as noise", symbol(options, "≈", "~"));
    }
    for event in &file.changes {
        render_event(event, out, options, 4);
    }
    if options.explain_hidden {
        for event in &file.hidden_changes {
            let _ = writeln!(out, "    hidden {}", event.id.0);
            render_event(event, out, options, 6);
        }
    }
}

fn render_event(event: &ChangeEvent, out: &mut String, options: &RenderOptions, indent: usize) {
    let prefix = " ".repeat(indent);
    let marker = match event.kind {
        ChangeKind::MovedUnchanged => symbol(options, "↪", "->"),
        ChangeKind::MovedModified => symbol(options, "↪", "->"),
        ChangeKind::ImportReorder => symbol(options, "⇅", "~"),
        ChangeKind::FormattingOnly | ChangeKind::WhitespaceOnly | ChangeKind::BlankLinesOnly => symbol(options, "≈", "~"),
        ChangeKind::Added => "+",
        ChangeKind::Deleted => "-",
        _ => "~",
    };
    let message = event
        .evidence
        .first()
        .map_or("behavioral significance unknown", |evidence| evidence.message.as_str());
    let _ = writeln!(
        out,
        "{prefix}{marker} {:?} ({:?}, {:.2})",
        event.kind,
        event.confidence.label,
        f32::from(event.confidence.score_basis_points) / 10_000.0
    );
    let _ = writeln!(out, "{prefix}  {message}");
    for child in &event.children {
        render_event(child, out, options, indent + 2);
    }
}

#[must_use]
pub fn render_summary(report: &DiffReport) -> String {
    format!(
        "{} files, {} meaningful, {} formatting-only, {} moves, {} hidden\n",
        report.summary.files_changed,
        report.summary.meaningful_events,
        report.summary.formatting_only_events,
        report.summary.moved_unchanged_events + report.summary.moved_modified_events,
        report.summary.hidden_events
    )
}

fn render_sarif(report: &DiffReport) -> Result<String, RenderError> {
    let mut results = Vec::new();
    for file in &report.files {
        for event in &file.changes {
            if event.kind.severity() >= Severity::Low {
                results.push(serde_json::json!({
                    "ruleId": event.evidence.first().map_or("intentdiff.change", |e| e.rule_id.as_str()),
                    "level": sarif_level(event.kind.severity()),
                    "message": { "text": event.evidence.first().map_or("intentdiff change", |e| e.message.as_str()) },
                    "locations": [{
                        "physicalLocation": {
                            "artifactLocation": { "uri": display_path(file) },
                            "region": { "startLine": event.new_range.as_ref().or(event.old_range.as_ref()).map_or(1, |r| r.start_line) }
                        }
                    }]
                }));
            }
        }
    }
    let sarif = serde_json::json!({
        "version": "2.1.0",
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "runs": [{
            "tool": { "driver": { "name": "intentdiff", "informationUri": "https://github.com/harivilasp/intentdiff" } },
            "results": results
        }]
    });
    serde_json::to_string_pretty(&sarif).map_err(RenderError::Serialize)
}

#[must_use]
pub fn render_html(report: &DiffReport, options: &RenderOptions) -> String {
    let body = escape_html(&render_terminal(report, options));
    format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>intentdiff report</title><style>body{{font:14px system-ui;margin:2rem;background:#fff;color:#111}}@media(prefers-color-scheme:dark){{body{{background:#111;color:#eee}}}}pre{{white-space:pre-wrap}}</style><h1>intentdiff report</h1><pre>{body}</pre></html>"
    )
}

#[must_use]
pub fn json_schema() -> String {
    let schema = schemars::schema_for!(DiffReport);
    serde_json::to_string_pretty(&schema).unwrap_or_else(|_| "{}".to_string())
}

fn display_path(file: &FileChange) -> String {
    file.new_path
        .as_ref()
        .or(file.old_path.as_ref())
        .map_or_else(|| "<unknown>".to_string(), |p| p.display().to_string())
}

fn symbol<'a>(options: &RenderOptions, unicode: &'a str, ascii: &'a str) -> &'a str {
    if options.ascii {
        ascii
    } else {
        unicode
    }
}

fn confidence_label(count: usize) -> &'static str {
    if count == 0 {
        "not applicable"
    } else {
        "high"
    }
}

fn sarif_level(severity: Severity) -> &'static str {
    match severity {
        Severity::Error | Severity::High => "error",
        Severity::Medium => "warning",
        _ => "note",
    }
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
