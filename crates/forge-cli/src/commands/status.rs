//! `forge status` — show project status.

use forge_core::config::ForgeConfig;
use forge_core::irr::RuleStatus;
use forge_core::spec::SpecStore;

pub async fn run() -> anyhow::Result<()> {
    let cwd = std::env::current_dir()?;

    // Find project root
    let config_path = ForgeConfig::find_config_file(&cwd);
    let project_root = match &config_path {
        Some(p) => p
            .parent()
            .and_then(|p| p.parent())
            .unwrap_or(&cwd)
            .to_path_buf(),
        None => {
            eprintln!("Not in a Forge project. Run `forge init` first.");
            std::process::exit(1);
        }
    };

    let config = ForgeConfig::load_or_default(&project_root)?;
    let store = SpecStore::new(&project_root);
    let spec_names = store.list()?;

    println!("🔥 Forge Project Status");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("   Root: {}", project_root.display());
    println!("   Specs: {}", spec_names.len());
    println!();

    if spec_names.is_empty() {
        println!("   No specifications ingested yet.");
        println!("   Run `forge ingest <document>` to get started.");
    } else {
        for name in &spec_names {
            if let Ok(spec) = store.load(name) {
                let total = spec.rules.len();
                let extracted = spec.count_by_status(RuleStatus::Extracted);
                let approved = spec.count_by_status(RuleStatus::Approved);
                let rejected = spec.count_by_status(RuleStatus::Rejected);
                let needs_review = spec.rules_needing_review().len();

                println!("   📄 {}", name);
                println!("      Source: {}", spec.metadata.source_document);
                println!("      Rules:  {} total", total);
                println!(
                    "      Status: {} extracted, {} approved, {} rejected",
                    extracted, approved, rejected
                );
                if needs_review > 0 {
                    println!("      ⚡ {} rules need review", needs_review);
                }
                println!();
            }
        }
    }

    // Provider info
    println!("   Providers:");
    for (name, provider) in &config.providers {
        println!(
            "      {} → {} ({})",
            name, provider.model, provider.provider_type
        );
    }

    Ok(())
}
