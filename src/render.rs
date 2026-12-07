use crate::spec::{DEFAULT_FPS, Sprite};
use std::borrow::Cow;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

/// RGBA bytes of one frame, each sprite pixel drawn as a `scale` x `scale` block.
pub fn frame_rgba(sprite: &Sprite, frame: usize, scale: usize) -> Vec<u8> {
    let indices = scaled_indices(
        &sprite.frames[frame].pixels,
        sprite.width,
        sprite.height,
        scale,
    );
    indices
        .iter()
        .flat_map(|&i| sprite.palette[i as usize].rgba)
        .collect()
}

/// All frames side by side in one row. Returns (width, height, rgba).
pub fn sheet_rgba(sprite: &Sprite, scale: usize) -> (usize, usize, Vec<u8>) {
    let frame_w = sprite.width * scale;
    let frame_h = sprite.height * scale;
    let sheet_w = frame_w * sprite.frames.len();
    let mut out = vec![0u8; sheet_w * frame_h * 4];
    for i in 0..sprite.frames.len() {
        let frame = frame_rgba(sprite, i, scale);
        for y in 0..frame_h {
            let src = &frame[y * frame_w * 4..(y + 1) * frame_w * 4];
            let start = (y * sheet_w + i * frame_w) * 4;
            out[start..start + frame_w * 4].copy_from_slice(src);
        }
    }
    (sheet_w, frame_h, out)
}

pub fn write_png(path: &Path, width: usize, height: usize, rgba: &[u8]) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("couldn't write {}: {e}", path.display());
    let file = File::create(path).map_err(|e| fail(&e))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| fail(&e))?;
    writer.write_image_data(rgba).map_err(|e| fail(&e))?;
    writer.finish().map_err(|e| fail(&e))
}

/// Animated, looping GIF. Colours with alpha under 128 become transparent,
/// since GIF pixels are either fully opaque or fully see-through.
pub fn write_gif(path: &Path, sprite: &Sprite, scale: usize) -> Result<(), String> {
    let transparent = sprite.palette.iter().position(|s| s.rgba[3] < 128);
    let remap: Vec<u8> = sprite
        .palette
        .iter()
        .enumerate()
        .map(|(i, s)| match transparent {
            Some(t) if s.rgba[3] < 128 => t as u8,
            _ => i as u8,
        })
        .collect();
    let colours: Vec<[u8; 4]> = sprite.palette.iter().map(|s| s.rgba).collect();
    let frames: Vec<Vec<u8>> = sprite
        .frames
        .iter()
        .map(|frame| {
            scaled_indices(&frame.pixels, sprite.width, sprite.height, scale)
                .iter()
                .map(|&i| remap[i as usize])
                .collect()
        })
        .collect();
    let size = (sprite.width * scale, sprite.height * scale);
    write_gif_frames(path, size, &colours, transparent, sprite.fps, &frames)
}

/// Writes frames of palette indices as a looping GIF.
pub fn write_gif_frames(
    path: &Path,
    (width, height): (usize, usize),
    colours: &[[u8; 4]],
    transparent: Option<usize>,
    fps: Option<u16>,
    frames: &[Vec<u8>],
) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("couldn't write {}: {e}", path.display());
    let rgb: Vec<u8> = colours.iter().flat_map(|c| [c[0], c[1], c[2]]).collect();
    let (width, height) = (width as u16, height as u16);
    let delay = 100 / fps.unwrap_or(DEFAULT_FPS).min(100);

    let file = File::create(path).map_err(|e| fail(&e))?;
    let mut encoder =
        gif::Encoder::new(BufWriter::new(file), width, height, &rgb).map_err(|e| fail(&e))?;
    encoder
        .set_repeat(gif::Repeat::Infinite)
        .map_err(|e| fail(&e))?;
    for indices in frames {
        let gif_frame = gif::Frame {
            width,
            height,
            delay,
            transparent: transparent.map(|t| t as u8),
            dispose: gif::DisposalMethod::Background,
            buffer: Cow::Borrowed(indices),
            ..gif::Frame::default()
        };
        encoder.write_frame(&gif_frame).map_err(|e| fail(&e))?;
    }
    Ok(())
}

fn scaled_indices(pixels: &[u8], width: usize, height: usize, scale: usize) -> Vec<u8> {
    let out_w = width * scale;
    let mut out = Vec::with_capacity(out_w * height * scale);
    for y in 0..height * scale {
        for x in 0..out_w {
            out.push(pixels[(y / scale) * width + x / scale]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::parse;

    fn two_frames() -> Sprite {
        parse(
            r##"
size = [2, 1]
[palette]
"." = "transparent"
"r" = "#ff0000"
[[frames]]
rows = "r."
[[frames]]
rows = ".r"
"##,
        )
        .unwrap()
    }

    #[test]
    fn frame_uses_palette_colours() {
        let rgba = frame_rgba(&two_frames(), 0, 1);
        assert_eq!(rgba, vec![255, 0, 0, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn scale_repeats_pixels() {
        let rgba = frame_rgba(&two_frames(), 1, 2);
        assert_eq!(rgba.len(), 4 * 2 * 4);
        // Second row of the scaled image matches the first.
        assert_eq!(rgba[..16], rgba[16..]);
        assert_eq!(&rgba[8..12], &[255, 0, 0, 255]);
    }

    #[test]
    fn sheet_places_frames_side_by_side() {
        let (w, h, rgba) = sheet_rgba(&two_frames(), 1);
        assert_eq!((w, h), (4, 1));
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&rgba[12..16], &[255, 0, 0, 255]);
        assert_eq!(rgba[4 + 3], 0);
    }

    #[test]
    fn writes_png_and_gif_files() {
        let dir = std::env::temp_dir().join(format!("spritegen-render-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sprite = two_frames();
        let png_path = dir.join("a.png");
        let (w, h, rgba) = sheet_rgba(&sprite, 3);
        write_png(&png_path, w, h, &rgba).unwrap();
        assert!(std::fs::read(&png_path).unwrap().starts_with(b"\x89PNG"));
        let gif_path = dir.join("a.gif");
        write_gif(&gif_path, &sprite, 3).unwrap();
        assert!(std::fs::read(&gif_path).unwrap().starts_with(b"GIF89a"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
