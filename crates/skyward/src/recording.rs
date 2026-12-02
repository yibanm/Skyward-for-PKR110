//! Streaming GIF encoding. A bounded queue keeps recording memory constant.

use anyhow::{Context, Result, ensure};
use std::borrow::Cow;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};

pub const INTERVAL_MS: u64 = 100;
pub const MAX_WIDTH: u32 = 720;

pub struct Frame {
    pub pixels: Vec<u8>,
    pub at: u64,
}

pub struct Recording {
    sender: Option<SyncSender<Frame>>,
    worker: Option<JoinHandle<Result<()>>>,
}

impl Recording {
    pub fn start(file: File, width: u16, height: u16) -> Result<Self> {
        ensure!(width > 0 && height > 0, "GIF dimensions must be nonzero");
        let (sender, frames) = mpsc::sync_channel::<Frame>(2);
        let worker = thread::Builder::new().name("gif recording".into()).spawn(move || {
            let mut output = BufWriter::new(file);
            encode(&mut output, width, height, frames)?;
            output.flush()?;
            output.get_ref().sync_all()?;
            Ok(())
        }).context("start GIF encoder")?;
        Ok(Self { sender: Some(sender), worker: Some(worker) })
    }

    pub fn frame(&self, frame: Frame) -> Result<()> {
        match self.sender.as_ref().context("GIF recording already stopped")?.try_send(frame) {
            Ok(()) | Err(TrySendError::Full(_)) => Ok(()),
            Err(TrySendError::Disconnected(_)) => anyhow::bail!("GIF encoder stopped writing"),
        }
    }

    pub fn finish(mut self) -> Result<()> {
        self.sender.take();
        self.worker.take().expect("an active recording has a worker").join().map_err(|_| anyhow::anyhow!("GIF encoder panicked"))?
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// RGB332 keeps UI text sharp without per-frame palette analysis.
pub fn indexed_rgba(rgba: &[u8], width: u32, height: u32) -> (u16, u16, Vec<u8>) {
    let out_w = width.clamp(1, MAX_WIDTH);
    let out_h = ((u64::from(height) * u64::from(out_w) / u64::from(width.max(1))).max(1)).min(u64::from(u16::MAX)) as u32;
    let mut pixels = Vec::with_capacity((out_w * out_h) as usize);
    for y in 0..out_h {
        for x in 0..out_w {
            let source = (((y * height / out_h) * width + x * width / out_w) * 4) as usize;
            let (r, g, b) = (rgba[source], rgba[source + 1], rgba[source + 2]);
            pixels.push((r & 0xe0) | ((g & 0xe0) >> 3) | (b >> 6));
        }
    }
    (out_w as u16, out_h as u16, pixels)
}

fn encode(output: &mut impl Write, width: u16, height: u16, frames: impl IntoIterator<Item = Frame>) -> Result<()> {
    let palette: Vec<u8> = (0u16..256).flat_map(|index| [
        (((index >> 5) & 7) * 255 / 7) as u8,
        (((index >> 2) & 7) * 255 / 7) as u8,
        ((index & 3) * 255 / 3) as u8,
    ]).collect();
    let mut encoder = gif::Encoder::new(output, width, height, &palette)?;
    encoder.set_repeat(gif::Repeat::Infinite)?;
    let mut previous: Option<Frame> = None;
    let mut write_frame = |frame: Frame, delay: u16| -> Result<()> {
        ensure!(frame.pixels.len() == usize::from(width) * usize::from(height), "GIF frame dimensions changed");
        encoder.write_frame(&gif::Frame {
            width,
            height,
            delay,
            dispose: gif::DisposalMethod::Keep,
            buffer: Cow::Owned(frame.pixels),
            ..gif::Frame::default()
        })?;
        Ok(())
    };
    for frame in frames {
        if let Some(old) = previous.take() {
            let delay = ((frame.at.saturating_sub(old.at) + 5) / 10).clamp(1, u16::MAX as u64) as u16;
            write_frame(old, delay)?;
        }
        previous = Some(frame);
    }
    if let Some(last) = previous {
        write_frame(last, (INTERVAL_MS / 10) as u16)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_recording_finishes_a_valid_file_without_retaining_all_frames() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let recording = Recording::start(file.reopen().unwrap(), 2, 1).unwrap();
        let (width, height, pixels) = indexed_rgba(&[0, 0, 0, 255, 255, 255, 255, 255], 2, 1);
        assert_eq!((width, height), (2, 1));
        recording.frame(Frame { pixels, at: 0 }).unwrap();
        recording.finish().unwrap();
        let bytes = std::fs::read(file.path()).unwrap();
        let mut decoded = gif::DecodeOptions::new().read_info(bytes.as_slice()).unwrap();
        assert_eq!(&*decoded.read_next_frame().unwrap().unwrap().buffer, &[0, 255]);
        assert!(decoded.read_next_frame().unwrap().is_none());
    }

    #[test]
    fn gif_round_trips_pixels_and_preserves_timing_when_the_queue_drops_a_frame() {
        let mut bytes = Vec::new();
        encode(&mut bytes, 2, 1, [Frame { pixels: vec![0, 255], at: 0 }, Frame { pixels: vec![255, 0], at: 300 }]).unwrap();
        let mut decoder = gif::DecodeOptions::new().read_info(bytes.as_slice()).unwrap();
        let first = decoder.read_next_frame().unwrap().unwrap();
        assert_eq!(first.delay, 30);
        assert_eq!(&*first.buffer, &[0, 255]);
        let second = decoder.read_next_frame().unwrap().unwrap();
        assert_eq!(second.delay, 10);
        assert_eq!(&*second.buffer, &[255, 0]);
        assert!(decoder.read_next_frame().unwrap().is_none());
    }
}
