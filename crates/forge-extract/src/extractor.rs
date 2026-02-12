//! Main extraction pipeline — orchestrates chunk → provider → IRR.

use forge_core::error::ForgeResult;
use forge_core::irr::ForgeSpec;
use forge_ingest::{Chunk, IngestedDocument};
use forge_provider::Provider;
use tracing::{debug, info, warn};

use crate::dedup::dedup_rules;
use crate::normalize::normalize_rule;

/// The extraction pipeline coordinates LLM-based rule extraction from
/// document chunks and produces a normalized `ForgeSpec`.
pub struct ExtractionPipeline<'a> {
    provider: &'a dyn Provider,
}

impl<'a> ExtractionPipeline<'a> {
    /// Create a new extraction pipeline with the given provider.
    pub fn new(provider: &'a dyn Provider) -> Self {
        Self { provider }
    }

    /// Run extraction across all chunks and assemble a `ForgeSpec`.
    ///
    /// 1. For each chunk, calls the provider to extract raw rules.
    /// 2. Normalizes each `ExtractedRule` into an IRR `Rule`.
    /// 3. De-duplicates rules from overlapping chunks.
    /// 4. Assembles into a `ForgeSpec` with full metadata.
    pub async fn extract(
        &self,
        doc: &IngestedDocument,
        chunks: &[Chunk],
    ) -> ForgeResult<ForgeSpec> {
        let model_info = self.provider.model_info();
        let mut spec = ForgeSpec::new(&doc.name, &model_info.name);
        spec.metadata.source_hash = doc.content_hash.clone();

        // Derive a prefix from the document name.
        let prefix = derive_prefix(&doc.name);

        info!(
            document = %doc.name,
            chunks = chunks.len(),
            model = %model_info.name,
            "Starting extraction pipeline"
        );

        let mut global_seq: u32 = 0;

        for (i, chunk) in chunks.iter().enumerate() {
            debug!(
                chunk = i + 1,
                total = chunks.len(),
                chars = chunk.text.len(),
                sections = ?chunk.source_sections,
                "Processing chunk"
            );

            match self.provider.extract_rules(&chunk.text, &doc.name).await {
                Ok(extracted) => {
                    info!(
                        chunk = i + 1,
                        rules = extracted.len(),
                        "Extracted rules from chunk"
                    );

                    for raw in &extracted {
                        global_seq += 1;
                        let rule = normalize_rule(raw, &prefix, global_seq, &doc.name);
                        spec.rules.push(rule);
                    }
                }
                Err(e) => {
                    warn!(
                        chunk = i + 1,
                        error = %e,
                        "Failed to extract rules from chunk, skipping"
                    );
                }
            }
        }

        // Deduplicate rules from overlapping chunks.
        let before = spec.rules.len();
        dedup_rules(&mut spec.rules);
        let after = spec.rules.len();
        if before != after {
            info!(
                removed = before - after,
                "Removed duplicate rules from overlapping chunks"
            );
        }

        // Re-number rules sequentially after dedup.
        for (i, rule) in spec.rules.iter_mut().enumerate() {
            rule.id = format!("{}-{:03}", prefix, i + 1);
        }

        let high_confidence = spec.rules.iter().filter(|r| r.confidence >= 0.8).count();
        let needs_review = spec.rules.len() - high_confidence;

        info!(
            total_rules = spec.rules.len(),
            high_confidence, needs_review, "Extraction complete"
        );

        Ok(spec)
    }
}

/// Derive a short uppercase prefix from the document name.
///
/// Examples:
/// - "eu-ai-act" → "EUAI"
/// - "privacy-policy" → "PRIV"
/// - "terms-of-service" → "TOS"
fn derive_prefix(name: &str) -> String {
    let clean: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
        .collect();

    let words: Vec<&str> = clean
        .split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .collect();

    if words.is_empty() {
        return "RULE".to_string();
    }

    // If there are few words, take first letters. Otherwise abbreviate.
    let prefix: String = if words.len() <= 3 {
        words
            .iter()
            .map(|w| w.chars().next().unwrap_or('X').to_uppercase().to_string())
            .collect()
    } else {
        // Take first letter of significant words (skip "of", "the", "and")
        let skip_words = ["of", "the", "and", "or", "a", "an", "in", "on", "for", "to"];
        words
            .iter()
            .filter(|w| !skip_words.contains(&w.to_lowercase().as_str()))
            .take(4)
            .map(|w| w.chars().next().unwrap_or('X').to_uppercase().to_string())
            .collect()
    };

    if prefix.is_empty() {
        "RULE".to_string()
    } else {
        prefix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_derive_prefix() {
        assert_eq!(derive_prefix("eu-ai-act"), "EAA");
        assert_eq!(derive_prefix("privacy-policy"), "PP");
        assert_eq!(derive_prefix("terms-of-service"), "TOS"); // 3 words → all first letters
        assert_eq!(derive_prefix("demo-eu-ai-act"), "DEAA");
        assert_eq!(derive_prefix(""), "RULE");
    }
}
