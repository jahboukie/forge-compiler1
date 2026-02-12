//! `forge ingest <file>` — parse and chunk a document.

use forge_ingest::ingest_file;
use std::path::PathBuf;
use tracing::info;

#[derive(clap::Args)]
pub struct IngestArgs {
    /// Path to the document to ingest.
    pub file: String,

    /// Name for the spec (default: derived from filename).
    #[arg(long)]
    pub name: Option<String>,
}

pub async fn run(args: IngestArgs) -> anyhow::Result<()> {
    let path = PathBuf::from(&args.file);

    // Determine spec name.
    let spec_name = args.name.unwrap_or_else(|| {
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("spec")
            .to_string()
    });

    println!("📄 Ingesting: {}", path.display());

    // Parse the document.
    let doc = ingest_file(&path)?;

    info!(
        name = %doc.name,
        sections = doc.sections.len(),
        hash = %doc.content_hash,
        "Document parsed"
    );

    // Save the ingested document for the extract step.
    let forge_dir = find_forge_dir()?;
    let ingested_dir = forge_dir.join("ingested");
    std::fs::create_dir_all(&ingested_dir)?;

    let ingested_path = ingested_dir.join(format!("{}.json", spec_name));
    let json = serde_json::to_string_pretty(&doc)?;
    std::fs::write(&ingested_path, json)?;

    // Print summary.
    println!("✓ Parsed {} sections", doc.sections.len());
    println!();

    for (i, section) in doc.sections.iter().enumerate() {
        let title = section.title.as_deref().unwrap_or("[untitled]");
        let chars = section.content.len();
        println!(
            "   {}. {} ({} chars, lines {}-{})",
            i + 1,
            title,
            chars,
            section.line_range.0,
            section.line_range.1,
        );
    }

    println!();
    println!("   Hash: {}", doc.content_hash);
    println!("   Saved: {}", ingested_path.display());
    println!();
    println!("   Next: forge extract --spec {}", spec_name);

    Ok(())
}

/// Find the `.forge` directory by searching upward from the current directory.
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
                // No .forge found — create one in the current directory.
                let forge_dir = cwd.join(".forge");
                std::fs::create_dir_all(&forge_dir)?;
                return Ok(forge_dir);
            }
        }
    }
}
