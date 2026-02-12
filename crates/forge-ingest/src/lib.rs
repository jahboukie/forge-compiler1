//! Document ingestion and text chunking for Forge.
//!
//! This crate handles parsing documents (Markdown, plain text, PDF)
//! and splitting them into semantic chunks for LLM extraction.

pub mod chunker;
pub mod document;
pub mod markdown;
pub mod plaintext;

pub use chunker::{Chunk, Chunker, ChunkerConfig};
pub use document::{IngestedDocument, Parser, Section};
pub use markdown::MarkdownParser;
pub use plaintext::PlainTextParser;

use forge_core::error::{ForgeError, ForgeResult};
use std::path::Path;

/// Auto-detect document format and parse.
///
/// Detects format by file extension:
/// - `.md`, `.markdown` → Markdown parser
/// - `.txt`, anything else → Plain text parser
pub fn ingest_file(path: &Path) -> ForgeResult<IngestedDocument> {
    if !path.exists() {
        return Err(ForgeError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("File not found: {}", path.display()),
        )));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "md" | "markdown" => {
            let parser = MarkdownParser;
            parser.parse(path)
        }
        _ => {
            let parser = PlainTextParser;
            parser.parse(path)
        }
    }
}
