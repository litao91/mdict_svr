#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod api;
mod art;
mod audio;
mod entry;
mod field;
mod navigation;
mod preview;
#[cfg(test)]
mod server_test;
mod settings;
mod shortcuts;
mod ui;

use api::{Dictionary, Server};
use field::Field;
use gpui::{prelude::*, *};
use navigation::{History, Lookup, Visit};
use preview::Preview;
use settings::Settings;
use std::{cell::RefCell, rc::Rc};

// Only a single server is remembered. The keychain account binds the token to
// its exact normalized endpoint, independent of any editable settings file.
const KEYCHAIN: &str = "mdict-client";
struct Dwell {
    position: Point<Pixels>,
    _timer: Task<()>,
    card: Option<Entity<Preview>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Options,
    Sources,
    Shortcuts,
}

const DEFAULT_FONT_SIZE: i32 = 17;

struct Reader {
    prefs: Settings,
    address: Entity<Field>,
    token: Entity<Field>,
    search: Entity<Field>,
    server: Option<Server>,
    dictionaries: Vec<Dictionary>,
    current: usize,
    editing: bool,
    connecting: bool,
    remember: bool,
    notice: String,
    word: String,
    sections: Vec<entry::Entry>,
    playback: audio::Playback,
    expanded_audio: Option<usize>,
    illustrations: Vec<Task<()>>,
    enlarged: Option<ui::Viewer>,
    error: Option<anyhow::Error>,
    history: History,
    showing_saved: bool,
    saved_scroll: UniformListScrollHandle,
    feedback: Option<(String, Task<()>)>,
    snapback: Option<String>,
    suggestions: Vec<String>,
    suggestion_task: Option<Task<()>>,
    list_scroll: ScrollHandle,
    source_scroll: ScrollHandle,
    menu: Option<Menu>,
    order_editor: Option<ui::OrderEditor>,
    lookup: Option<Task<()>>,
    dwell: Option<Dwell>,
    desktop: Option<Task<()>>,
    popup: Option<WindowHandle<Preview>>,
    scroll: ScrollHandle,
}

