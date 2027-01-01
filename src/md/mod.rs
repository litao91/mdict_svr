//! Record text decoding and HTML → Markdown conversion (done at query time).
//!
//! Dictionary HTML is not ordinary prose. Five different markup vocabularies
//! appear across the corpus; line structure usually comes from `<br>` and
//! `display:block` rather than from block tags; records are pretty-printed, so
//! their indentation is not content; and they carry a good deal of web-app
//! chrome that the dictionary's own stylesheet hides. The converter here is
//! written against that data — see `role` for the class vocabulary and `filter`
//! for what gets dropped.

mod emit;
mod escape;
mod filter;
mod node;
mod role;
mod text;

pub use text::decode_record;

use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{parse_document, ParseOpts};
use markup5ever_rcdom::{Handle, RcDom};

/// MDict stores some entries as a bare `@@@LINK=<target>` redirect instead of
/// HTML — 24,298 of OALD9's records, 29% of that dictionary.
/// `lookup::Dict::lookup_word` resolves them to the target entry; this only
/// handles one that survives (an unresolvable target), so the raw control string
/// never reaches the output.
const LINK_PREFIX: &str = "@@@LINK=";

fn redirect_stub(record: &str) -> Option<String> {
    let trimmed = record.trim();
    // The caller joins multi-slot records with markup, so only treat this as a
    // stub when the control string is the whole record.
    if trimmed.contains('<') {
        return None;
    }
    let target = trimmed.strip_prefix(LINK_PREFIX)?.trim();
    if target.is_empty() {
        return None;
    }
    Some(format!("→ {target}\n"))
}

/// Convert an HTML fragment to Markdown.
pub fn html_to_markdown(html: &str) -> String {
    convert(html, false)
}

/// For autocomplete, prefer an explicitly marked sense over inflection
/// tables, publisher navigation and examples preceding the first definition.
pub(crate) fn first_sense_markdown(html: &str) -> String {
    convert(html, true)
}

fn first_definition(root: &Handle) -> Option<Handle> {
    let mut stack = vec![root.clone()];
    while let Some(node) = stack.pop() {
        if let Some(el) = node::El::new(&node) {
            if filter::dropped_tag(el.tag) || filter::is_hidden(&el) || filter::is_chrome(&el) {
                continue;
            }
            if el.has_any_class(&[
                "def",
                "def-g",
                "definition",
                "meaning",
                "dcb",
                "dcn",
                "collinsMajorTrans",
            ]) {
                return Some(node.clone());
            }
        }
        stack.extend(node.children.borrow().iter().rev().cloned());
    }
    None
}

fn convert(html: &str, preview: bool) -> String {
    // Records are stored NUL-terminated; `decode_record` strips that, but the CLI
    // and HTTP paths can hand over anything.
    let html = html.trim_end_matches('\0');
    if let Some(stub) = redirect_stub(html) {
        return stub;
    }
    let dom = parse_document(RcDom::default(), ParseOpts::default()).one(StrTendril::from(html));
    let sense = if preview {
        first_definition(&dom.document)
    } else {
        None
    };
    let mut writer = emit::Writer::new(if sense.is_some() { 256 } else { html.len() });
    writer.run(sense.as_ref().unwrap_or(&dom.document));
    emit::normalize(&writer.finish())
}

#[cfg(test)]
mod tests;
