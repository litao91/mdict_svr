//! Single-line, horizontally scrolling GPUI input with Unicode selection and IME support.
use crate::art::Icon;
use gpui::{prelude::*, *};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

pub struct Edited;
impl EventEmitter<Edited> for Field {}

pub struct Field {
    pub focus: FocusHandle,
    pub value: String,
    hint: &'static str,
    icon: Icon,
    secret: bool,
    anchor: usize,
    caret: usize,
    marked: Option<Range<usize>>,
    layout: Option<(ShapedLine, Point<Pixels>)>,
    scroll: Pixels,
    dragging: bool,
}

fn byte_at(s: &str, unit: usize) -> usize {
    let mut n = 0;
    for (i, ch) in s.char_indices() {
        if n >= unit {
            return i;
        }
        n += ch.len_utf16();
    }
    s.len()
}

impl Field {
    pub fn new(hint: &'static str, icon: Icon, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle().tab_stop(true),
            value: String::new(),
            hint,
            icon,
            secret: matches!(icon, Icon::Key),
            anchor: 0,
            caret: 0,
            marked: None,
            layout: None,
            scroll: px(0.),
            dragging: false,
        }
    }
    pub fn set(&mut self, text: String, cx: &mut Context<Self>) {
        self.value = text;
        self.anchor = self.value.len();
        self.caret = self.anchor;
        self.marked = None;
        self.layout = None;
        self.scroll = px(0.);
        cx.notify();
    }
    pub fn is_composing(&self) -> bool {
        self.marked.is_some()
    }

    pub fn focus_and_select(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(w, cx);
        self.anchor = 0;
        self.move_to(self.value.len(), true, w, cx);
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    fn units(&self, r: Range<usize>) -> Range<usize> {
        self.value[..r.start].encode_utf16().count()..self.value[..r.end].encode_utf16().count()
    }
    fn bytes(&self, r: Range<usize>) -> Range<usize> {
        byte_at(&self.value, r.start)..byte_at(&self.value, r.end)
    }
    fn move_to(&mut self, at: usize, extend: bool, w: &Window, cx: &mut Context<Self>) {
        if !extend {
            self.anchor = at;
        }
        self.caret = at;
        w.notify_text_selection_changed(&self.focus);
        cx.notify();
    }
    fn hit(&self, pt: Point<Pixels>) -> usize {
        self.layout
            .as_ref()
            .map(|(line, origin)| line.closest_index_for_x(pt.x - origin.x))
            .unwrap_or(0)
            .min(self.value.len())
    }
    fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if self.marked.is_some() {
            return;
        }
        let key = e.keystroke.key.as_str();
        let m = &e.keystroke.modifiers;
        let cmd = if cfg!(target_os = "macos") {
            m.platform
        } else {
            m.control
        };
        let selection = self.selection();
        match (cmd, key) {
            (true, "a") => {
                self.anchor = 0;
                self.move_to(self.value.len(), true, w, cx);
            }
            (true, "c" | "x") => {
                if !selection.is_empty() && !self.secret {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        self.value[selection].to_owned(),
                    ));
                    if key == "x" {
                        self.replace_text_in_range(None, "", w, cx);
                    }
                }
            }
            (true, "v") => {
                if let Some(item) = cx.read_from_clipboard() {
                    self.paste(item, w, cx);
                }
            }
            (_, "home") | (true, "left") => self.move_to(0, m.shift, w, cx),
            (_, "end") | (true, "right") => self.move_to(self.value.len(), m.shift, w, cx),
            (_, "left" | "right" | "delete" | "backspace") => {
                let erase = matches!(key, "delete" | "backspace");
                let left = matches!(key, "left" | "backspace");
                let edge = if left {
                    self.value[..self.caret]
                        .grapheme_indices(true)
                        .next_back()
                        .map_or(0, |(i, _)| i)
                } else {
                    self.value[self.caret..]
                        .graphemes(true)
                        .next()
                        .map_or(self.value.len(), |g| self.caret + g.len())
                };
                if erase {
                    if selection.is_empty() {
                        self.anchor = edge;
                    }
                    self.replace_text_in_range(None, "", w, cx);
                } else if !m.shift && !selection.is_empty() {
                    self.move_to(
                        if left { selection.start } else { selection.end },
                        false,
                        w,
                        cx,
                    );
                } else {
                    self.move_to(edge, m.shift, w, cx)
                }
            }
            _ => return,
        }
        w.prevent_default();
        cx.stop_propagation();
    }

    fn paint(&mut self, b: Bounds<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        w.handle_input(&self.focus, ElementInputHandler::new(b, cx.entity()), cx);
        let style = w.text_style();
        let empty = self.value.is_empty();
        let display: SharedString = if empty {
            self.hint.into()
        } else if self.secret {
            "*".repeat(self.value.len()).into()
        } else {
            self.value.clone().into()
        };
        let run = TextRun {
            len: display.len(),
            font: style.font(),
            color: if empty {
                rgb(0x8a8a90).into()
            } else {
                style.color
            },
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = w.text_system().shape_line(display, px(14.), &[run], None);
        let caret = line.x_for_index(self.caret);
        self.scroll = self
            .scroll
            .min(caret)
            .max(caret - b.size.width + px(3.))
            .max(px(0.));
        let origin = point(b.left() - self.scroll, b.top());
        if self.focus.is_focused(w) {
            let sel = self.selection();
            let x = origin.x + line.x_for_index(sel.start);
            let width = (line.x_for_index(sel.end) - line.x_for_index(sel.start)).max(px(1.5));
            let color = if sel.is_empty() {
                0x007affff
            } else {
                0xadd4ffff
            };
            w.paint_quad(fill(
                Bounds::new(point(x, b.top()), size(width, b.size.height)),
                rgba(color),
            ));
        }
        let _ = line.paint(origin, b.size.height, TextAlign::Left, None, w, cx);
        self.layout = Some((line, origin));
    }
}

