//! On-demand pronunciation playback. Only the foreground task may start audio.
//! Cancelling it stops its player and discards late downloads on navigation.
use crate::Reader;
use anyhow::{Context as _, Result, ensure};
use gpui::{AppContext as _, Context, Task};
use rodio::{Decoder, DeviceSinkBuilder, Player, Source, buffer::SamplesBuffer};
use std::{collections::VecDeque, io::Cursor, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    pub section: usize,
    pub index: usize,
}

#[derive(Default)]
pub enum Status {
    #[default]
    Idle,
    Loading(Track),
    Playing(Track),
    Failed(Track, String),
}

#[derive(Default)]
pub struct Playback {
    pub status: Status,
    task: Option<Task<()>>,
    // The last two clips let learners compare accents without another request.
    recent: VecDeque<(Track, SamplesBuffer)>,
}

impl Playback {
    pub fn stop(&mut self) {
        self.task = None;
        self.status = Status::Idle;
    }

    fn fail(&mut self, track: Track, message: String) {
        self.stop();
        self.status = Status::Failed(track, message);
    }
}

fn decode(bytes: Vec<u8>) -> Result<SamplesBuffer> {
    let decoder = Decoder::try_from(Cursor::new(bytes)).context("Unsupported recording.")?;
    let channels = decoder.channels();
    let rate = decoder.sample_rate();
    ensure!(
        channels.get() <= 2 && rate.get() <= 192_000,
        "Unsupported recording format."
    );
    // Older servers forward FFmpeg's unknown RIFF lengths from a pipe.
    // Measure the actual PCM samples and bound the decoded allocation.
    let limit = (rate.get() as usize * channels.get() as usize * 30).min(4_000_000);
    let samples: Vec<_> = decoder.take(limit + 1).collect();
    ensure!(
        !samples.is_empty() && samples.len() <= limit,
        "Invalid recording length."
    );
    Ok(SamplesBuffer::new(channels, rate, samples))
}

impl Reader {
    pub fn pronounce(&mut self, track: Track, cx: &mut Context<Self>) {
        let Some(entry) = self.sections.get(track.section) else {
            return;
        };
        let Some(recording) = entry.audio.get(track.index) else {
            return;
        };
        let Some(server) = self.server.clone() else {
            return;
        };
        let stop =
            matches!(self.playback.status, Status::Loading(t) | Status::Playing(t) if t == track);
        self.playback.stop();
        if stop {
            cx.notify();
            return;
        }

        let name = entry.name.clone();
        let path = recording.path.clone();
        let cached = self
            .playback
            .recent
            .iter()
            .find(|(id, _)| *id == track)
            .map(|(_, clip)| clip.clone());
        self.end_dwell(cx);
        self.playback.status = Status::Loading(track);
        let prepare = cx.background_spawn(async move {
            let clip = if let Some(clip) = cached {
                clip
            } else {
                let bytes = server.recording(&name, &path)?;
                let message = if path.to_ascii_lowercase().ends_with(".spx") {
                    "Could not play Speex. Check FFmpeg on the dictionary server."
                } else {
                    "This recording is unavailable or unsupported."
                };
                decode(bytes).context(message)?
            };
            let mut output = DeviceSinkBuilder::open_default_sink()
                .context("Could not open the audio output. Check your sound settings.")?;
            output.log_on_drop(false);
            anyhow::Ok((clip, output))
        });
        self.playback.task = Some(cx.spawn(async move |this, cx| {
            let (clip, output) = match prepare.await {
                Ok(prepared) => prepared,
                Err(error) => {
                    let _ = this.update(cx, |s, cx| {
                        s.playback.fail(track, error.to_string());
                        cx.notify();
                    });
                    return;
                }
            };
            let duration = clip.total_duration().unwrap_or_default();
            let player = Player::connect_new(output.mixer());
            if this
                .update(cx, |s, cx| {
                    s.playback.recent.retain(|(id, _)| *id != track);
                    s.playback.recent.push_front((track, clip.clone()));
                    s.playback.recent.truncate(2);
                    s.playback.status = Status::Playing(track);
                    player.append(clip);
                    cx.notify();
                })
                .is_err()
            {
                return;
            }
            // A newly opened device can take a moment to start. Wait for the
            // mixer to finish and leave time for the last hardware buffer.
            // Bound the wait in case the device gets unplugged mid-clip.
            let executor = cx.background_executor();
            executor.timer(duration).await;
            for _ in 0..20 {
                if player.empty() {
                    break;
                }
                executor.timer(Duration::from_millis(100)).await;
            }
            executor.timer(Duration::from_millis(150)).await;
            let _ = this.update(cx, |s, cx| {
                if player.empty() {
                    s.playback.stop();
                } else {
                    s.playback.fail(
                        track,
                        "Playback was interrupted. Check your audio output.".into(),
                    );
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 8 kHz, 16-bit mono PCM with the unknown lengths used by ffmpeg pipe:1.
    fn streamed_wav(frames: usize) -> Vec<u8> {
        let mut wav = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\x01\0\x01\0\
                         \x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\xff\xff\xff\xff"
            .to_vec();
        wav.resize(wav.len() + frames * 2, 0);
        wav
    }

    #[test]
    fn measures_streamed_wav_instead_of_trusting_placeholder_length() {
        let clip = decode(streamed_wav(4800)).unwrap();
        assert_eq!(clip.total_duration(), Some(Duration::from_millis(600)));
        assert_eq!(clip.count(), 4800);
    }

    #[test]
    fn rejects_invalid_and_oversized_recordings() {
        assert!(decode(b"not a recording".to_vec()).is_err());
        assert!(decode(streamed_wav(31 * 8000)).is_err());
    }

    #[test]
    fn retry_keeps_the_selected_recording_until_dismissed() {
        let mut playback = Playback::default();
        let selected = Track {
            section: 2,
            index: 3,
        };
        playback.fail(selected, "Unavailable".into());
        assert!(matches!(playback.status, Status::Failed(t, _) if t == selected));
        playback.stop();
        assert!(matches!(playback.status, Status::Idle));
    }
}
