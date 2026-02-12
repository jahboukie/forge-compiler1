//! Intermediate Rule Representation (IRR) — the heart of Forge.
//!
//! The IRR is a normalized, model-independent format that decouples
//! rule extraction (LLM-powered) from artifact compilation (backends).
//! Analogous to LLVM IR in the compiler world.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A complete Forge specification — the unit of work.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ForgeSpec {
    /// IRR schema version.
    pub version: String,
    /// Metadata about the extraction.
    pub metadata: SpecMetadata,
    /// The extracted rules.
    pub rules: Vec<Rule>,
}

impl ForgeSpec {
    /// Create a new empty spec for a given source document.
    pub fn new(source_document: &str, extractor_model: &str) -> Self {
        Self {
            version: "1.0".to_string(),
            metadata: SpecMetadata {
                source_document: source_document.to_string(),
                source_hash: String::new(),
                extracted_at: Utc::now(),
                extractor_model: extractor_model.to_string(),
                extractor_version: env!("CARGO_PKG_VERSION").to_string(),
            },
            rules: Vec::new(),
        }
    }

    /// Count rules by status.
    pub fn count_by_status(&self, status: RuleStatus) -> usize {
        self.rules.iter().filter(|r| r.status == status).count()
    }

    /// Get all rules that need human review (low confidence or extracted status).
    pub fn rules_needing_review(&self) -> Vec<&Rule> {
        self.rules
            .iter()
            .filter(|r| r.status == RuleStatus::Extracted || r.confidence < 0.8)
            .collect()
    }
}

/// Metadata about a spec extraction run.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SpecMetadata {
    /// Path or name of the source document.
    pub source_document: String,
    /// SHA-256 hash of the source document.
    pub source_hash: String,
    /// When the extraction was performed.
    pub extracted_at: DateTime<Utc>,
    /// Which LLM model performed the extraction.
    pub extractor_model: String,
    /// Forge version used for extraction.
    pub extractor_version: String,
}

/// A single atomic rule extracted from a specification document.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    /// Unique identifier for this rule (e.g., "GDPR-17-001").
    pub id: String,
    /// Classification of the rule.
    #[serde(rename = "type")]
    pub rule_type: RuleType,
    /// Domain category (e.g., "data_deletion", "transparency").
    pub category: String,
    /// The original natural-language text of the rule.
    pub natural_language: String,
    /// Structured representation of the rule for compilation.
    pub structured: serde_json::Value,
    /// Where in the source document this rule was found.
    pub provenance: Provenance,
    /// Extraction confidence score (0.0 - 1.0).
    pub confidence: f64,
    /// Current review status.
    pub status: RuleStatus,
    /// IDs of rules this rule depends on.
    #[serde(default)]
    pub dependencies: Vec<String>,
    /// IDs of rules that may conflict with this one.
    #[serde(default)]
    pub conflicts_with: Vec<String>,
    /// Categorization tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Who reviewed/approved this rule.
    #[serde(default)]
    pub reviewed_by: Option<String>,
    /// When this rule was reviewed.
    #[serde(default)]
    pub reviewed_at: Option<DateTime<Utc>>,
}

impl Rule {
    /// Create a new rule with a generated ID.
    pub fn new(
        prefix: &str,
        sequence: u32,
        rule_type: RuleType,
        category: &str,
        natural_language: &str,
    ) -> Self {
        Self {
            id: format!("{}-{:03}", prefix, sequence),
            rule_type,
            category: category.to_string(),
            natural_language: natural_language.to_string(),
            structured: serde_json::Value::Object(serde_json::Map::new()),
            provenance: Provenance::default(),
            confidence: 0.0,
            status: RuleStatus::Extracted,
            dependencies: Vec::new(),
            conflicts_with: Vec::new(),
            tags: Vec::new(),
            reviewed_by: None,
            reviewed_at: None,
        }
    }

    /// Mark this rule as approved.
    pub fn approve(&mut self, reviewer: &str) {
        self.status = RuleStatus::Approved;
        self.reviewed_by = Some(reviewer.to_string());
        self.reviewed_at = Some(Utc::now());
    }

    /// Mark this rule as rejected.
    pub fn reject(&mut self, reviewer: &str) {
        self.status = RuleStatus::Rejected;
        self.reviewed_by = Some(reviewer.to_string());
        self.reviewed_at = Some(Utc::now());
    }
}

/// Classification of a rule's type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleType {
    /// Something that MUST be done.
    Requirement,
    /// A limitation or boundary.
    Constraint,
    /// A term or concept definition.
    Definition,
    /// An override to another rule.
    Exception,
    /// A rule that applies only under certain conditions.
    Conditional,
}

