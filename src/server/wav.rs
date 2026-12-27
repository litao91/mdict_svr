//! Decode pronunciation clips into complete, seekable PCM WAV responses.

use bytes::Bytes;
use std::collections::VecDeque;

/// Keep a small working set. A single dictionary can contain hundreds of
/// thousands of clips and PCM is substantially larger than the source.
#[derive(Default)]
pub(super) struct Cache {
    clips: VecDeque<(String, Bytes)>,
    size: usize,
}

impl Cache {
    const MAX_BYTES: usize = 32 << 20;
    const MAX_CLIPS: usize = 512;

    pub(super) fn get(&mut self, key: &str) -> Option<Bytes> {
        let index = self.clips.iter().position(|(k, _)| k == key)?;
        let entry = self.clips.remove(index)?;
        let clip = entry.1.clone();
        self.clips.push_front(entry);
        Some(clip)
    }

    pub(super) fn insert(&mut self, key: String, clip: Bytes) {
        // Two concurrent requests can finish the same conversion.
        if clip.len() > Self::MAX_BYTES || self.get(&key).is_some() {
            return;
        }
        while self.clips.len() >= Self::MAX_CLIPS || self.size + clip.len() > Self::MAX_BYTES {
            let (_, old) = self.clips.pop_back().unwrap();
            self.size -= old.len();
        }
        self.size += clip.len();
        self.clips.push_front((key, clip));
    }
}

pub(super) fn decode(ffmpeg: &std::path::Path, input: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            "pipe:0",
            "-f",
            "wav",
            "-c:a",
            "pcm_s16le",
            "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to start {}: {e}", ffmpeg.display()))?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "ffmpeg stdin unavailable".to_owned())?;
    // Drain the output while feeding the decoder. Large inputs and decoded
    // PCM can otherwise fill both pipes and leave each side waiting for space.
    let (out, written) = std::thread::scope(|scope| {
        let writer = scope.spawn(move || stdin.write_all(input));
        (child.wait_with_output(), writer.join())
    });
    let mut out = out.map_err(|e| e.to_string())?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(stderr.trim().chars().take(300).collect());
    }
    written
        .map_err(|_| "ffmpeg input writer failed".to_owned())?
        .map_err(|e| e.to_string())?;
    finish_header(&mut out.stdout)?;
    Ok(out.stdout)
}

/// FFmpeg cannot seek on stdout, so it writes u32::MAX for the RIFF and
/// data lengths. Once the complete file is in memory, replace both. Walk
/// chunks because optional LIST metadata and padding change the data offset.
fn finish_header(wav: &mut [u8]) -> Result<(), &'static str> {
    const INVALID: &str = "invalid WAV output from ffmpeg";
    let (header, mut chunks) = wav.split_at_mut_checked(12).ok_or(INVALID)?;
    if &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
        return Err(INVALID);
    }
    let riff_len = u32::try_from(chunks.len() + 4).map_err(|_| INVALID)?;
    while let Some((chunk, rest)) = chunks.split_at_mut_checked(8) {
        let len = u32::from_le_bytes(chunk[4..].try_into().unwrap());
        if &chunk[..4] == b"data" {
            if len == u32::MAX {
                if rest.is_empty() {
                    return Err(INVALID);
                }
                chunk[4..].copy_from_slice(&(rest.len() as u32).to_le_bytes());
            } else if len == 0 || len as usize > rest.len() {
                return Err(INVALID);
            }
            header[4..8].copy_from_slice(&riff_len.to_le_bytes());
            return Ok(());
        }
        // RIFF chunks are padded to a word boundary.
        let padded = len.checked_add(len % 2).ok_or(INVALID)?;
        chunks = rest.get_mut(padded as usize..).ok_or(INVALID)?;
    }
    Err(INVALID)
}

#[cfg(test)]
mod tests {
    use super::{finish_header, Bytes, Cache};

    #[test]
    fn evicts_the_least_recently_played_clip_at_the_byte_limit() {
        let mut cache = Cache::default();
        let clip = Bytes::from(vec![0; 1 << 20]);
        for i in 0..Cache::MAX_BYTES / clip.len() {
            cache.insert(i.to_string(), clip.clone());
        }
        assert!(cache.get("0").is_some());
        cache.insert("new".into(), clip.clone());
        cache.insert("new".into(), clip);
        assert!(cache.get("0").is_some());
        assert!(cache.get("1").is_none());
        assert!(cache.get("2").is_some());
        assert_eq!(cache.size, Cache::MAX_BYTES);
    }

    #[test]
    fn also_bounds_the_number_of_small_recordings() {
        let mut cache = Cache::default();
        for i in 0..=Cache::MAX_CLIPS {
            cache.insert(i.to_string(), Bytes::from_static(b"data"));
        }
        assert!(cache.get("0").is_none());
        assert_eq!(cache.size, 4 * Cache::MAX_CLIPS);
    }

    #[test]
    fn fixes_streamed_lengths_without_changing_metadata_or_pcm() {
        let mut wav = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\x01\0\x01\0\
                        \x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0\
                        JUNK\x05\0\0\0data!\0data\xff\xff\xff\xff\x01\0\x02\0"
            .to_vec();
        let original = wav.clone();
        finish_header(&mut wav).unwrap();
        assert_eq!(&wav[4..8], &((wav.len() - 8) as u32).to_le_bytes());
        assert_eq!(&wav[8..50], &original[8..50]);
        assert_eq!(&wav[50..], b"data\x04\0\0\0\x01\0\x02\0");
        let fixed = wav.clone();
        finish_header(&mut wav).unwrap();
        assert_eq!(wav, fixed);
    }

    #[test]
    fn rejects_empty_truncated_or_malformed_output() {
        for sample in [
            b"".as_slice(),
            b"RIFF\0\0\0\0WAVE",
            b"RIFF\0\0\0\0WAVEfmt \xff\xff\xff\xff",
            b"RIFF\0\0\0\0WAVEdata\xff\xff\xff\xff",
            b"RIFF\0\0\0\0WAVEdata\x04\0\0\0\x01\0",
            b"RIFF\0\0\0\0AVI data\x02\0\0\0\x01\0",
        ] {
            assert!(finish_header(&mut sample.to_vec()).is_err());
        }
    }
}
