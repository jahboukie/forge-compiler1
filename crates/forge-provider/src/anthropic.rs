//! Anthropic Claude provider implementation.

use async_trait::async_trait;
use forge_core::config::ProviderConfig;
use forge_core::error::{ForgeError, ForgeResult};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tracing::debug;

use crate::{ExtractedRule, ModelInfo, Provider};

const ANTHROPIC_API_URL: &str = "https://api.anthropic.com/v1/messages";

pub struct AnthropicProvider {
    client: Client,
    api_key: String,
    model: String,
    temperature: f64,
    max_tokens: u32,
}

impl AnthropicProvider {
    pub fn new(config: &ProviderConfig) -> ForgeResult<Self> {
        let api_key = config.resolve_api_key()?;
        Ok(Self {
            client: Client::new(),
            api_key,
            model: config.model.clone(),
            temperature: config.temperature,
            max_tokens: config.max_tokens,
        })
    }
}

/// Anthropic Messages API request.
#[derive(Debug, Serialize)]
struct MessagesRequest {
    model: String,
    max_tokens: u32,
    temperature: f64,
    system: String,
    messages: Vec<Message>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Message {
    role: String,
    content: String,
}

/// Anthropic Messages API response.
#[derive(Debug, Deserialize)]
struct MessagesResponse {
    content: Vec<ContentBlock>,
    #[serde(default)]
    usage: Option<Usage>,
}

#[derive(Debug, Deserialize)]
struct ContentBlock {
    #[serde(rename = "type")]
    block_type: String,
    #[serde(default)]
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Usage {
    input_tokens: u32,
    output_tokens: u32,
}

const EXTRACTION_SYSTEM_PROMPT: &str = r#"You are Forge, an AI specification compiler. Your job is to extract discrete, atomic, enforceable rules from regulatory or specification documents.

For each rule you extract, provide a JSON object with these fields:
- id_prefix: A short uppercase prefix derived from the document name (e.g., "EUAI" for EU AI Act)
- rule_type: One of "requirement", "constraint", "definition", "exception", "conditional"
- category: A short snake_case categorization (e.g., "data_governance", "transparency")
- natural_language: The exact text of the rule from the source document
- structured: A JSON object capturing the rule's key elements (subject, action, object, condition, etc.)
- source_section: The section/article reference (e.g., "Article 5(1)(a)")
- confidence: Your confidence in the extraction accuracy (0.0 to 1.0)
- tags: An array of relevant tags

Return ONLY a JSON array of rule objects. Extract ALL rules — do not summarize or skip.
Focus on rules that are ENFORCEABLE or TESTABLE — skip preamble, commentary, and non-binding guidance."#;

#[async_trait]
impl Provider for AnthropicProvider {
    async fn extract_rules(
        &self,
        text_chunk: &str,
        document_name: &str,
    ) -> ForgeResult<Vec<ExtractedRule>> {
        let request = MessagesRequest {
            model: self.model.clone(),
            max_tokens: self.max_tokens,
            temperature: self.temperature,
            system: EXTRACTION_SYSTEM_PROMPT.to_string(),
            messages: vec![Message {
                role: "user".to_string(),
                content: format!(
                    "Extract all enforceable rules from the following section of '{}':\n\n{}",
                    document_name, text_chunk
                ),
            }],
        };

        debug!(model = %self.model, chunk_len = text_chunk.len(), "Sending extraction request to Anthropic");

        let response = self
            .client
            .post(ANTHROPIC_API_URL)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| ForgeError::Provider(format!("Anthropic API request failed: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "Unable to read response body".to_string());
            return Err(ForgeError::Provider(format!(
                "Anthropic API error ({}): {}",
                status, body
            )));
        }

        let api_response: MessagesResponse = response.json().await.map_err(|e| {
            ForgeError::Provider(format!("Failed to parse Anthropic response: {}", e))
        })?;

        if let Some(usage) = &api_response.usage {
            debug!(
                input_tokens = usage.input_tokens,
                output_tokens = usage.output_tokens,
                "Anthropic API usage"
            );
        }

        // Extract text from content blocks
        let text = api_response
            .content
            .iter()
            .filter_map(|block| {
                if block.block_type == "text" {
                    block.text.as_deref()
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("");

        // Parse the JSON array from the response
        // The model might wrap it in ```json ... ```, so strip that
        let json_text = text
            .trim()
            .trim_start_matches("```json")
            .trim_start_matches("```")
            .trim_end_matches("```")
            .trim();

        let rules: Vec<ExtractedRule> = serde_json::from_str(json_text).map_err(|e| {
            ForgeError::Extraction(format!(
                "Failed to parse extracted rules from LLM response: {}. Response was: {}",
                e,
                &json_text[..json_text.len().min(200)]
            ))
        })?;

        Ok(rules)
    }

    async fn resolve_ambiguity(&self, rule_text: &str, context: &str) -> ForgeResult<String> {
        let request = MessagesRequest {
            model: self.model.clone(),
            max_tokens: self.max_tokens,
            temperature: self.temperature,
            system: "You are a regulatory analysis expert. Clarify ambiguous rules by providing a precise, unambiguous restatement.".to_string(),
            messages: vec![Message {
                role: "user".to_string(),
                content: format!(
                    "The following rule is ambiguous:\n\n\"{}\"\n\nContext:\n{}\n\nProvide a clear, unambiguous restatement of this rule.",
                    rule_text, context
                ),
            }],
        };

        let response = self
            .client
            .post(ANTHROPIC_API_URL)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| ForgeError::Provider(format!("Anthropic API request failed: {}", e)))?;

        let api_response: MessagesResponse = response
            .json()
            .await
            .map_err(|e| ForgeError::Provider(format!("Failed to parse response: {}", e)))?;

        Ok(api_response
            .content
            .iter()
            .filter_map(|b| b.text.as_deref())
            .collect::<Vec<_>>()
            .join(""))
    }

    fn model_info(&self) -> ModelInfo {
        ModelInfo {
            name: self.model.clone(),
            provider: "anthropic".to_string(),
            cost_per_input_token: Some(0.003 / 1000.0),
            cost_per_output_token: Some(0.015 / 1000.0),
        }
    }
}
