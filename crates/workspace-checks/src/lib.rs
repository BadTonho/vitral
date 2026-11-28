//! Checks that keep the Vitral workspace self-contained and ready to publish. Not published.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// License files every published crate must ship, identical to the copies at the workspace
/// root. Cargo only packages files inside the crate folder, so each crate keeps its own copy.
pub const LICENSE_FILES: &[&str] = &["LICENSE-MIT", "LICENSE-APACHE"];

/// A dependency that ties the framework to code outside its workspace.
#[derive(Debug, PartialEq, Eq)]
pub struct Violation {
    pub package: String,
    pub dependency: String,
    pub reason: String,
}

/// The workspace root: the folder holding this crate's `crates/` folder.
pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the checks crate lives in the workspace's crates folder")
        .to_path_buf()
}

fn packages(metadata: &Value) -> &[Value] {
    metadata["packages"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
}

/// Finds every `path` dependency in `cargo metadata --no-deps` output that points outside
/// `root`. Code outside the workspace will not exist once the repository is cloned alone.
pub fn find_violations(metadata: &Value, root: &Path) -> Vec<Violation> {
    let root = normalize(root);
    let mut violations = Vec::new();
    for package in packages(metadata) {
        let package_name = package["name"].as_str().unwrap_or("<unnamed>");
        let dependencies = package["dependencies"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        for dependency in dependencies {
            let Some(path) = dependency["path"].as_str() else {
                continue;
            };
            if !normalize(Path::new(path)).starts_with(&root) {
                violations.push(Violation {
                    package: package_name.to_owned(),
                    dependency: dependency["name"]
                        .as_str()
                        .unwrap_or("<unnamed>")
                        .to_owned(),
                    reason: format!("path {path} is outside the workspace"),
                });
            }
        }
    }
    violations
}

/// Lists every published crate whose license files are missing or differ from the ones at
/// `root`. Crates with `publish = false` are skipped.
pub fn find_license_problems(metadata: &Value, root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for package in packages(metadata) {
        // `publish` is null when the crate can be published, and an empty list for
        // `publish = false`.
        if package["publish"].as_array().is_some_and(Vec::is_empty) {
            continue;
        }
        let name = package["name"].as_str().unwrap_or("<unnamed>");
        let Some(folder) = package["manifest_path"]
            .as_str()
            .and_then(|manifest| Path::new(manifest).parent())
        else {
            problems.push(format!("{name}: no manifest path"));
            continue;
        };
        for file in LICENSE_FILES {
            let Some(expected) = read_text(&root.join(file)) else {
                problems.push(format!("{file} is missing at the workspace root"));
                continue;
            };
            match read_text(&folder.join(file)) {
                None => problems.push(format!("{name}: {file} is missing")),
                Some(copy) if copy != expected => {
                    problems.push(format!("{name}: {file} differs from the root copy"))
                }
                Some(_) => {}
            }
        }
    }
    problems
}

/// Reads a text file, ignoring the line endings Git may convert on checkout.
fn read_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|text| text.replace("\r\n", "\n"))
}

/// Resolves `..` and symbolic links when the path exists, so equal folders compare equal.
fn normalize(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    fn metadata(dependencies: Value) -> Value {
        json!({ "packages": [{ "name": "vitral-render", "dependencies": dependencies }] })
    }

    #[test]
    fn accepts_registry_and_inner_path_dependencies() {
        let root = Path::new("/work/vitral");
        let value = metadata(json!([
            { "name": "wgpu" },
            { "name": "vitral-core", "path": "/work/vitral/crates/core" },
        ]));
        assert_eq!(find_violations(&value, root), Vec::new());
    }

    #[test]
    fn rejects_paths_outside_the_workspace() {
        let root = Path::new("/work/vitral");
        let value = metadata(json!([
            { "name": "helpers", "path": "/work/crates/helpers" },
            { "name": "vitral-core", "path": "/work/vitral/crates/core" },
        ]));
        let found = find_violations(&value, root);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].dependency, "helpers");
        assert!(found[0].reason.contains("outside"));
    }

    #[test]
    fn a_sibling_folder_with_a_longer_name_is_outside() {
        let root = Path::new("/work/vitral");
        let value = metadata(json!([
            { "name": "extra", "path": "/work/vitral-extra/crates/extra" },
        ]));
        assert_eq!(find_violations(&value, root).len(), 1);
    }

    /// A temporary workspace with root license files and one folder per crate.
    struct TempWorkspace(PathBuf);

    impl TempWorkspace {
        fn new(test: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("vitral-checks-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            for file in LICENSE_FILES {
                fs::write(dir.join(file), format!("{file} text\n")).unwrap();
            }
            Self(dir)
        }

        fn add_crate(&self, name: &str, licenses: &[(&str, &str)]) -> Value {
            let folder = self.0.join(name);
            fs::create_dir_all(&folder).unwrap();
            for (file, text) in licenses {
                fs::write(folder.join(file), text).unwrap();
            }
            json!({
                "name": name,
                "publish": null,
                "manifest_path": folder.join("Cargo.toml").to_string_lossy(),
            })
        }
    }

    impl Drop for TempWorkspace {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn license_copies_must_exist_and_match() {
        let workspace = TempWorkspace::new("licenses");
        let good = workspace.add_crate(
            "good",
            // Line endings converted by Git on checkout still count as identical.
            &[
                ("LICENSE-MIT", "LICENSE-MIT text\r\n"),
                ("LICENSE-APACHE", "LICENSE-APACHE text\n"),
            ],
        );
        let missing = workspace.add_crate("missing", &[("LICENSE-MIT", "LICENSE-MIT text\n")]);
        let changed = workspace.add_crate(
            "changed",
            &[
                ("LICENSE-MIT", "edited\n"),
                ("LICENSE-APACHE", "LICENSE-APACHE text\n"),
            ],
        );
        let mut unpublished = workspace.add_crate("unpublished", &[]);
        unpublished["publish"] = json!([]);

        let value = json!({ "packages": [good, missing, changed, unpublished] });
        let problems = find_license_problems(&value, &workspace.0);
        assert_eq!(
            problems,
            [
                "missing: LICENSE-APACHE is missing",
                "changed: LICENSE-MIT differs from the root copy",
            ],
        );
    }
}
