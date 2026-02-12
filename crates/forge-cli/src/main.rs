mod commands;

use clap::Parser;
use tracing_subscriber::EnvFilter;

/// Forge — AI-Powered Specification Compiler
///
/// Compile natural-language specifications into machine-enforceable artifacts.
/// Treat your specifications as source code.
#[derive(Parser)]
#[command(name = "forge", version, about, long_about = None)]
#[command(propagate_version = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Path to forge.config.yaml (default: auto-discover)
    #[arg(long, global = true)]
    config: Option<String>,

    /// Enable verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Suppress all output except errors
    #[arg(short, long, global = true)]
    quiet: bool,
}

#[derive(clap::Subcommand)]
enum Commands {
    /// Initialize a new Forge project
    Init(commands::init::InitArgs),
    /// View or modify configuration
    Config(commands::config::ConfigArgs),
    /// Parse and chunk a document
    Ingest(commands::ingest::IngestArgs),
    /// Extract rules from an ingested document using an LLM
    Extract(commands::extract::ExtractArgs),
    /// Compile extracted rules into machine-enforceable artifacts
    Compile(commands::compile::CompileArgs),
    /// Compare two spec versions and show semantic rule changes
    Diff(commands::diff::DiffArgs),
    /// Review extracted rules and approve/reject them
    Review(commands::review::ReviewArgs),
    /// Show project status
    Status,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // Set up tracing based on verbosity
    let filter = if cli.quiet {
        "error"
    } else if cli.verbose {
        "debug"
    } else {
        "info"
    };

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(filter)),
        )
        .with_target(false)
        .init();

    match cli.command {
        Commands::Init(args) => commands::init::run(args).await?,
        Commands::Config(args) => commands::config::run(args).await?,
        Commands::Ingest(args) => commands::ingest::run(args).await?,
        Commands::Extract(args) => commands::extract::run(args).await?,
        Commands::Compile(args) => commands::compile::run(args).await?,
        Commands::Diff(args) => commands::diff::run(args).await?,
        Commands::Review(args) => commands::review::run(args).await?,
        Commands::Status => commands::status::run().await?,
    }

    Ok(())
}
