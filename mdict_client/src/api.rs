use crate::entry::Entry;
use anyhow::{Context, Result, ensure};
use gpui::RenderImage;
use image::{Frame, ImageReader, Limits};
use serde::Deserialize;
use std::{sync::Arc, time::Duration};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::{Body, http::Response};
use url::Url;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookupAction {
    Retry,
    SearchAll,
    Settings,
}

pub fn lookup_action(error: &anyhow::Error, all: bool) -> Option<LookupAction> {
    use ureq::Error::StatusCode;
    match error.downcast_ref::<ureq::Error>()? {
        StatusCode(401 | 403) => Some(LookupAction::Settings),
        StatusCode(404) if !all => Some(LookupAction::SearchAll),
        StatusCode(408 | 429 | 500..=599) => Some(LookupAction::Retry),
        StatusCode(_) => None,
        _ => Some(LookupAction::Retry),
    }
}

fn content_type(response: &Response<Body>) -> &str {
    response
        .headers()
        .get("Content-Type")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        .unwrap_or_default()
}

fn read_text(mut response: Response<Body>, expected: &str) -> Result<String> {
    ensure!(
        content_type(&response) == expected,
        "Unexpected response. Check that the endpoint points to mdict_svr."
    );
    response
        .body_mut()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_to_string()
        .context("Could not read the server response.")
}

#[derive(Clone, Deserialize)]
pub struct Dictionary {
    pub name: String,
    #[serde(default)]
    pub title: String,
    pub entries: u64,
}

impl Dictionary {
    pub fn label(&self) -> &str {
        if self.title.trim().is_empty() || self.title == "Title (No HTML code allowed)" {
            &self.name
        } else {
            &self.title
        }
    }
}

#[derive(Deserialize)]
pub struct Catalog {
    pub dictionaries: Vec<Dictionary>,
    #[serde(default)]
    pub ordered_lookup: bool,
}

#[derive(Clone)]
pub struct Server {
    base: Url,
    token: Arc<str>,
    agent: ureq::Agent,
    pub ordered_lookup: bool,
    pub all: Arc<[String]>,
}

pub fn endpoint(input: &str) -> Result<Url> {
    let mut url = Url::parse(input.trim())
        .context("Enter a complete server URL including http:// or https://")?;
    ensure!(
        matches!(url.scheme(), "http" | "https") && url.host().is_some(),
        "Use an HTTP or HTTPS endpoint."
    );
    ensure!(
        url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "Enter the server address without credentials, query parameters or fragments."
    );
    if !url.path().ends_with('/') {
        url.path_segments_mut().unwrap().push("");
    }
    Ok(url)
}

impl Server {
    pub fn new(input: &str, token: &str) -> Result<Self> {
        let base = endpoint(input)?;
        let token = token.trim();
        ensure!(
            !token.is_empty() && token.bytes().all(|b| b.is_ascii_graphic()),
            "Enter a valid access token."
        );
        let config = ureq::Agent::config_builder()
            .tls_config(
                TlsConfig::builder()
                    .provider(TlsProvider::NativeTls)
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(REQUEST_TIMEOUT));
        let config = if matches!(base.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")) {
            config.proxy(None)
        } else {
            config
        };
        Ok(Self {
            base,
            token: Arc::from(token),
            agent: config.build().into(),
            ordered_lookup: false,
            all: Arc::default(),
        })
    }

    pub fn address(&self) -> &str {
        self.base.as_str()
    }

    fn request(&self, url: Url, accept: &str, timeout: Duration) -> Result<Response<Body>> {
        let response = self
            .agent
            .get(url.as_str())
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", accept)
            .config()
            .timeout_global(Some(timeout))
            .build()
            .call()
            .context("Cannot reach the server. Check the address and connection.")?;
        let status = response.status().as_u16();
        let message = match status {
            200 => return Ok(response),
            401 | 403 => "Access denied. Check your token in Settings.".into(),
            404 if url.path().ends_with("/lookup") => {
                "No entry found. Try another word or dictionary.".into()
            }
            300..=399 => {
                "The server redirected the request. Enter its final address directly.".into()
            }
            404 if accept == "audio/*" => "This recording is missing from the dictionary.".into(),
            429 => "Too many requests. Try again in a moment.".into(),
            500..=599 if accept == "audio/*" => {
                format!("Recording temporarily unavailable (HTTP {status}).")
            }
            408 | 500..=599 => format!("Server temporarily unavailable (HTTP {status})."),
            _ => format!("Server returned HTTP {status}. Check the endpoint."),
        };
        // Preserve the status for recovery without displaying server-supplied text.
        Err(anyhow::Error::new(ureq::Error::StatusCode(status)).context(message))
    }

