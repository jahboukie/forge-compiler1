//! Rule extraction pipeline for Forge.
//!
//! Orchestrates the LLM-powered extraction of atomic rules from
//! ingested document chunks, producing IRR-formatted output.

pub mod dedup;
pub mod extractor;
pub mod normalize;
pub mod prompts;

pub use dedup::dedup_rules;
pub use extractor::ExtractionPipeline;
pub use normalize::normalize_rule;
