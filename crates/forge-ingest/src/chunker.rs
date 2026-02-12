//! Section-aware text chunker for LLM extraction.
//!
//! Groups small sections together and splits large sections with overlap,
//! respecting section boundaries when possible.

use crate::document::Section;
use serde::{Deserialize, Serialize};

/// A chunk of text ready for LLM extraction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chunk {
    /// The text content of this chunk.
    pub text: String,
    /// Section titles that contributed to this chunk.
    pub source_sections: Vec<String>,
    /// Indices into the original sections array.
    pub section_indices: Vec<usize>,
}

/// Configuration for the chunker.
#[derive(Debug, Clone)]
pub struct ChunkerConfig {
    /// Maximum characters per chunk (default: 6000).
    pub max_chunk_chars: usize,
    /// Overlap characters when splitting large sections (default: 500).
    pub overlap_chars: usize,
}

impl Default for ChunkerConfig {
    fn default() -> Self {
        Self {
            max_chunk_chars: 6000,
            overlap_chars: 500,
        }
    }
}

/// Splits sections into appropriately-sized chunks for LLM processing.
pub struct Chunker {
    config: ChunkerConfig,
}

impl Chunker {
    pub fn new(config: ChunkerConfig) -> Self {
        Self { config }
    }

    pub fn with_defaults() -> Self {
        Self::new(ChunkerConfig::default())
    }

    /// Chunk sections into LLM-sized pieces.
    ///
    /// Strategy:
    /// 1. Small adjacent sections are grouped together up to `max_chunk_chars`.
    /// 2. Large sections are split with `overlap_chars` overlap.
    pub fn chunk(&self, sections: &[Section]) -> Vec<Chunk> {
        let mut chunks: Vec<Chunk> = Vec::new();
        let mut current_text = String::new();
        let mut current_sections: Vec<String> = Vec::new();
        let mut current_indices: Vec<usize> = Vec::new();

        for (i, section) in sections.iter().enumerate() {
            let section_text = format_section(section);

            // If this single section is larger than max, split it.
            if section_text.len() > self.config.max_chunk_chars {
                // First, flush any accumulated content.
                if !current_text.is_empty() {
                    chunks.push(Chunk {
                        text: current_text.trim().to_string(),
                        source_sections: current_sections.clone(),
                        section_indices: current_indices.clone(),
                    });
                    current_text.clear();
                    current_sections.clear();
                    current_indices.clear();
                }

                // Split the large section with overlap.
                let sub_chunks = self.split_large_text(&section_text, section.title.as_deref(), i);
                chunks.extend(sub_chunks);
                continue;
            }

            // If adding this section would exceed the limit, flush first.
            if !current_text.is_empty()
                && current_text.len() + section_text.len() > self.config.max_chunk_chars
            {
                chunks.push(Chunk {
                    text: current_text.trim().to_string(),
                    source_sections: current_sections.clone(),
                    section_indices: current_indices.clone(),
                });
                current_text.clear();
                current_sections.clear();
                current_indices.clear();
            }

            // Accumulate.
            if !current_text.is_empty() {
                current_text.push_str("\n\n");
            }
            current_text.push_str(&section_text);
            if let Some(title) = &section.title {
                current_sections.push(title.clone());
            }
            current_indices.push(i);
        }

        // Flush remaining.
        if !current_text.is_empty() {
            chunks.push(Chunk {
                text: current_text.trim().to_string(),
                source_sections: current_sections,
                section_indices: current_indices,
            });
        }

        chunks
    }

