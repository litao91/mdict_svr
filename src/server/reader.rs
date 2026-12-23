//! Text-only reader view matching mdict_client's entry renderer. Keep offsets on
//! the Rust side so the browser never has to translate UTF-8 indices to UTF-16.
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde::Serialize;

#[derive(Serialize)]
pub(super) struct Section {
    name: String,
    pronunciation: String,
    part: String,
    pub(super) runs: Vec<Run>,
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

pub(super) fn section(word: &str, name: String, md: &str) -> Section {
    // Some HTML exporters indent the whole entry as a Markdown code block.
    // Keep paragraphs, omit navigation controls and unplayable media.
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

    let mut runs = parse(&cleaned);
    let text = runs.iter().map(|r| r.text.as_str()).collect::<String>();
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
                && matches!(
                    line.split_whitespace().next(),
                    Some(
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
                )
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
    Section {
        name,
        pronunciation,
        part,
        runs,
    }
}

fn parse(md: &str) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut pending = String::new();
    let mut bold = 0u32;
    let mut italic = 0u32;
    let mut link = None;
    let mut media = false;
    let mut image = false;
    for event in Parser::new(md) {
        match event {
            Event::Start(Tag::Image { .. }) => image = true,
            Event::End(TagEnd::Image) => image = false,
            _ if image => {}
            Event::Start(Tag::Link { dest_url, .. }) => {
                media = dest_url.starts_with("/res/")
                    && [".wav", ".mp3", ".ogg", ".m4a", ".spx"]
                        .iter()
                        .any(|ext| dest_url.ends_with(ext));

                link = lookup_word(&dest_url);
            }
            Event::End(TagEnd::Link) => {
                media = false;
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
            Event::Text(t) | Event::Code(t) if !media => {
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
