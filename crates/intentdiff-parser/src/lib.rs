//! Parser facade for intentdiff.
//!
//! v0.1 provides deterministic language-aware lexical and entity extraction
//! heuristics. The facade is kept separate so tree-sitter adapters can be added
//! without changing callers.

pub use intentdiff_core::{
    comment_tokens, extract_entities, normalize_text, tokenize, CommentToken, Entity, Language, LanguageCapability, NormalizationMode,
    NormalizedText, TokenMode,
};
