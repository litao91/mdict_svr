mod gallery;
mod order;
mod pronunciation;
mod saved;
mod viewer;

pub(crate) use order::OrderEditor;
pub(crate) use viewer::Viewer;

use super::{Menu, Reader, art::Icon, shortcuts};
use gpui::{prelude::*, *};

pub const INK: u32 = 0x1f2329;
pub const MUTED: u32 = 0x5c6470;
pub const ACCENT: u32 = 0x0f6cbd;
pub const LINE: u32 = 0xdfe3e9;
pub const TINT: u32 = 0xe3effb;
pub const FONT: &str = if cfg!(windows) {
    "Segoe UI"
} else if cfg!(target_os = "macos") {
    ".SystemUIFont"
} else {
    "DejaVu Sans"
};
const CHROME: u32 = 0xf3f5f9;
const ROLLOVER: u32 = 0xe8ecf2;

fn row() -> Div {
    div().flex().items_center()
}
fn column() -> Div {
    div().flex().flex_col()
}
fn tool(id: &'static str) -> Stateful<Div> {
    row()
        .id(id)
        .justify_center()
        .w(px(34.))
        .h(px(34.))
        .rounded(px(5.))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(ROLLOVER)))
        .active(|d| d.bg(rgb(0xdce1e8)))
}
fn mark(size: f32) -> Div {
    row()
        .size(px(size))
        .justify_center()
        .rounded(px(size * 0.22))
        .bg(rgb(ACCENT))
        .child(Icon::Book.draw(size * 0.69, 0xffffff))
}
fn divider() -> Div {
    div().w(px(1.)).h(px(20.)).mx(px(8.)).bg(rgb(0xd1d5db))
}
fn action(id: &'static str, title: &'static str) -> Stateful<Div> {
    row()
        .id(id)
        .justify_center()
        .px_3()
        .h(px(32.))
        .text_size(px(13.))
        .bg(white())
        .rounded(px(5.))
        .shadow_sm()
        .cursor_pointer()
        .child(title)
}
fn bar() -> Div {
    row()
        .h(px(56.))
        .px_4()
        .flex_none()
        .bg(rgb(CHROME))
        .child(mark(30.))
        .child(
            div()
                .ml(px(10.))
                .mr(px(16.))
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Dictionary"),
        )
}

