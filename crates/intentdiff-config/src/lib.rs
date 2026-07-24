//! Configuration loading for `intentdiff`.

use intentdiff_core::AnalysisOptions;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Canonical configuration version.
pub const CONFIG_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IntentDiffConfig {
    pub version: u32,
    #[serde(default)]
    pub display: DisplayConfig,
    #[serde(default)]
    pub analysis: AnalysisConfig,
    #[serde(default)]
    pub moves: MoveConfig,
    #[serde(default)]
    pub external_tools: ExternalToolsConfig,
}

impl Default for IntentDiffConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            display: DisplayConfig::default(),
            analysis: AnalysisConfig::default(),
            moves: MoveConfig::default(),
            external_tools: ExternalToolsConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct DisplayConfig {
    pub layout: String,
    pub collapse_formatting: bool,
    pub collapse_unchanged_moves: bool,
    pub context: usize,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            layout: "auto".to_string(),
            collapse_formatting: true,
            collapse_unchanged_moves: true,
            context: 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct AnalysisConfig {
    pub ignore_comments: bool,
    pub ignore_docs: bool,
    pub generated_files: String,
    pub max_file_size: String,
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self {
            ignore_comments: false,
            ignore_docs: false,
            generated_files: "summarize".to_string(),
            max_file_size: "2 MiB".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct MoveConfig {
    pub cross_file: bool,
    pub minimum_tokens: usize,
    pub minimum_similarity: f32,
}

impl Default for MoveConfig {
    fn default() -> Self {
        Self {
            cross_file: true,
            minimum_tokens: 8,
            minimum_similarity: 0.82,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ExternalToolsConfig {
    pub rustfmt: Option<ExternalToolConfig>,
    pub black: Option<ExternalToolConfig>,
    pub prettier: Option<ExternalToolConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct ExternalToolConfig {
    pub enabled: bool,
    pub command: String,
    pub timeout_ms: u64,
}

impl Default for ExternalToolConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            command: String::new(),
            timeout_ms: 3_000,
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config {path}: {source}")]
    Read { path: Box<PathBuf>, source: std::io::Error },
    #[error("failed to parse TOML config {path}: {source}")]
    Toml { path: Box<PathBuf>, source: toml::de::Error },
    #[error("failed to parse YAML config {path}: {source}")]
    Yaml { path: Box<PathBuf>, source: serde_yaml::Error },
    #[error("unsupported config version {0}")]
    Version(u32),
    #[error("invalid size value `{0}`")]
    Size(String),
}

/// Load the first project config found from `start` upward.
///
/// # Errors
///
/// Returns parse and IO errors for discovered config files.
pub fn load_project_config(start: &Path) -> Result<Option<(PathBuf, IntentDiffConfig)>, ConfigError> {
    let mut current = Some(start);
    while let Some(dir) = current {
        for name in [".intentdiff.toml", ".intentdiff.yaml", ".intentdiff.yml"] {
            let path = dir.join(name);
            if path.exists() {
                return Ok(Some((path.clone(), load_config(&path)?)));
            }
        }
        current = dir.parent();
    }
    Ok(None)
}

/// Load a TOML or YAML config file.
///
/// # Errors
///
/// Returns parse and IO errors.
pub fn load_config(path: &Path) -> Result<IntentDiffConfig, ConfigError> {
    let text = fs::read_to_string(path).map_err(|source| ConfigError::Read {
        path: Box::new(path.to_path_buf()),
        source,
    })?;
    let config = match path.extension().and_then(|ext| ext.to_str()) {
        Some("yaml" | "yml") => serde_yaml::from_str(&text).map_err(|source| ConfigError::Yaml {
            path: Box::new(path.to_path_buf()),
            source,
        })?,
        _ => toml::from_str(&text).map_err(|source| ConfigError::Toml {
            path: Box::new(path.to_path_buf()),
            source,
        })?,
    };
    validate(config)
}

/// Validate a config value.
///
/// # Errors
///
/// Returns invalid version or size errors.
pub fn validate(config: IntentDiffConfig) -> Result<IntentDiffConfig, ConfigError> {
    if config.version != CONFIG_VERSION {
        return Err(ConfigError::Version(config.version));
    }
    parse_size(&config.analysis.max_file_size)?;
    Ok(config)
}

/// Convert config to analysis options.
///
/// # Errors
///
/// Returns an error if max-file-size cannot be parsed.
pub fn to_analysis_options(config: &IntentDiffConfig) -> Result<AnalysisOptions, ConfigError> {
    Ok(AnalysisOptions {
        ignore_comments: config.analysis.ignore_comments,
        ignore_docs: config.analysis.ignore_docs,
        collapse_moves: config.display.collapse_unchanged_moves,
        max_file_size: parse_size(&config.analysis.max_file_size)?,
        move_minimum_tokens: config.moves.minimum_tokens,
        move_minimum_similarity_basis_points: (config.moves.minimum_similarity.clamp(0.0, 1.0) * 10_000.0).round() as u16,
        ..AnalysisOptions::default()
    })
}

#[must_use]
pub fn default_toml() -> String {
    r#"version = 1

[display]
layout = "auto"
collapse_formatting = true
collapse_unchanged_moves = true
context = 3

[analysis]
ignore_comments = false
ignore_docs = false
generated_files = "summarize"
max_file_size = "2 MiB"

[moves]
cross_file = true
minimum_tokens = 8
minimum_similarity = 0.82

[external_tools.rustfmt]
enabled = false
command = "rustfmt"
timeout_ms = 3000
"#
    .to_string()
}

fn parse_size(value: &str) -> Result<usize, ConfigError> {
    let parts = value.split_whitespace().collect::<Vec<_>>();
    let (number, unit) = match parts.as_slice() {
        [number] => (*number, "B"),
        [number, unit] => (*number, *unit),
        _ => return Err(ConfigError::Size(value.to_string())),
    };
    let number: usize = number.parse().map_err(|_| ConfigError::Size(value.to_string()))?;
    let multiplier = match unit.to_ascii_lowercase().as_str() {
        "b" | "byte" | "bytes" => 1,
        "kb" | "kib" => 1024,
        "mb" | "mib" => 1024 * 1024,
        "gb" | "gib" => 1024 * 1024 * 1024,
        _ => return Err(ConfigError::Size(value.to_string())),
    };
    Ok(number.saturating_mul(multiplier))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_fields() {
        let err = toml::from_str::<IntentDiffConfig>("version = 1\nunknown = true\n").expect_err("unknown fields rejected");
        assert!(err.to_string().contains("unknown"));
    }

    #[test]
    fn maps_config_to_options() {
        let options = to_analysis_options(&IntentDiffConfig::default()).expect("valid options");
        assert_eq!(options.move_minimum_tokens, 8);
        assert_eq!(options.max_file_size, 2 * 1024 * 1024);
    }
}
