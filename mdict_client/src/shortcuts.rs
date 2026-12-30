//! Reader commands are scoped to the connected window, never the token form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Search,
    SaveWord,
    SavedWords,
    History(isize),
    Dictionary(isize),
    Zoom(i32),
    ResetZoom,
    Hover,
    Pronounce(usize),
    Copy,
    Help,
    Settings,
}

pub fn command(key: &str, shift: bool) -> Option<Command> {
    use Command::*;
    match (key, shift) {
        ("f" | "k" | "l", false) => Some(Search),
        ("d", false) => Some(SaveWord),
        ("b", false) => Some(SavedWords),
        ("[", false) => Some(History(-1)),
        ("]", false) => Some(History(1)),
        ("up", false) => Some(Dictionary(-1)),
        ("down", false) => Some(Dictionary(1)),
        ("=" | "+", _) => Some(Zoom(1)),
        ("-", false) => Some(Zoom(-1)),
        ("0", false) => Some(ResetZoom),
        ("h" | "H", true) => Some(Hover),
        ("p" | "P", _) => Some(Pronounce(usize::from(shift))),
        ("enter", false) => Some(Copy),
        ("/", false) => Some(Help),
        (",", false) => Some(Settings),
        _ => None,
    }
}

pub fn adjacent(current: usize, count: usize, delta: isize) -> Option<usize> {
    (count > 0).then(|| (current as isize + delta).rem_euclid(count as isize) as usize)
}

pub const PRIMARY: &str = if cfg!(target_os = "macos") {
    "⌘"
} else {
    "Ctrl"
};

pub const HELP: &[(&str, &str)] = &[
    ("Focus and select search", "F / K"),
    ("Previous / next dictionary", "↑ / ↓"),
    ("Back / forward", "[ / ]"),
    ("Copy definition", "Enter"),
    ("Save word / show saved", "D / B"),
    ("First recording", "P / F8"),
    ("Second recording", "Shift + P / Shift + F8"),
    ("Toggle hover lookup", "Shift + H"),
    ("Larger / smaller text", "+ / −"),
    ("Reset text size", "0"),
    ("Server settings", ","),
    ("Keyboard shortcuts", "/"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_modifiers_preserve_editing_keys() {
        assert_eq!(command("enter", false), Some(Command::Copy));
        assert_eq!(command("d", false), Some(Command::SaveWord));
        assert_eq!(command("b", false), Some(Command::SavedWords));
        assert_eq!(command("b", true), None);
        assert_eq!(command("up", false), Some(Command::Dictionary(-1)));
        assert_eq!(command("down", false), Some(Command::Dictionary(1)));
        assert_eq!(command("h", true), Some(Command::Hover));
        assert_eq!(command("h", false), None);
        assert_eq!(command("p", false), Some(Command::Pronounce(0)));
        assert_eq!(command("P", true), Some(Command::Pronounce(1)));
        assert_eq!(command("c", false), None);
        assert_eq!(command("v", false), None);
        assert_eq!(command("/", false), Some(Command::Help));
    }

    #[test]
    fn cycles_through_all_and_individual_dictionaries() {
        assert_eq!(adjacent(0, 0, 1), None);
        assert_eq!(adjacent(0, 1, -1), Some(0));
        assert_eq!(adjacent(0, 4, -1), Some(3));
        assert_eq!(adjacent(3, 4, 1), Some(0));
    }
}