impl Reader {
    fn setup(&self, cx: &mut Context<Self>) -> Div {
        let connected = self.server.is_some();
        let title = if connected {
            "Dictionary Settings"
        } else {
            "Connect to Dictionary"
        };
        let form = column()
            .w(px(456.))
            .p(px(30.))
            .bg(white())
            .rounded(px(12.))
            .border_1()
            .border_color(rgb(LINE))
            .shadow_md()
            .gap(px(8.))
            .child(row().justify_center().mb_2().child(mark(48.)))
            .child(
                div()
                    .text_center()
                    .text_size(px(21.))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_center()
                    .text_color(rgb(MUTED))
                    .mb_3()
                    .child("Use your server address and access token."),
            )
            .child("Server address")
            .child(self.address.clone())
            .child(div().mt_1().child("Access token"))
            .child(self.token.clone())
            .child(
                row()
                    .id("remember")
                    .mt_1()
                    .gap_2()
                    .cursor_pointer()
                    .child(
                        row()
                            .size(px(15.))
                            .rounded(px(4.))
                            .border_1()
                            .justify_center()
                            .when(self.remember, |d| {
                                d.bg(rgb(ACCENT))
                                    .border_color(rgb(ACCENT))
                                    .text_color(white())
                                    .child("✓")
                            })
                            .when(!self.remember, |d| {
                                d.bg(white()).border_color(rgb(0xb1b1b4))
                            }),
                    )
                    .child("Remember token on this device")
                    .on_click(cx.listener(|s, _, _, cx| {
                        if !s.connecting {
                            s.remember = !s.remember;
                            cx.notify()
                        }
                    })),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(MUTED))
                    .child("HTTP sends your token without encryption."),
            )
            .when(!self.notice.is_empty(), |d| {
                d.child(div().text_color(rgb(0x9e332b)).child(self.notice.clone()))
            })
            .child(
                row()
                    .mt_3()
                    .gap_2()
                    .when(connected || self.prefs.remember, |d| {
                        d.child(
                            action("forget", "Disconnect and forget")
                                .text_color(rgb(0xb53630))
                                .hover(|d| d.bg(rgb(0xe2e2e5)))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if !s.connecting {
                                        s.disconnect(cx)
                                    }
                                })),
                        )
                    })
                    .child(div().flex_1())
                    .when(connected, |d| {
                        d.child(
                            action("cancel", "Cancel")
                                .hover(|d| d.bg(rgb(0xe2e2e5)))
                                .on_click(cx.listener(|s, _, w, cx| s.settings(false, w, cx))),
                        )
                    })
                    .child(
                        action(
                            "connect",
                            if self.connecting {
                                "Connecting…"
                            } else {
                                "Connect"
                            },
                        )
                        .bg(rgb(ACCENT))
                        .text_color(white())
                        .hover(|d| d.bg(rgb(0x115ea3)))
                        .on_click(cx.listener(|s, _, _, cx| s.submit(cx))),
                    ),
            );
        column().size_full().bg(rgb(CHROME)).child(
            column()
                .flex_1()
                .justify_center()
                .items_center()
                .child(form),
        )
    }

    fn toolbar(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let previous = self.history.can_move(-1);
        let next = self.history.can_move(1);
        let color = |enabled| if enabled { INK } else { 0xaeb5bf };
        let navigation = row()
            .child(
                tool("back")
                    .child(Icon::Back.draw(20., color(previous)))
                    .on_click(cx.listener(|s, _, _, cx| s.move_history(-1, cx))),
            )
            .child(
                tool("next")
                    .child(Icon::Next.draw(20., color(next)))
                    .on_click(cx.listener(|s, _, _, cx| s.move_history(1, cx))),
            );
        let zoom = row()
            .child(
                tool("smaller")
                    .text_size(px(13.))
                    .child("A")
                    .on_click(cx.listener(|s, _, _, cx| s.zoom(-1, cx))),
            )
            .child(
                tool("larger")
                    .text_size(px(19.))
                    .child("A")
                    .on_click(cx.listener(|s, _, _, cx| s.zoom(1, cx))),
            );
        let search = row()
            .relative()
            .w(px(260.))
            .child(self.search.clone())
            .child(
                row()
                    .absolute()
                    .right(px(9.))
                    .gap(px(6.))
                    .when(self.snapback.is_some(), |d| {
                        d.child(
                            row()
                                .id("return")
                                .cursor_pointer()
                                .bg(rgb(ACCENT))
                                .rounded_full()
                                .w(px(23.))
                                .h(px(16.))
                                .justify_center()
                                .child(Icon::Return.draw(14., 0xffffff))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    if let Some(word) = s.snapback.take() {
                                        s.open_word(word, cx)
                                    }
                                })),
                        )
                    })
                    .when(!self.search.read(cx).value.is_empty(), |d| {
                        d.child(
                            row()
                                .id("clear")
                                .size(px(15.))
                                .rounded_full()
                                .bg(rgb(MUTED))
                                .cursor_pointer()
                                .justify_center()
                                .child(Icon::Close.draw(12., 0xffffff))
                                .on_click(cx.listener(|s, _, w, cx| {
                                    s.clear(cx);
                                    s.search.read(cx).focus.clone().focus(w, cx)
                                })),
                        )
                    }),
            );
        bar()
            .child(divider())
            .child(navigation)
            .child(self.saved_button(compact, cx))
            .child(div().flex_1())
            .child(zoom)
            .child(divider())
            .child(
                tool("options")
                    .mr(px(12.))
                    .child(Icon::Gear.draw(19., 0x424244))
                    .on_click(cx.listener(|s, _, _, cx| s.toggle_menu(Menu::Options, cx))),
            )
            .child(search)
    }

    fn sources(&self, cx: &mut Context<Self>) -> Div {
        row()
            .h(px(42.))
            .flex_none()
            .px_3()
            .bg(rgb(CHROME))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(
                row()
                    .id("sources")
                    .overflow_x_scroll()
                    .track_scroll(&self.source_scroll)
                    .gap_1()
                    .flex_1()
                    .min_w_0()
                    .children(self.dictionaries.iter().enumerate().map(|(i, d)| {
                        let text = if d.name.is_empty() {
                            "All"
                        } else if d.name.chars().count() <= 12 {
                            &d.name
                        } else {
                            d.label()
                        };
                        row()
                            .id(("source", i))
                            .px(px(10.))
                            .h(px(41.))
                            .relative()
                            .flex_none()
                            .cursor_pointer()
                            .text_size(px(14.))
                            .text_color(rgb(0x454b54))
                            .when(self.current == i, |d| {
                                d.text_color(rgb(INK))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(
                                        div()
                                            .absolute()
                                            .bottom_0()
                                            .left(px(10.))
                                            .right(px(10.))
                                            .h(px(3.))
                                            .rounded_full()
                                            .bg(rgb(ACCENT)),
                                    )
                            })
                            .when(self.current != i, |d| d.hover(|d| d.bg(rgb(ROLLOVER))))
                            .child(div().max_w(px(158.)).truncate().child(text.to_owned()))
                            .when(i == 0, |row| row.children(self.subset_count()))
                            .on_click(cx.listener(move |s, _, _, cx| s.select(i, cx)))
                    })),
            )
            .child(
                tool("more")
                    .ml_2()
                    .child(Icon::More.draw(16., 0x464649))
                    .on_click(cx.listener(|s, _, _, cx| s.toggle_menu(Menu::Sources, cx))),
            )
    }

    fn menu(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let sources = self.menu == Some(Menu::Sources);
        let shortcuts = self.menu == Some(Menu::Shortcuts);
        let mut panel = column()
            .id("menu")
            .absolute()
            .top(px(if sources { 96. } else { 48. }))
            .right(px(if sources { 12. } else { 286. }))
            .w(px(if sources {
                378.
            } else if shortcuts {
                342.
            } else {
                266.
            }))
            .max_h(px(if shortcuts { 450. } else { 374. }))
            .overflow_y_scroll()
            .p(px(6.))
            .rounded(px(8.))
            .shadow_lg()
            .bg(rgb(0xffffff))
            .border_1()
            .border_color(rgb(LINE))
            .occlude()
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                s.menu = None;
                cx.notify()
            }));
        if shortcuts {
            let header = row()
                .px_2()
                .justify_between()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Keyboard shortcuts"),
                )
                .child(
                    tool("dismiss-help")
                        .child(Icon::Close.draw(14., MUTED))
                        .on_click(cx.listener(|s, _, _, cx| s.toggle_menu(Menu::Shortcuts, cx))),
                );
            let modified = shortcuts::HELP
                .iter()
                .map(|(label, key)| (*label, format!("{} + {key}", shortcuts::PRIMARY)));
            let plain = [
                ("Browse suggestions", "↑ / ↓".to_owned()),
                ("Exact lookup", "Enter".to_owned()),
                ("Close or clear", "Esc".to_owned()),
            ];
            return panel
                .child(header)
                .children(modified.chain(plain).map(|(label, key)| {
                    row()
                        .px_2()
                        .h(px(26.))
                        .flex_none()
                        .justify_between()
                        .child(label)
                        .child(
                            div()
                                .bg(rgb(CHROME))
                                .rounded_sm()
                                .px_2()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child(key),
                        )
                }));
        }
        panel = panel.child(
            row()
                .id("customize-all")
                .flex_none()
                .h(px(32.))
                .pl(px(28.))
                .rounded_md()
                .text_color(rgb(ACCENT))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(|d| d.bg(rgb(ROLLOVER)))
                .child("Customize All")
                .on_click(cx.listener(|s, _, w, cx| s.customize(w, cx))),
        );
        if sources {
            return panel.child(div().h(px(1.)).bg(rgb(LINE)).my_1()).children(
                self.dictionaries.iter().enumerate().map(|(i, d)| {
                    row()
                        .id(("menu-dict", i))
                        .flex_none()
                        .h(px(32.))
                        .rounded_md()
                        .px_2()
                        .gap_1()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(ROLLOVER)))
                        .child(
                            div()
                                .w(px(16.))
                                .child(if self.current == i { "✓" } else { "" }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(d.label().to_owned()),
                        )
                        .when(i != 0, |v| {
                            v.child(div().text_xs().child(d.entries.to_string()))
                        })
                        .when(i == 0, |row| row.children(self.subset_count()))
                        .on_click(cx.listener(move |s, _, _, cx| s.select(i, cx)))
                }),
            );
        }
        let item = |id: &'static str, title: &'static str, on: bool| {
            row()
                .id(id)
                .h(px(32.))
                .px_2()
                .rounded_md()
                .gap_1()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(ROLLOVER)))
                .child(div().w(px(16.)).child(if on { "✓" } else { "" }))
                .child(title)
        };
        panel = panel.child(
            item("hover", "Hover lookup", self.prefs.hover)
                .on_click(cx.listener(|s, _, _, cx| s.toggle_hover(cx))),
        );
        if self.prefs.hover && cfg!(any(windows, target_os = "macos")) {
            panel = panel
                .child(
                    item("external", "Other apps", self.desktop.is_some()).on_click(cx.listener(
                        |s, _, _, cx| {
                            s.toggle_desktop(cx);
                            s.menu = None;
                            cx.notify()
                        },
                    )),
                )
                .child(
                    div()
                        .text_xs()
                        .px_3()
                        .py_1()
                        .text_color(rgb(MUTED))
                        .child("Sends words under the pointer in other apps to your server."),
                );
        }
        panel
            .child(div().h(px(1.)).bg(rgb(LINE)).my_1())
            .when(
                self.sections.iter().any(|entry| !entry.text.is_empty()),
                |d| {
                    d.child(
                        item("copy", "Copy definition", false)
                            .child(div().flex_1())
                            .child(Icon::Copy.draw(15., MUTED))
                            .on_click(cx.listener(|s, _, _, cx| s.copy_definition(cx))),
                    )
                },
            )
            .child(
                item("shortcuts", "Keyboard shortcuts", false)
                    .child(div().flex_1())
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(format!("{} + /", shortcuts::PRIMARY)),
                    )
                    .on_click(cx.listener(|s, _, _, cx| s.toggle_menu(Menu::Shortcuts, cx))),
            )
            .child(
                item("settings", "Server settings…", false)
                    .on_click(cx.listener(|s, _, w, cx| s.settings(true, w, cx))),
            )
    }
    fn sidebar(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        if self.showing_saved || self.search.read(cx).value.is_empty() {
            return self.word_list(cx);
        }
        let mut words = self.suggestions.iter().collect::<Vec<_>>();
        if !self.word.is_empty() && !words.contains(&&self.word) && self.error.is_none() {
            words.insert(0, &self.word);
        }
        div()
            .id("words")
            .w(px(208.))
            .h_full()
            .border_r_1()
            .border_color(rgb(LINE))
            .bg(rgb(0xf8f9fc))
            .flex_none()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .p(px(8.))
            .children(words.into_iter().enumerate().map(|(i, word)| {
                let selected = word == &self.word;
                let query = word.clone();
                row()
                    .id(("match", i))
                    .relative()
                    .px(px(14.))
                    .h(px(32.))
                    .mb(px(2.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .when(selected, |d| {
                        d.bg(rgb(TINT)).font_weight(FontWeight::SEMIBOLD).child(
                            div()
                                .absolute()
                                .left_0()
                                .w(px(3.))
                                .h(px(18.))
                                .rounded_full()
                                .bg(rgb(ACCENT)),
                        )
                    })
                    .when(!selected, |d| d.hover(|d| d.bg(rgb(ROLLOVER))))
                    .child(div().truncate().child(word.clone()))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.snapback = None;
                        s.fetch(query.clone(), cx)
                    }))
            }))
    }

    fn lookup_status(&self, cx: &mut Context<Self>) -> Div {
        use crate::api::{LookupAction, lookup_action};
        let panel = column()
            .size_full()
            .items_center()
            .justify_center()
            .gap_3()
            .text_center()
            .text_color(rgb(MUTED))
            .text_size(px(16.));
        if self.lookup.is_some() {
            return panel.child("Searching…");
        }
        let title = div()
            .w_full()
            .truncate()
            .text_color(rgb(INK))
            .text_size(px(22.))
            .font_weight(FontWeight::SEMIBOLD);
        let Some(error) = &self.error else {
            return panel
                .child(Icon::Book.draw(52., ACCENT))
                .child(title.child("Look up a word"))
                .child("Search for a word or phrase above.");
        };
        let panel = panel
            .child(title.child(self.word.clone()))
            .child(error.to_string());
        let Some(next) = lookup_action(error, self.current == 0) else {
            return panel;
        };
        let label = match next {
            LookupAction::Retry => "Retry",
            LookupAction::SearchAll => "Look up in All",
            LookupAction::Settings => "Settings",
        };
        panel.child(
            action("recover-lookup", label)
                .bg(rgb(TINT))
                .text_color(rgb(ACCENT))
                .font_weight(FontWeight::SEMIBOLD)
                .hover(|d| d.bg(rgb(0xcfe5fc)))
                .on_click(cx.listener(move |s, _, w, cx| match next {
                    LookupAction::Retry => s.fetch(s.word.clone(), cx),
                    LookupAction::SearchAll => s.select(0, cx),
                    LookupAction::Settings => s.settings(true, w, cx),
                })),
        )
    }

    fn entry(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let pane = column()
            .h_full()
            .flex_1()
            .min_w_0()
            .px(px(if compact { 22. } else { 34. }))
            .pt(px(if compact { 18. } else { 26. }))
            .bg(white());
        if self.word.is_empty() || self.error.is_some() || self.lookup.is_some() {
            return pane.child(self.lookup_status(cx));
        }
        let size = self.prefs.font_size as f32;
        let mut heading = row().flex_1().min_w_0().flex_wrap().gap_4().child(
            div()
                .max_w_full()
                .line_clamp(2)
                .text_size(px(size * 1.88))
                .line_height(px(size * 2.35))
                .font_weight(FontWeight::BOLD)
                .child(self.word.clone()),
        );
        // An All lookup needs a source label even when only one dictionary matched.
        let inline = self.current != 0 && self.sections.len() == 1;
        if inline {
            heading = heading.children(self.pronunciation(0, cx));
        }
        let pane = pane.child(
            row()
                .flex_none()
                .items_start()
                .gap_2()
                .pb_2()
                .border_b_1()
                .border_color(rgb(LINE))
                .child(heading)
                .child(
                    self.save_button(cx)
                        .mt(px(((size * 2.35 - 30.) / 2.).max(0.))),
                ),
        );
        // Only the definitions scroll. Keep the word, bookmark and any
        // single-dictionary pronunciation in the fixed header.
        let mut page = div()
            .id("entry")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .pb_6();
        if self.prefs.hover {
            page = page.on_scroll(cx.listener(|s, _, _, cx| s.end_dwell(cx)));
        }
        for (section, entry) in self.sections.iter().enumerate() {
            if !inline {
                page = page.child(
                    row()
                        .pt_4()
                        .when(section > 0, |d| d.border_t_1().border_color(rgb(LINE)))
                        .flex_wrap()
                        .gap_3()
                        .child(
                            div()
                                .text_size(px(size))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(entry.name.clone()),
                        )
                        .children(self.pronunciation(section, cx)),
                );
            }
            if !entry.audio.is_empty() {
                page = page.child(self.recording_details(section, cx));
            }
            if !entry.part.is_empty() {
                page = page.child(
                    div()
                        .text_size(px(size * 0.82))
                        .mt_3()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(ACCENT))
                        .child(entry.part.clone()),
                );
            }
            if entry.text.trim().is_empty() && entry.images.is_empty() {
                page = page.child(if self.sections.len() == 1 {
                    self.audio_only(cx)
                } else {
                    div().h_4()
                });
            } else {
                page = page.child(self.definition(section, compact, cx));
            }
        }
        pane.child(page)
    }

    fn definition(&self, section: usize, compact: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let size = self.prefs.font_size as f32;
        let entry = &self.sections[section];
        let rich = StyledText::new(entry.text.clone()).with_highlights(entry.styles.clone());
        let layout = rich.layout().clone();
        let click = layout.clone();
        let mut body = div()
            .id(("definition", section))
            .cursor_pointer()
            .min_w_0()
            .when(compact, |d| d.w_full())
            .when(!compact, |d| d.flex_1())
            .text_size(px(size))
            .line_height(px(size * 1.53))
            .on_click(cx.listener(move |s, e: &ClickEvent, _, cx| {
                if let Ok(index) = click.index_for_position(e.position()) {
                    let Some(entry) = s.sections.get(section) else {
                        return;
                    };
                    let word = entry
                        .links
                        .iter()
                        .find(|(r, _)| r.contains(&index))
                        .map(|(_, w)| w.as_str())
                        .or_else(|| mdict_hover::word_at(&entry.text, index));
                    if let Some(word) = word {
                        s.follow(word.to_owned(), cx);
                    }
                }
            }));
        if self.prefs.hover {
            body = body
                .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                    s.hover_word(section, e.position, &layout, cx)
                }))
                .on_hover(cx.listener(|s, inside: &bool, _, cx| {
                    if !*inside {
                        s.end_dwell(cx)
                    }
                }));
        }
        let pictures = (!entry.images.is_empty()).then(|| self.thumbnails(entry, compact, cx));
        let text = (!entry.text.is_empty()).then(|| body.child(rich));
        let content = div()
            .id(("section", section))
            .flex()
            .items_start()
            .gap_4()
            .mt_4()
            .pb_8();
        if compact {
            content.flex_col().children(pictures).children(text)
        } else {
            content.children(text).children(pictures)
        }
    }

    fn library(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        // Leave enough space for a line of text when the user zooms in.
        let width = window.viewport_size().width;
        let compact = width < px(276. + self.prefs.font_size as f32 * 33.);
        column()
            .size_full()
            .bg(white())
            .child(self.toolbar(width < px(774.), cx))
            .child(self.sources(cx))
            .when(!self.notice.is_empty(), |d| {
                d.child(
                    div()
                        .px_4()
                        .py_1()
                        .text_color(rgb(0x943321))
                        .child(self.notice.clone()),
                )
            })
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .child(self.sidebar(cx))
                    .child(self.entry(compact, cx)),
            )
            .when_some(self.dwell.as_ref(), |root, dwell| {
                root.when_some(dwell.card.as_ref(), |root, card| {
                    root.child(anchored().position(dwell.position).child(card.clone()))
                })
            })
            .when_some(self.feedback.as_ref(), |d, (text, _)| {
                d.child(
                    row()
                        .absolute()
                        .bottom_4()
                        .left_0()
                        .right_0()
                        .justify_center()
                        .child(
                            div()
                                .bg(rgb(INK))
                                .text_color(white())
                                .px_3()
                                .py_2()
                                .rounded_md()
                                .shadow_md()
                                .child(text.clone()),
                        ),
                )
            })
            .when(self.menu.is_some(), |d| d.child(self.menu(cx)))
            .when_some(self.order_editor.as_ref(), |d, editor| {
                d.child(self.order_dialog(editor, cx))
            })
            .when_some(self.enlarged, |d, viewer| {
                d.children(self.image_viewer(viewer, cx))
            })
    }
}

impl Render for Reader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .font_family(FONT)
            .text_color(rgb(INK))
            .text_size(px(14.))
            .when(self.enlarged.is_some(), |d| {
                d.capture_key_down(cx.listener(Self::viewer_key))
            })
            .when(self.order_editor.is_some(), |d| {
                d.capture_key_down(cx.listener(Self::order_key))
            })
            .on_key_down(cx.listener(Self::key))
            .child(if self.editing {
                self.setup(cx)
            } else {
                self.library(window, cx)
            })
    }
}