impl EntityInputHandler for Field {
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.units(self.selection()),
            reversed: self.caret < self.anchor,
        })
    }
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let bytes = self.bytes(r);
        *adjusted = Some(self.units(bytes.clone()));
        Some(if self.secret {
            "*".repeat(bytes.len())
        } else {
            self.value[bytes].to_owned()
        })
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.clone().map(|r| self.units(r))
    }
    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        w.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = r
            .map(|r| self.bytes(r))
            .or_else(|| self.marked.take())
            .unwrap_or_else(|| self.selection());
        let insert = if self.secret {
            text.trim().to_owned()
        } else {
            text.replace(['\r', '\n', '\t'], " ")
        };
        if self.secret && !insert.bytes().all(|b| b.is_ascii_graphic()) {
            return;
        }
        self.anchor = range.start + insert.len();
        self.caret = self.anchor;
        self.value.replace_range(range, &insert);
        cx.emit(Edited);
        self.layout = None;
        self.unmark_text(w, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.secret {
            return;
        }
        self.replace_text_in_range(r, text, w, cx);
        if !text.is_empty() {
            let start = self.caret - text.len();
            self.marked = Some(start..self.caret);
            if let Some(sel) = selected {
                self.anchor = start + byte_at(text, sel.start);
                self.caret = start + byte_at(text, sel.end);
            }
        }
    }
    fn bounds_for_range(
        &mut self,
        r: Range<usize>,
        b: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (line, origin) = self.layout.as_ref()?;
        let bytes = self.bytes(r);
        Some(Bounds::from_corners(
            point(origin.x + line.x_for_index(bytes.start), b.top()),
            point(origin.x + line.x_for_index(bytes.end), b.bottom()),
        ))
    }
    fn character_index_for_point(
        &mut self,
        p: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.value[..self.hit(p)].encode_utf16().count())
    }
}

impl Render for Field {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let input = cx.entity();
        div()
            .id("field")
            .track_focus(&self.focus)
            .w_full()
            .flex()
            .items_center()
            .px(px(9.))
            .h(px(34.))
            .gap(px(6.))
            .when(matches!(self.icon, Icon::Search), |d| d.pr(px(52.)))
            .bg(white())
            .border_1()
            .border_color(rgb(0xd1d5db))
            .rounded(px(5.))
            .relative()
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .rounded_full()
                    .h(px(if self.focus.is_focused(w) { 2. } else { 1. }))
                    .bg(rgb(if self.focus.is_focused(w) {
                        crate::ui::ACCENT
                    } else {
                        0x858b94
                    })),
            )
            .child(self.icon.draw(16., 0x545b64))
            .cursor_text()
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, w, cx| {
                    s.focus.focus(w, cx);
                    s.dragging = true;
                    s.move_to(s.hit(e.position), e.modifiers.shift, w, cx);
                }),
            )
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, w, cx| {
                if s.dragging {
                    s.move_to(s.hit(e.position), true, w, cx)
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.dragging = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.dragging = false),
            )
            .child(
                div().flex_1().min_w_0().overflow_hidden().child(
                    canvas(
                        |_, _, _| (),
                        move |b, _, w, cx| {
                            input.update(cx, |s, cx| s.paint(b, w, cx));
                        },
                    )
                    .w_full()
                    .h(px(22.)),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::byte_at;
    #[test]
    fn ime_offsets() {
        let s = "A😀語";
        assert_eq!(byte_at(s, 3), 5);
        assert_eq!(byte_at(s, 4), s.len());
    }
}
