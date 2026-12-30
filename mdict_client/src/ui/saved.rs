use super::{ACCENT, CHROME, INK, Icon, LINE, MUTED, ROLLOVER, Reader, TINT, column, row, tool};
use crate::{navigation::Lookup, shortcuts::PRIMARY};
use gpui::{prelude::*, *};

impl Reader {
    pub(super) fn saved_button(&self, compact: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let count = self.prefs.saved().len();
        let color = if self.showing_saved { ACCENT } else { INK };
        row()
            .id("saved-list")
            .ml_1()
            .h(px(34.))
            .flex_none()
            .px_2()
            .gap_1()
            .rounded_md()
            .cursor_pointer()
            .when(self.showing_saved, |d| d.bg(rgb(TINT)))
            .hover(|d| d.bg(rgb(ROLLOVER)))
            .child(Icon::Collection.draw(18., color))
            .when(!compact, |d| {
                d.text_color(rgb(color))
                    .child("Saved")
                    .when(count > 0, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(rgb(MUTED))
                                .child(count.to_string()),
                        )
                    })
            })
            .on_click(cx.listener(|s, _, _, cx| s.toggle_saved_list(cx)))
    }

    pub(super) fn save_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let saved = self.prefs.saved_index(&self.word).is_some();
        let color = if saved { ACCENT } else { MUTED };
        let icon = if saved {
            Icon::Bookmarked
        } else {
            Icon::Bookmark
        };
        row()
            .id("save-word")
            .flex_none()
            .h(px(30.))
            .px_2()
            .gap_1()
            .text_size(px(13.))
            .text_color(rgb(color))
            .rounded_md()
            .cursor_pointer()
            .when(saved, |d| d.bg(rgb(TINT)))
            .hover(|d| d.bg(rgb(ROLLOVER)))
            .child(icon.draw(16., color))
            .child(if saved { "Saved" } else { "Save" })
            .on_click(cx.listener(|s, _, _, cx| s.save_current(cx)))
    }

    fn word_row(&self, index: usize, item: &Lookup, cx: &mut Context<Self>) -> Stateful<Div> {
        let selected = item.matches(&self.prefs.dictionary, &self.word);
        let dictionary = if item.dictionary.is_empty() {
            "All"
        } else {
            &item.dictionary
        };
        let target = item.clone();
        row()
            .id(("word-row", index))
            .w_full()
            .h(px(52.))
            .pl_3()
            .pr_1()
            .rounded_md()
            .cursor_pointer()
            .when(selected, |d| d.bg(rgb(TINT)))
            .when(!selected, |d| d.hover(|d| d.bg(rgb(ROLLOVER))))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(item.word.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(dictionary.to_owned()),
                    ),
            )
            .when(self.showing_saved, |d| {
                let remove = item.clone();
                d.child(
                    row()
                        .id("remove-saved")
                        .flex_none()
                        .size(px(26.))
                        .justify_center()
                        .rounded_md()
                        .hover(|d| d.bg(white()))
                        .child(Icon::Close.draw(14., MUTED))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.toggle_saved(remove.clone(), cx);
                        })),
                )
            })
            .on_click(cx.listener(move |s, _, _, cx| s.reopen(target.clone().into(), cx)))
    }

    pub(super) fn word_list(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let saved = self.showing_saved;
        let mut panel = column()
            .id("word-list")
            .w(px(208.))
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(rgb(LINE))
            .bg(rgb(0xf8f9fc))
            .p_2();
        let recent = self.history.recent();
        if !saved && recent.is_empty() {
            return panel;
        }
        panel = panel.child(
            row()
                .flex_none()
                .h(px(34.))
                .mb_1()
                .pl_2()
                .justify_between()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(if saved {
                    "Saved words"
                } else {
                    "Recent searches"
                }))
                .when(saved, |d| {
                    d.child(
                        tool("close-saved")
                            .child(Icon::Close.draw(15., MUTED))
                            .on_click(cx.listener(|s, _, _, cx| s.toggle_saved_list(cx))),
                    )
                }),
        );
        if !saved {
            return panel.child(
                div()
                    .id("recent")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(
                        recent
                            .into_iter()
                            .enumerate()
                            .map(|(i, item)| self.word_row(i, item, cx)),
                    ),
            );
        }
        let count = self.prefs.saved().len();
        if count == 0 {
            return panel.child(
                column()
                    .mt_4()
                    .gap_2()
                    .px_3()
                    .items_center()
                    .text_center()
                    .text_color(rgb(MUTED))
                    .child(Icon::Bookmark.draw(26., ACCENT))
                    .child("Choose Save beside a word to review it here.")
                    .child(
                        div()
                            .bg(rgb(CHROME))
                            .px_2()
                            .rounded_sm()
                            .text_xs()
                            .child(format!("{PRIMARY} + D")),
                    ),
            );
        }
        // Large collections only lay out the visible rows.
        panel.child(
            uniform_list(
                "saved-words",
                count,
                cx.processor(|s, range: std::ops::Range<usize>, _, cx| {
                    range
                        .filter_map(|i| s.prefs.saved().get(i).map(|item| s.word_row(i, item, cx)))
                        .collect()
                }),
            )
            .flex_1()
            .w_full()
            .min_h_0()
            .track_scroll(&self.saved_scroll),
        )
    }
}
