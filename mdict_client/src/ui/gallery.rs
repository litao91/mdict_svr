use super::{ACCENT, INK, Icon, LINE, MUTED, Reader, Viewer, column, row, tool};
use crate::{
    entry::{Entry, ImageState},
    shortcuts,
};
use gpui::{prelude::*, *};
use std::sync::Arc;

fn picture(image: &Arc<RenderImage>) -> Img {
    img(image.clone())
        .size_full()
        .max_h_full()
        .max_w_full()
        .object_fit(ObjectFit::Contain)
}

impl Reader {
    pub(super) fn thumbnails(&self, entry: &Entry, compact: bool, cx: &mut Context<Self>) -> Div {
        let standalone = entry.text.is_empty();
        let strip = compact && !standalone;
        div()
            .flex()
            .when(strip, |d| d.w_full().flex_wrap())
            .when(!strip, |d| d.flex_col())
            .when(!strip && !standalone, |d| {
                d.w(relative(0.27)).max_w(px(182.))
            })
            .when(standalone, |d| d.w_full())
            .gap_3()
            .children(entry.images.iter().enumerate().map(|(index, item)| {
                let frame = row()
                    .justify_center()
                    .id(("illustration", index))
                    .when(strip, |d| d.w(px(132.)).h(px(102.)))
                    .when(!strip, |d| {
                        d.w_full().h(px(if standalone { 300. } else { 146. }))
                    })
                    .p_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(LINE))
                    .text_xs()
                    .text_color(rgb(MUTED));
                match &item.state {
                    ImageState::Loading => frame.child("Loading…"),
                    ImageState::Unavailable => frame.child("Image unavailable"),
                    ImageState::Ready(image) => {
                        let id = image.id;
                        frame
                            .cursor_pointer()
                            .hover(|d| d.border_color(rgb(ACCENT)))
                            .child(picture(image))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.end_dwell(cx);
                                s.enlarged = Some(Viewer::new(id));
                                cx.notify();
                            }))
                    }
                }
            }))
    }

    // Keep selection stable as other illustrations finish loading.
    fn gallery(&self) -> Vec<(&str, &Arc<RenderImage>)> {
        self.sections
            .iter()
            .flat_map(|entry| {
                entry
                    .images
                    .iter()
                    .filter_map(move |item| match &item.state {
                        ImageState::Ready(image) => Some((entry.name.as_str(), image)),
                        _ => None,
                    })
            })
            .collect()
    }

    fn step_image(&mut self, delta: isize, cx: &mut Context<Self>) {
        let images = self.gallery();
        if let Some(current) = images
            .iter()
            .position(|(_, image)| Some(image.id) == self.enlarged.map(|viewer| viewer.id))
            && let Some(next) = shortcuts::adjacent(current, images.len(), delta)
        {
            self.enlarged = Some(Viewer::new(images[next].1.id));
            cx.notify();
        }
    }

    pub(super) fn viewer_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event.keystroke.key.as_str() {
            "left" => self.step_image(-1, cx),
            "right" => self.step_image(1, cx),
            "+" | "=" => self.zoom_image(1, cx),
            "-" => self.zoom_image(-1, cx),
            "0" => self.zoom_image(0, cx),
            "escape" | "enter" => {
                self.enlarged = None;
                cx.notify();
            }
            "w" | "q" if event.keystroke.modifiers.secondary(cx) => return,
            _ => {}
        }
        window.prevent_default();
        cx.stop_propagation();
    }

    pub(super) fn image_viewer(
        &self,
        viewer: Viewer,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let images = self.gallery();
        let current = images.iter().position(|(_, image)| image.id == viewer.id)?;
        let (source, image) = images[current];
        let size = image.size(0);
        let header = row()
            .flex_none()
            .gap_2()
            .h(px(48.))
            .pl_4()
            .pr_2()
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.word.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(MUTED))
                    .child(source.to_owned()),
            )
            .child(self.zoom_buttons(viewer, cx))
            .when(images.len() > 1, |d| {
                let arrow = |name, icon: Icon, delta| {
                    tool(name).child(icon.draw(16., INK)).on_click(cx.listener(
                        move |s, _, _, cx| {
                            cx.stop_propagation();
                            s.step_image(delta, cx);
                        },
                    ))
                };
                d.child(arrow("previous-image", Icon::Back, -1))
                    .child(format!("{} / {}", current + 1, images.len()))
                    .child(arrow("next-image", Icon::Next, 1))
            })
            .child(tool("close-image").child(Icon::Close.draw(16., INK)));
        Some(
            row()
                .id("enlarged")
                .absolute()
                .inset_0()
                .occlude()
                .justify_center()
                .bg(rgba(0x101926b8))
                .p_6()
                .child(
                    column()
                        .size_full()
                        // Single pictures can use a compact panel. Keep the controls
                        // stationary when paging through a set of different sizes.
                        .when(images.len() == 1, |panel| {
                            panel
                                .max_w(px((size.width.0 as f32 * 2. + 48.).max(420.)))
                                .max_h(px((size.height.0 as f32 * 2. + 88.).max(360.)))
                        })
                        .when(images.len() > 1, |panel| {
                            panel.max_w(px(1160.)).max_h(px(820.))
                        })
                        .bg(white())
                        .rounded_lg()
                        .shadow_lg()
                        .child(header)
                        .child(self.image_surface(viewer, image.clone(), cx)),
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.enlarged = None;
                    cx.notify();
                })),
        )
    }
}
