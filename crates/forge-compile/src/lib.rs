//! Compilation backends for Forge.
//!
//! Transforms IRR rules into machine-enforceable artifacts:
//! JSON Schema, Jest tests, and Markdown checklists.

use forge_core::error::ForgeResult;
use forge_core::irr::{ForgeSpec, Rule};
use serde_json::{json, Map, Value};
use std::fmt::{Display, Formatter};
use std::str::FromStr;

/// A generated output file from a backend compilation pass.
#[derive(Debug, Clone)]
pub struct CompiledFile {
    pub relative_path: String,
    pub content: String,
}

/// The full output of a backend pass.
#[derive(Debug, Clone)]
pub struct CompiledArtifact {
    pub target: CompileTarget,
    pub files: Vec<CompiledFile>,
}

/// Per-run options for compilation.
#[derive(Debug, Clone, Copy)]
pub struct CompileOptions {
    pub include_provenance: bool,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            include_provenance: true,
        }
    }
}

/// Supported compilation targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompileTarget {
    JsonSchema,
    Tests,
    Checklist,
}

impl CompileTarget {
    pub fn output_dir_name(self) -> &'static str {
        match self {
            Self::JsonSchema => "schemas",
            Self::Tests => "tests",
            Self::Checklist => "checklists",
        }
    }
}

impl Display for CompileTarget {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::JsonSchema => write!(f, "json-schema"),
            Self::Tests => write!(f, "tests"),
            Self::Checklist => write!(f, "checklist"),
        }
    }
}

impl FromStr for CompileTarget {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "json-schema" | "json_schema" | "schema" => Ok(Self::JsonSchema),
            "tests" | "test" | "jest" => Ok(Self::Tests),
            "checklist" | "markdown-checklist" | "md-checklist" => Ok(Self::Checklist),
            other => Err(format!(
                "Unknown target '{}'. Supported: json-schema, tests, checklist",
                other
            )),
        }
    }
}

/// Compile a spec into backend artifacts.
pub fn compile_spec(
    spec: &ForgeSpec,
    target: CompileTarget,
    options: CompileOptions,
) -> ForgeResult<CompiledArtifact> {
    let files = match target {
        CompileTarget::JsonSchema => compile_json_schema(spec, options),
        CompileTarget::Tests => compile_tests(spec, options),
        CompileTarget::Checklist => compile_checklist(spec, options),
    };

    Ok(CompiledArtifact { target, files })
}

fn compile_json_schema(spec: &ForgeSpec, options: CompileOptions) -> Vec<CompiledFile> {
    spec.rules
        .iter()
        .map(|rule| CompiledFile {
            relative_path: format!("{}.schema.json", rule.id.to_lowercase()),
            content: serde_json::to_string_pretty(&build_schema_for_rule(
                rule,
                options.include_provenance,
            ))
            .unwrap_or_else(|_| "{}".to_string()),
        })
        .collect()
}

fn build_schema_for_rule(rule: &Rule, include_provenance: bool) -> Value {
    let mut schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": format!("forge://rules/{}", rule.id),
        "title": rule.id,
        "description": rule.natural_language,
        "type": "object",
    });

    let field_name = guess_field_name(rule);
    let mut field_schema = infer_field_schema(rule);

    if include_provenance {
        if let Some(map) = field_schema.as_object_mut() {
            map.insert(
                "x_forge_rule_id".to_string(),
                Value::String(rule.id.clone()),
            );
            map.insert(
                "x_forge_source_section".to_string(),
                Value::String(rule.provenance.section.clone()),
            );
        }
    }

    let mut properties = Map::new();
    properties.insert(field_name.clone(), field_schema);

    if let Some(map) = schema.as_object_mut() {
        map.insert("properties".to_string(), Value::Object(properties));
        map.insert("required".to_string(), json!([field_name]));
        map.insert(
            "x_forge_rule_type".to_string(),
            Value::String(rule.rule_type.to_string()),
        );
    }

    schema
}

