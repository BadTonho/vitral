//! Checks that keep the framework workspace self-contained, so it can move to its own
//! repository unchanged. Not published.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// Prefixes of crates that belong to applications built with the framework. The framework
/// must never depend on them.
pub const FORBIDDEN_PREFIXES: &[&str] = &["graphite"];

/// A dependency that ties the framework to code outside its workspace.
#[derive(Debug, PartialEq, Eq)]
pub struct Violation {
    pub package: String,
    pub dependency: String,
    pub reason: String,
}

/// The framework workspace root: the folder holding this crate's `crates/` folder.
pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the checks crate lives in the framework's crates folder")
        .to_path_buf()
}

/// Finds every dependency in `cargo metadata --no-deps` output that points outside `root`
/// or names an application crate.
pub fn find_violations(metadata: &Value, root: &Path) -> Vec<Violation> {
    let root = normalize(root);
    let mut violations = Vec::new();
    let packages = metadata["packages"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    for package in packages {
        let package_name = package["name"].as_str().unwrap_or("<unnamed>");
        let dependencies = package["dependencies"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        for dependency in dependencies {
            let name = dependency["name"].as_str().unwrap_or("<unnamed>");
            let mut violation = |reason: String| {
                violations.push(Violation {
                    package: package_name.to_owned(),
                    dependency: name.to_owned(),
                    reason,
                })
            };
            if FORBIDDEN_PREFIXES
                .iter()
                .any(|prefix| name.starts_with(prefix))
            {
                violation("names an application crate".to_owned());
            }
            if let Some(path) = dependency["path"].as_str() {
                if !normalize(Path::new(path)).starts_with(&root) {
                    violation(format!("path {path} is outside the framework workspace"));
                }
            }
        }
    }
    violations
}

/// Resolves `..` and symbolic links when the path exists, so equal folders compare equal.
fn normalize(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn metadata(dependencies: Value) -> Value {
        json!({ "packages": [{ "name": "vitral-render", "dependencies": dependencies }] })
    }

    #[test]
    fn accepts_registry_and_inner_path_dependencies() {
        let root = Path::new("/work/framework");
        let value = metadata(json!([
            { "name": "wgpu" },
            { "name": "vitral-core", "path": "/work/framework/crates/core" },
        ]));
        assert_eq!(find_violations(&value, root), Vec::new());
    }

    #[test]
    fn rejects_application_crates_and_outer_paths() {
        let root = Path::new("/work/framework");
        let value = metadata(json!([
            { "name": "graphite-text" },
            { "name": "helpers", "path": "/work/crates/helpers" },
            { "name": "graphite-render", "path": "/work/crates/graphite-render" },
        ]));
        let found: Vec<_> = find_violations(&value, root)
            .into_iter()
            .map(|violation| (violation.dependency, violation.reason))
            .collect();
        assert_eq!(found.len(), 4, "{found:?}");
        assert_eq!(found[0].0, "graphite-text");
        assert_eq!(found[1].0, "helpers");
        assert!(found[1].1.contains("outside"));
        assert!(found[2..].iter().all(|(name, _)| name == "graphite-render"));
    }

    #[test]
    fn a_sibling_folder_with_a_longer_name_is_outside() {
        let root = Path::new("/work/framework");
        let value = metadata(json!([
            { "name": "extra", "path": "/work/framework-extra/crates/extra" },
        ]));
        assert_eq!(find_violations(&value, root).len(), 1);
    }
}
