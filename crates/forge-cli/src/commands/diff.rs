//! `forge diff` — compare two IRR specs.

use forge_core::spec::SpecStore;
use forge_diff::{diff_specs, render_report};
use std::path::{Path, PathBuf};

#[derive(clap::Args)]
pub struct DiffArgs {
    /// Old spec name (from .forge/specs) or path to .irr.yaml
    #[arg(long)]
    pub old: String,

    /// New spec name (from .forge/specs) or path to .irr.yaml
    #[arg(long)]
    pub new: String,

    /// Emit report as JSON
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

pub async fn run(args: DiffArgs) -> anyhow::Result<()> {
    let forge_dir = find_forge_dir()?;
    let project_root = forge_dir.parent().unwrap_or_else(|| Path::new("."));
    let store = SpecStore::new(project_root);

    let old_spec = load_spec_input(&store, &args.old)?;
    let new_spec = load_spec_input(&store, &args.new)?;

    let report = diff_specs(&old_spec, &new_spec);

    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!("{}", render_report(&report));
    }

    Ok(())
}

fn load_spec_input(store: &SpecStore, input: &str) -> anyhow::Result<forge_core::irr::ForgeSpec> {
    let path = PathBuf::from(input);

    if path.exists() {
        return Ok(SpecStore::load_from_path(&path)?);
    }

    Ok(store.load(input)?)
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
