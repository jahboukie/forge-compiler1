# Forge

[![CI](https://github.com/jahboukie/forge-compiler1/actions/workflows/ci.yml/badge.svg)](https://github.com/jahboukie/forge-compiler1/actions/workflows/ci.yml)
[![CD](https://github.com/jahboukie/forge-compiler1/actions/workflows/cd.yml/badge.svg)](https://github.com/jahboukie/forge-compiler1/actions/workflows/cd.yml)

Forge is a specification compiler that transforms natural-language documents into machine-enforceable artifacts.

## Current MVP Flow

- `forge init`
- `forge ingest <file>`
- `forge extract --spec <name>`
- `forge review --spec <name>`
- `forge compile --spec <name> --target <json-schema|tests|checklist>`
- `forge diff --old <spec-or-path> --new <spec-or-path>`

## Quickstart

### 1) Build the CLI

```bash
cargo build -p forge-cli
```

### 2) Initialize a project

```bash
forge init
```

### 3) Ingest a document

```bash
forge ingest ./policy.md --name policy
```

### 4) Extract rules (requires provider API key)

```bash
forge extract --spec policy
```

### 5) Review rules

List pending queue:

```bash
forge review --spec policy
```

Approve selected rules:

```bash
forge review --spec policy --approve POLICY-001,POLICY-002 --reviewer alice
```

Auto-approve high-confidence rules:

```bash
forge review --spec policy --approve-high-confidence --threshold 0.85 --reviewer alice
```

### 6) Compile approved rules

```bash
forge compile --spec policy --approved-only --target json-schema
forge compile --spec policy --approved-only --target tests
forge compile --spec policy --approved-only --target checklist
```

### 7) Diff spec versions

```bash
forge diff --old policy-v1 --new policy-v2
forge diff --old policy-v1 --new policy-v2 --json
```

## Supported Compile Targets

- `json-schema`: emits one schema file per rule
- `tests`: emits Jest-style test stubs per rule
- `checklist`: emits a Markdown checklist

## CI/CD

### CI (`.github/workflows/ci.yml`)

Runs on push to `main` and all pull requests:

- `cargo fmt --all -- --check`
- `cargo check --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`

### CD (`.github/workflows/cd.yml`)

Runs on tags matching `v*` and manual dispatch:

- Builds `forge-cli` release binaries for Linux, macOS, and Windows
- Uploads binaries as workflow artifacts

For release steps, see `RELEASE.md`.

## Notes

- Forge stores project data under `.forge/`.
- Extraction providers are configured in `.forge/forge.config.yaml`.
- Use `forge status` to inspect specs and review progress.
