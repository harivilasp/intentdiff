//! Parser facade for intentdiff.
//!
//! This crate owns language parsing dependencies so the core model can stay
//! independent from parser implementation details. Tree-sitter backends are
//! pinned through Cargo dependencies and parsing failures are returned as
//! structured values rather than panics.

pub use intentdiff_core::{
    comment_tokens, extract_entities, normalize_text, tokenize, CommentToken, Entity, Language, LanguageCapability, NormalizationMode,
    NormalizedText, TokenMode,
};
use thiserror::Error;
use tree_sitter::{Language as TreeSitterLanguage, Parser};

/// Result of a syntax parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxParse {
    /// Language requested by the caller.
    pub language: Language,
    /// Tree-sitter root node kind, for example `source_file` or `module`.
    pub root_kind: String,
    /// Whether tree-sitter reported at least one error node.
    pub has_error: bool,
    /// Byte length of the parsed input.
    pub bytes: usize,
}

/// Parser errors are explicit so callers can fall back to token/text analysis.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ParserError {
    #[error("tree-sitter backend is not available for {0:?}")]
    Unsupported(Language),
    #[error("tree-sitter rejected grammar for {0:?}: {1}")]
    Grammar(Language, String),
    #[error("tree-sitter produced no tree for {0:?}")]
    Empty(Language),
}

/// Parse source text with the pinned tree-sitter backend for the language.
///
/// # Errors
///
/// Returns [`ParserError::Unsupported`] for languages that intentionally remain
/// token/text-only in this release, and structured errors for parser setup
/// failures.
pub fn parse_syntax(language: Language, text: &str) -> Result<SyntaxParse, ParserError> {
    let tree_sitter_language = tree_sitter_language(language)?;
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_language)
        .map_err(|error| ParserError::Grammar(language, error.to_string()))?;
    let tree = parser.parse(text, None).ok_or(ParserError::Empty(language))?;
    let root = tree.root_node();
    Ok(SyntaxParse {
        language,
        root_kind: root.kind().to_string(),
        has_error: root.has_error(),
        bytes: text.len(),
    })
}

fn tree_sitter_language(language: Language) -> Result<TreeSitterLanguage, ParserError> {
    match language {
        Language::Rust => Ok(tree_sitter_rust::LANGUAGE.into()),
        Language::Python => Ok(tree_sitter_python::LANGUAGE.into()),
        Language::JavaScript => Ok(tree_sitter_javascript::LANGUAGE.into()),
        Language::TypeScript => Ok(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        Language::Tsx => Ok(tree_sitter_typescript::LANGUAGE_TSX.into()),
        other => Err(ParserError::Unsupported(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_syntax, ParserError};
    use intentdiff_core::Language;

    #[test]
    fn parses_tier_one_code_languages() {
        let cases = [
            (Language::Rust, "fn add(a: i32, b: i32) -> i32 { a + b }\n", "source_file"),
            (Language::Python, "def add(a, b):\n    return a + b\n", "module"),
            (Language::JavaScript, "function add(a, b) { return a + b; }\n", "program"),
            (
                Language::TypeScript,
                "function add(a: number, b: number): number { return a + b; }\n",
                "program",
            ),
            (Language::Tsx, "export const App = () => <main>Hello</main>;\n", "program"),
        ];

        for (language, source, root_kind) in cases {
            let parsed = parse_syntax(language, source).expect("tier one parser should be available");
            assert_eq!(parsed.language, language);
            assert_eq!(parsed.root_kind, root_kind);
            assert!(!parsed.has_error, "{language:?} should parse without tree-sitter errors");
            assert_eq!(parsed.bytes, source.len());
        }
    }

    #[test]
    fn malformed_code_is_reported_without_panicking() {
        let parsed = parse_syntax(Language::Python, "def broken(:\n").expect("parser should recover");
        assert!(parsed.has_error);
    }

    #[test]
    fn unsupported_languages_return_error() {
        let error = parse_syntax(Language::Markdown, "# title\n").expect_err("markdown has no tree-sitter backend yet");
        assert_eq!(error, ParserError::Unsupported(Language::Markdown));
    }
}
