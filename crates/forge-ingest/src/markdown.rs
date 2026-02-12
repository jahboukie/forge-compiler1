//! Markdown document parser using pulldown-cmark.

use crate::document::{compute_hash, IngestedDocument, Parser, Section};
use forge_core::error::ForgeResult;
use pulldown_cmark::{Event, HeadingLevel, Tag, TagEnd};
use std::path::Path;

/// Parses Markdown documents by splitting on headings.
pub struct MarkdownParser;

impl Parser for MarkdownParser {
    fn parse(&self, path: &Path) -> ForgeResult<IngestedDocument> {
        let raw_text = std::fs::read_to_string(path)?;
        let content_hash = compute_hash(raw_text.as_bytes());
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        let sections = parse_markdown_sections(&raw_text);

        Ok(IngestedDocument {
            name,
            source_path: path.display().to_string(),
            content_hash,
            sections,
            raw_text,
        })
    }
}

/// Walk the Markdown AST and split into sections at heading boundaries.
fn parse_markdown_sections(text: &str) -> Vec<Section> {
    let lines: Vec<&str> = text.lines().collect();
    let total_lines = lines.len();
    let mut sections: Vec<Section> = Vec::new();

    // Track current heading info
    let mut current_title: Option<String> = None;
    let mut current_level: u32 = 0;
    let mut current_content = String::new();
    let mut section_start_line: usize = 1;
    let mut in_heading = false;
    let mut heading_text = String::new();

    // We need to map byte offsets to line numbers.
    // Build a lookup: byte offset -> line number.
    let line_starts: Vec<usize> = {
        let mut starts = vec![0usize];
        for (i, ch) in text.char_indices() {
            if ch == '\n' {
                starts.push(i + 1);
            }
        }
        starts
    };

    let offset_to_line = |offset: usize| -> usize {
        match line_starts.binary_search(&offset) {
            Ok(idx) => idx + 1,
            Err(idx) => idx, // idx is the insertion point, which is the 1-indexed line
        }
    };

    let parser = pulldown_cmark::Parser::new(text).into_offset_iter();

    for (event, range) in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                // Flush the previous section.
                if current_title.is_some() || !current_content.trim().is_empty() {
                    let end_line = if range.start > 0 {
                        offset_to_line(range.start.saturating_sub(1)).max(section_start_line)
                    } else {
                        section_start_line
                    };
                    sections.push(Section {
                        title: current_title.take(),
                        content: current_content.trim().to_string(),
                        level: current_level,
                        page: None,
                        line_range: (section_start_line, end_line),
                    });
                    current_content.clear();
                }

                in_heading = true;
                heading_text.clear();
                current_level = heading_level_to_u32(level);
                section_start_line = offset_to_line(range.start);
            }
            Event::End(TagEnd::Heading(_)) => {
                in_heading = false;
                current_title = Some(heading_text.trim().to_string());
                heading_text.clear();
            }
            Event::Text(text_content) => {
                if in_heading {
                    heading_text.push_str(&text_content);
                } else {
                    current_content.push_str(&text_content);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if in_heading {
                    heading_text.push(' ');
                } else {
                    current_content.push('\n');
                }
            }
            Event::Code(code) => {
                if in_heading {
                    heading_text.push('`');
                    heading_text.push_str(&code);
                    heading_text.push('`');
                } else {
                    current_content.push('`');
                    current_content.push_str(&code);
                    current_content.push('`');
                }
            }
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                if !in_heading {
                    current_content.push_str("\n\n");
                }
            }
            Event::Start(Tag::Item) => {
                current_content.push_str("- ");
            }
            Event::End(TagEnd::Item) => {
                current_content.push('\n');
            }
            Event::Start(Tag::BlockQuote(_)) => {
                current_content.push_str("> ");
            }
            Event::Rule => {
                // Horizontal rules — treat as visual separator, don't create section
            }
            _ => {}
        }
    }

    // Flush the last section.
    if current_title.is_some() || !current_content.trim().is_empty() {
        sections.push(Section {
            title: current_title.take(),
            content: current_content.trim().to_string(),
            level: current_level,
            page: None,
            line_range: (section_start_line, total_lines),
        });
    }

    sections
}

fn heading_level_to_u32(level: HeadingLevel) -> u32 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_markdown_parse_headings() {
        let md = "\
# Title

Intro text.

## Section A

Content of section A.

## Section B

Content of section B.

### Sub-section B.1

Nested content.
";
        let sections = parse_markdown_sections(md);

        assert_eq!(sections.len(), 4);

        assert_eq!(sections[0].title.as_deref(), Some("Title"));
        assert_eq!(sections[0].level, 1);
        assert!(sections[0].content.contains("Intro text"));

        assert_eq!(sections[1].title.as_deref(), Some("Section A"));
        assert_eq!(sections[1].level, 2);
        assert!(sections[1].content.contains("Content of section A"));

        assert_eq!(sections[2].title.as_deref(), Some("Section B"));
        assert_eq!(sections[2].level, 2);
        assert!(sections[2].content.contains("Content of section B"));

        assert_eq!(sections[3].title.as_deref(), Some("Sub-section B.1"));
        assert_eq!(sections[3].level, 3);
        assert!(sections[3].content.contains("Nested content"));
    }

    #[test]
    fn test_markdown_parse_eu_ai_act_structure() {
        // Simulate the structure of the EU AI Act demo
        let md = "\
# EU AI Act — Selected Articles

> Source: EU Regulation

---

## Article 4 — AI Literacy

Providers shall ensure AI literacy.

---

## Article 5 — Prohibited AI Practices

### 5(1) The following AI practices shall be prohibited:

**(a)** Subliminal techniques are prohibited.

**(b)** Exploitation of vulnerabilities is prohibited.
";
        let sections = parse_markdown_sections(md);

        // Should have: Title, Article 4, Article 5, 5(1)
        assert!(sections.len() >= 3);
        assert_eq!(
            sections[0].title.as_deref(),
            Some("EU AI Act — Selected Articles")
        );
        assert_eq!(
            sections[1].title.as_deref(),
            Some("Article 4 — AI Literacy")
        );
        assert_eq!(
            sections[2].title.as_deref(),
            Some("Article 5 — Prohibited AI Practices")
        );
    }

    #[test]
    fn test_markdown_empty_document() {
        let sections = parse_markdown_sections("");
        assert!(sections.is_empty());
    }

    #[test]
    fn test_markdown_no_headings() {
        let md = "Just some plain text without any headings.\n\nAnother paragraph.";
        let sections = parse_markdown_sections(md);

        assert_eq!(sections.len(), 1);
        assert!(sections[0].title.is_none());
        assert!(sections[0].content.contains("Just some plain text"));
    }
}
