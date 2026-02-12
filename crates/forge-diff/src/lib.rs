//! Semantic specification diff engine for Forge.
//!
//! Compares two versions of a specification to identify
//! added, removed, and modified rules with impact analysis.

use forge_core::irr::{ForgeSpec, Rule};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// High-level summary counts for a spec diff.
#[derive(Debug, Clone, Serialize, Default)]
pub struct DiffSummary {
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
    pub unchanged: usize,
}

/// A semantic diff report between two specs.
#[derive(Debug, Clone, Serialize, Default)]
pub struct SpecDiffReport {
    pub old_source: String,
    pub new_source: String,
    pub summary: DiffSummary,
    pub added: Vec<RuleSnapshot>,
    pub removed: Vec<RuleSnapshot>,
    pub modified: Vec<ModifiedRule>,
}

/// Rule snapshot used in reports.
#[derive(Debug, Clone, Serialize)]
pub struct RuleSnapshot {
    pub id: String,
    pub rule_type: String,
    pub category: String,
    pub natural_language: String,
    pub confidence: f64,
    pub source_section: String,
}

/// A modified rule with field-level changes.
#[derive(Debug, Clone, Serialize)]
pub struct ModifiedRule {
    pub id: String,
    pub before: RuleSnapshot,
    pub after: RuleSnapshot,
    pub changed_fields: Vec<String>,
    pub impact: Vec<String>,
}

/// Compute semantic rule diff between two specs.
///
/// Matching strategy:
/// - Rules are matched by `id`.
/// - Rule fields are compared to determine modifications.
pub fn diff_specs(old: &ForgeSpec, new: &ForgeSpec) -> SpecDiffReport {
    let old_by_id: BTreeMap<&str, &Rule> = old.rules.iter().map(|r| (r.id.as_str(), r)).collect();
    let new_by_id: BTreeMap<&str, &Rule> = new.rules.iter().map(|r| (r.id.as_str(), r)).collect();

    let old_ids: BTreeSet<&str> = old_by_id.keys().copied().collect();
    let new_ids: BTreeSet<&str> = new_by_id.keys().copied().collect();

    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut modified = Vec::new();
    let mut unchanged = 0usize;

    for id in new_ids.difference(&old_ids) {
        if let Some(rule) = new_by_id.get(id) {
            added.push(snapshot(rule));
        }
    }

    for id in old_ids.difference(&new_ids) {
        if let Some(rule) = old_by_id.get(id) {
            removed.push(snapshot(rule));
        }
    }

    for id in old_ids.intersection(&new_ids) {
        let old_rule = old_by_id[id];
        let new_rule = new_by_id[id];
        let changed_fields = changed_fields(old_rule, new_rule);

        if changed_fields.is_empty() {
            unchanged += 1;
        } else {
            modified.push(ModifiedRule {
                id: (*id).to_string(),
                before: snapshot(old_rule),
                after: snapshot(new_rule),
                changed_fields,
                impact: infer_impact(new_rule),
            });
        }
    }

    added.sort_by(|a, b| a.id.cmp(&b.id));
    removed.sort_by(|a, b| a.id.cmp(&b.id));
    modified.sort_by(|a, b| a.id.cmp(&b.id));

    SpecDiffReport {
        old_source: old.metadata.source_document.clone(),
        new_source: new.metadata.source_document.clone(),
        summary: DiffSummary {
            added: added.len(),
            removed: removed.len(),
            modified: modified.len(),
            unchanged,
        },
        added,
        removed,
        modified,
    }
}

