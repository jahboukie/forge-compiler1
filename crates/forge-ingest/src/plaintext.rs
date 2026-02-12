//! Plain text document parser.
//!
//! Splits on double-blank-lines or lines that look like headings
//! (ALL CAPS lines, numbered sections like "1.", "Section 2", etc.).

use crate::document::{compute_hash, IngestedDocument, Parser, Section};
use forge_core::error::ForgeResult;
use std::path::Path;

/// Parses plain text documents by detecting section boundaries.
pub struct PlainTextParser;

impl Parser for PlainTextParser {
    fn parse(&self, path: &Path) -> ForgeResult<IngestedDocument> {
        let raw_text = std::fs::read_to_string(path)?;
        let content_hash = compute_hash(raw_text.as_bytes());
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();

        let sections = parse_plaintext_sections(&raw_text);

        Ok(IngestedDocument {
            name,
            source_path: path.display().to_string(),
            content_hash,
            sections,
            raw_text,
        })
    }
}

/// Split plain text into sections based on structural cues.
fn parse_plaintext_sections(text: &str) -> Vec<Section> {
    if text.trim().is_empty() {
        return Vec::new();
    }

    let lines: Vec<&str> = text.lines().collect();
    let mut sections: Vec<Section> = Vec::new();
    let mut current_title: Option<String> = None;
    let mut current_lines: Vec<&str> = Vec::new();
    let mut section_start: usize = 1;

    for (i, line) in lines.iter().enumerate() {
        let line_num = i + 1;

        // Check if this line looks like a section heading.
        // Heuristic: It's a heading if matches the pattern AND (it's the first line OR follows a blank line).
        let conversion_is_likely_heading =
            is_heading_line(line) && (i == 0 || lines[i - 1].trim().is_empty());
        if conversion_is_likely_heading {
            // Flush previous section.
            let content = current_lines.join("\n").trim().to_string();
            if !content.is_empty() || current_title.is_some() {
                sections.push(Section {
                    title: current_title.take(),
                    content,
                    level: 1,
                    page: None,
                    line_range: (section_start, line_num.saturating_sub(1).max(section_start)),
                });
            }
            current_lines.clear();
            current_title = Some(line.trim().to_string());
            section_start = line_num;
            continue;
        }

        // Check for double-blank-line boundary: if we see two consecutive empty lines.
        if line.trim().is_empty() && i > 0 && lines[i - 1].trim().is_empty() {
            let content = current_lines.join("\n").trim().to_string();
            if !content.is_empty() || current_title.is_some() {
                sections.push(Section {
                    title: current_title.take(),
                    content,
                    level: 1,
                    page: None,
                    line_range: (section_start, line_num.saturating_sub(1).max(section_start)),
                });
                current_lines.clear();
                section_start = line_num + 1;
            }
            continue;
        }

        current_lines.push(line);
    }

    // Flush remaining content.
    let content = current_lines.join("\n").trim().to_string();
    if !content.is_empty() || current_title.is_some() {
        sections.push(Section {
            title: current_title.take(),
            content,
            level: 1,
            page: None,
            line_range: (section_start, lines.len()),
        });
    }

    // If no section boundaries were found, return the whole document as one section.
    if sections.is_empty() && !text.trim().is_empty() {
        sections.push(Section {
            title: None,
            content: text.trim().to_string(),
            level: 0,
            page: None,
            line_range: (1, lines.len()),
        });
    }

    sections
}

/// Heuristic: does this line look like a section heading?
fn is_heading_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.len() < 3 {
        return false;
    }

    // ALL CAPS lines (with at least 3 word characters)
    let alpha_chars: Vec<char> = trimmed.chars().filter(|c| c.is_alphabetic()).collect();
    if alpha_chars.len() >= 3 && alpha_chars.iter().all(|c| c.is_uppercase()) {
        return true;
    }

    // Numbered sections: "1.", "1.1", "Section 1", "Article 5"
    if trimmed.starts_with("Section ") || trimmed.starts_with("SECTION ") {
        return true;
    }
    if trimmed.starts_with("Article ") || trimmed.starts_with("ARTICLE ") {
        return true;
    }
    if trimmed.starts_with("Chapter ") || trimmed.starts_with("CHAPTER ") {
        return true;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plaintext_double_blank_split() {
        let text =
            "First section content.\nMore text.\n\n\nSecond section content.\nMore text here.\n";
        let sections = parse_plaintext_sections(text);

        assert_eq!(sections.len(), 2);
        assert!(sections[0].content.contains("First section"));
        assert!(sections[1].content.contains("Second section"));
    }

    #[test]
    fn test_plaintext_allcaps_heading() {
        let text = "INTRODUCTION\nThis is the intro.\n\nBACKGROUND\nSome background info.\n";
        let sections = parse_plaintext_sections(text);

        assert!(sections.len() >= 2);
        assert_eq!(sections[0].title.as_deref(), Some("INTRODUCTION"));
        assert_eq!(sections[1].title.as_deref(), Some("BACKGROUND"));
    }

    #[test]
    fn test_plaintext_section_keyword() {
        let text = "Section 1\nFirst part.\n\nSection 2\nSecond part.\n";
        let sections = parse_plaintext_sections(text);

        assert!(sections.len() >= 2);
    }

    #[test]
    fn test_plaintext_no_boundaries() {
        let text = "Just a plain paragraph of text with no structure at all.";
        let sections = parse_plaintext_sections(text);

        assert_eq!(sections.len(), 1);
        assert!(sections[0].title.is_none());
    }

    #[test]
    fn test_plaintext_empty() {
        let sections = parse_plaintext_sections("");
        assert!(sections.is_empty());
    }
}
