use super::{
    ACCENT, CHROME, INK, Icon, LINE, MUTED, ROLLOVER, Reader, TINT, action, column, row, tool,
};
use crate::settings::{self, Choice};
use gpui::{prelude::*, *};

/// Draft changes stay local to the dialog until Apply.
pub(crate) struct OrderEditor {
    choices: Vec<Choice>,
    cursor: usize,
    scroll: ScrollHandle,
    focus: FocusHandle,
}

impl OrderEditor {
    fn count(&self) -> usize {
        self.choices.iter().filter(|c| c.enabled).count()
    }

    fn toggle(&mut self, index: usize) {
        self.cursor = index;
        self.choices[index].enabled = !self.choices[index].enabled;
    }

    fn step(&mut self, index: usize, delta: isize, reorder: bool) {
        let Some(to) = index
            .checked_add_signed(delta)
            .filter(|i| *i < self.choices.len())
        else {
            return;
        };
        if reorder {
            self.choices.swap(index, to);
        }
        self.cursor = to;
        self.scroll.scroll_to_item(to);
    }
}

impl Reader {
    pub(super) fn subset_count(&self) -> Option<Div> {
        let count = self.server.as_ref()?.all.len();
        let total = self.dictionaries.len().saturating_sub(1);
        (count > 0 && count < total).then(|| {
            div()
                .ml_1()
                .text_xs()
                .text_color(rgb(ACCENT))
                .child(format!("{count}/{total}"))
        })
    }

    pub(super) fn customize(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.end_dwell(cx);
        self.hide_popup(cx);
        let focus = cx.focus_handle();
        focus.focus(w, cx);
        self.order_editor = Some(OrderEditor {
            choices: self.prefs.choices(&self.dictionaries),
            cursor: 0,
            scroll: ScrollHandle::new(),
            focus,
        });
        cx.notify();
    }

    fn close_order(&mut self, apply: bool, w: &mut Window, cx: &mut Context<Self>) {
        if apply && self.order_editor.as_ref().is_some_and(|e| e.count() == 0) {
            return;
        }
        let Some(editor) = self.order_editor.take() else {
            return;
        };
        self.search.read(cx).focus.clone().focus(w, cx);
        if apply {
            let order = settings::lookup_order(&self.dictionaries, &editor.choices);
            self.prefs.set_order(if order.is_empty() {
                vec![]
            } else {
                editor.choices
            });
            if let Some(server) = &mut self.server {
                server.all = order.into();
            }
            // Switching to All saves the new order together with the tab.
            if self.current == 0 {
                self.save();
            }
            self.select(0, cx);
        }
        cx.notify();
    }

