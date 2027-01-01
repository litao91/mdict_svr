//! Styled text and dictionary resources for the web reader. Keep offsets on
//! the Rust side so the browser never has to translate UTF-8 indices to UTF-16.
use crate::lookup::Dict;
use percent_encoding::percent_decode_str;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde::Serialize;

#[derive(Default, Serialize)]
pub(super) struct Section {
    name: String,
    pronunciation: String,
    part: String,
    runs: Vec<Run>,
    images: Vec<Media>,
    audio: Vec<Media>,
}

#[derive(Serialize)]
struct Media {
    path: String,
    label: String,
}

impl Section {
    // Publishers can reference missing files. Only offer media that belongs
    // to this dictionary and exists in its attached resource store.
    pub(super) fn with_resources(mut self, resources: Option<&Dict>) -> Option<Self> {
        let available = |item: &Media| {
            resources
                .and_then(|r| r.lookup_resource(&item.path))
                .is_some()
        };
        // Oxford hides its full-size image in the publisher markup. Prefer the original when this store provides both.
        if let Some(store) = resources {
            for image in &mut self.images {
                if image.path.contains("/thumb/") {
                    let full = image.path.replacen("/thumb/", "/fullsize/", 1);
                    if store.lookup_resource(&full).is_some() {
                        image.path = full;
                    }
                }
            }
        }
        self.images.retain(available);
        self.audio.retain(available);
        if self.runs.is_empty() && self.images.is_empty() && self.audio.is_empty() {
            None
        } else {
            Some(self)
        }
    }

    fn add_media(&mut self, mut item: Media, image: bool) {
        let raw = item.path.split(['#', '?']).next().unwrap_or_default();
        let Ok(decoded) = percent_decode_str(raw).decode_utf8() else {
            return;
        };
        let path = decoded.replace('\\', "/");
        let path = if let Some(rest) = path.strip_prefix("/res/") {
            let Some(relative) = rest
                .strip_prefix(&self.name)
                .and_then(|p| p.strip_prefix('/'))
            else {
                return;
            };
            relative
        } else {
            path.as_str()
        };
        if path.contains(':') || path.starts_with("//") || path.split('/').any(|part| part == "..")
        {
            return;
        }
        let path = path.trim_start_matches('/').trim_start_matches("./");
        let list = if image {
            &mut self.images
        } else {
            &mut self.audio
        };
        if !path.is_empty() && !list.iter().any(|m| m.path == path) {
            item.path = path.to_owned();
            list.push(item);
        }
    }
}

#[derive(Default, Serialize)]
pub(super) struct Run {
    text: String,
    bold: bool,
    italic: bool,
    link: Option<String>,
}

fn lookup_word(url: &str) -> Option<String> {
    let query = url.strip_prefix("/lookup?")?.split('#').next()?;
    form_urlencoded::parse(query.as_bytes())
        .find(|(k, v)| k == "word" && !v.trim().is_empty())
        .map(|(_, v)| v.into_owned())
}

fn part_of_speech(token: &str) -> bool {
    matches!(
        token,
        "noun"
            | "adjective"
            | "adverb"
            | "verb"
            | "pronoun"
            | "preposition"
            | "conjunction"
            | "exclamation"
            | "interjection"
            | "n"
            | "v"
            | "adj"
            | "adv"
    )
}

// Older dictionaries use <br> and font styling for both headers and senses.
// Prefer an explicit first sense or CEFR level over an unmarked line of prose.
fn preview_line<'a>(word: &str, text: &'a str) -> &'a str {
    let mut first = None;
    for line in text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(12)
    {
        let mut body = line.trim_start_matches(['•', ' ']);
        let sense = body.split_once(' ').filter(|(tag, _)| {
            matches!(
                *tag,
                "1" | "1." | "1)" | "A1" | "A2" | "B1" | "B2" | "C1" | "C2" | "F0"
            )
        });
        if let Some((_, rest)) = sense {
            body = rest.trim_start();
        }
        if let Some((label, rest)) = body.strip_prefix('[').and_then(|s| s.split_once(']')) {
            if label.len() < 64 {
                body = rest.trim_start();
            }
        }
        let body = body.trim_start_matches(". ");
        let token = body
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .trim_end_matches(',');
        let title = body
            .strip_prefix("- ")
            .unwrap_or(body)
            .trim_end_matches(['¹', '²', '³']);
        if !body.chars().any(char::is_alphabetic)
            || title.eq_ignore_ascii_case(word)
            || title
                .strip_prefix("the ")
                .is_some_and(|s| s.eq_ignore_ascii_case(word))
            || body.starts_with(['/', '→', '⇒', '↑'])
            || body.starts_with("--›")
            || body.starts_with("Also called:")
            || body.starts_with("This word or phrase is not in this dictionary")
            || matches!(
                token,
                "Thesaurus+" | "Thesaurus+:" | "aep" | "bep" | "BrE" | "NAmE" | "vb" | "pl"
            )
            || body.starts_with("Main Entry:")
            || part_of_speech(token)
        {
            continue;
        }
        if sense.is_some() {
            return body;
        }
        first.get_or_insert(body);
    }
    first.unwrap_or_default()
}

