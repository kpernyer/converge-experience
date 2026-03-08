# AGENTS - converge-experience

Start here for tasks in this repo. Keep this file short; load details just-in-time.

## Quick Start

- Check: `cargo check`
- Run: `cargo test`
- Run before handoff: `cargo fmt -- --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test`

## Load On Demand

- Shared workflow: `../docs/agent/workflow.md`
- Rust commands/style/testing: `../docs/agent/rust.md`
- Repo manifests: `Cargo.toml`

## Local Rules

- This crate provides concrete implementations of `ExperienceStore` from `converge-core`
- `InMemoryExperienceStore` is the default (no features required)
- `SurrealDbExperienceStore` requires `features = ["surrealdb"]`
- If present, load `.cursorrules`, `.cursor/rules/`, and `.github/copilot-instructions.md`
