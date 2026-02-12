//! `forge config` — view and modify configuration.

use forge_core::config::ForgeConfig;

#[derive(clap::Args)]
pub struct ConfigArgs {
    #[command(subcommand)]
    pub action: ConfigAction,
}

#[derive(clap::Subcommand)]
pub enum ConfigAction {
    /// Show current configuration
    Show,
    /// Set a configuration value
    Set {
        /// Configuration key (e.g., "routing.extraction")
        key: String,
        /// Value to set
        value: String,
    },
    /// Show the path to the configuration file
    Path,
}

pub async fn run(args: ConfigArgs) -> anyhow::Result<()> {
    let cwd = std::env::current_dir()?;

    match args.action {
        ConfigAction::Show => {
            let config = ForgeConfig::load_or_default(&cwd)?;
            let yaml = serde_yaml::to_string(&config)?;
            println!("{}", yaml);
        }
        ConfigAction::Set { key, value } => {
            let config_path = ForgeConfig::find_config_file(&cwd).ok_or_else(|| {
                anyhow::anyhow!("No forge.config.yaml found. Run `forge init` first.")
            })?;

            let mut config = ForgeConfig::load(&config_path)?;

            // Simple key-value setting for common paths
            let display_value = value.clone();
            match key.as_str() {
                "output.directory" => config.output.directory = value,
                "output.include_provenance" => {
                    config.output.include_provenance = value.parse()?;
                }
                "routing.extraction" => config.routing.extraction = value,
                "routing.classification" => config.routing.classification = value,
                "routing.ambiguity_resolution" => config.routing.ambiguity_resolution = value,
                _ => {
                    eprintln!("⚠  Unknown config key: {}", key);
                    eprintln!("   Available keys:");
                    eprintln!("     output.directory");
                    eprintln!("     output.include_provenance");
                    eprintln!("     routing.extraction");
                    eprintln!("     routing.classification");
                    eprintln!("     routing.ambiguity_resolution");
                    return Ok(());
                }
            }

            config.save(&config_path)?;
            println!("✅ Set {} = {}", key, display_value);
        }
        ConfigAction::Path => match ForgeConfig::find_config_file(&cwd) {
            Some(path) => println!("{}", path.display()),
            None => {
                eprintln!("No forge.config.yaml found. Run `forge init` first.");
                std::process::exit(1);
            }
        },
    }

    Ok(())
}
