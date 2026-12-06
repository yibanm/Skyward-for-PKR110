//! The user's supplied artwork, decoded once and shared by both runtimes.
use crate::{Canvas, Rgba, Theme};
use std::{io::Cursor, sync::OnceLock};

pub fn paint(out: &mut Canvas, t: &Theme, opacity: f32, scroll: f32) {
    static IMAGE: OnceLock<(u32, u32, Vec<u8>)> = OnceLock::new();
    if opacity <= 0.0 {
        return;
    }
    let (w, h, pixels) = IMAGE.get_or_init(|| {
        let mut decoder = png::Decoder::new(Cursor::new(include_bytes!(
            "../../../assets/richkobe-avatar.png"
        )));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().expect("bundled avatar is valid PNG");
        let mut bytes = vec![0; reader.output_buffer_size()];
        let info = reader
            .next_frame(&mut bytes)
            .expect("bundled avatar pixels");
        let mut rgba = Vec::with_capacity((info.width * info.height * 4) as usize);
        for px in bytes[..info.buffer_size()].chunks_exact(info.color_type.samples()) {
            let p = match info.color_type {
                png::ColorType::Rgb => [px[0], px[1], px[2], 255],
                png::ColorType::Rgba => [px[0], px[1], px[2], px[3]],
                png::ColorType::GrayscaleAlpha => [px[0], px[0], px[0], px[1]],
                _ => [px[0], px[0], px[0], 255],
            };
            rgba.extend_from_slice(&p);
        }
        (info.width, info.height, rgba)
    });
    let size = t.m.dp(78.0).round() as u32;
    let x0 = (out.w - size) / 2;
    let y0 = (t.m.dp(337.0) - scroll).round() as i32;
    let radius = t.m.dp(20.0);
    for y in 0..size {
        for x in 0..size {
            let dx = (radius - x as f32 - 0.5)
                .max(x as f32 + 0.5 - (size as f32 - radius))
                .max(0.0);
            let dy = (radius - y as f32 - 0.5)
                .max(y as f32 + 0.5 - (size as f32 - radius))
                .max(0.0);
            let cov = (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
            let i = (((y * h / size) * w + x * w / size) * 4) as usize;
            out.blend(
                (x0 + x) as i32,
                y0 + y as i32,
                Rgba {
                    r: pixels[i],
                    g: pixels[i + 1],
                    b: pixels[i + 2],
                    a: pixels[i + 3],
                },
                cov * opacity,
            );
        }
    }
}
