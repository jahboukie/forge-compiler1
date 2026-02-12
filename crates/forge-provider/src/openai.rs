//! OpenAI provider implementation.

use async_trait::async_trait;
use forge_core::config::ProviderConfig;
use forge_core::error::{ForgeError, ForgeResult};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tracing::debug;

use crate::{ExtractedRule, ModelInfo, Provider};

const OPENAI_API_URL: &str = "https://api.openai.com/v1/chat/completions";

pub struct OpenAiProvider {
    client: Client,
    api_key: String,
    model: String,
    temperature: f64,
    max_tokens: u32,
    endpoint: String,
}

impl OpenAiProvider {
    pub fn new(config: &ProviderConfig) -> ForgeResult<Self> {
        let api_key = config.resolve_api_key()?;
        let endpoint = config
            .endpoint
            .clone()
            .unwrap_or_else(|| OPENAI_API_URL.to_string());
        Ok(Self {
            client: Client::new(),
            api_key,
            model: config.model.clone(),
            temperature: config.temperature,
            max_tokens: config.max_tokens,
            endpoint,
        })
    }
}

/// OpenAI Chat Completions request.
#[derive(Debug, Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    temperature: f64,
    max_tokens: u32,
    response_format: ResponseFormat,
}

#[derive(Debug, Serialize)]
struct ResponseFormat {
    #[serde(rename = "type")]
    format_type: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ChatMessage {
    role: String,
    content: String,
}

/// OpenAI Chat Completions response.
#[derive(Debug, Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
    #[serde(default)]
    usage: Option<ChatUsage>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ChatMessage,
}

#[derive(Debug, Deserialize)]
struct ChatUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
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

Return ONLY a JSON object with a "rules" key containing the array of rule objects. Extract ALL rules — do not summarize or skip.
Focus on rules that are ENFORCEABLE or TESTABLE — skip preamble, commentary, and non-binding guidance."#;

#[async_trait]
impl Provider for OpenAiProvider {
    async fn extract_rules(
        &self,
        text_chunk: &str,
        document_name: &str,
    ) -> ForgeResult<Vec<ExtractedRule>> {
        let request = ChatRequest {
            model: self.model.clone(),
            messages: vec![
                ChatMessage {
                    role: "system".to_string(),
                    content: EXTRACTION_SYSTEM_PROMPT.to_string(),
                },
                ChatMessage {
                    role: "user".to_string(),
                    content: format!(
                        "Extract all enforceable rules from the following section of '{}':\n\n{}",
                        document_name, text_chunk
                    ),
                },
            ],
            temperature: self.temperature,
            max_tokens: self.max_tokens,
            response_format: ResponseFormat {
                format_type: "json_object".to_string(),
            },
        };

        debug!(model = %self.model, chunk_len = text_chunk.len(), "Sending extraction request to OpenAI");

        let response = self
            .client
            .post(&self.endpoint)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| ForgeError::Provider(format!("OpenAI API request failed: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "Unable to read response body".to_string());
            return Err(ForgeError::Provider(format!(
                "OpenAI API error ({}): {}",
                status, body
            )));
        }

        let api_response: ChatResponse = response
            .json()
            .await
            .map_err(|e| ForgeError::Provider(format!("Failed to parse OpenAI response: {}", e)))?;

        if let Some(usage) = &api_response.usage {
            debug!(
                prompt_tokens = usage.prompt_tokens,
                completion_tokens = usage.completion_tokens,
                total_tokens = usage.total_tokens,
                "OpenAI API usage"
            );
        }

        let text = api_response
            .choices
            .first()
            .map(|c| c.message.content.as_str())
            .unwrap_or("{}");

        // Parse the JSON response — OpenAI json_object mode wraps in {"rules": [...]}
        let parsed: serde_json::Value = serde_json::from_str(text).map_err(|e| {
            ForgeError::Extraction(format!("Failed to parse OpenAI JSON response: {}", e))
        })?;

        let rules_array = parsed
            .get("rules")
            .and_then(|v| v.as_array())
            .ok_or_else(|| {
                ForgeError::Extraction("OpenAI response missing 'rules' array".to_string())
            })?;

        let rules: Vec<ExtractedRule> =
            serde_json::from_value(serde_json::Value::Array(rules_array.clone())).map_err(|e| {
                ForgeError::Extraction(format!("Failed to parse extracted rules: {}", e))
            })?;

        Ok(rules)
    }

    async fn resolve_ambiguity(&self, rule_text: &str, context: &str) -> ForgeResult<String> {
        let request = ChatRequest {
            model: self.model.clone(),
            messages: vec![
                ChatMessage {
                    role: "system".to_string(),
                    content: "You are a regulatory analysis expert. Clarify ambiguous rules by providing a precise, unambiguous restatement.".to_string(),
                },
                ChatMessage {
                    role: "user".to_string(),
                    content: format!(
                        "The following rule is ambiguous:\n\n\"{}\"\n\nContext:\n{}\n\nProvide a clear, unambiguous restatement.",
                        rule_text, context
                    ),
                },
            ],
            temperature: self.temperature,
            max_tokens: self.max_tokens,
            response_format: ResponseFormat {
                format_type: "text".to_string(),
            },
        };

        let response = self
            .client
            .post(&self.endpoint)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| ForgeError::Provider(format!("OpenAI API request failed: {}", e)))?;

        let api_response: ChatResponse = response
            .json()
            .await
            .map_err(|e| ForgeError::Provider(format!("Failed to parse response: {}", e)))?;

        Ok(api_response
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .unwrap_or_default())
    }

    fn model_info(&self) -> ModelInfo {
        ModelInfo {
            name: self.model.clone(),
            provider: "openai".to_string(),
            cost_per_input_token: Some(0.005 / 1000.0),
            cost_per_output_token: Some(0.015 / 1000.0),
        }
    }
}
