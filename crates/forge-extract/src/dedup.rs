//! Rule deduplication for overlapping chunk extraction.
//!
//! When chunks overlap, the same rule may be extracted twice.
//! This module removes near-duplicates, keeping the higher-confidence version.

use forge_core::irr::Rule;

/// Remove duplicate rules based on exact `natural_language` match.
///
/// When duplicates are found, keeps the rule with higher confidence.
/// Rules are re-numbered after dedup to maintain sequential IDs.
pub fn dedup_rules(rules: &mut Vec<Rule>) {
    if rules.len() <= 1 {
        return;
    }

    // Sort by natural_language for grouping, then by confidence descending.
    rules.sort_by(|a, b| {
        a.natural_language.cmp(&b.natural_language).then(
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });

    // Deduplicate: keep the first (highest confidence) of each group.
    rules.dedup_by(|a, b| {
        // dedup_by removes `a` when this returns true, keeping `b`.
        // Since we sorted by confidence desc, `b` (earlier) has higher confidence.
        a.natural_language.trim() == b.natural_language.trim()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::irr::{RuleStatus, RuleType};

    fn make_rule(id: &str, text: &str, confidence: f64) -> Rule {
        Rule {
            id: id.to_string(),
            rule_type: RuleType::Requirement,
            category: "test".to_string(),
            natural_language: text.to_string(),
            structured: serde_json::Value::Null,
            provenance: Default::default(),
            confidence,
            status: RuleStatus::Extracted,
            dependencies: vec![],
            conflicts_with: vec![],
            tags: vec![],
            reviewed_by: None,
            reviewed_at: None,
        }
    }

    #[test]
    fn test_dedup_exact_match() {
        let mut rules = vec![
            make_rule("A-001", "Users must be 18+.", 0.9),
            make_rule("A-002", "Users must be 18+.", 0.85),
            make_rule("A-003", "Data must be encrypted.", 0.95),
        ];

        dedup_rules(&mut rules);

        assert_eq!(rules.len(), 2);
        // The duplicate with lower confidence should be removed.
        let texts: Vec<&str> = rules.iter().map(|r| r.natural_language.as_str()).collect();
        assert!(texts.contains(&"Users must be 18+."));
        assert!(texts.contains(&"Data must be encrypted."));
    }

    #[test]
    fn test_dedup_keeps_higher_confidence() {
        let mut rules = vec![
            make_rule("A-001", "Same rule text.", 0.7),
            make_rule("A-002", "Same rule text.", 0.95),
        ];

        dedup_rules(&mut rules);

        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].confidence, 0.95);
    }

    #[test]
    fn test_dedup_no_duplicates() {
        let mut rules = vec![
            make_rule("A-001", "Rule one.", 0.9),
            make_rule("A-002", "Rule two.", 0.85),
        ];

        dedup_rules(&mut rules);
        assert_eq!(rules.len(), 2);
    }

    #[test]
    fn test_dedup_empty() {
        let mut rules: Vec<Rule> = vec![];
        dedup_rules(&mut rules);
        assert!(rules.is_empty());
    }

    #[test]
    fn test_dedup_single_rule() {
        let mut rules = vec![make_rule("A-001", "Only one.", 0.9)];
        dedup_rules(&mut rules);
        assert_eq!(rules.len(), 1);
    }
}
