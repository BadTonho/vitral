# Vitral Rules (`AGENTS.md`)

These rules apply to everything inside this folder. The folder is meant to become its own repository, so they must hold without anything outside it.

## 1. Self-Contained Workspace
- This is an independent Cargo workspace with its own `Cargo.lock`. Nothing here may depend on code outside this folder: no `path` dependency that leaves it and no crate of an application built with the framework.
- `vitral-workspace-checks` enforces this in `cargo test --workspace`. Never weaken or skip that test.
- Do not mention the applications that use the framework in code, docs or examples.

## 2. Errors, Text and Settings Come From the Application
- The framework never writes log files. It reports failures through `Result` values or hooks the application provides, and the application decides where they go and at which severity.
- The framework never ships user-facing strings that need translation; the application supplies them.
- Never log tokens, credentials or raw user content.

## 3. Windows and Linux
- Everything must work on both Windows and Linux. Use `#[cfg(...)]` or platform abstractions where platform code is unavoidable. Running tests on both systems in the same run is not required.

## 4. Tests
- Add or update tests for new or changed behavior and for each bug fix, covering success and failure cases, without personal files or network access.
- Before completing a change, run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` in this folder. Report any check that fails or could not run.

## 5. Documentation
- English docs live in `docs/en/`, with a synchronized Portuguese (`pt-BR`) translation in `docs/pt-BR/` mirroring the same files. Update both in the same change.

## 6. Changelog
- Version `0.1.0` is the initial release and has no changelog. Every later version gets `changelog/<version>/en.md` and `pt-BR.md`, split into `New features`, `Improvements` and `Fixes`. Released changelogs are never rewritten.

## 7. Security
- Never commit secrets, keys, credentials or local databases. Check `git status` and `git diff` before every commit.