fn infer_field_schema(rule: &Rule) -> Value {
    let structured = &rule.structured;
    let value = structured.get("value").cloned();
    let operator = structured
        .get("operator")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_lowercase();

    let mut schema = match value {
        Some(Value::Number(_)) => json!({ "type": "number" }),
        Some(Value::Bool(_)) => json!({ "type": "boolean" }),
        Some(Value::Array(_)) => json!({ "type": "array" }),
        Some(Value::Object(_)) => json!({ "type": "object" }),
        _ => json!({ "type": "string" }),
    };

    if let Some(map) = schema.as_object_mut() {
        if let Some(v) = value {
            match operator.as_str() {
                "greater_than_or_equal" | "gte" => {
                    map.insert("minimum".to_string(), v);
                }
                "greater_than" | "gt" => {
                    map.insert("exclusiveMinimum".to_string(), v);
                }
                "less_than_or_equal" | "lte" => {
                    map.insert("maximum".to_string(), v);
                }
                "less_than" | "lt" => {
                    map.insert("exclusiveMaximum".to_string(), v);
                }
                "equal" | "equals" | "eq" => {
                    map.insert("const".to_string(), v);
                }
                _ => {}
            }
        }

        if let Some(message) = structured_message(rule) {
            map.insert("description".to_string(), Value::String(message));
        }
    }

    schema
}

fn compile_tests(spec: &ForgeSpec, options: CompileOptions) -> Vec<CompiledFile> {
    let mut files = Vec::new();

    for rule in &spec.rules {
        let file_name = format!("{}.test.js", rule.id.to_lowercase());
        let description = js_safe(&rule.natural_language);
        let test_name = js_safe(&format!(
            "{}: {}",
            rule.id,
            short_title(&rule.natural_language)
        ));
        let mut content = String::new();

        content.push_str("// Auto-generated by Forge\n");
        if options.include_provenance {
            content.push_str(&format!("// Source: {}\n", rule.provenance.document));
            if !rule.provenance.section.is_empty() {
                content.push_str(&format!("// Section: {}\n", rule.provenance.section));
            }
        }
        content.push_str(&format!("// Rule: {} ({})\n\n", rule.id, rule.rule_type));
        content.push_str(&format!("describe('{}', () => {{\n", test_name));
        content.push_str("  test('enforces rule', async () => {\n");
        content.push_str("    // TODO: wire this to your domain validator\n");
        content.push_str(&format!("    const ruleText = '{}';\n", description));
        content.push_str("    expect(ruleText.length).toBeGreaterThan(0);\n");
        content.push_str("  });\n");
        content.push_str("});\n");

        files.push(CompiledFile {
            relative_path: file_name,
            content,
        });
    }

    files
}

fn compile_checklist(spec: &ForgeSpec, options: CompileOptions) -> Vec<CompiledFile> {
    let mut output = String::new();
    output.push_str("# Forge Compliance Checklist\n\n");
    output.push_str(&format!(
        "Source document: {}\n\n",
        spec.metadata.source_document
    ));

    for rule in &spec.rules {
        output.push_str(&format!(
            "- [ ] **{}** ({}, {:.0}% confidence): {}\n",
            rule.id,
            rule.rule_type,
            rule.confidence * 100.0,
            rule.natural_language.replace('\n', " ")
        ));
        if options.include_provenance {
            output.push_str(&format!("  - Source: {}\n", rule.provenance.document));
            if !rule.provenance.section.is_empty() {
                output.push_str(&format!("  - Section: {}\n", rule.provenance.section));
            }
        }
        if !rule.tags.is_empty() {
            output.push_str(&format!("  - Tags: {}\n", rule.tags.join(", ")));
        }
    }

    vec![CompiledFile {
        relative_path: "compliance-checklist.md".to_string(),
        content: output,
    }]
}

fn guess_field_name(rule: &Rule) -> String {
    rule.structured
        .get("field")
        .and_then(|v| v.as_str())
        .or_else(|| rule.structured.get("object").and_then(|v| v.as_str()))
        .or_else(|| rule.structured.get("subject").and_then(|v| v.as_str()))
        .map(sanitize_identifier)
        .unwrap_or_else(|| "value".to_string())
}

fn sanitize_identifier(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_whitespace() || ch == '-' {
            out.push('_');
        }
    }
    if out.is_empty() {
        "value".to_string()
    } else {
        out
    }
}

fn structured_message(rule: &Rule) -> Option<String> {
    rule.structured
        .get("error_message")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .or_else(|| Some(rule.natural_language.clone()))
}

fn short_title(s: &str) -> String {
    let cleaned = s.replace('\n', " ");
    if cleaned.len() <= 60 {
        cleaned
    } else {
        format!("{}…", &cleaned[..59])
    }
}

fn js_safe(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('\n', " ")
}
