//! ExtractedRule → IRR Rule normalization.
//!
//! Maps the raw LLM output (ExtractedRule) into the canonical
//! Intermediate Rule Representation (Rule) format.

use forge_core::irr::{Provenance, Rule, RuleStatus, RuleType};
use forge_provider::ExtractedRule;

/// Normalize a raw `ExtractedRule` from the LLM into an IRR `Rule`.
pub fn normalize_rule(raw: &ExtractedRule, prefix: &str, seq: u32, doc_name: &str) -> Rule {
    Rule {
        id: format!("{}-{:03}", prefix, seq),
        rule_type: parse_rule_type(&raw.rule_type),
        category: raw.category.clone(),
        natural_language: raw.natural_language.clone(),
        structured: raw.structured.clone(),
        provenance: Provenance {
            document: doc_name.to_string(),
            section: raw.source_section.clone(),
            page: None,
            line_range: None,
        },
        confidence: raw.confidence,
        status: RuleStatus::Extracted,
        dependencies: Vec::new(),
        conflicts_with: Vec::new(),
        tags: raw.tags.clone(),
        reviewed_by: None,
        reviewed_at: None,
    }
}

/// Parse a rule type string from the LLM into the `RuleType` enum.
fn parse_rule_type(s: &str) -> RuleType {
    match s.to_lowercase().trim() {
        "requirement" => RuleType::Requirement,
        "constraint" => RuleType::Constraint,
        "definition" => RuleType::Definition,
        "exception" => RuleType::Exception,
        "conditional" => RuleType::Conditional,
        _ => RuleType::Requirement, // default fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_extracted_rule() -> ExtractedRule {
        ExtractedRule {
            id_prefix: "EUAI".to_string(),
            rule_type: "requirement".to_string(),
            category: "ai_literacy".to_string(),
            natural_language: "Providers shall ensure AI literacy of their staff.".to_string(),
            structured: json!({
                "subject": "providers",
                "action": "ensure",
                "object": "ai_literacy",
                "scope": "staff"
            }),
            source_section: "Article 4".to_string(),
            confidence: 0.92,
            tags: vec!["literacy".to_string(), "training".to_string()],
        }
    }

    #[test]
    fn test_normalize_extracted_rule() {
        let raw = sample_extracted_rule();
        let rule = normalize_rule(&raw, "EUAI", 1, "eu-ai-act.md");

        assert_eq!(rule.id, "EUAI-001");
        assert_eq!(rule.rule_type, RuleType::Requirement);
        assert_eq!(rule.category, "ai_literacy");
        assert_eq!(rule.status, RuleStatus::Extracted);
        assert_eq!(rule.confidence, 0.92);
        assert_eq!(rule.provenance.document, "eu-ai-act.md");
        assert_eq!(rule.provenance.section, "Article 4");
        assert_eq!(rule.tags.len(), 2);
    }

    #[test]
    fn test_parse_rule_type_variants() {
        assert_eq!(parse_rule_type("requirement"), RuleType::Requirement);
        assert_eq!(parse_rule_type("CONSTRAINT"), RuleType::Constraint);
        assert_eq!(parse_rule_type("Definition"), RuleType::Definition);
        assert_eq!(parse_rule_type("exception"), RuleType::Exception);
        assert_eq!(parse_rule_type("conditional"), RuleType::Conditional);
        // Unknown defaults to Requirement
        assert_eq!(parse_rule_type("unknown"), RuleType::Requirement);
    }

    #[test]
    fn test_normalize_sequential_ids() {
        let raw = sample_extracted_rule();
        let rule1 = normalize_rule(&raw, "TEST", 1, "doc.md");
        let rule2 = normalize_rule(&raw, "TEST", 2, "doc.md");
        let rule3 = normalize_rule(&raw, "TEST", 15, "doc.md");

        assert_eq!(rule1.id, "TEST-001");
        assert_eq!(rule2.id, "TEST-002");
        assert_eq!(rule3.id, "TEST-015");
    }
}
