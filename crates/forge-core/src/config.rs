//! Configuration system for Forge.
//!
//! Loads and manages `forge.config.yaml` which defines LLM providers,
//! routing rules, and output settings.

use crate::error::{ForgeError, ForgeResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Top-level Forge configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForgeConfig {
    /// Named provider configurations.
    #[serde(default)]
    pub providers: HashMap<String, ProviderConfig>,
    /// Routing rules: which provider to use for which task.
    #[serde(default)]
    pub routing: RoutingConfig,
    /// Output settings.
    #[serde(default)]
    pub output: OutputConfig,
}

impl Default for ForgeConfig {
    fn default() -> Self {
        let mut providers = HashMap::new();
        providers.insert(
            "primary".to_string(),
            ProviderConfig {
                provider_type: ProviderType::Anthropic,
                model: "claude-sonnet-4-20250514".to_string(),
                api_key_env: "ANTHROPIC_API_KEY".to_string(),
                temperature: 0.0,
                max_tokens: 4096,
                endpoint: None,
            },
        );
        Self {
            providers,
            routing: RoutingConfig::default(),
            output: OutputConfig::default(),
        }
    }
}

impl ForgeConfig {
    /// Load configuration from a YAML file.
    pub fn load(path: &Path) -> ForgeResult<Self> {
        let contents = std::fs::read_to_string(path)?;
        let config: Self = serde_yaml::from_str(&contents)?;
        Ok(config)
    }

    /// Save configuration to a YAML file.
    pub fn save(&self, path: &Path) -> ForgeResult<()> {
        let yaml = serde_yaml::to_string(self)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, yaml)?;
        Ok(())
    }

    /// Find the forge.config.yaml by searching upward from the current directory.
    pub fn find_config_file(start_dir: &Path) -> Option<PathBuf> {
        let mut current = start_dir.to_path_buf();
        loop {
            let config_path = current.join(".forge").join("forge.config.yaml");
            if config_path.exists() {
                return Some(config_path);
            }
            if !current.pop() {
                return None;
            }
        }
    }

    /// Load config from the nearest forge.config.yaml, or return defaults.
    pub fn load_or_default(start_dir: &Path) -> ForgeResult<Self> {
        match Self::find_config_file(start_dir) {
            Some(path) => Self::load(&path),
            None => Ok(Self::default()),
        }
    }

    /// Get the provider config for a given routing task.
    pub fn provider_for_task(&self, task: RoutingTask) -> ForgeResult<&ProviderConfig> {
        let provider_name = match task {
            RoutingTask::Extraction => &self.routing.extraction,
            RoutingTask::Classification => &self.routing.classification,
            RoutingTask::AmbiguityResolution => &self.routing.ambiguity_resolution,
        };
        self.providers.get(provider_name).ok_or_else(|| {
            ForgeError::Config(format!("Provider '{}' not found in config", provider_name))
        })
    }
}

/// Configuration for a single LLM provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Type of provider (anthropic, openai, ollama, etc.).
    #[serde(rename = "type")]
    pub provider_type: ProviderType,
    /// Model identifier.
    pub model: String,
    /// Environment variable name containing the API key.
    #[serde(default)]
    pub api_key_env: String,
    /// Temperature for generation (0.0 = deterministic).
    #[serde(default)]
    pub temperature: f64,
    /// Maximum tokens for generation.
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
    /// Custom endpoint URL (for Ollama or compatible APIs).
    #[serde(default)]
    pub endpoint: Option<String>,
}

fn default_max_tokens() -> u32 {
    4096
}

impl ProviderConfig {
    /// Resolve the API key from the environment.
    pub fn resolve_api_key(&self) -> ForgeResult<String> {
        if self.api_key_env.is_empty() {
            return Ok(String::new());
        }
        std::env::var(&self.api_key_env).map_err(|_| {
            ForgeError::Config(format!(
                "API key environment variable '{}' not set",
                self.api_key_env
            ))
        })
    }
}

/// Supported LLM provider types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderType {
    Anthropic,
    OpenAi,
    Ollama,
    Custom,
}

impl std::fmt::Display for ProviderType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Anthropic => write!(f, "anthropic"),
            Self::OpenAi => write!(f, "openai"),
            Self::Ollama => write!(f, "ollama"),
            Self::Custom => write!(f, "custom"),
        }
    }
}

/// Routing configuration — which provider handles which task.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingConfig {
    /// Provider name for rule extraction.
    #[serde(default = "default_primary")]
    pub extraction: String,
    /// Provider name for rule classification.
    #[serde(default = "default_primary")]
    pub classification: String,
    /// Provider name for ambiguity resolution.
    #[serde(default = "default_primary")]
    pub ambiguity_resolution: String,
}

fn default_primary() -> String {
    "primary".to_string()
}

impl Default for RoutingConfig {
    fn default() -> Self {
        Self {
            extraction: "primary".to_string(),
            classification: "primary".to_string(),
            ambiguity_resolution: "primary".to_string(),
        }
    }
}

/// Tasks that can be routed to different providers.
#[derive(Debug, Clone, Copy)]
pub enum RoutingTask {
    Extraction,
    Classification,
    AmbiguityResolution,
}

/// Output settings for compiled artifacts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConfig {
    /// Directory for compiled output (relative to project root).
    #[serde(default = "default_output_dir")]
    pub directory: String,
    /// Whether to include provenance comments in compiled artifacts.
    #[serde(default = "default_true")]
    pub include_provenance: bool,
}

fn default_output_dir() -> String {
    "forge-output".to_string()
}

fn default_true() -> bool {
    true
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            directory: "forge-output".to_string(),
            include_provenance: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_serializes() {
        let config = ForgeConfig::default();
        let yaml = serde_yaml::to_string(&config).expect("Failed to serialize default config");
        assert!(yaml.contains("anthropic"));
        assert!(yaml.contains("ANTHROPIC_API_KEY"));
    }

    #[test]
    fn test_config_roundtrip() {
        let config = ForgeConfig::default();
        let yaml = serde_yaml::to_string(&config).expect("Failed to serialize");
        let deserialized: ForgeConfig = serde_yaml::from_str(&yaml).expect("Failed to deserialize");

        assert_eq!(config.providers.len(), deserialized.providers.len());
        assert!(deserialized.providers.contains_key("primary"));
        let primary = &deserialized.providers["primary"];
        assert_eq!(primary.provider_type, ProviderType::Anthropic);
        assert_eq!(primary.temperature, 0.0);
    }

    #[test]
    fn test_provider_for_task() {
        let config = ForgeConfig::default();
        let provider = config
            .provider_for_task(RoutingTask::Extraction)
            .expect("Should find primary provider");
        assert_eq!(provider.provider_type, ProviderType::Anthropic);
    }

    #[test]
    fn test_missing_provider_returns_error() {
        let mut config = ForgeConfig::default();
        config.routing.extraction = "nonexistent".to_string();
        let result = config.provider_for_task(RoutingTask::Extraction);
        assert!(result.is_err());
    }
}