    /// Split a large text into overlapping chunks, preferring sentence boundaries.
    fn split_large_text(&self, text: &str, title: Option<&str>, section_idx: usize) -> Vec<Chunk> {
        let mut chunks = Vec::new();
        let mut start = 0;

        while start < text.len() {
            let end = (start + self.config.max_chunk_chars).min(text.len());

            // Try to find a sentence boundary near the end.
            let actual_end = if end < text.len() {
                find_sentence_boundary(text, end).unwrap_or(end)
            } else {
                end
            };

            let chunk_text = text[start..actual_end].trim().to_string();
            if !chunk_text.is_empty() {
                chunks.push(Chunk {
                    text: chunk_text,
                    source_sections: title.map(|t| vec![t.to_string()]).unwrap_or_default(),
                    section_indices: vec![section_idx],
                });
            }

            // Advance with overlap.
            if actual_end >= text.len() {
                break;
            }
            start = actual_end.saturating_sub(self.config.overlap_chars);
        }

        chunks
    }
}

/// Format a section as text for inclusion in a chunk.
fn format_section(section: &Section) -> String {
    let mut text = String::new();
    if let Some(title) = &section.title {
        text.push_str(title);
        text.push_str("\n\n");
    }
    text.push_str(&section.content);
    text
}

/// Find a sentence boundary (period, question mark, exclamation) near the target position.
/// Looks backwards from `target` to find the last sentence end.
fn find_sentence_boundary(text: &str, target: usize) -> Option<usize> {
    let search_start = target.saturating_sub(200);
    let region = &text[search_start..target];

    // Find the last sentence-ending punctuation followed by whitespace.
    for (i, ch) in region.char_indices().rev() {
        if (ch == '.' || ch == '?' || ch == '!') && search_start + i + 1 < text.len() {
            let next_char = text.as_bytes().get(search_start + i + 1);
            if matches!(next_char, Some(b' ') | Some(b'\n') | Some(b'\r')) {
                return Some(search_start + i + 1);
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_section(title: Option<&str>, content: &str) -> Section {
        Section {
            title: title.map(String::from),
            content: content.to_string(),
            level: 1,
            page: None,
            line_range: (1, 1),
        }
    }

    #[test]
    fn test_chunker_groups_small_sections() {
        let sections = vec![
            make_section(Some("A"), "Short A."),
            make_section(Some("B"), "Short B."),
            make_section(Some("C"), "Short C."),
        ];

        let chunker = Chunker::with_defaults();
        let chunks = chunker.chunk(&sections);

        // All three small sections should be grouped into one chunk.
        assert_eq!(chunks.len(), 1);
        assert!(chunks[0].text.contains("Short A"));
        assert!(chunks[0].text.contains("Short B"));
        assert!(chunks[0].text.contains("Short C"));
        assert_eq!(chunks[0].section_indices, vec![0, 1, 2]);
    }

    #[test]
    fn test_chunker_respects_max_size() {
        let long_text = "x".repeat(4000);
        let sections = vec![
            make_section(Some("First"), &long_text),
            make_section(Some("Second"), &long_text),
        ];

        let config = ChunkerConfig {
            max_chunk_chars: 5000,
            overlap_chars: 500,
        };
        let chunker = Chunker::new(config);
        let chunks = chunker.chunk(&sections);

        // Each section is 4000+ chars, so they can't fit together in 5000.
        assert_eq!(chunks.len(), 2);
    }

    #[test]
    fn test_chunker_splits_large_section() {
        let large_text = "This is a sentence. ".repeat(500); // ~10,000 chars
        let sections = vec![make_section(Some("Huge"), &large_text)];

        let config = ChunkerConfig {
            max_chunk_chars: 3000,
            overlap_chars: 300,
        };
        let chunker = Chunker::new(config);
        let chunks = chunker.chunk(&sections);

        // Should split into multiple chunks.
        assert!(chunks.len() > 1);
        // Each chunk should be under the limit (with some tolerance for sentence boundaries).
        for chunk in &chunks {
            assert!(chunk.text.len() <= 3200); // small tolerance
        }
    }

    #[test]
    fn test_chunker_empty_sections() {
        let sections: Vec<Section> = Vec::new();
        let chunker = Chunker::with_defaults();
        let chunks = chunker.chunk(&sections);
        assert!(chunks.is_empty());
    }
}