    fn get(&self, url: Url, kind: &str) -> Result<String> {
        read_text(self.request(url, kind, REQUEST_TIMEOUT)?, kind)
    }

    // Never resolve publisher paths as URLs. Keep the configured origin and
    // any reverse-proxy prefix, and encode each component exactly once.
    fn resource_url(&self, dictionary: &str, path: &str) -> Result<Url> {
        let mut url = self.base.join("res/")?;
        {
            let mut segments = url.path_segments_mut().unwrap();
            segments.pop_if_empty();
            for part in std::iter::once(dictionary).chain(path.split('/')) {
                ensure!(
                    !matches!(part, "" | "." | "..") && !part.contains([':', '/', '\\']),
                    "Invalid dictionary resource path."
                );
                segments.push(part);
            }
        }
        Ok(url)
    }

    fn resource(&self, dictionary: &str, path: &str, media: &str) -> Result<Vec<u8>> {
        let mut response =
            self.request(self.resource_url(dictionary, path)?, media, REQUEST_TIMEOUT)?;
        let kind = content_type(&response);
        ensure!(
            kind == "application/octet-stream"
                || (media == "audio/*" && kind == "application/ogg")
                || kind.starts_with(media.trim_end_matches('*')),
            "Unexpected dictionary resource type."
        );
        response
            .body_mut()
            .with_config()
            .limit(8 << 20)
            .read_to_vec()
            .context("Could not read the dictionary resource.")
    }

    pub fn recording(&self, dictionary: &str, path: &str) -> Result<Vec<u8>> {
        self.resource(dictionary, path, "audio/*")
    }

    pub fn illustration(&self, dictionary: &str, path: &str) -> Result<Arc<RenderImage>> {
        let bytes = self.resource(dictionary, path, "image/*")?;
        let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(64 << 20);
        reader.limits(limits);
        let mut pixels = reader.decode()?.into_rgba8();
        // GPUI's sprite atlas expects BGRA.
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        Ok(Arc::new(RenderImage::new([Frame::new(pixels)])))
    }

    pub fn catalog(&self) -> Result<Catalog> {
        let raw = self.get(self.base.join("dicts")?, "application/json")?;
        let catalog = serde_json::from_str::<Catalog>(&raw).context("Invalid dictionary list.")?;
        ensure!(
            !catalog.dictionaries.is_empty(),
            "This server has no dictionaries."
        );
        Ok(catalog)
    }

    fn add_dictionaries(&self, url: &mut Url, dict: &str) {
        if dict.is_empty() {
            for name in self.all.iter() {
                url.query_pairs_mut().append_pair("dict", name);
            }
        } else {
            url.query_pairs_mut().append_pair("dict", dict);
        }
    }

    // Servers predating ordered lookups reject repeated dict fields. Ask only
    // the selected dictionaries on these servers, never an unrestricted All.
    fn individual_requests(&self, dict: &str) -> bool {
        dict.is_empty() && self.all.len() > 1 && !self.ordered_lookup
    }

    pub fn suggest(&self, dict: &str, prefix: &str) -> Result<Vec<String>> {
        if self.individual_requests(dict) {
            let mut words = Vec::new();
            for name in self.all.iter() {
                for word in self.suggest(name, prefix)? {
                    if !words.contains(&word) {
                        words.push(word);
                    }
                    if words.len() == 40 {
                        break;
                    }
                }
                if words.len() == 40 {
                    break;
                }
            }
            if !prefix.contains(['*', '?']) {
                words.sort();
            }
            return Ok(words);
        }
        #[derive(Deserialize)]
        struct Suggestions {
            words: Vec<String>,
        }
        let mut url = self.base.join("suggest")?;
        url.query_pairs_mut().append_pair("prefix", prefix);
        self.add_dictionaries(&mut url, dict);
        Ok(serde_json::from_str::<Suggestions>(&self.get(url, "application/json")?)?.words)
    }

    fn lookup_url(&self, dict: &str, word: &str, format: &str) -> Result<Url> {
        let mut url = self.base.join("lookup")?;
        url.query_pairs_mut().append_pair("word", word.trim());
        self.add_dictionaries(&mut url, dict);
        url.query_pairs_mut().append_pair("format", format);
        Ok(url)
    }

    pub fn sections(&self, dict: &str, word: &str) -> Result<Vec<Entry>> {
        if self.individual_requests(dict) {
            let mut entries = Vec::new();
            for name in self.all.iter() {
                match self.request_sections(name, word) {
                    Ok(sections) => entries.extend(sections),
                    Err(e)
                        if matches!(
                            e.downcast_ref::<ureq::Error>(),
                            Some(ureq::Error::StatusCode(404))
                        ) => {}
                    Err(e) => return Err(e),
                }
            }
            ensure!(
                !entries.is_empty(),
                "No entry found. Try another word or dictionary."
            );
            return Ok(entries);
        }
        let entries = self.request_sections(dict, word)?;
        ensure!(!entries.is_empty(), "This entry has no readable content.");
        Ok(entries)
    }