impl std::fmt::Display for RuleType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Requirement => write!(f, "requirement"),
            Self::Constraint => write!(f, "constraint"),
            Self::Definition => write!(f, "definition"),
            Self::Exception => write!(f, "exception"),
            Self::Conditional => write!(f, "conditional"),
        }
    }
}

/// Review status of a rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleStatus {
    /// Just extracted by the LLM, not yet reviewed.
    Extracted,
    /// Reviewed but not yet approved or rejected.
    Reviewed,
    /// Approved for compilation.
    Approved,
    /// Rejected — will not be compiled.
    Rejected,
}

impl std::fmt::Display for RuleStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Extracted => write!(f, "extracted"),
            Self::Reviewed => write!(f, "reviewed"),
            Self::Approved => write!(f, "approved"),
            Self::Rejected => write!(f, "rejected"),
        }
    }
}

/// Source provenance — where in the document a rule was found.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Provenance {
    /// Source document path or name.
    #[serde(default)]
    pub document: String,
    /// Section identifier (e.g., "Article 17(1)").
    #[serde(default)]
    pub section: String,
    /// Page number (if applicable).
    #[serde(default)]
    pub page: Option<u32>,
    /// Line range in the source [start, end].
    #[serde(default)]
    pub line_range: Option<(u32, u32)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_irr_yaml_roundtrip() {
        let mut spec = ForgeSpec::new("test-document.pdf", "test-model");
        spec.metadata.source_hash = "sha256:abc123".to_string();

        let mut rule = Rule::new(
            "TEST",
            1,
            RuleType::Requirement,
            "testing",
            "Users must be at least 18 years old.",
        );
        rule.confidence = 0.95;
        rule.provenance = Provenance {
            document: "test-document.pdf".to_string(),
            section: "Section 4.1".to_string(),
            page: Some(12),
            line_range: Some((45, 47)),
        };
        rule.structured = serde_json::json!({
            "subject": "user",
            "field": "age",
            "operator": "greater_than_or_equal",
            "value": 18
        });
        rule.tags = vec!["age-restriction".to_string(), "user-validation".to_string()];
        spec.rules.push(rule);

        // Serialize to YAML
        let yaml = serde_yaml::to_string(&spec).expect("Failed to serialize to YAML");

        // Deserialize back
        let deserialized: ForgeSpec =
            serde_yaml::from_str(&yaml).expect("Failed to deserialize from YAML");

        assert_eq!(spec.version, deserialized.version);
        assert_eq!(
            spec.metadata.source_document,
            deserialized.metadata.source_document
        );
        assert_eq!(spec.rules.len(), deserialized.rules.len());
        assert_eq!(spec.rules[0].id, deserialized.rules[0].id);
        assert_eq!(spec.rules[0].rule_type, deserialized.rules[0].rule_type);
        assert_eq!(spec.rules[0].confidence, deserialized.rules[0].confidence);
        assert_eq!(spec.rules[0].provenance, deserialized.rules[0].provenance);
    }

    #[test]
    fn test_irr_json_roundtrip() {
        let spec = ForgeSpec::new("test.md", "claude-sonnet");

        let json = serde_json::to_string_pretty(&spec).expect("Failed to serialize to JSON");
        let deserialized: ForgeSpec =
            serde_json::from_str(&json).expect("Failed to deserialize from JSON");

        assert_eq!(spec.version, deserialized.version);
        assert_eq!(spec.rules.len(), deserialized.rules.len());
    }

    #[test]
    fn test_rule_approve_reject() {
        let mut rule = Rule::new("TEST", 1, RuleType::Constraint, "test", "Test rule");

        assert_eq!(rule.status, RuleStatus::Extracted);
        assert!(rule.reviewed_by.is_none());

        rule.approve("reviewer@example.com");
        assert_eq!(rule.status, RuleStatus::Approved);
        assert_eq!(rule.reviewed_by.as_deref(), Some("reviewer@example.com"));
        assert!(rule.reviewed_at.is_some());
    }

    #[test]
    fn test_spec_count_by_status() {
        let mut spec = ForgeSpec::new("test.md", "model");
        spec.rules
            .push(Rule::new("T", 1, RuleType::Requirement, "a", "rule 1"));
        spec.rules
            .push(Rule::new("T", 2, RuleType::Constraint, "b", "rule 2"));

        let mut rule3 = Rule::new("T", 3, RuleType::Definition, "c", "rule 3");
        rule3.approve("user");
        spec.rules.push(rule3);

        assert_eq!(spec.count_by_status(RuleStatus::Extracted), 2);
        assert_eq!(spec.count_by_status(RuleStatus::Approved), 1);
    }
}
