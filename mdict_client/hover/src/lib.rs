//! Hit testing for dictionary lookups. Platform objects never leave the worker thread.
use unicode_segmentation::UnicodeSegmentation;

#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;

#[cfg(any(windows, target_os = "macos"))]
pub use platform::{Reader, allowed};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub x: f32,
    pub y: f32,
    pub display: Option<u64>,
}

pub fn word_at(s: &str, byte: usize) -> Option<&str> {
    s.unicode_word_indices().find_map(|(start, word)| {
        (start <= byte
            && byte < start + word.len()
            && word.len() <= 128
            && word.chars().any(char::is_alphabetic))
        .then_some(word)
    })
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn allowed() -> bool {
    false
}

pub enum Event {
    Hide,
    Show(Position, String),
    Unavailable,
}

// Dropping the receiver stops the worker. Native calls, including COM initialization,
// stay on this thread, never on GPUI's foreground or a migrating async executor.
#[cfg(any(windows, target_os = "macos"))]
pub fn watch() -> async_channel::Receiver<Event> {
    use std::time::{Duration, Instant};
    let (send, recv) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let Some(reader) = Reader::new() else {
            let _ = send.send_blocking(Event::Unavailable);
            return;
        };
        let mut last = None;
        let mut moved = Instant::now();
        let mut checked = false;
        let mut visible = false;
        while !send.is_closed() {
            std::thread::sleep(Duration::from_millis(80));
            if send.is_closed() {
                break;
            }
            let point = reader.pointer();
            if point != last {
                if visible && send.send_blocking(Event::Hide).is_err() {
                    break;
                }
                visible = false;
                checked = false;
                moved = Instant::now();
                last = point;
            } else if !checked && moved.elapsed() >= Duration::from_millis(500) {
                checked = true;
                if let Some(p) = point
                    && let Some((pos, text)) = reader.lookup(p)
                    && reader.pointer() == point
                    && !text.starts_with("mdict_")
                {
                    if send.send_blocking(Event::Show(pos, text)).is_err() {
                        break;
                    }
                    visible = true;
                }
            }
        }
    });
    recv
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn watch() -> async_channel::Receiver<Event> {
    let (tx, rx) = async_channel::bounded(1);
    let _ = tx.try_send(Event::Unavailable);
    rx
}

#[cfg(test)]
mod tests {
    use super::word_at;
    #[test]
    fn selects_only_the_word_under_the_pointer() {
        let text = "  café, don't! 語";
        assert_eq!(word_at(text, 4), Some("café"));
        assert_eq!(word_at(text, 7), None);
        assert_eq!(word_at(text, 0), None);
        assert_eq!(word_at(text, 12), Some("don't"));
        assert_eq!(word_at(text, text.find('語').unwrap()), Some("語"));
        assert_eq!(word_at(text, text.len()), None);
        assert_eq!(word_at("123", 1), None);
    }
}