/// Compact plain text only. Reuse the reader's removal of the headword,
/// pronunciation, recordings and formatting, without fetching any media.
pub(super) fn preview(word: &str, name: &str, html: &str, follow: Option<&Dict>) -> String {
    let md = crate::md::first_sense_markdown(html);
    let entry = section(word, name.to_owned(), &md);
    let text = entry
        .runs
        .iter()
        .map(|run| run.text.as_str())
        .collect::<String>();
    // Some dictionaries store aliases as a single linked arrow instead of
    // @@@LINK. Follow only one local entry link, even if aliases form a cycle.
    if text.starts_with('⇒') && !text.contains('\n') {
        let target = entry.runs.iter().find_map(|run| run.link.as_deref());
        let Some((dict, target)) = follow.zip(target) else {
            return String::new();
        };
        return dict
            .lookup_word(target)
            .into_iter()
            .map(|record| {
                let html = super::rewrite_urls(&crate::md::decode_record(record), name);
                preview(target, name, &html, None)
            })
            .find(|sense| !sense.is_empty())
            .unwrap_or_default();
    }
    let plain = preview_line(word, &text)
        .trim_end_matches(':')
        .replace("**", "")
        .split_whitespace()
        .filter(|word| !word.chars().all(|ch| ch == '.'))
        .collect::<Vec<_>>()
        .join(" ");
    let mut chars = plain.chars();
    let mut short: String = chars.by_ref().take(140).collect();
    if chars.next().is_some() {
        short.push('…');
    }
    short
}