    fn request_sections(&self, dict: &str, word: &str) -> Result<Vec<Entry>> {
        // A cold All lookup may need to open resources across many dictionaries.
        // Give just the full entry more time. Suggestions and hover stay short.
        let timeout = if dict.is_empty() {
            Duration::from_secs(30)
        } else {
            REQUEST_TIMEOUT
        };
        let response = self.request(
            self.lookup_url(dict, word, "reader")?,
            "application/json",
            timeout,
        )?;
        // Servers predating the reader format default to HTML for unknown formats.
        if content_type(&response) == "text/html" {
            let mut entry = self.lookup(dict, word)?;
            entry.name = dict.to_owned();
            return Ok(vec![entry]);
        }
        Entry::from_reader(&read_text(response, "application/json")?)
            .context("Invalid dictionary entry.")
    }

    pub fn lookup(&self, dict: &str, word: &str) -> Result<Entry> {
        let entry = if self.individual_requests(dict) {
            Entry::combine(self.sections(dict, word)?)
        } else {
            let raw = self.get(self.lookup_url(dict, word, "md")?, "text/markdown")?;
            Entry::for_word(word, &raw)
        };
        ensure!(
            !entry.text.trim().is_empty(),
            "This entry has no readable text."
        );
        Ok(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
    };

    #[test]
    fn keeps_base_paths_and_rejects_embedded_secrets() {
        assert_eq!(
            endpoint(" http://localhost:8080/base ")
                .unwrap()
                .join("dicts")
                .unwrap()
                .as_str(),
            "http://localhost:8080/base/dicts"
        );
        for invalid in [
            "file:///tmp",
            "https://name:pass@example.org",
            "http://localhost?token=xyz",
            "",
        ] {
            assert!(endpoint(invalid).is_err());
        }
    }

    fn respond(listener: &TcpListener, path: &str, kind: &str, body: &[u8]) {
        let (mut stream, _) = listener.accept().unwrap();
        let lines = BufReader::new(&stream)
            .lines()
            .map(Result::unwrap)
            .take_while(|line| !line.is_empty())
            .collect::<Vec<_>>();
        assert_eq!(lines[0], format!("GET {path} HTTP/1.1"));
        assert!(
            lines
                .iter()
                .any(|line| line.eq_ignore_ascii_case("authorization: Bearer fixture"))
        );
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
        stream.write_all(body).unwrap();
    }

    #[test]
    fn authenticates_and_scopes_encoded_lookups() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server::new(
            &format!("http://{}/base", listener.local_addr().unwrap()),
            "fixture",
        )
        .unwrap();
        let worker = thread::spawn(move || {
            for (path, kind, body) in [
                (
                    "/base/dicts",
                    "application/json",
                    r#"{"dictionaries":[{"name":"English & 中文","entries":30}]}"#,
                ),
                (
                    "/base/lookup?word=C%2B%2B+%26+%23&dict=English+%26+%E4%B8%AD%E6%96%87&format=md",
                    "text/markdown",
                    "**language** [noun](/lookup?word=noun)",
                ),
            ] {
                respond(&listener, path, kind, body.as_bytes());
            }
        });
        let dict = server.catalog().unwrap().dictionaries.remove(0);
        assert_eq!(
            server.lookup(&dict.name, "C++ & #").unwrap().text.as_ref(),
            "language noun"
        );
        worker.join().unwrap();
    }

