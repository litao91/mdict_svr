use std::{path::Path, process::Command};

/// Cargo runs each build script in its package directory. Resolve Git paths
/// against the workspace root, including in linked worktrees.
fn revision(root: &Path) -> Option<String> {
    // An unpacked source archive might itself be inside an unrelated checkout.
    if !root.join(".git").exists() {
        return None;
    }

    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
    };
    let git_path = |name: &str| git(&["rev-parse", "--git-path", name]).map(|path| root.join(path));

    let head = git_path("HEAD")?;
    println!("cargo:rerun-if-changed={}", head.display());
    // Committing normally updates the branch ref without changing HEAD.
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
        let reference = git_path(&branch)?;
        println!("cargo:rerun-if-changed={}", reference.display());
        let packed = git_path("packed-refs")?;
        if packed.exists() {
            println!("cargo:rerun-if-changed={}", packed.display());
        }
    }
    git(&["rev-parse", "--verify", "HEAD"])
}

pub fn emit(workspace_root: &str) {
    println!("cargo:rerun-if-changed=build.rs");
    let commit = revision(Path::new(workspace_root)).unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=MDICT_COMMIT={commit}");
}
