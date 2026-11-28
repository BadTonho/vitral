use std::process::Command;
use vitral_workspace_checks::{find_violations, workspace_root};

/// Runs `cargo metadata` on the real framework workspace and fails on any dependency that
/// would break when the framework moves to its own repository.
#[test]
fn vitral_workspace_is_self_contained() {
    let root = workspace_root();
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(root.join("Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");

    let members = metadata["packages"].as_array().expect("packages list");
    assert!(
        members
            .iter()
            .any(|package| package["name"] == "vitral-core"),
        "the metadata describes the framework workspace"
    );
    let violations = find_violations(&metadata, &root);
    assert!(violations.is_empty(), "{violations:#?}");
}
