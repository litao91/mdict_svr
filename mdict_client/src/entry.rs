//! Render native dictionary entries. Links are queries in the selected
//! dictionary, never URLs to open with the user's credentials.
use crate::ui::{ACCENT, MUTED};
use gpui::{FontStyle, FontWeight, HighlightStyle, SharedString, rgb};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde::Deserialize;
use std::{ops::Range, sync::Arc};

#[derive(Debug, Deserialize)]
pub struct Illustration {
    pub path: String,
    #[serde(skip)]
    pub state: ImageState,
}

#[derive(Debug, Deserialize)]
pub struct Recording {
    pub path: String,
    #[serde(default)]
    pub label: String,
}

// The reader API supplies publisher labels, often just "audio". Prefer
// explicit region markers and the naming conventions of Cambridge's store.
fn label_recordings(name: &str, audio: &mut [Recording]) {
    let mut uk = 0;
    let mut us = 0;
    let count = audio.len();
    for (index, item) in audio.iter_mut().enumerate() {
        let file = item.path.to_ascii_lowercase();
        let mut parts = file.split(['/', '_', '.']);
        let cambridge = name == "CALD4" && file.ends_with(".spx");
        let region = if parts.clone().any(|p| matches!(p, "uk" | "gb"))
            || (cambridge && file.starts_with("uk"))
        {
            Some(("UK", &mut uk))
        } else if parts.any(|p| p == "us") || cambridge {
            Some(("US", &mut us))
        } else {
            None
        };
        if let Some((label, number)) = region {
            *number += 1;
            item.label = if *number == 1 {
                label.to_owned()
            } else {
                format!("{label} {number}")
            };
        } else if item.label.trim().is_empty() || item.label.eq_ignore_ascii_case("audio") {
            item.label = if count == 1 {
                "Play".to_owned()
            } else {
                format!("Clip {}", index + 1)
            };
        }
    }
}

#[derive(Default, Debug)]
pub enum ImageState {
    #[default]
    Loading,
    Ready(Arc<gpui::RenderImage>),
    Unavailable,
}

#[derive(Deserialize)]
struct Section {
    name: String,
    pronunciation: String,
    part: String,
    runs: Vec<Run>,
    #[serde(default)]
    images: Vec<Illustration>,
    #[serde(default)]
    audio: Vec<Recording>,
}

#[derive(Deserialize)]
struct Run {
    text: String,
    bold: bool,
    italic: bool,
    link: Option<String>,
}

#[derive(Default, Debug)]
pub struct Entry {
    pub name: String,
    pub images: Vec<Illustration>,
    pub audio: Vec<Recording>,
    pub pronunciation: String,
    pub part: String,
    pub text: SharedString,
    pub styles: Vec<(Range<usize>, HighlightStyle)>,
    pub links: Vec<(Range<usize>, String)>,
}

fn lookup_word(url: &str) -> Option<String> {
    let query = url.strip_prefix("/lookup?")?.split('#').next()?;
    url::form_urlencoded::parse(query.as_bytes())
        .find(|(k, v)| k == "word" && !v.trim().is_empty())
        .map(|(_, v)| v.into_owned())
}

fn style(bold: bool, italic: bool, link: bool) -> HighlightStyle {
    HighlightStyle {
        font_weight: (bold || link).then_some(FontWeight::SEMIBOLD),
        font_style: italic.then_some(FontStyle::Italic),
        color: if link {
            Some(rgb(ACCENT).into())
        } else if italic {
            Some(rgb(MUTED).into())
        } else {
            None
        },
        ..Default::default()
    }
}

impl Entry {
    pub fn from_reader(json: &str) -> serde_json::Result<Vec<Self>> {
        let sections = serde_json::from_str::<Vec<Section>>(json)?;
        Ok(sections
            .into_iter()
            .map(|mut section| {
                label_recordings(&section.name, &mut section.audio);
                let mut entry = Self {
                    name: section.name,
                    pronunciation: section.pronunciation,
                    part: section.part,
                    images: section.images,
                    audio: section.audio,
                    ..Default::default()
                };
                let mut text = String::new();
                for run in section.runs {
                    let start = text.len();
                    text.push_str(&run.text);
                    let range = start..text.len();
                    if run.bold || run.italic || run.link.is_some() {
                        entry.styles.push((
                            range.clone(),
                            style(run.bold, run.italic, run.link.is_some()),
                        ));
                    }
                    if let Some(word) = run.link {
                        entry.links.push((range, word));
                    }
                }
                entry.text = text.into();
                entry
            })
            .filter(|entry| {
                !entry.text.trim().is_empty() || !entry.images.is_empty() || !entry.audio.is_empty()
            })
            .collect())
    }

    pub fn append_heading(&self, text: &mut String) -> Range<usize> {
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        let start = text.len();
        text.push_str(&self.name);
        let heading = start..text.len();
        text.push('\n');
        if !self.pronunciation.is_empty() {
            text.push_str(&format!("| {} |  ", self.pronunciation));
        }
        text.push_str(&self.part);
        if !self.part.is_empty() || !self.pronunciation.is_empty() {
            text.push('\n');
        }
        heading
    }

