use super::{INK, MUTED, Reader, row, tool};
use gpui::{prelude::*, *};
use std::sync::Arc;

/// Zoom is relative to the fitted picture, independent of text zoom.
#[derive(Clone, Copy)]
pub(crate) struct Viewer {
    pub id: ImageId,
    frame: Bounds<Pixels>,
    fitted: Size<Pixels>,
    zoom: f32,
    pan: Point<Pixels>,
    drag: Option<Point<Pixels>>,
}

impl Viewer {
    pub fn new(id: ImageId) -> Self {
        Self {
            id,
            frame: Bounds::default(),
            fitted: Size::default(),
            zoom: 1.,
            pan: Point::default(),
            drag: None,
        }
    }

    fn zoom_at(&mut self, factor: f32, cursor: Option<Point<Pixels>>) {
        let pivot = cursor.unwrap_or(self.frame.center()) - self.frame.center();
        let next = (self.zoom * factor).clamp(1., 4.);
        self.pan = pivot + (self.pan - pivot) * (next / self.zoom);
        self.zoom = next;
        self.clamp_pan();
    }

    fn clamp_pan(&mut self) {
        let limit = |image: Pixels, frame| ((image * self.zoom - frame) / 2.).max(px(0.));
        let x = limit(self.fitted.width, self.frame.size.width);
        let y = limit(self.fitted.height, self.frame.size.height);
        self.pan.x = self.pan.x.clamp(-x, x);
        self.pan.y = self.pan.y.clamp(-y, y);
    }

    fn layout(&mut self, frame: Bounds<Pixels>, original: Size<DevicePixels>) -> Bounds<Pixels> {
        self.frame = frame;
        // Don't blow up a small thumbnail to fill the entire window on open.
        let size = original.map(|d| px((d.0 as f32 * 2.5).max(300.)));
        let area = Bounds::centered_at(frame.center(), frame.size.min(&size));
        self.fitted = ObjectFit::Contain.get_bounds(area, original).size;
        self.clamp_pan();
        Bounds::centered_at(
            frame.center() + self.pan,
            self.fitted.map(|v| v * self.zoom),
        )
    }
}

impl Reader {
    pub(super) fn zoom_image(&mut self, step: i32, cx: &mut Context<Self>) {
        if let Some(viewer) = &mut self.enlarged {
            let zoom = if step == 0 {
                1.
            } else {
                viewer.zoom + step as f32 * 0.5
            };
            viewer.zoom_at(zoom / viewer.zoom, None);
            cx.notify();
        }
    }

    pub(super) fn zoom_buttons(&self, viewer: Viewer, cx: &mut Context<Self>) -> Div {
        let button = |id, step, label: String, disabled| {
            tool(id)
                .flex_none()
                .when(step == 0, |d| d.w(px(54.)).text_size(px(12.)))
                .when(step != 0, |d| d.text_size(px(19.)))
                .text_color(rgb(if disabled { MUTED } else { INK }))
                .when(disabled, |d| d.opacity(0.42))
                .child(label)
                .on_click(cx.listener(move |s, _, _, cx| {
                    cx.stop_propagation();
                    if !disabled {
                        s.zoom_image(step, cx);
                    }
                }))
        };
        let fit = viewer.zoom <= 1.;
        row()
            .flex_none()
            .child(button("shrink-image", -1, "−".into(), fit))
            .child(button(
                "fit-image",
                0,
                if fit {
                    "Fit".into()
                } else {
                    format!("{:.0}%", viewer.zoom * 100.)
                },
                false,
            ))
            .child(button("grow-image", 1, "+".into(), viewer.zoom >= 4.))
    }

