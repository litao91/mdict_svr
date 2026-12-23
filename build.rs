use std::{path::Path, process::Command};

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
}

fn revision() -> Option<String> {
    // Don't pick up an unrelated parent repository when building an archive.
    if !Path::new(".git").exists() {
        return None;
    }
    // HEAD changes on checkout, but a commit usually changes only the branch
    // ref. Ask Git for the paths so linked worktrees work too.
    let head = git(&["rev-parse", "--git-path", "HEAD"])?;
    println!("cargo:rerun-if-changed={head}");
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
        let reference = git(&["rev-parse", "--git-path", &branch])?;
        println!("cargo:rerun-if-changed={reference}");
        let packed = git(&["rev-parse", "--git-path", "packed-refs"])?;
        if Path::new(&packed).exists() {
            println!("cargo:rerun-if-changed={packed}");
        }
    }
    git(&["rev-parse", "--verify", "HEAD"])
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let commit = revision().unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=MDICT_COMMIT={commit}");
}