pub(super) fn section(word: &str, name: String, md: &str) -> Section {
    // Some HTML exporters indent the whole entry as a Markdown code block.
    // Keep paragraphs and media, and omit publisher navigation controls.
    let cleaned = md
        .lines()
        .map(str::trim_start)
        .filter(|s| {
            !s.starts_with("[Add to my wordlist]")
                && !(s.starts_with('[')
                    && s.contains("](/lookup?word=#")
                    && s.trim_end().ends_with(')'))
                && !(s.starts_with("**《") && s.trim_end().ends_with("》**"))
                && !s.starts_with("[jump to other results]")
                && !s.contains("enlarge image]()")
                && *s != "[]()"
        })
        .collect::<Vec<_>>()
        .join("\n")
        .replace("\n\n» ", "\n• ")
        .replace("» ", "\n• ")
        .replace("• • •", "")
        .replace("► ", "")
        .replace("◙ ", "")
        .replace("Thesaurus<sup>+", "\n\nThesaurus")
        .replace("BrE BrE//", "BrE /")
        .replace("NAmE NAmE//", "NAmE /");

    let mut section = Section {
        name,
        ..Section::default()
    };
    let mut runs = parse(&cleaned, &mut section);
    let text = runs.iter().map(|r| r.text.as_str()).collect::<String>();
    // Spaces between removed media links don't constitute a text entry.
    if text.trim().is_empty() || (!section.audio.is_empty() && text.trim() == word) {
        return section;
    }
    let mut pronunciation = String::new();
    let mut part = String::new();
    let mut rest = text.trim_start();
    let mut found = false;
    for _ in 0..2 {
        // Some dictionaries separate homographs with an em dash.
        let candidate = if found {
            rest.strip_prefix('—').unwrap_or(rest)
        } else {
            rest
        };
        let Some(head) = candidate.get(..word.len()) else {
            break;
        };
        if head.to_lowercase() != word.to_lowercase()
            || !candidate[word.len()..].starts_with(char::is_whitespace)
        {
            break;
        }
        let tail = &candidate[word.len()..];
        if !tail
            .trim_start_matches([' ', '\t'])
            .starts_with(['\n', '/', '['])
        {
            break;
        }
        rest = tail.trim_start();
        found = true;
    }
    if found {
        for _ in 0..3 {
            if let Some(ipa) = rest
                .strip_prefix('/')
                .and_then(|s| s.split_once('/'))
                .filter(|(ipa, _)| {
                    ipa.len() < 80 && !ipa.contains('\n') && pronunciation.is_empty()
                })
            {
                pronunciation = ipa.0.trim().to_owned();
                rest = ipa.1.trim_start();
                continue;
            }
            let line = rest.lines().next().unwrap_or_default().trim();
            if line.starts_with("BrE /") && pronunciation.is_empty() {
                let sounds = line
                    .split(';')
                    .filter_map(|part| part.split('/').nth(1))
                    .filter(|sound| !sound.is_empty())
                    .collect::<Vec<_>>();
                if let Some(first) = sounds.first() {
                    pronunciation = if sounds.last() != Some(first) {
                        sounds.join(" ; ")
                    } else {
                        first.to_string()
                    };
                    rest = rest[line.len()..].trim_start();
                    continue;
                }
            }
            if line.starts_with('[')
                && line.ends_with(']')
                && line.len() < 70
                && pronunciation.is_empty()
            {
                pronunciation = line[1..line.len() - 1].to_owned();
            } else if line.len() < 80
                && line.split_whitespace().next().is_some_and(part_of_speech)
                && (line.split_whitespace().count() == 1
                    || line.contains('[')
                    || line.contains(" , "))
            {
                if part.is_empty() {
                    part = line.to_owned();
                } else if line != part {
                    break;
                }
            } else {
                break;
            }
            rest = rest[line.len()..].trim_start();
        }
    }
    let skip = text.len() - rest.len();
    if skip > 0 && !rest.is_empty() {
        let mut remaining = skip;
        for run in &mut runs {
            let n = remaining.min(run.text.len());
            run.text.drain(..n);
            remaining -= n;
            if remaining == 0 {
                break;
            }
        }
    }
    runs.retain(|r| !r.text.is_empty());
    section.pronunciation = pronunciation;
    section.part = part;
    section.runs = runs;
    section
}

fn read_media(path: String, events: &mut Parser<'_>, end: TagEnd) -> Media {
    let mut label = String::new();
    for event in events {
        match event {
            Event::End(tag) if tag == end => break,
            Event::Text(text) | Event::Code(text) => label.push_str(&text),
            _ => {}
        }
    }
    Media { path, label }
}

