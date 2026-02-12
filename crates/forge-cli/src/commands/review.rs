//! `forge review` — human-in-the-loop rule review.

use forge_core::irr::{ForgeSpec, RuleStatus};
use forge_core::spec::SpecStore;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(clap::Args)]
pub struct ReviewArgs {
    /// Name of the extracted spec to review.
    #[arg(long, default_value = "")]
    pub spec: String,

    /// Comma-separated rule IDs to approve.
    #[arg(long, value_delimiter = ',')]
    pub approve: Vec<String>,

    /// Comma-separated rule IDs to reject.
    #[arg(long, value_delimiter = ',')]
    pub reject: Vec<String>,

    /// Approve all non-rejected rules above confidence threshold.
    #[arg(long, default_value_t = false)]
    pub approve_high_confidence: bool,

    /// Confidence threshold used with --approve-high-confidence.
    #[arg(long, default_value = "0.8")]
    pub threshold: f64,

    /// Reviewer identity written into `reviewed_by`.
    #[arg(long)]
    pub reviewer: Option<String>,

    /// Show all rules, not just pending ones.
    #[arg(long, default_value_t = false)]
    pub all: bool,
}

pub async fn run(args: ReviewArgs) -> anyhow::Result<()> {
    validate_args(&args)?;

    let forge_dir = find_forge_dir()?;
    let project_root = forge_dir.parent().unwrap_or_else(|| Path::new("."));
    let store = SpecStore::new(project_root);

    let spec_name = if args.spec.is_empty() {
        find_latest_spec_name(&store)?
    } else {
        args.spec.clone()
    };

    let mut spec = store.load(&spec_name)?;

    let has_actions =
        !args.approve.is_empty() || !args.reject.is_empty() || args.approve_high_confidence;

    if !has_actions {
        print_review_queue(&spec, args.all, args.threshold);
        return Ok(());
    }

    let reviewer = args.reviewer.unwrap_or_else(default_reviewer);

    let approved_ids = normalize_ids(args.approve);
    let rejected_ids = normalize_ids(args.reject);

    let (approved_count, rejected_count, auto_count) = apply_reviews(
        &mut spec,
        &approved_ids,
        &rejected_ids,
        args.approve_high_confidence,
        args.threshold,
        &reviewer,
    )?;

    store.save(&spec_name, &spec)?;

    println!("✓ Review updates saved for spec '{}'", spec_name);
    println!(
        "   Approved: {} (manual) + {} (auto), Rejected: {}",
        approved_count, auto_count, rejected_count
    );

    let pending = pending_rules(&spec, args.threshold);
    println!("   Remaining pending: {}", pending.len());

    Ok(())
}

fn validate_args(args: &ReviewArgs) -> anyhow::Result<()> {
    if !(0.0..=1.0).contains(&args.threshold) {
        anyhow::bail!("--threshold must be between 0.0 and 1.0");
    }

    let approve: BTreeSet<String> = normalize_ids(args.approve.clone());
    let reject: BTreeSet<String> = normalize_ids(args.reject.clone());
    let overlap: Vec<_> = approve.intersection(&reject).cloned().collect();
    if !overlap.is_empty() {
        anyhow::bail!(
            "Rule IDs cannot be both approved and rejected: {:?}",
            overlap
        );
    }

    Ok(())
}

fn apply_reviews(
    spec: &mut ForgeSpec,
    approve_ids: &BTreeSet<String>,
    reject_ids: &BTreeSet<String>,
    approve_high_confidence: bool,
    threshold: f64,
    reviewer: &str,
) -> anyhow::Result<(usize, usize, usize)> {
    let existing: BTreeSet<String> = spec.rules.iter().map(|r| r.id.clone()).collect();

    let missing_approve: Vec<_> = approve_ids
        .iter()
        .filter(|id| !existing.contains(*id))
        .cloned()
        .collect();
    let missing_reject: Vec<_> = reject_ids
        .iter()
        .filter(|id| !existing.contains(*id))
        .cloned()
        .collect();

    if !missing_approve.is_empty() {
        anyhow::bail!("Unknown rule IDs in --approve: {:?}", missing_approve);
    }
    if !missing_reject.is_empty() {
        anyhow::bail!("Unknown rule IDs in --reject: {:?}", missing_reject);
    }

    let mut approved_count = 0usize;
    let mut rejected_count = 0usize;
    let mut auto_count = 0usize;

    for rule in &mut spec.rules {
        if reject_ids.contains(&rule.id) {
            if rule.status != RuleStatus::Rejected {
                rule.reject(reviewer);
                rejected_count += 1;
            }
            continue;
        }

        if approve_ids.contains(&rule.id) {
            if rule.status != RuleStatus::Approved {
                rule.approve(reviewer);
                approved_count += 1;
            }
            continue;
        }

        if approve_high_confidence
            && rule.status != RuleStatus::Approved
            && rule.status != RuleStatus::Rejected
            && rule.confidence >= threshold
        {
            rule.approve(reviewer);
            auto_count += 1;
        }
    }

    Ok((approved_count, rejected_count, auto_count))
}

fn print_review_queue(spec: &ForgeSpec, show_all: bool, threshold: f64) {
    let rows: Vec<_> = if show_all {
        spec.rules.iter().collect()
    } else {
        pending_rules(spec, threshold)
    };

    if rows.is_empty() {
        println!("No rules need review.");
        return;
    }

    println!("Review queue ({} rules)", rows.len());
    for rule in rows {
        let status = rule.status.to_string();
        let confidence = format!("{:.0}%", rule.confidence * 100.0);
        println!(
            "- {} [{} | {}] {}",
            rule.id,
            status,
            confidence,
            truncate(&rule.natural_language, 90)
        );
    }
    println!();
    println!("Examples:");
    println!("  forge review --spec <name> --approve RULE-001,RULE-002 --reviewer alice");
    println!("  forge review --spec <name> --reject RULE-003 --reviewer alice");
    println!(
        "  forge review --spec <name> --approve-high-confidence --threshold 0.85 --reviewer alice"
    );
}

fn pending_rules(spec: &ForgeSpec, threshold: f64) -> Vec<&forge_core::irr::Rule> {
    spec.rules
        .iter()
        .filter(|r| {
            r.status == RuleStatus::Extracted
                || r.status == RuleStatus::Reviewed
                || (r.confidence < threshold
                    && r.status != RuleStatus::Approved
                    && r.status != RuleStatus::Rejected)
        })
        .collect()
}

fn normalize_ids(ids: Vec<String>) -> BTreeSet<String> {
    ids.into_iter()
        .flat_map(|raw| raw.split(',').map(ToString::to_string).collect::<Vec<_>>())
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect()
}

fn default_reviewer() -> String {
    std::env::var("FORGE_REVIEWER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "reviewer".to_string())
}

fn find_latest_spec_name(store: &SpecStore) -> anyhow::Result<String> {
    let names = store.list()?;
    names.last().cloned().ok_or_else(|| {
        anyhow::anyhow!("No specs found in .forge/specs. Run `forge extract` first.")
    })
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

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        format!("{}…", &s[..max.saturating_sub(1)])
    }
}
