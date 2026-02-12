//! Core types for ingested documents.

use forge_core::error::ForgeResult;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

/// A parsed, structured document ready for chunking and extraction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestedDocument {
    /// Display name of the document.
    pub name: String,
    /// Original file path.
    pub source_path: String,
    /// SHA-256 hash of the raw file contents.
    pub content_hash: String,
    /// Structured sections extracted from the document.
    pub sections: Vec<Section>,
    /// The complete raw text of the document.
    pub raw_text: String,
}

/// A single section of a document (e.g., one article, one heading block).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Section {
    /// Section title (from heading), if present.
    pub title: Option<String>,
    /// The text content of this section (excluding the heading itself).
    pub content: String,
    /// Heading depth (1 = top-level, 2 = sub-heading, etc.). 0 for untitled.
    pub level: u32,
    /// Page number, if applicable (e.g., from PDF).
    pub page: Option<u32>,
    /// Line range in the source file (1-indexed, inclusive).
    pub line_range: (usize, usize),
}

/// Trait for document format parsers.
pub trait Parser {
    /// Parse a file at the given path into an `IngestedDocument`.
    fn parse(&self, path: &Path) -> ForgeResult<IngestedDocument>;
}

/// Compute the SHA-256 hash of file contents.
pub fn compute_hash(content: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content);
    format!("sha256:{:x}", hasher.finalize())
}
