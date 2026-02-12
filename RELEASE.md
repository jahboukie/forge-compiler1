# Forge Release Process

This project uses GitHub Actions CD workflow at `.github/workflows/cd.yml`.

## Triggering a Release Build

CD triggers on any pushed tag matching `v*`.

Example:

```bash
git checkout main
git pull --ff-only
git tag v0.1.0
git push origin v0.1.0
```

You can also run the workflow manually from the Actions tab via `workflow_dispatch`.

## What CD Produces

For each release run, CD builds `forge-cli` on:

- `ubuntu-latest` (artifact: `forge`)
- `macos-latest` (artifact: `forge`)
- `windows-latest` (artifact: `forge.exe`)

Artifacts are uploaded to the workflow run and can be downloaded from GitHub Actions.

## Recommended Pre-Tag Checks

Run locally before tagging:

```bash
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Optional: Create GitHub Release

After CD completes, create a GitHub Release for the tag and attach binaries from workflow artifacts.

## Rollback

If a bad tag is pushed:

```bash
git tag -d v0.1.0
git push origin :refs/tags/v0.1.0
```

Then fix issues and publish a new tag (for example `v0.1.1`).