/// Render a human-readable report string.
pub fn render_report(report: &SpecDiffReport) -> String {
    let mut out = String::new();

    out.push_str("FORGE DIFF REPORT\n");
    out.push_str("=================\n");
    out.push_str(&format!("Old source: {}\n", report.old_source));
    out.push_str(&format!("New source: {}\n\n", report.new_source));

    out.push_str("Summary\n");
    out.push_str(&format!("  Added:    {}\n", report.summary.added));
    out.push_str(&format!("  Removed:  {}\n", report.summary.removed));
    out.push_str(&format!("  Modified: {}\n", report.summary.modified));
    out.push_str(&format!("  Unchanged:{}\n\n", report.summary.unchanged));

    if !report.modified.is_empty() {
        out.push_str("Modified Rules\n");
        for item in &report.modified {
            out.push_str(&format!("  - {}\n", item.id));
            out.push_str(&format!(
                "    Changed fields: {}\n",
                item.changed_fields.join(", ")
            ));
            for impact in &item.impact {
                out.push_str(&format!("    Impact: {}\n", impact));
            }
        }
        out.push('\n');
    }

    if !report.added.is_empty() {
        out.push_str("Added Rules\n");
        for item in &report.added {
            out.push_str(&format!(
                "  - {} [{}] {}\n",
                item.id, item.rule_type, item.natural_language
            ));
        }
        out.push('\n');
    }

    if !report.removed.is_empty() {
        out.push_str("Removed Rules\n");
        for item in &report.removed {
            out.push_str(&format!(
                "  - {} [{}] {}\n",
                item.id, item.rule_type, item.natural_language
            ));
        }
    }

    out
}

fn snapshot(rule: &Rule) -> RuleSnapshot {
    RuleSnapshot {
        id: rule.id.clone(),
        rule_type: rule.rule_type.to_string(),
        category: rule.category.clone(),
        natural_language: rule.natural_language.clone(),
        confidence: rule.confidence,
        source_section: rule.provenance.section.clone(),
    }
}

fn changed_fields(old: &Rule, new: &Rule) -> Vec<String> {
    let mut fields = Vec::new();

    if old.rule_type != new.rule_type {
        fields.push("type".to_string());
    }
    if old.category != new.category {
        fields.push("category".to_string());
    }
    if normalize_ws(&old.natural_language) != normalize_ws(&new.natural_language) {
        fields.push("natural_language".to_string());
    }
    if old.structured != new.structured {
        fields.push("structured".to_string());
    }
    if old.status != new.status {
        fields.push("status".to_string());
    }
    if normalize_ws(&old.provenance.section) != normalize_ws(&new.provenance.section) {
        fields.push("provenance.section".to_string());
    }

    fields
}

fn infer_impact(rule: &Rule) -> Vec<String> {
    let mut impact = Vec::new();
    impact.push(format!("schemas/{}.schema.json", rule.id.to_lowercase()));
    impact.push(format!("tests/{}.test.js", rule.id.to_lowercase()));
    impact.push("checklists/compliance-checklist.md".to_string());
    impact
}

fn normalize_ws(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_core::irr::{ForgeSpec, Provenance, Rule, RuleStatus, RuleType};

    fn spec_with_rules(source: &str, rules: Vec<Rule>) -> ForgeSpec {
        let mut spec = ForgeSpec::new(source, "model");
        spec.rules = rules;
        spec.metadata.source_hash = "sha256:test".to_string();
        spec
    }

    fn rule(id: &str, text: &str) -> Rule {
        Rule {
            id: id.to_string(),
            rule_type: RuleType::Requirement,
            category: "test".to_string(),
            natural_language: text.to_string(),
            structured: serde_json::json!({ "field": "x", "value": 1 }),
            provenance: Provenance {
                document: "doc.md".to_string(),
                section: "Section 1".to_string(),
                page: None,
                line_range: None,
            },
            confidence: 0.9,
            status: RuleStatus::Extracted,
            dependencies: vec![],
            conflicts_with: vec![],
            tags: vec![],
            reviewed_by: None,
            reviewed_at: None,
        }
    }

    #[test]
    fn detects_added_removed_modified() {
        let old = spec_with_rules(
            "old.md",
            vec![rule("R-001", "alpha"), rule("R-002", "beta")],
        );

        let mut changed = rule("R-001", "alpha updated");
        changed.structured = serde_json::json!({ "field": "x", "value": 2 });
        let new = spec_with_rules("new.md", vec![changed, rule("R-003", "gamma")]);

        let report = diff_specs(&old, &new);
        assert_eq!(report.summary.added, 1);
        assert_eq!(report.summary.removed, 1);
        assert_eq!(report.summary.modified, 1);
        assert_eq!(report.summary.unchanged, 0);
    }
}
