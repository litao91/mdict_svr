use super::{ACCENT, INK, Icon, MUTED, Reader, TINT, row, tool};
use crate::audio::{Status, Track};
use gpui::{prelude::*, *};

impl Reader {
    fn recording(&self, track: Track, cx: &mut Context<Self>) -> Stateful<Div> {
        let item = &self.sections[track.section].audio[track.index];
        let (icon, active) = match self.playback.status {
            Status::Loading(id) if id == track => (Icon::Clock, true),
            Status::Playing(id) if id == track => (Icon::Stop, true),
            _ => (Icon::Speaker, false),
        };
        row()
            .id(("recording", track.index))
            .h(px(29.))
            .px_2()
            .gap_1()
            .rounded_md()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .when(active, |d| d.bg(rgb(ACCENT)).text_color(white()))
            .when(!active, |d| {
                d.text_color(rgb(ACCENT))
                    .bg(rgb(TINT))
                    .hover(|d| d.bg(rgb(0xcfe5fc)))
            })
            .child(icon.draw(16., if active { 0xffffff } else { ACCENT }))
            .child(
                div()
                    .max_w(px(145.))
                    .truncate()
                    .child(if active && item.label == "Play" {
                        "Stop".to_owned()
                    } else {
                        item.label.clone()
                    }),
            )
            .on_click(cx.listener(move |s, _, _, cx| s.pronounce(track, cx)))
    }

    pub(super) fn pronunciation(
        &self,
        section: usize,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let entry = &self.sections[section];
        let count = entry.audio.len();
        if entry.pronunciation.is_empty() && count == 0 {
            return None;
        }
        let expanded = self.expanded_audio == Some(section);
        let first = Track { section, index: 0 };
        Some(
            row()
                .id(("pronunciation", section))
                .min_w_0()
                .flex_wrap()
                .gap_2()
                .when(!entry.pronunciation.is_empty(), |d| {
                    d.child(
                        div()
                            .id("ipa")
                            .text_size(px(self.prefs.font_size as f32 * 1.06))
                            .text_color(rgb(MUTED))
                            .child(format!("/{}/", entry.pronunciation))
                            .when(count > 0, |d| {
                                d.cursor_pointer()
                                    .text_color(rgb(ACCENT))
                                    .hover(|d| d.underline())
                                    .on_click(
                                        cx.listener(move |s, _, _, cx| s.pronounce(first, cx)),
                                    )
                            }),
                    )
                })
                .children(
                    (0..count.min(2)).map(|index| self.recording(Track { section, index }, cx)),
                )
                .when(count > 2, |d| {
                    d.child(
                        row()
                            .id("more-recordings")
                            .h(px(29.))
                            .px_2()
                            .rounded_md()
                            .text_size(px(13.))
                            .text_color(rgb(ACCENT))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(TINT)))
                            .child(if expanded {
                                "Less".to_owned()
                            } else {
                                format!("+{} more", count - 2)
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if let Status::Loading(track) | Status::Playing(track) =
                                    s.playback.status
                                    && track.index >= 2
                                {
                                    s.playback.stop();
                                }
                                s.expanded_audio = (!expanded).then_some(section);
                                cx.notify();
                            })),
                    )
                }),
        )
    }

    pub(super) fn audio_only(&self, cx: &mut Context<Self>) -> Div {
        row()
            .mt_4()
            .gap_2()
            .flex_wrap()
            .text_color(rgb(MUTED))
            .child("This entry has recordings only.")
            .when(self.current != 0, |d| {
                d.child(
                    row()
                        .id("all-definitions")
                        .h(px(34.))
                        .px_2()
                        .rounded_md()
                        .text_color(rgb(ACCENT))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(TINT)))
                        .child("Look up in All")
                        .on_click(cx.listener(|s, _, _, cx| s.select(0, cx))),
                )
            })
    }

    pub(super) fn recording_details(
        &self,
        section: usize,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let count = self.sections[section].audio.len();
        let mut details = div().id(("recording-details", section));
        if self.expanded_audio == Some(section) && count > 2 {
            details =
                details.child(row().mt_2().flex_wrap().gap_2().children(
                    (2..count).map(|index| self.recording(Track { section, index }, cx)),
                ));
        }
        if let Status::Failed(track, message) = &self.playback.status
            && track.section == section
        {
            let track = *track;
            details = details.child(
                row()
                    .mt_2()
                    .gap_2()
                    .text_color(rgb(0x943321))
                    .child(div().flex_1().min_w_0().child(message.clone()))
                    .child(
                        row()
                            .id("retry-recording")
                            .flex_none()
                            .h(px(29.))
                            .px_2()
                            .rounded_md()
                            .text_color(rgb(ACCENT))
                            .bg(rgb(TINT))
                            .hover(|d| d.bg(rgb(0xcfe5fc)))
                            .cursor_pointer()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Retry")
                            .on_click(cx.listener(move |s, _, _, cx| s.pronounce(track, cx))),
                    )
                    .child(
                        tool("dismiss-recording-error")
                            .child(Icon::Close.draw(14., INK))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.playback.stop();
                                cx.notify();
                            })),
                    ),
            );
        }
        details
    }
}