    // Older servers and compact text previews use Markdown.
    pub fn for_word(word: &str, md: &str) -> Self {
        // The server now reserves level one for dictionary names. Older
        // releases used level two for the same section boundary.
        for (heading, divider) in [("# ", "\n\n---\n\n# "), ("## ", "\n\n---\n\n## ")] {
            let Some(sections) = md.strip_prefix(heading).filter(|s| s.contains(divider)) else {
                continue;
            };
            return Self::combine(sections.split(divider).filter_map(|section| {
                let (source, body) = section.split_once('\n')?;
                let mut entry = Self::single(word, body);
                entry.name = source.to_string();
                Some(entry)
            }));
        }
        Self::single(word, md)
    }

    // Preserve source headings, links and styles in previews, including on
    // older servers where each dictionary was fetched separately.
    pub fn combine(entries: impl IntoIterator<Item = Self>) -> Self {
        let mut combined = Self::default();
        let mut text = String::new();
        for entry in entries {
            if entry.text.trim().is_empty() {
                continue;
            }
            combined.styles.push((
                entry.append_heading(&mut text),
                HighlightStyle {
                    color: Some(rgb(MUTED).into()),
                    font_weight: Some(FontWeight::SEMIBOLD),
                    ..Default::default()
                },
            ));
            let at = text.len();
            text.push_str(&entry.text);
            combined.styles.extend(
                entry
                    .styles
                    .into_iter()
                    .map(|(r, v)| (r.start + at..r.end + at, v)),
            );
            combined.links.extend(
                entry
                    .links
                    .into_iter()
                    .map(|(r, v)| (r.start + at..r.end + at, v)),
            );
        }
        combined.text = text.into();
        combined
    }

