use crate::{
    api::Server,
    ui::{ACCENT, FONT, INK, LINE, TINT},
};
use gpui::{prelude::*, *};
use mdict_hover::Position;

pub enum Placement {
    Tooltip,
    Desktop,
}

pub struct Preview {
    placement: Placement,
    word: String,
    dictionary: String,
    definition: String,
}

impl Preview {
    pub fn new(
        server: Server,
        dictionary: String,
        word: String,
        placement: Placement,
        cx: &mut Context<Self>,
    ) -> Self {
        let request = {
            let word = word.clone();
            let dict = dictionary.clone();
            cx.background_spawn(async move { server.lookup(&dict, &word) })
        };
        cx.spawn(async move |this, cx| {
            let text = request
                .await
                .map(|entry| entry.text)
                .unwrap_or_else(|e| e.to_string().into());
            let _ = this.update(cx, |s, cx| {
                // A preview needs a compact excerpt even when the source includes blank paragraphs.
                s.definition = text.split_whitespace().collect::<Vec<_>>().join(" ");
                cx.notify();
            });
        })
        .detach();
        Self {
            placement,
            word,
            dictionary,
            definition: "Looking up…".into(),
        }
    }
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let card = div()
            .flex()
            .flex_col()
            .w(px(352.))
            .max_h(px(186.))
            .overflow_hidden()
            .bg(rgb(0xffffff))
            .text_color(rgb(INK))
            .border_1()
            .border_color(rgb(LINE))
            .when(matches!(self.placement, Placement::Desktop), |d| {
                d.child(div().h(px(4.)).bg(rgb(ACCENT)).flex_none())
            })
            .child(
                div()
                    .px_4()
                    .pt_3()
                    .pb_2()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .font_family(FONT)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(23.))
                            .line_height(px(28.))
                            .child(self.word.clone()),
                    )
                    .child(
                        div()
                            .max_w(px(142.))
                            .truncate()
                            .text_size(px(12.))
                            .px_2()
                            .py_1()
                            .rounded_md()
                            .bg(rgb(TINT))
                            .text_color(rgb(ACCENT))
                            .child(if self.dictionary.is_empty() {
                                "All".to_string()
                            } else {
                                self.dictionary.clone()
                            }),
                    ),
            )
            .child(
                div()
                    .px_4()
                    .pb_3()
                    .font_family(FONT)
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .line_clamp(5)
                    .text_ellipsis()
                    .child(self.definition.clone()),
            );
        match self.placement {
            // GPUI flips the tooltip above the cursor near the bottom of a window.
            Placement::Tooltip => div().py_5().child(card.rounded(px(8.)).shadow_lg()),
            Placement::Desktop => card.h(px(186.)),
        }
    }
}

pub fn options(pos: Position, cx: &App) -> WindowOptions {
    let size = size(px(352.), px(186.));
    let cursor = point(px(pos.x), px(pos.y));
    let display = cx
        .displays()
        .into_iter()
        .find(|d| match pos.display {
            Some(id) => u64::from(d.id()) == id,
            None => d.bounds().contains(&cursor),
        })
        .or_else(|| cx.primary_display());
    let mut origin = cursor + point(px(14.), px(20.));
    if let Some(d) = &display {
        let area = d.visible_bounds();
        if origin.y + size.height > area.bottom() {
            origin.y = cursor.y - size.height - px(12.);
        }
        origin.x = origin.x.min(area.right() - size.width).max(area.left());
        origin.y = origin.y.max(area.top());
    }
    WindowOptions {
        kind: WindowKind::PopUp,
        focus: false,
        titlebar: None,
        is_resizable: false,
        is_movable: false,
        is_minimizable: false,
        display_id: display.map(|d| d.id()),
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, size))),
        ..Default::default()
    }
}
