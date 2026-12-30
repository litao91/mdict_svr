#[path = "../build_support/revision.rs"]
mod revision;

fn main() {
    revision::emit("..");
    println!("cargo:rerun-if-changed=windows.rc");
    println!("cargo:rerun-if-changed=assets/mdict.ico");
    // GPUI loads application icon resource 1 for its Windows window class.
    embed_resource::compile("windows.rc", embed_resource::NONE)
        .manifest_required()
        .expect("compile the MDict icon resource");
}
