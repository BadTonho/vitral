use serde_json::Value;
use std::process::Command;
use vitral_workspace_checks::{find_license_problems, find_violations, workspace_root};

/// `cargo metadata` for the real workspace.
fn workspace_metadata() -> Value {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(workspace_root().join("Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");
    let members = metadata["packages"].as_array().expect("packages list");
    assert!(
        members
            .iter()
            .any(|package| package["name"] == "vitral-core"),
        "the metadata describes the Vitral workspace"
    );
    metadata
}

/// Fails on any dependency that would break when the repository is cloned on its own.
#[test]
fn vitral_workspace_is_self_contained() {
    let violations = find_violations(&workspace_metadata(), &workspace_root());
    assert!(violations.is_empty(), "{violations:#?}");
}

/// Fails when a published crate would ship without the license texts, or with outdated ones.
#[test]
fn published_crates_ship_the_license_files() {
    let problems = find_license_problems(&workspace_metadata(), &workspace_root());
    assert!(problems.is_empty(), "{problems:#?}");
}