    pub(super) fn image_surface(
        &self,
        viewer: Viewer,
        image: Arc<RenderImage>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let reader = cx.entity();
        div()
            .id("image-surface")
            .flex_1()
            .min_h_0()
            .mx_4()
            .mb_4()
            .cursor(if viewer.drag.is_some() {
                CursorStyle::ClosedHand
            } else if viewer.zoom > 1. {
                CursorStyle::OpenHand
            } else {
                CursorStyle::PointingHand
            })
            .on_scroll(cx.listener(|s, event: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                if let Some(viewer) = &mut s.enlarged {
                    let delta = event.delta.pixel_delta(px(40.));
                    if event.delta.precise() && !event.modifiers.secondary(cx) {
                        viewer.pan += delta;
                        viewer.clamp_pan();
                    } else {
                        viewer.zoom_at((delta.y / px(180.)).exp(), Some(event.position));
                    }
                    cx.notify();
                }
            }))
            .on_pinch(cx.listener(|s, event: &PinchEvent, _, cx| {
                if let Some(viewer) = &mut s.enlarged {
                    viewer.zoom_at(1. + event.delta, Some(event.position));
                    cx.notify();
                }
            }))
            .when(viewer.zoom > 1., |d| {
                let release =
                    |s: &mut Reader, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Reader>| {
                        if let Some(viewer) = &mut s.enlarged {
                            viewer.drag = None;
                            cx.notify();
                        }
                    };
                d.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, event: &MouseDownEvent, _, cx| {
                        if let Some(viewer) = &mut s.enlarged {
                            viewer.drag = Some(event.position);
                            cx.notify();
                        }
                    }),
                )
                .on_mouse_move(cx.listener(|s, event: &MouseMoveEvent, _, cx| {
                    if let Some(viewer) = &mut s.enlarged
                        && event.dragging()
                        && let Some(previous) = viewer.drag
                    {
                        viewer.pan += event.position - previous;
                        viewer.drag = Some(event.position);
                        viewer.clamp_pan();
                        cx.notify();
                    }
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(release))
                .on_mouse_up_out(MouseButton::Left, cx.listener(release))
                .on_click(|_, _, cx| cx.stop_propagation())
            })
            .child(
                canvas(
                    |_, _, _| (),
                    move |frame, _, window, cx| {
                        let target = reader.update(cx, |s, _| {
                            s.enlarged.as_mut().map(|v| v.layout(frame, image.size(0)))
                        });
                        if let Some(target) = target {
                            let _ = window.paint_image(
                                frame,
                                target,
                                Corners::default(),
                                image,
                                0,
                                false,
                            );
                        }
                    },
                )
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::Viewer;
    use gpui::{Bounds, DevicePixels, ImageId, Point, point, px, size};

    #[test]
    fn keeps_the_point_under_the_cursor_and_resets_to_fit() {
        let frame = Bounds::new(point(px(20.), px(40.)), size(px(400.), px(300.)));
        let original = size(DevicePixels(800), DevicePixels(600));
        let mut viewer = Viewer::new(ImageId(0));
        assert_eq!(viewer.layout(frame, original), frame);
        let cursor = point(px(120.), px(115.));
        viewer.zoom_at(2., Some(cursor));
        let enlarged = viewer.layout(frame, original);
        assert_eq!(cursor - enlarged.origin, (cursor - frame.origin) * 2.);
        viewer.zoom_at(0.01, None);
        assert_eq!(viewer.layout(frame, original), frame);
        assert_eq!(viewer.pan, Point::default());
    }

    #[test]
    fn bounds_panning_and_centers_the_short_axis_after_resize() {
        let mut viewer = Viewer::new(ImageId(1));
        let original = size(DevicePixels(800), DevicePixels(100));
        let mut frame = Bounds::new(point(px(10.), px(20.)), size(px(400.), px(300.)));
        viewer.layout(frame, original);
        viewer.zoom_at(10., None);
        assert_eq!(viewer.zoom, 4.);
        viewer.pan = point(px(4000.), px(-2000.));
        let target = viewer.layout(frame, original);
        assert_eq!(target.left(), frame.left());
        assert_eq!(target.center().y, frame.center().y);
        frame.size.width = px(300.);
        viewer.pan.x = px(-2000.);
        let target = viewer.layout(frame, original);
        assert_eq!(target.right(), frame.right());
        assert_eq!(target.center().y, frame.center().y);
    }
}
