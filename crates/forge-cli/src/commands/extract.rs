//! `forge extract` — extract rules from an ingested document using an LLM.

use forge_core::config::ForgeConfig;
use forge_core::irr::RuleStatus;
use forge_core::spec::SpecStore;
use forge_extract::ExtractionPipeline;
use forge_ingest::{Chunker, ChunkerConfig, IngestedDocument};
use forge_provider::create_provider;
use std::path::PathBuf;
use tracing::info;

#[derive(clap::Args)]
pub struct ExtractArgs {
    /// Name of the ingested spec to extract from.
    #[arg(long, default_value = "")]
    pub spec: String,

    /// Override the provider to use (e.g., "primary", "fallback").
    #[arg(long)]
    pub model: Option<String>,

    /// Maximum chunk size in characters.
    #[arg(long, default_value = "6000")]
    pub chunk_size: usize,

    /// Chunk overlap in characters.
    #[arg(long, default_value = "500")]
    pub overlap: usize,
}

pub async fn run(args: ExtractArgs) -> anyhow::Result<()> {
    // Find the .forge directory.
    let forge_dir = find_forge_dir()?;
    let ingested_dir = forge_dir.join("ingested");

    // Determine which spec to extract.
    let spec_name = if args.spec.is_empty() {
        // Auto-detect: find the most recently modified ingested file.
        find_latest_ingested(&ingested_dir)?
    } else {
        args.spec.clone()
    };

    let ingested_path = ingested_dir.join(format!("{}.json", spec_name));
    if !ingested_path.exists() {
        anyhow::bail!(
            "No ingested document found: {}\nRun `forge ingest <file>` first.",
            ingested_path.display()
        );
    }

    // Load the ingested document.
    let json = std::fs::read_to_string(&ingested_path)?;
    let doc: IngestedDocument = serde_json::from_str(&json)?;

    println!("🔍 Extracting rules from: {}", doc.name);
    println!(
        "   {} sections, {} chars",
        doc.sections.len(),
        doc.raw_text.len()
    );

    // Chunk the document.
    let chunker = Chunker::new(ChunkerConfig {
        max_chunk_chars: args.chunk_size,
        overlap_chars: args.overlap,
    });
    let chunks = chunker.chunk(&doc.sections);
    println!("   {} chunks prepared", chunks.len());

    // Load config and create provider.
    let cwd = std::env::current_dir()?;
    let config = ForgeConfig::load_or_default(&cwd)?;

    let provider_name = args.model.as_deref().unwrap_or("primary");
    let provider_config = config.providers.get(provider_name).ok_or_else(|| {
        anyhow::anyhow!(
            "Provider '{}' not found in config. Available: {:?}",
            provider_name,
            config.providers.keys().collect::<Vec<_>>()
        )
    })?;

    let provider = create_provider(provider_config)?;
    let model_info = provider.model_info();
    println!(
        "   Using model: {} ({})",
        model_info.name, model_info.provider
    );
    println!();

    // Run extraction.
    let pipeline = ExtractionPipeline::new(provider.as_ref());
    let spec = pipeline.extract(&doc, &chunks).await?;

    // Save the spec.
    let project_root = forge_dir
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."));
    let store = SpecStore::new(project_root);
    let spec_path = store.save(&spec_name, &spec)?;

    // Print summary.
    let high_conf = spec.count_by_status(RuleStatus::Extracted);
    let high_confidence = spec.rules.iter().filter(|r| r.confidence >= 0.8).count();
    let needs_review = high_conf - high_confidence;

    println!(
        "✓ Extracted {} rules ({} high-confidence, {} need review)",
        spec.rules.len(),
        high_confidence,
        needs_review
    );
    println!();

    // Show a sample of rules.
    for rule in spec.rules.iter().take(5) {
        let conf_bar = if rule.confidence >= 0.9 {
            "██████████"
        } else if rule.confidence >= 0.7 {
            "███████░░░"
        } else {
            "████░░░░░░"
        };
        println!(
            "   {} [{}] {} ({:.0}%)",
            rule.id,
            rule.rule_type,
            truncate(&rule.natural_language, 60),
            rule.confidence * 100.0
        );
        let _ = conf_bar; // suppress unused warning
    }

    if spec.rules.len() > 5 {
        println!("   ... and {} more rules", spec.rules.len() - 5);
    }

    println!();
    println!("   Saved: {}", spec_path.display());
    println!();
    println!("   Next: forge review --spec {}", spec_name);

    info!(
        spec = %spec_name,
        rules = spec.rules.len(),
        "Extraction complete"
    );

    Ok(())
}

/// Find the `.forge` directory by searching upward.
fn find_forge_dir() -> anyhow::Result<PathBuf> {
    let cwd = std::env::current_dir()?;
    let mut dir = cwd.as_path();

    loop {
        let forge_dir = dir.join(".forge");
        if forge_dir.exists() {
            return Ok(forge_dir);
        }
        match dir.parent() {
            Some(parent) => dir = parent,
            None => {
                anyhow::bail!(
                    "No Forge project found (no .forge/ directory).\nRun `forge init` first."
                );
            }
        }
    }
}

/// Find the most recently modified ingested file.
fn find_latest_ingested(dir: &std::path::Path) -> anyhow::Result<String> {
    if !dir.exists() {
        anyhow::bail!("No ingested documents found. Run `forge ingest <file>` first.");
    }

    let mut latest: Option<(String, std::time::SystemTime)> = None;

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            let modified = entry.metadata()?.modified()?;
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();

            if let Some((_, latest_time)) = &latest {
                if modified > *latest_time {
                    latest = Some((name, modified));
                }
            } else {
                latest = Some((name, modified));
            }
        }
    }

    latest.map(|(name, _)| name).ok_or_else(|| {
        anyhow::anyhow!("No ingested documents found. Run `forge ingest <file>` first.")
    })
}

/// Truncate a string for display.
fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..max.saturating_sub(1)])
    }
}
