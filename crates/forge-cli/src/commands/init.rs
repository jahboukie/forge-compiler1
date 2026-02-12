//! `forge init` — initialize a new Forge project.

use forge_core::config::ForgeConfig;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct InitArgs {
    /// Directory to initialize (default: current directory)
    #[arg(default_value = ".")]
    pub directory: String,
}

pub async fn run(args: InitArgs) -> anyhow::Result<()> {
    let project_dir = PathBuf::from(&args.directory);
    let forge_dir = project_dir.join(".forge");
    let specs_dir = forge_dir.join("specs");
    let config_path = forge_dir.join("forge.config.yaml");

    if config_path.exists() {
        println!(
            "⚠  Forge project already initialized at {}",
            forge_dir.display()
        );
        return Ok(());
    }

    // Create directories
    std::fs::create_dir_all(&specs_dir)?;

    // Write default config
    let config = ForgeConfig::default();
    config.save(&config_path)?;

    // Write .gitignore for the forge directory
    let gitignore_path = forge_dir.join(".gitignore");
    std::fs::write(
        &gitignore_path,
        "# Ignore compiled output (regenerate with `forge compile`)\n\
         /output/\n\
         \n\
         # Keep specs and config tracked\n\
         !specs/\n\
         !forge.config.yaml\n",
    )?;

    println!("🔥 Forge project initialized at {}", forge_dir.display());
    println!();
    println!("   Created:");
    println!("   ├── .forge/");
    println!("   │   ├── forge.config.yaml");
    println!("   │   ├── specs/");
    println!("   │   └── .gitignore");
    println!();
    println!("   Next steps:");
    println!("   1. Set your API key: export ANTHROPIC_API_KEY=your-key");
    println!("   2. Ingest a spec:    forge ingest document.md");
    println!("   3. Extract rules:    forge extract");
    println!("   4. Review rules:     forge review");
    println!("   5. Compile output:   forge compile --target json-schema");

    Ok(())
}
