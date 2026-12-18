//! Inspect Cargo's resolved graph, including optional and target-specific edges.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn tree(args: &[&str]) -> Result<String> {
    let output = Command::new(env!("CARGO"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["tree", "--locked", "--offline", "--format", "{p}"])
        .args(["--color", "never", "--all-features", "--target", "all"])
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "cargo tree {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

#[test]
fn workspace_edges_follow_layer_boundaries() -> Result<()> {
    const CORE: &str = "clipboard-core";
    const MACOS: &str = "clipboard-macos";
    const IMAGING: &str = "clipboard-imaging";
    const PRESENTATION: &str = "clipboard-presentation";
    const STORAGE: &str = "clipboard-storage";
    const UI: &str = "clipboard-ui";
    let expected = BTreeMap::from([
        (CORE, BTreeSet::new()),
        (MACOS, BTreeSet::from([CORE])),
        (IMAGING, BTreeSet::from([CORE])),
        (PRESENTATION, BTreeSet::from([CORE])),
        (STORAGE, BTreeSet::from([CORE])),
        (UI, BTreeSet::from([CORE, PRESENTATION])),
        (
            "clipboard-studio",
            BTreeSet::from([CORE, MACOS, IMAGING, PRESENTATION, STORAGE, UI]),
        ),
        ("clipboard-tools", BTreeSet::new()),
    ]);

    // Cargo filters workspace packages itself. Depth zero identifies each
    // member and depth one identifies its direct dependencies. Keep repeated
    // subtrees so a member seen earlier as a dependency is still inspected.
    let graph = tree(&[
        "--workspace",
        "--depth",
        "workspace",
        "--prefix",
        "depth",
        "--no-dedupe",
    ])?;
    let mut actual = BTreeMap::new();
    let mut current = None;
    for token in graph
        .lines()
        .filter_map(|line| line.split_whitespace().next())
    {
        let name = token.trim_start_matches(|c: char| c.is_ascii_digit());
        match &token[..token.len() - name.len()] {
            "0" => current = Some(actual.entry(name).or_insert_with(BTreeSet::new)),
            "1" => {
                current
                    .as_mut()
                    .ok_or("dependency without a workspace root")?
                    .insert(name);
            }
            _ => {}
        }
    }
    assert_eq!(actual, expected, "workspace dependency boundaries changed");
    Ok(())
}

#[test]
fn pure_crates_have_no_transitive_objective_c_bindings() -> Result<()> {
    for package in [
        "clipboard-core",
        "clipboard-presentation",
        "clipboard-storage",
    ] {
        // Deliberately allow third-party nodes at all depths in this check.
        let graph = tree(&["-p", package, "--prefix", "none"])?;
        let names: BTreeSet<_> = graph
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .collect();
        assert!(
            names.contains(package),
            "missing dependency tree for {package}"
        );
        for name in names {
            assert!(
                !name.starts_with("objc"),
                "{package} depends on {name}\n{graph}"
            );
        }
    }
    Ok(())
}