impl Reader {
    fn new(w: &mut Window, cx: &mut Context<Self>) -> Self {
        let prefs = Settings::load();
        let address = cx.new(|cx| {
            let mut input = Field::new("http://127.0.0.1:8080", art::Icon::Server, cx);
            input.set(prefs.endpoint.clone(), cx);
            input
        });
        address.read(cx).focus.clone().focus(w, cx);
        let token = cx.new(|cx| Field::new("Paste your access token", art::Icon::Key, cx));
        let search = cx.new(|cx| Field::new("Search", art::Icon::Search, cx));
        cx.subscribe(&search, |s, _, _: &field::Edited, cx| s.edited(cx))
            .detach();
        if prefs.remember {
            let credentials = cx.read_credentials(KEYCHAIN);
            cx.spawn(async move |this, cx| {
                if let Ok(Some((endpoint, secret))) = credentials.await
                    && let Ok(secret) = String::from_utf8(secret)
                {
                    let _ = this.update(cx, |s, cx| {
                        if s.server.is_none()
                            && !s.connecting
                            && s.token.read(cx).value.is_empty()
                            && endpoint == s.address.read(cx).value
                            && endpoint == s.prefs.endpoint
                        {
                            s.connect(&secret, false, cx);
                        }
                    });
                }
            })
            .detach();
        }
        Self {
            remember: prefs.remember,
            prefs,
            address,
            token,
            search,
            server: None,
            dictionaries: vec![],
            current: 0,
            editing: true,
            connecting: false,
            notice: String::new(),
            word: String::new(),
            sections: Vec::new(),
            playback: audio::Playback::default(),
            expanded_audio: None,
            illustrations: Vec::new(),
            enlarged: None,
            error: None,
            history: History::default(),
            showing_saved: false,
            saved_scroll: UniformListScrollHandle::default(),
            feedback: None,
            snapback: None,
            suggestions: Vec::new(),
            suggestion_task: None,
            list_scroll: ScrollHandle::new(),
            source_scroll: ScrollHandle::new(),
            menu: None,
            order_editor: None,
            lookup: None,
            dwell: None,
            desktop: None,
            popup: None,
            scroll: ScrollHandle::new(),
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.editing {
            let token = self.token.read(cx).value.clone();
            self.connect(&token, true, cx);
        } else {
            let query = self.search.read(cx).value.trim().to_owned();
            self.snapback = None;
            self.open_word(query, cx);
        }
    }

    fn connect(&mut self, token: &str, save: bool, cx: &mut Context<Self>) {
        if self.connecting {
            return;
        }
        let address = &self.address.read(cx).value;
        let mut server = match Server::new(address, token) {
            Ok(server) => server,
            Err(e) => {
                self.notice = e.to_string();
                cx.notify();
                return;
            }
        };
        self.connecting = true;
        self.notice.clear();
        cx.notify();
        let api = server.clone();
        let catalog = cx.background_spawn(async move { api.catalog() });
        let secret = token.trim().to_owned();
        let remember = self.remember;
        let previously_saved = self.prefs.remember;
        cx.spawn(async move |this, cx| {
            let result = catalog.await;
            let mut warning = String::new();
            if save && result.is_ok() && remember {
                let store = cx.update(|cx| {
                    cx.write_credentials(KEYCHAIN, server.address(), secret.as_bytes())
                });
                if store.await.is_err() {
                    warning =
                        "Connected for this session. The system credential store is unavailable."
                            .into();
                }
            }
            if save
                && result.is_ok()
                && !remember
                && previously_saved
                && cx
                    .update(|cx| cx.delete_credentials(KEYCHAIN))
                    .await
                    .is_err()
            {
                warning = "Check the system credential store to remove the previous token.".into();
            }
            let _ = this.update_in(cx, |s, w, cx| {
                s.connecting = false;
                match result {
                    Err(error) => s.notice = error.to_string(),
                    Ok(catalog) => {
                        server.ordered_lookup = catalog.ordered_lookup;
                        let mut catalog = catalog.dictionaries;
                        catalog.insert(
                            0,
                            Dictionary {
                                name: String::new(),
                                title: "All".into(),
                                entries: 0,
                            },
                        );
                        s.current = catalog
                            .iter()
                            .position(|d| d.name == s.prefs.dictionary)
                            .unwrap_or(0);
                        s.dictionaries = catalog;
                        s.source_scroll.scroll_to_item(s.current);
                        s.prefs.endpoint = server.address().into();
                        s.prefs.dictionary = s.dictionaries[s.current].name.clone();
                        let choices = s.prefs.choices(&s.dictionaries);
                        server.all = settings::lookup_order(&s.dictionaries, &choices).into();
                        s.server = Some(server);
                        s.prefs.remember = remember && warning.is_empty();
                        s.notice = warning;
                        s.editing = false;
                        s.history = History::default();
                        s.saved_scroll = UniformListScrollHandle::default();
                        s.clear(cx);
                        s.save();
                        s.token.update(cx, |t, cx| t.set(String::new(), cx));
                        s.search.read(cx).focus.clone().focus(w, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn save(&mut self) {
        if self.prefs.save().is_err() {
            self.notice = "Could not save settings to your configuration directory.".into();
        }
    }

    fn settings(&mut self, open: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.connecting {
            return;
        }
        self.stop_desktop(cx);
        self.menu = None;
        self.enlarged = None;
        self.feedback = None;
        self.playback.stop();
        self.editing = open;
        self.remember = self.prefs.remember;
        self.notice.clear();
        self.token.update(cx, |t, cx| t.set(String::new(), cx));
        self.address
            .update(cx, |a, cx| a.set(self.prefs.endpoint.clone(), cx));
        let input = if open { &self.address } else { &self.search };
        input.read(cx).focus.clone().focus(w, cx);
        cx.notify();
    }

    fn disconnect(&mut self, cx: &mut Context<Self>) {
        self.server = None;
        self.dictionaries.clear();
        self.history = History::default();
        self.clear(cx);
        self.token.update(cx, |t, cx| t.set(String::new(), cx));
        self.remember = false;
        if !self.prefs.remember {
            self.notice = "Disconnected.".into();
            cx.notify();
            return;
        }
        self.prefs.remember = false;
        self.save();
        self.connecting = true;
        let forget = cx.delete_credentials(KEYCHAIN);
        cx.spawn(async move |this, cx| {
            let result = forget.await;
            let _ = this.update(cx, |s, cx| {
                s.connecting = false;
                s.notice = if result.is_ok() {
                    "Disconnected. Saved token removed."
                } else {
                    "Disconnected. Check your system credential store to confirm removal."
                }
                .into();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn set_dictionary(&mut self, index: usize, cx: &mut Context<Self>) {
        self.menu = None;
        self.source_scroll.scroll_to_item(index);
        if self.current != index {
            self.current = index;
            self.prefs.dictionary = self.dictionaries[index].name.clone();
            self.save();
        }
        self.hide_popup(cx);
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.set_dictionary(index, cx);
        let query = self.search.read(cx).value.trim().to_owned();
        if !query.is_empty() {
            let selected = if self.error.is_some() || self.suggestions.contains(&self.word) {
                self.word.clone()
            } else {
                query.clone()
            };
            self.suggest(query, false, cx);
            self.fetch(selected, cx);
        }
        cx.notify();
    }

    fn edited(&mut self, cx: &mut Context<Self>) {
        if self.editing {
            return;
        }
        let prefix = self.search.read(cx).value.trim().to_owned();
        self.showing_saved = false;
        self.lookup = None;
        if self.error.take().is_some() {
            self.word.clear();
        }
        self.enlarged = None;
        self.playback.stop();
        self.end_dwell(cx);
        self.snapback = None;
        if prefix.is_empty() {
            self.clear(cx);
            return;
        }
        self.suggest(prefix, true, cx);
        cx.notify();
    }

    // Keep the typed prefix while previewing its first match. An older server
    // without /suggest can still look up an exact word.
    fn suggest(&mut self, prefix: String, live: bool, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else {
            return;
        };
        let dict = self.prefs.dictionary.clone();
        let delay = cx
            .background_executor()
            .timer(std::time::Duration::from_millis(if live { 220 } else { 0 }));
        self.suggestions.clear();
        self.suggestion_task = Some(cx.spawn(async move |this, cx| {
            delay.await;
            let query = prefix.clone();
            let words = cx
                .background_spawn(async move { server.suggest(&dict, &query) })
                .await
                .unwrap_or_default();
            let _ = this.update(cx, |s, cx| {
                s.suggestions = words;
                s.list_scroll.set_offset(Default::default());
                if live {
                    let first = s.suggestions.first().cloned().unwrap_or(prefix);
                    s.fetch(first, cx);
                }
                cx.notify();
            });
        }));
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        self.dwell = None;
        self.feedback = None;
        self.showing_saved = false;
        self.lookup = None;
        self.suggestion_task = None;
        self.suggestions.clear();
        self.snapback = None;
        self.word.clear();
        self.reset_sections(cx);
        self.error = None;
        self.search.update(cx, |s, cx| s.set(String::new(), cx));
        cx.notify();
    }

    fn open_word(&mut self, word: String, cx: &mut Context<Self>) {
        if word.is_empty() {
            self.clear(cx);
            return;
        }
        self.search.update(cx, |s, cx| s.set(word.clone(), cx));
        self.suggest(word.clone(), false, cx);
        self.fetch(word, cx);
    }

    fn follow(&mut self, word: String, cx: &mut Context<Self>) {
        if self.snapback.is_none() {
            self.snapback = Some(self.word.clone());
        }
        self.open_word(word, cx);
    }

    fn reopen(&mut self, visit: Visit, cx: &mut Context<Self>) {
        let Some(index) = self
            .dictionaries
            .iter()
            .position(|d| d.name == visit.target.dictionary)
        else {
            self.flash("This dictionary is unavailable on the server.", cx);
            return;
        };
        self.set_dictionary(index, cx);
        self.snapback = visit.snapback;
        self.search
            .update(cx, |s, cx| s.set(visit.prefix.clone(), cx));
        self.suggest(visit.prefix, false, cx);
        self.fetch(visit.target.word, cx);
    }

    fn move_history(&mut self, offset: isize, cx: &mut Context<Self>) {
        if let Some(visit) = self.history.step(offset) {
            self.reopen(visit, cx);
        }
    }

    fn flash(&mut self, message: &str, cx: &mut Context<Self>) {
        let timeout = cx
            .background_executor()
            .timer(std::time::Duration::from_secs(2));
        let task = cx.spawn(async move |this, cx| {
            timeout.await;
            let _ = this.update(cx, |s, cx| {
                s.feedback = None;
                cx.notify();
            });
        });
        self.feedback = Some((message.to_owned(), task));
        cx.notify();
    }

    fn toggle_saved_list(&mut self, cx: &mut Context<Self>) {
        self.end_dwell(cx);
        self.menu = None;
        self.showing_saved = !self.showing_saved;
        self.reveal_saved_word();
        cx.notify();
    }

    fn reveal_saved_word(&self) {
        if self.showing_saved
            && let Some(index) = self.prefs.saved_index(&self.word)
        {
            self.saved_scroll
                .scroll_to_item(index, ScrollStrategy::Nearest);
        }
    }

    fn current_lookup(&self) -> Lookup {
        Lookup {
            dictionary: self.prefs.dictionary.clone(),
            word: self.word.clone(),
        }
    }

    fn save_current(&mut self, cx: &mut Context<Self>) {
        if !self.sections.is_empty() {
            self.toggle_saved(self.current_lookup(), cx);
        }
    }

    fn toggle_saved(&mut self, target: Lookup, cx: &mut Context<Self>) {
        let mut prefs = self.prefs.clone();
        prefs.toggle_saved(target);
        if prefs.save().is_err() {
            self.flash(
                "Could not update saved words. Check your settings folder.",
                cx,
            );
            return;
        }
        self.prefs = prefs;
        self.reveal_saved_word();
        cx.notify();
    }

    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.showing_saved {
            let index = self
                .prefs
                .saved_index(&self.word)
                .map_or(0, |i| i.saturating_add_signed(delta));
            if let Some(lookup) = self.prefs.saved().get(index).cloned() {
                self.reopen(lookup.into(), cx);
            }
            return;
        }
        let current = self.suggestions.iter().position(|word| word == &self.word);
        let index = current.map(|n| n.saturating_add_signed(delta)).unwrap_or(0);
        let Some(word) = self.suggestions.get(index).cloned() else {
            return;
        };
        self.suggestion_task = None;
        self.list_scroll.scroll_to_item(index);
        self.fetch(word, cx);
    }

    fn reset_sections(&mut self, cx: &mut Context<Self>) {
        self.playback = audio::Playback::default();
        self.expanded_audio = None;
        self.illustrations.clear();
        self.enlarged = None;
        for item in self.sections.drain(..).flat_map(|entry| entry.images) {
            if let entry::ImageState::Ready(image) = item.state {
                cx.drop_image(image, None);
            }
        }
    }

    // Keep text and other pictures usable if one resource is slow. Only the
    // foreground workers touch the queue. Navigation drops all workers.
    fn load_illustrations(&mut self, server: Server, cx: &mut Context<Self>) {
        const MAX_IN_FLIGHT: usize = 3;
        let mut pending = Vec::new();
        for (section, entry) in self.sections.iter().enumerate() {
            for (index, item) in entry.images.iter().enumerate() {
                pending.push((section, index, entry.name.clone(), item.path.clone()));
            }
        }
        let workers = pending.len().min(MAX_IN_FLIGHT);
        let queue = Rc::new(RefCell::new(pending.into_iter()));
        for _ in 0..workers {
            let queue = Rc::clone(&queue);
            let server = server.clone();
            self.illustrations.push(cx.spawn(async move |this, cx| {
                // Release the RefCell borrow before awaiting the download.
                let next = || queue.borrow_mut().next();
                while let Some((section, index, name, path)) = next() {
                    let server = server.clone();
                    let image = cx
                        .background_spawn(async move { server.illustration(&name, &path) })
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        s.sections[section].images[index].state = match image {
                            Ok(image) => entry::ImageState::Ready(image),
                            Err(_) => entry::ImageState::Unavailable,
                        };
                        cx.notify();
                    });
                }
            }));
        }
    }

    fn fetch(&mut self, word: String, cx: &mut Context<Self>) {
        let Some(server) = self.server.clone() else {
            return;
        };
        self.dwell = None;
        self.feedback = None;
        self.word = word.clone();
        self.reveal_saved_word();
        self.reset_sections(cx);
        self.error = None;
        self.scroll.set_offset(Default::default());
        let dictionary = self.prefs.dictionary.clone();
        let api = server.clone();
        let request = cx.background_spawn(async move { api.sections(&dictionary, &word) });
        self.lookup = Some(cx.spawn(async move |this, cx| {
            let response = request.await;
            let _ = this.update(cx, |s, cx| {
                s.lookup = None;
                match response {
                    Ok(sections) => {
                        s.history.record(Visit {
                            target: s.current_lookup(),
                            prefix: s.search.read(cx).value.clone(),
                            snapback: s.snapback.clone(),
                        });
                        s.sections = sections;
                        s.load_illustrations(server, cx);
                    }
                    Err(e) => s.error = Some(e),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn zoom(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.end_dwell(cx);
        let size = (self.prefs.font_size + delta).clamp(12, 32);
        if self.prefs.font_size != size {
            self.prefs.font_size = size;
            self.save();
        }
        cx.notify();
    }

    fn end_dwell(&mut self, cx: &mut Context<Self>) {
        if self.dwell.take().is_some_and(|d| d.card.is_some()) {
            cx.notify();
        }
    }

    fn hover_word(
        &mut self,
        section: usize,
        position: Point<Pixels>,
        layout: &TextLayout,
        cx: &mut Context<Self>,
    ) {
        if self.dwell.as_ref().is_some_and(|d| d.position == position) {
            return;
        }
        self.end_dwell(cx);
        let Ok(index) = layout.index_for_position(position) else {
            return;
        };
        // Dropping the previous timer cancels the lookup when the pointer moves.
        let delay = cx
            .background_executor()
            .timer(std::time::Duration::from_millis(450));
        let timer = cx.spawn(async move |this, cx| {
            delay.await;
            let _ = this.update(cx, |s, cx| {
                let Some(dwell) = &mut s.dwell else { return };
                let Some(word) = mdict_hover::word_at(&s.sections[section].text, index) else {
                    return;
                };
                let Some(server) = s.server.clone() else {
                    return;
                };
                let dict = s.prefs.dictionary.clone();
                dwell.card = Some(cx.new(|cx| {
                    Preview::new(
                        server,
                        dict,
                        word.to_owned(),
                        preview::Placement::Tooltip,
                        cx,
                    )
                }));
                cx.notify();
            });
        });
        self.dwell = Some(Dwell {
            position,
            _timer: timer,
            card: None,
        });
    }

    fn hide_popup(&mut self, cx: &mut Context<Self>) {
        if let Some(window) = self.popup.take() {
            let _ = window.update(cx, |_, w, _| w.remove_window());
        }
    }

    fn stop_desktop(&mut self, cx: &mut Context<Self>) {
        self.desktop = None;
        self.dwell = None;
        self.hide_popup(cx);
    }

    fn toggle_desktop(&mut self, cx: &mut Context<Self>) {
        if self.desktop.is_some() {
            self.stop_desktop(cx);
            cx.notify();
            return;
        }
        if !mdict_hover::allowed() {
            self.notice = "Allow MDict in System Settings → Privacy & Security → Accessibility, then try again.".into();
            cx.notify();
            return;
        }
        self.notice.clear();
        let events = mdict_hover::watch();
        self.desktop = Some(cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                let Ok(open) = this.update(cx, |s, cx| {
                    s.hide_popup(cx);
                    match event {
                        mdict_hover::Event::Show(pos, word) => {
                            if s.order_editor.is_some() {
                                return None;
                            }
                            let server = s.server.clone()?;
                            let dict = s.prefs.dictionary.clone();
                            let options = preview::options(pos, cx);
                            Some(cx.open_window(options, move |_, cx| {
                                cx.new(|cx| {
                                    Preview::new(
                                        server,
                                        dict,
                                        word,
                                        preview::Placement::Desktop,
                                        cx,
                                    )
                                })
                            }))
                        }
                        mdict_hover::Event::Unavailable => {
                            s.notice = "Could not start desktop hover.".into();
                            s.desktop = None;
                            cx.notify();
                            None
                        }
                        _ => None,
                    }
                }) else {
                    break;
                };
                if let Some(open) = open {
                    let popup = open.await;
                    let _ = this.update(cx, |s, cx| match popup {
                        Ok(handle) => s.popup = Some(handle),
                        Err(_) => {
                            s.notice = "Could not open the hover window.".into();
                            cx.notify();
                        }
                    });
                }
            }
        }));
        cx.notify();
    }

    fn toggle_menu(&mut self, menu: Menu, cx: &mut Context<Self>) {
        self.menu = (self.menu != Some(menu)).then_some(menu);
        self.end_dwell(cx);
        cx.notify();
    }

    fn toggle_hover(&mut self, cx: &mut Context<Self>) {
        self.prefs.hover = !self.prefs.hover;
        if !self.prefs.hover {
            self.stop_desktop(cx);
        }
        self.save();
        cx.notify();
    }

    fn copy_definition(&mut self, cx: &mut Context<Self>) {
        if self
            .sections
            .iter()
            .any(|entry| !entry.text.trim().is_empty())
        {
            let mut text = String::new();
            for entry in self
                .sections
                .iter()
                .filter(|entry| !entry.text.trim().is_empty())
            {
                if self.sections.len() > 1 {
                    entry.append_heading(&mut text);
                }
                text.push_str(&entry.text);
            }
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            self.flash("Definition copied", cx);
        } else {
            self.flash("This entry has no text to copy.", cx);
        }
        self.menu = None;
        cx.notify();
    }

    fn command(&mut self, command: shortcuts::Command, w: &mut Window, cx: &mut Context<Self>) {
        use shortcuts::Command::*;
        if command != Help {
            self.menu = None;
        }
        match command {
            Search => {
                self.showing_saved = false;
                self.search
                    .update(cx, |field, cx| field.focus_and_select(w, cx));
            }
            SaveWord => self.save_current(cx),
            SavedWords => self.toggle_saved_list(cx),
            History(delta) => self.move_history(delta, cx),
            Dictionary(delta) => {
                if let Some(index) =
                    shortcuts::adjacent(self.current, self.dictionaries.len(), delta)
                {
                    self.select(index, cx);
                }
            }
            Zoom(delta) => self.zoom(delta, cx),
            ResetZoom => self.zoom(DEFAULT_FONT_SIZE - self.prefs.font_size, cx),
            Hover => self.toggle_hover(cx),
            Pronounce(index) => {
                if let Some(section) = self
                    .sections
                    .iter()
                    .position(|entry| entry.audio.len() > index)
                {
                    self.pronounce(audio::Track { section, index }, cx);
                }
            }
            Copy => self.copy_definition(cx),
            Settings => self.settings(true, w, cx),
            Help => self.toggle_menu(Menu::Shortcuts, cx),
        }
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        let cmd = if cfg!(target_os = "macos") {
            modifiers.platform
        } else {
            modifiers.control
        };
        let key = event.keystroke.key.as_str();
        if event.prefer_character_input
            || modifiers.alt
            || [&self.search, &self.address, &self.token]
                .iter()
                .any(|field| {
                    let field = field.read(cx);
                    field.focus.is_focused(w) && field.is_composing()
                })
        {
            return;
        }
        match key {
            "escape" if self.menu.is_some() => {
                self.menu = None;
                cx.notify();
            }
            "w" if cmd => w.remove_window(),
            "q" if modifiers.platform => cx.quit(),
            _ if cmd && !self.editing => {
                let Some(command) = shortcuts::command(key, modifiers.shift) else {
                    return;
                };
                use shortcuts::Command::{Copy, Help, Hover, Pronounce, SaveWord, SavedWords};
                if !event.is_held
                    || !matches!(
                        command,
                        Copy | Help | Hover | Pronounce(_) | SaveWord | SavedWords
                    )
                {
                    self.command(command, w, cx);
                }
            }
            _ if cmd || modifiers.platform || modifiers.control => return,
            "f8" if !self.editing => {
                if !event.is_held {
                    self.command(shortcuts::Command::Pronounce(modifiers.shift.into()), w, cx);
                }
            }
            "up" if !self.editing => self.move_selection(-1, cx),
            "down" if !self.editing => self.move_selection(1, cx),
            "enter" => self.submit(cx),
            "tab" if modifiers.shift => w.focus_prev(cx),
            "tab" => w.focus_next(cx),
            "escape" if self.editing && self.server.is_some() => self.settings(false, w, cx),
            "escape" if !matches!(self.playback.status, audio::Status::Idle) => {
                self.playback.stop();
                cx.notify();
            }
            "escape" if self.expanded_audio.is_some() => {
                self.expanded_audio = None;
                cx.notify();
            }
            "escape" if self.showing_saved && !self.editing => self.toggle_saved_list(cx),
            "escape" if !self.editing => self.clear(cx),
            _ => return,
        }
        w.prevent_default();
        cx.stop_propagation();
    }
}

fn print_version() {
    // Windows GUI builds have no console by default. Preserve stdout when a
    // caller redirected it, otherwise write to the launching terminal.
    #[cfg(all(windows, not(debug_assertions)))]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

        if std::io::stdout().as_raw_handle().is_null() {
            // SAFETY: ATTACH_PARENT_PROCESS is the documented parent console ID.
            unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
        }
    }
    println!(
        "{} {} ({})",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION"),
        env!("MDICT_COMMIT")
    );
}

fn main() {
    if let Some(arg) = std::env::args_os().nth(1)
        && (arg == "--version" || arg == "-V")
    {
        print_version();
        return;
    }

    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(980.), px(670.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(690.), px(520.))),
                #[cfg(target_os = "linux")]
                icon: Some(
                    image::load_from_memory(include_bytes!("../assets/mdict.ico"))
                        .expect("embedded MDict icon")
                        .into_rgba8()
                        .into(),
                ),
                ..Default::default()
            },
            |w, cx| {
                w.set_window_title("Dictionary");
                let main = w.window_handle().window_id();
                cx.on_window_closed(move |cx, id| {
                    if id == main {
                        cx.quit()
                    }
                })
                .detach();
                cx.new(|cx| Reader::new(w, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
