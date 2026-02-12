//! `forge compile` — compile IRR specs into artifacts.

use forge_compile::{compile_spec, CompileOptions, CompileTarget};
use forge_core::config::ForgeConfig;
use forge_core::irr::{ForgeSpec, RuleStatus};
use forge_core::spec::SpecStore;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct CompileArgs {
    /// Name of the extracted spec to compile.
    #[arg(long, default_value = "")]
    pub spec: String,

    /// Compilation target.
    #[arg(long, value_parser = parse_target, default_value = "json-schema")]
    pub target: CompileTarget,

    /// Output directory override (defaults to config.output.directory).
    #[arg(long)]
    pub output: Option<String>,

    /// Compile only approved rules.
    #[arg(long, default_value_t = false)]
    pub approved_only: bool,
}

pub async fn run(args: CompileArgs) -> anyhow::Result<()> {
    let cwd = std::env::current_dir()?;
    let forge_dir = find_forge_dir()?;

    let config = ForgeConfig::load_or_default(&cwd)?;

    let project_root = forge_dir
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."));
    let store = SpecStore::new(project_root);

    let spec_name = if args.spec.is_empty() {
        find_latest_spec_name(&store)?
    } else {
        args.spec.clone()
    };

    let spec = store.load(&spec_name)?;
    let effective_spec = if args.approved_only {
        filter_approved(spec)
    } else {
        spec
    };

    if effective_spec.rules.is_empty() {
        anyhow::bail!(
            "No rules available to compile for spec '{}'. Try without --approved-only or run review first.",
            spec_name
        );
    }

    let output_base = args
        .output
        .map(PathBuf::from)
        .unwrap_or_else(|| project_root.join(&config.output.directory));

    let options = CompileOptions {
        include_provenance: config.output.include_provenance,
    };

    let artifact = compile_spec(&effective_spec, args.target, options)?;
    let target_dir = output_base.join(args.target.output_dir_name());
    std::fs::create_dir_all(&target_dir)?;

    for file in &artifact.files {
        let full_path = target_dir.join(&file.relative_path);
        if let Some(parent) = full_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&full_path, &file.content)?;
    }

    println!(
        "✓ Compiled {} rule(s) to {} artifact(s) [{}]",
        effective_spec.rules.len(),
        artifact.files.len(),
        args.target
    );
    println!("   Output: {}", target_dir.display());

    Ok(())
}

fn parse_target(value: &str) -> Result<CompileTarget, String> {
    value.parse()
}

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
                anyhow::bail!("No Forge project found (missing .forge/). Run `forge init` first.")
            }
        }
    }
}

fn find_latest_spec_name(store: &SpecStore) -> anyhow::Result<String> {
    let names = store.list()?;
    names.last().cloned().ok_or_else(|| {
        anyhow::anyhow!("No specs found in .forge/specs. Run `forge extract` first.")
    })
}

fn filter_approved(mut spec: ForgeSpec) -> ForgeSpec {
    spec.rules.retain(|r| r.status == RuleStatus::Approved);
    spec
}
