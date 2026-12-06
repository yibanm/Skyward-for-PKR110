//! Original user-supplied appreciation code, with no crop or recolouring.
use crate::{Canvas, Rgba, geom::Rect};
use std::{io::Cursor, sync::OnceLock};

pub fn paint(out: &mut Canvas, rect: Rect) -> f32 {
    static IMAGE: OnceLock<(u32, u32, Vec<u8>)> = OnceLock::new();
    let (width, height, pixels) = IMAGE.get_or_init(|| {
        let mut decoder = png::Decoder::new(Cursor::new(include_bytes!(
            "../../../assets/richkobe-appreciation.png"
        )));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().expect("bundled appreciation code is valid PNG");
        let mut bytes = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut bytes).expect("bundled appreciation pixels");
        let mut rgba = Vec::with_capacity((info.width * info.height * 4) as usize);
        for pixel in bytes[..info.buffer_size()].chunks_exact(info.color_type.samples()) {
            rgba.extend_from_slice(&match info.color_type {
                png::ColorType::Rgb => [pixel[0], pixel[1], pixel[2], 255],
                png::ColorType::Rgba => [pixel[0], pixel[1], pixel[2], pixel[3]],
                png::ColorType::GrayscaleAlpha => [pixel[0], pixel[0], pixel[0], pixel[1]],
                _ => [pixel[0], pixel[0], pixel[0], 255],
            });
        }
        (info.width, info.height, rgba)
    });
    let scale = (rect.w / *width as f32).min(rect.h / *height as f32);
    let w = (*width as f32 * scale).round().max(1.0) as u32;
    let h = (*height as f32 * scale).round().max(1.0) as u32;
    let x0 = (rect.x + (rect.w - w as f32) / 2.0).round() as u32;
    let y0 = rect.y.round() as u32;
    // Only visit the rows and columns requested by the scrolling renderer.
    let rows = out.held();
    let cols = out.cols();
    for y in rows.start.max(y0)..rows.end.min(y0 + h) {
        for x in cols.start.max(x0)..cols.end.min(x0 + w) {
            let source = ((((y - y0) * height / h) * width + (x - x0) * width / w) * 4) as usize;
            out.blend(x as i32, y as i32, Rgba {
                r: pixels[source], g: pixels[source + 1], b: pixels[source + 2], a: pixels[source + 3],
            }, 1.0);
        }
    }
    (y0 + h) as f32
}
