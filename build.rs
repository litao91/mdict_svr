#[path = "build_support/revision.rs"]
mod revision;

fn main() {
    revision::emit(".");
}