    pub(super) fn order_key(
        &mut self,
        event: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = &mut self.order_editor else {
            return;
        };
        let key = event.keystroke.key.as_str();
        match key {
            "up" | "down" => editor.step(
                editor.cursor,
                if key == "up" { -1 } else { 1 },
                event.keystroke.modifiers.alt,
            ),
            "space" => editor.toggle(editor.cursor),
            "escape" | "enter" => self.close_order(key == "enter", w, cx),
            "w" | "q" if event.keystroke.modifiers.secondary(cx) => return,
            _ => {}
        }
        w.prevent_default();
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn order_dialog(
        &self,
        editor: &OrderEditor,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let count = editor.count();
        let total = editor.choices.len();
        let all = count == total;
        let header = column()
            .px_5()
            .pt_3()
            .pb_1()
            .flex_none()
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Customize All"),
                    )
                    .child(
                        tool("close-order")
                            .child(Icon::Close.draw(16., INK))
                            .on_click(cx.listener(|s, _, w, cx| s.close_order(false, w, cx))),
                    ),
            )
            .child(
                div()
                    .text_color(rgb(MUTED))
                    .child("Choose dictionaries and arrange their results from top to bottom."),
            )
            .child(
                row()
                    .mt_2()
                    .text_size(px(13.))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{count} of {total} selected")),
                    )
                    .child(
                        tool("toggle-all")
                            .w_auto()
                            .px_2()
                            .text_color(rgb(ACCENT))
                            .child(if all { "Clear all" } else { "Select all" })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if let Some(editor) = &mut s.order_editor {
                                    for c in &mut editor.choices {
                                        c.enabled = !all;
                                    }
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        tool("reset-order")
                            .w_auto()
                            .px_2()
                            .text_color(rgb(ACCENT))
                            .child("Reset")
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let Some(editor) = &mut s.order_editor {
                                    editor.choices = settings::choices(&s.dictionaries, &[]);
                                    editor.cursor = 0;
                                    editor.scroll.set_offset(Default::default());
                                    cx.notify();
                                }
                            })),
                    ),
            );
        let list = column()
            .id("order-list")
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&editor.scroll)
            .border_t_1()
            .border_b_1()
            .border_color(rgb(LINE))
            .px_3()
            .py_1()
            .children(editor.choices.iter().enumerate().map(|(index, item)| {
                let move_button = |id: &'static str, icon: Icon, delta, disabled| {
                    row()
                        .id((id, index))
                        .size(px(34.))
                        .justify_center()
                        .flex_none()
                        .rounded_md()
                        .child(icon.draw(16., if disabled { 0xaeb5bf } else { INK }))
                        .when(!disabled, |button| {
                            button
                                .cursor_pointer()
                                .hover(|d| d.bg(rgb(ROLLOVER)))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    if let Some(editor) = &mut s.order_editor {
                                        editor.step(index, delta, true);
                                        cx.notify();
                                    }
                                }))
                        })
                };
                row()
                    .id(("order-row", index))
                    .flex_none()
                    .min_h(px(44.))
                    .rounded_md()
                    .px_2()
                    .when(editor.cursor == index, |d| d.bg(rgb(TINT)))
                    .when(editor.cursor != index, |d| d.hover(|d| d.bg(rgb(CHROME))))
                    .child(
                        row()
                            .id(("enable-dict", index))
                            .flex_1()
                            .min_w_0()
                            .min_h(px(44.))
                            .py_1()
                            .gap_3()
                            .cursor_pointer()
                            .child(
                                row()
                                    .size(px(17.))
                                    .flex_none()
                                    .justify_center()
                                    .rounded_sm()
                                    .border_1()
                                    .border_color(rgb(MUTED))
                                    .when(item.enabled, |d| {
                                        d.border_color(rgb(ACCENT))
                                            .bg(rgb(ACCENT))
                                            .child(Icon::Check.draw(14., 0xffffff))
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .line_height(px(20.))
                                    .line_clamp(3)
                                    .text_color(rgb(if item.enabled { INK } else { MUTED }))
                                    .child(item.name.clone()),
                            )
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if let Some(editor) = &mut s.order_editor {
                                    editor.toggle(index);
                                    cx.notify();
                                }
                            })),
                    )
                    .child(move_button("move-up", Icon::Up, -1, index == 0))
                    .child(move_button("move-down", Icon::Down, 1, index + 1 == total))
            }));
        let footer = row()
            .flex_none()
            .bg(rgb(CHROME))
            .px_5()
            .py_3()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(if count == 0 {
                        "Choose at least one."
                    } else {
                        "Alt + ↑ / ↓ to reorder"
                    }),
            )
            .child(
                action("cancel-order", "Cancel")
                    .hover(|d| d.bg(rgb(ROLLOVER)))
                    .on_click(cx.listener(|s, _, w, cx| s.close_order(false, w, cx))),
            )
            .child(
                action("apply-order", "Apply")
                    .px_5()
                    .when(count == 0, |d| {
                        d.bg(rgb(ROLLOVER)).text_color(rgb(MUTED)).cursor_default()
                    })
                    .when(count > 0, |d| {
                        d.bg(rgb(ACCENT))
                            .text_color(white())
                            .hover(|d| d.bg(rgb(0x115ea3)))
                            .on_click(cx.listener(|s, _, w, cx| s.close_order(true, w, cx)))
                    }),
            );
        row()
            .id("order-dialog")
            .absolute()
            .inset_0()
            .occlude()
            .justify_center()
            .bg(rgba(0x0e1a2a66))
            .p_5()
            .track_focus(&editor.focus)
            .child(
                column()
                    .w(px(458.))
                    .h_full()
                    .max_h(px(580.))
                    .overflow_hidden()
                    .rounded_lg()
                    .shadow_lg()
                    .bg(white())
                    .border_1()
                    .border_color(rgb(LINE))
                    .child(header)
                    .child(list)
                    .child(footer),
            )
    }
}