fn parse(md: &str, section: &mut Section) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut pending = String::new();
    let mut bold = 0u32;
    let mut italic = 0u32;
    let mut link = None;
    let mut events = Parser::new(md);
    while let Some(event) = events.next() {
        match event {
            Event::Start(Tag::Image { dest_url, .. }) => {
                let item = read_media(dest_url.into_string(), &mut events, TagEnd::Image);
                section.add_media(item, true);
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                let path = dest_url.split(['?', '#']).next().unwrap_or_default();
                let ext = path
                    .rsplit_once('.')
                    .map(|(_, ext)| ext.to_ascii_lowercase());
                if matches!(
                    ext.as_deref(),
                    Some(
                        "wav"
                            | "mp3"
                            | "ogg"
                            | "m4a"
                            | "spx"
                            | "wma"
                            | "amr"
                            | "mid"
                            | "opus"
                            | "flac"
                    )
                ) {
                    let item = read_media(dest_url.into_string(), &mut events, TagEnd::Link);
                    section.add_media(item, false);
                } else {
                    link = lookup_word(&dest_url);
                }
            }
            Event::End(TagEnd::Link) => {
                link = None;
            }
            Event::Start(Tag::Strong | Tag::Heading { .. }) => bold += 1,
            Event::End(TagEnd::Strong) => bold -= 1,
            Event::End(TagEnd::Heading(_)) => {
                bold -= 1;
                pending.push_str("\n\n");
            }
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic -= 1,
            Event::Text(t) | Event::Code(t) => {
                if !pending.is_empty() {
                    runs.push(Run {
                        text: std::mem::take(&mut pending),
                        ..Run::default()
                    });
                }
                runs.push(Run {
                    text: t.into_string(),
                    bold: bold > 0 || link.is_some(),
                    italic: italic > 0,
                    link: link.clone(),
                });
            }
            Event::Start(Tag::Item) => pending.push_str("• "),
            Event::End(TagEnd::Paragraph)
                if !pending.ends_with('\n') && (!runs.is_empty() || !pending.is_empty()) =>
            {
                pending.push_str("\n\n")
            }
            Event::SoftBreak | Event::HardBreak | Event::End(TagEnd::Item) => pending.push('\n'),
            Event::Rule => pending.push_str("\n—\n"),
            _ => {}
        }
    }
    if let Some(last) = runs.last_mut() {
        last.text.truncate(last.text.trim_end().len());
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(word: &str, name: &str, html: &str) -> String {
        super::preview(word, name, html, None)
    }

    #[test]
    fn autocomplete_uses_the_first_visible_sense_and_skips_media() {
        let markup = r#"<div style="display:none"><span class="def">hidden</span></div>
            <p>Verb forms</p><span class="def">to <b>look</b> &amp; see</span>
            <span class="def">next meaning</span>"#;
        assert_eq!(preview("see", "English", markup), "to look & see");
        assert_eq!(
            preview("see", "English", "<p>verb</p><p>A1 [T] to notice:</p>"),
            "to notice"
        );
        assert_eq!(
            preview("see", "Audio", r#"<a href="/res/Audio/see.mp3">see</a>"#),
            ""
        );
        let long = preview("word", "Book", &"中文字".repeat(100));
        assert_eq!(long.chars().count(), 141);
        assert!(long.ends_with('…'));
    }

    #[test]
    fn autocomplete_distinguishes_a_sense_from_labels_and_navigation() {
        for (lines, expected) in [
            (
                "/liːf/\nnoun 名词 plural 复数形式\na part of a plant",
                "a part of a plant",
            ),
            ("n informal\na page", "a page"),
            ("leaf¹\nnoun\n1. [C] part of a book", "part of a book"),
            ("[li:f] - ※ ★★★\n叶子", "叶子"),
            (
                "aep /li:f/ noun [C]\nThesaurus+: ↑Plants\nMain Entry: ↑tree",
                "",
            ),
            ("⇒ leaf", ""),
            (
                "This word or phrase is not in this dictionary, but is in another.",
                "",
            ),
        ] {
            assert_eq!(preview_line("leaf", lines), expected, "{lines}");
        }
        assert_eq!(
            preview(
                "leaf",
                "Bilingual",
                r#"<p>word forms</p><span class="dcn">叶子</span>"#
            ),
            "叶子"
        );
    }

    #[test]
    fn collects_only_local_images_and_pronunciations() {
        let entry = section("pear", "English UK".into(),
            "![pear](pic/pear%20tree.jpg) ![duplicate](/pic/pear%20tree.jpg) ![other](https://example.org/a.png) ![skip](/res/other/a.png)\n\n[audio](/res/English%20UK/uk/pear.spx) [pear](pear.MP3) [skip](../a.mp3)");
        assert_eq!(entry.images.len(), 1);
        assert_eq!(entry.images[0].path, "pic/pear tree.jpg");
        assert_eq!(entry.images[0].label, "pear");
        assert_eq!(entry.audio.len(), 2);
        assert_eq!(entry.audio[0].path, "uk/pear.spx");
        assert_eq!(entry.audio[1].label, "pear");
        assert!(entry.runs.is_empty());
    }

    #[test]
    fn separates_metadata_and_preserves_styled_lookup_targets() {
        let entry = section("pear", "English".into(), "**pear** [audio](/res/en/pear.spx)  \n/peə/ **noun**  \n[**梨**](/lookup?word=pear+tree) *fruit* [more](https://example.org)");
        assert_eq!(entry.pronunciation, "peə");
        assert_eq!(entry.part, "noun");
        assert_eq!(entry.runs[0].text, "梨");
        assert!(entry.runs[0].bold);
        assert_eq!(entry.runs[0].link.as_deref(), Some("pear tree"));
        assert!(entry.runs.iter().any(|r| r.italic && r.text == "fruit"));
        assert!(entry.runs.last().unwrap().link.is_none());
    }
}
