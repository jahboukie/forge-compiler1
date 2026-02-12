//! Model-agnostic LLM provider abstraction layer.
//!
//! Defines the `Provider` trait that all LLM backends must implement,
//! and a factory for creating providers from configuration.

pub mod anthropic;
pub mod openai;
pub mod router;

use async_trait::async_trait;
use forge_core::config::ProviderConfig;
use forge_core::error::ForgeResult;
use serde::{Deserialize, Serialize};

/// Information about a model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub name: String,
    pub provider: String,
    pub cost_per_input_token: Option<f64>,
    pub cost_per_output_token: Option<f64>,
}

/// A single extracted rule from the LLM (before IRR normalization).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedRule {
    /// Suggested rule ID prefix.
    pub id_prefix: String,
    /// Rule type classification.
    pub rule_type: String,
    /// Domain category.
    pub category: String,
    /// Original natural language text.
    pub natural_language: String,
    /// Structured representation.
    pub structured: serde_json::Value,
    /// Source section reference.
    pub source_section: String,
    /// Extraction confidence (0.0 - 1.0).
    pub confidence: f64,
    /// Suggested tags.
    pub tags: Vec<String>,
}

/// The core trait that all LLM providers must implement.
#[async_trait]
pub trait Provider: Send + Sync {
    /// Extract rules from a text chunk using the LLM.
    async fn extract_rules(
        &self,
        text_chunk: &str,
        document_name: &str,
    ) -> ForgeResult<Vec<ExtractedRule>>;

    /// Ask the LLM to resolve an ambiguous rule.
    async fn resolve_ambiguity(&self, rule_text: &str, context: &str) -> ForgeResult<String>;

    /// Get information about the model being used.
    fn model_info(&self) -> ModelInfo;
}

/// Create a provider from configuration.
pub fn create_provider(config: &ProviderConfig) -> ForgeResult<Box<dyn Provider>> {
    use forge_core::config::ProviderType;

    match config.provider_type {
        ProviderType::Anthropic => Ok(Box::new(anthropic::AnthropicProvider::new(config)?)),
        ProviderType::OpenAi => Ok(Box::new(openai::OpenAiProvider::new(config)?)),
        _ => Err(forge_core::error::ForgeError::Provider(format!(
            "Provider type '{}' is not yet supported",
            config.provider_type
        ))),
    }
}