    fn single(word: &str, md: &str) -> Self {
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
        let mut entry = Self::parse(&cleaned);
        let mut rest = entry.text.trim_start();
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
                if let Some(ipa) = rest.strip_prefix('/').and_then(|s| s.split_once('/'))
                    && ipa.0.len() < 80
                    && !ipa.0.contains('\n')
                    && entry.pronunciation.is_empty()
                {
                    entry.pronunciation = ipa.0.trim().to_owned();
                    rest = ipa.1.trim_start();
                    continue;
                }
                let line = rest.lines().next().unwrap_or_default().trim();
                if line.starts_with("BrE /") && entry.pronunciation.is_empty() {
                    let sounds = line
                        .split(';')
                        .filter_map(|part| part.split('/').nth(1))
                        .filter(|sound| !sound.is_empty())
                        .collect::<Vec<_>>();
                    if let Some(first) = sounds.first() {
                        entry.pronunciation = if sounds.last() != Some(first) {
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
                    && entry.pronunciation.is_empty()
                {
                    entry.pronunciation = line[1..line.len() - 1].to_owned();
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
                    if entry.part.is_empty() {
                        entry.part = line.to_owned();
                    } else if line != entry.part {
                        break;
                    }
                } else {
                    break;
                }
                rest = rest[line.len()..].trim_start();
            }
        }
        let skip = entry.text.len() - rest.len();
        if skip > 0 && !rest.is_empty() {
            entry.text = rest.to_owned().into();
            for range in entry
                .styles
                .iter_mut()
                .map(|v| &mut v.0)
                .chain(entry.links.iter_mut().map(|v| &mut v.0))
            {
                range.start = range.start.saturating_sub(skip);
                range.end = range.end.saturating_sub(skip);
            }
            entry.styles.retain(|v| !v.0.is_empty());
            entry.links.retain(|v| !v.0.is_empty());
        }
        entry
    }

    fn parse(md: &str) -> Self {
        let mut text = String::new();
        let mut styles = Vec::new();
        let mut links = Vec::new();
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
                    link = lookup_word(&dest_url).map(|word| (text.len(), word));
                }
                Event::End(TagEnd::Link) => {
                    media = false;
                    if let Some((start, word)) = link.take()
                        && text.len() > start
                    {
                        links.push((start..text.len(), word));
                    }
                }
                Event::Start(Tag::Strong | Tag::Heading { .. }) => bold += 1,
                Event::End(TagEnd::Strong) => bold -= 1,
                Event::End(TagEnd::Heading(_)) => {
                    bold -= 1;
                    text.push_str("\n\n");
                }
                Event::Start(Tag::Emphasis) => italic += 1,
                Event::End(TagEnd::Emphasis) => italic -= 1,
                Event::Text(t) | Event::Code(t) if !media => {
                    let start = text.len();
                    text.push_str(&t);
                    // A single run per text fragment keeps nested styles disjoint.
                    if start < text.len() && (bold > 0 || italic > 0 || link.is_some()) {
                        styles.push((
                            start..text.len(),
                            style(bold > 0, italic > 0, link.is_some()),
                        ));
                    }
                }
                Event::Start(Tag::Item) => text.push_str("• "),
                Event::End(TagEnd::Paragraph) if !text.ends_with('\n') && !text.is_empty() => {
                    text.push_str("\n\n")
                }
                Event::SoftBreak | Event::HardBreak | Event::End(TagEnd::Item) => text.push('\n'),
                Event::Rule => text.push_str("\n—\n"),
                _ => {}
            }
        }
        text.truncate(text.trim_end().len());
        for (range, _) in &mut styles {
            range.end = range.end.min(text.len());
        }
        styles.retain(|(range, _)| !range.is_empty());
        Self {
            text: text.into(),
            styles,
            links,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disambiguates_pronunciations_without_changing_resource_paths() {
        let entries = Entry::from_reader(
            r#"[
            {"name":"CALD4","runs":[],"pronunciation":"","part":"","audio":[
                {"path":"ukappen014.spx","label":"audio"},{"path":"apple.spx","label":"audio"}]},
            {"name":"OALD9","runs":[],"pronunciation":"","part":"","audio":[
                {"path":"english/uk_pron/book__gb_1.mp3"},{"path":"english/us_pron/book__us_1.mp3"},
                {"path":"books__gb_1.mp3"},{"path":"books__us_1.mp3"}]},
            {"name":"Other","runs":[],"pronunciation":"","part":"","audio":[
                {"path":"pron/pear.wav","label":"Pear"},{"path":"user.mp3","label":"audio"}]},
            {"name":"Other","runs":[],"pronunciation":"","part":"","audio":[{"path":"music.wav"}]}
        ]"#,
        )
        .unwrap();
        let labels = |i: usize| {
            entries[i]
                .audio
                .iter()
                .map(|r| r.label.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(0), ["UK", "US"]);
        assert_eq!(entries[0].audio[0].path, "ukappen014.spx");
        assert_eq!(labels(1), ["UK", "US", "UK 2", "US 2"]);
        assert_eq!(labels(2), ["Pear", "Clip 2"]);
        assert_eq!(labels(3), ["Play"]);
    }

    #[test]
    fn keeps_the_first_word_of_a_sentence() {
        assert_eq!(
            Entry::for_word("Book", "Book a ticket.").text.as_ref(),
            "Book a ticket."
        );
    }

    #[test]
    fn extracts_headword_without_moving_links() {
        let entry = Entry::for_word(
            "apple",
            "**apple**  \n**apple** /æpl/ **noun**  \n![file.jpg](file.jpg)[fruit](/lookup?word=fruit)",
        );
        let repeated = Entry::for_word("fruit", "**fruit**  \n\n—**fruit** /fruːt/  \n\nA food");
        assert_eq!(repeated.pronunciation, "fruːt");
        assert_eq!(repeated.text.as_ref(), "A food");
        assert_eq!(entry.pronunciation, "æpl");
        assert_eq!(entry.part, "noun");
        assert_eq!(&entry.text[entry.links[0].0.clone()], "fruit");
    }

    #[test]
    fn reads_current_server_headings_and_omits_speex_controls() {
        let md = "**apple**  \n**apple** [audio](/res/CALD4/uk.spx) /æpl/ **noun**  \nfruit";
        let single = Entry::for_word("apple", md);
        assert_eq!(single.pronunciation, "æpl");
        assert_eq!(single.text.as_ref(), "fruit");
        let all = Entry::for_word(
            "apple",
            &format!("# CALD4\n\n{md}\n\n---\n\n# Oxford\n\n## apple\n\nfruit"),
        );
        assert_eq!(
            all.text.as_ref(),
            "CALD4\n| æpl |  noun\nfruit\n\nOxford\nfruit"
        );
    }

    #[test]
    fn merges_dictionaries_without_duplicate_titles() {
        let e = Entry::for_word(
            "pear",
            "## One\n\n**pear**  \n/peə/ noun\n\n[fruit](/lookup?word=fruit)\n\n---\n\n## Two\n\npear\n\n[梨](/lookup?word=梨)",
        );
        assert_eq!(e.links.len(), 2);
        assert!(!e.text.contains("pear"));
        for (r, label) in &e.links {
            assert_eq!(&e.text[r.clone()], label);
        }
    }

    #[test]
    fn preserves_unicode_style_ranges_and_scopes_links() {
        let entry = Entry::parse(
            "**café** *noun* [**tea** house](/lookup?word=tea+house&dict=Elsewhere) [site](https://example.com/) [Listen](/res/en/test.wav)",
        );
        assert_eq!(entry.text.as_ref(), "café noun tea house site");
        assert_eq!(entry.links.len(), 1);
        let (range, word) = &entry.links[0];
        assert_eq!(&entry.text[range.clone()], "tea house");
        assert_eq!(word, "tea house");
        assert_eq!(entry.styles.len(), 4);
        assert!(entry.styles.windows(2).all(|s| s[0].0.end <= s[1].0.start));
    }
}