    #[test]
    fn loads_images_from_their_own_dictionary_with_authentication() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server::new(
            &format!("http://{}/base", listener.local_addr().unwrap()),
            "fixture",
        )
        .unwrap();
        let worker = thread::spawn(move || {
            let json = r#"[
                {"name":"A","pronunciation":"","part":"noun","runs":[
                    {"text":"果 ","bold":true,"italic":false},
                    {"text":"pear","bold":false,"italic":true,"link":"pear"}
                ]},
                {"name":"B 中文","pronunciation":"","part":"","runs":[],
                 "images":[{"path":"fruit/red #1.png","label":"pear"}]}
            ]"#;
            let mut png = std::io::Cursor::new(Vec::new());
            image::RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]))
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();
            for (path, kind, body) in [
                (
                    "/base/lookup?word=pear&format=reader",
                    "application/json",
                    json.as_bytes(),
                ),
                (
                    "/base/res/B%20%E4%B8%AD%E6%96%87/fruit/red%20%231.png",
                    "image/png",
                    png.get_ref().as_slice(),
                ),
            ] {
                respond(&listener, path, kind, body);
            }
        });
        let sections = server.sections("", "pear").unwrap();
        assert_eq!(sections.len(), 2);
        assert_eq!(&sections[0].text[sections[0].links[0].0.clone()], "pear");
        assert_eq!(sections[0].styles.len(), 2);
        assert!(sections[0].images.is_empty());
        let image = server
            .illustration(&sections[1].name, &sections[1].images[0].path)
            .unwrap();
        assert_eq!(image.as_bytes(0).unwrap(), &[3, 2, 1, 255]);
        worker.join().unwrap();
    }

    #[test]
    fn loads_audio_only_entries_without_guessing_the_format_from_the_path() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server::new(
            &format!("http://{}/dict", listener.local_addr().unwrap()),
            "fixture",
        )
        .unwrap();
        let worker = thread::spawn(move || {
            respond(
                &listener,
                "/dict/lookup?word=apple&format=reader",
                "application/json",
                br#"[{"name":"English UK","part":"","pronunciation":"","runs":[],
                    "audio":[{"path":"uk/a #1.spx","label":"audio"}]}]"#,
            );
            // /res can transcode a Speex resource to WAV on the fly.
            let path = "/dict/res/English%20UK/uk/a%20%231.spx";
            respond(&listener, path, "audio/wav; rate=44100", b"RIFF\x00\xff");
            respond(&listener, path, "text/html", b"unexpected response");
        });
        let entry = server.sections("", "apple").unwrap().remove(0);
        assert!(entry.text.is_empty());
        assert_eq!(entry.audio[0].label, "UK");
        let path = &entry.audio[0].path;
        assert_eq!(
            server.recording(&entry.name, path).unwrap(),
            b"RIFF\x00\xff"
        );
        assert!(server.recording(&entry.name, path).is_err());
        worker.join().unwrap();
    }

    #[test]
    fn falls_back_to_markdown_on_older_servers() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server::new(
            &format!("http://{}", listener.local_addr().unwrap()),
            "fixture",
        )
        .unwrap();
        let worker = thread::spawn(move || {
            respond(
                &listener,
                "/lookup?word=apple&dict=A&format=reader",
                "text/html",
                b"<html></html>",
            );
            respond(
                &listener,
                "/lookup?word=apple&dict=A&format=md",
                "text/markdown",
                b"round fruit",
            );
        });
        let entries = server.sections("A", "apple").unwrap();
        assert_eq!(entries[0].text.as_ref(), "round fruit");
        worker.join().unwrap();
    }

    #[test]
    fn rejects_absolute_or_traversing_resource_paths() {
        let server = Server::new("http://localhost/base/", "fixture").unwrap();
        for path in [
            "",
            "/foo",
            "//example.com/x",
            "https://example.com/x",
            "../x",
            "art/../x",
            "a\\b",
        ] {
            assert!(server.resource_url("English", path).is_err());
        }
        assert!(server.resource_url("..", "apple.png").is_err());
    }

    #[test]
    fn offers_recovery_by_status_without_exposing_response_content() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let server = Server::new(
            &format!("http://{}", listener.local_addr().unwrap()),
            "fixture",
        )
        .unwrap();
        let worker = thread::spawn(move || {
            for status in [
                "401 Unauthorized",
                "302 Found",
                "404 Not Found",
                "503 Service Unavailable",
                "429 Too Many Requests",
            ] {
                let (mut stream, _) = listener.accept().unwrap();
                for line in BufReader::new(&stream).lines() {
                    if line.unwrap().is_empty() {
                        break;
                    }
                }
                write!(stream,
                    "HTTP/1.1 {status}\r\nLocation: /other\r\nContent-Length: 7\r\nConnection: close\r\n\r\nfixture"
                ).unwrap();
            }
        });
        use LookupAction::*;
        for (expected, action) in [
            ("Access denied", Some(Settings)),
            ("redirected", None),
            ("No entry", Some(SearchAll)),
            ("temporarily unavailable", Some(Retry)),
            ("Too many requests", Some(Retry)),
        ] {
            let error = server.lookup("English", "apple").unwrap_err();
            assert_eq!(lookup_action(&error, false), action);
            assert_eq!(
                lookup_action(&error, true),
                action.filter(|a| *a != SearchAll)
            );
            let message = error.to_string();
            assert!(message.contains(expected), "{message}");
            assert!(!message.contains("fixture"));
        }
        worker.join().unwrap();
    }

    #[test]
    fn an_interrupted_lookup_can_be_retried_but_a_format_error_cannot() {
        let issue = ureq::Error::Io(std::io::ErrorKind::ConnectionReset.into());
        let error = anyhow::Error::new(issue).context("Connection interrupted.");
        assert_eq!(lookup_action(&error, true), Some(LookupAction::Retry));
        assert_eq!(
            lookup_action(&anyhow::anyhow!("Invalid entry."), false),
            None
        );
    }
}
