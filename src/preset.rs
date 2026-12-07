#[derive(Debug)]
pub struct Preset {
    pub name: &'static str,
    pub width: usize,
    pub height: usize,
    /// Area the sprite must fit in, centred on the canvas.
    pub safe_w: usize,
    pub safe_h: usize,
    pub note: &'static str,
}

/// Preset with a 10% margin on every side, so print trims and app crops miss the sprite.
const fn framed(name: &'static str, width: usize, height: usize, note: &'static str) -> Preset {
    Preset {
        name,
        width,
        height,
        safe_w: width * 4 / 5,
        safe_h: height * 4 / 5,
        note,
    }
}

pub const PRESETS: &[Preset] = &[
    Preset {
        name: "youtube-banner",
        width: 2560,
        height: 1440,
        safe_w: 1546,
        safe_h: 423,
        note: "channel art; sprite stays in the area every device shows",
    },
    framed("youtube-thumbnail", 1280, 720, "video thumbnail"),
    Preset {
        name: "profile",
        width: 800,
        height: 800,
        // Largest square inside the circle crop most sites apply.
        safe_w: 566,
        safe_h: 566,
        note: "avatar for YouTube, X, Instagram, Discord",
    },
    framed("instagram-square", 1080, 1080, "square post"),
    framed("instagram-portrait", 1080, 1350, "4:5 post"),
    framed("x-header", 1500, 500, "X / Twitter header"),
    framed("wallpaper", 1080, 1920, "phone wallpaper or story"),
    framed("a4", 2480, 3508, "A4 print at 300 dpi"),
    framed("a3", 3508, 4961, "A3 print at 300 dpi"),
    framed("poster", 2700, 3600, "18x24 in poster at 150 dpi"),
];

pub fn find(name: &str) -> Result<&'static Preset, String> {
    PRESETS.iter().find(|p| p.name == name).ok_or_else(|| {
        let names: Vec<&str> = PRESETS.iter().map(|p| p.name).collect();
        format!(
            "unknown preset \"{name}\". Use one of: {}",
            names.join(", ")
        )
    })
}

/// Largest whole-number scale that keeps the sprite inside the safe area.
pub fn fit_scale(sprite_w: usize, sprite_h: usize, preset: &Preset) -> usize {
    (preset.safe_w / sprite_w)
        .min(preset.safe_h / sprite_h)
        .max(1)
}

/// Fills the preset canvas with `background` and draws the already scaled
/// `frame` (`w` x `h` RGBA) in the middle, blending see-through pixels.
pub fn compose(frame: &[u8], w: usize, h: usize, preset: &Preset, background: [u8; 4]) -> Vec<u8> {
    let mut out = background.repeat(preset.width * preset.height);
    let left = preset.width.saturating_sub(w) / 2;
    let top = preset.height.saturating_sub(h) / 2;
    for y in 0..h.min(preset.height) {
        for x in 0..w.min(preset.width) {
            let src = &frame[(y * w + x) * 4..][..4];
            let at = ((top + y) * preset.width + left + x) * 4;
            let dst = &mut out[at..at + 4];
            let blended = over(
                [src[0], src[1], src[2], src[3]],
                [dst[0], dst[1], dst[2], dst[3]],
            );
            dst.copy_from_slice(&blended);
        }
    }
    out
}

/// Standard "source over destination" alpha blend.
fn over(src: [u8; 4], dst: [u8; 4]) -> [u8; 4] {
    let sa = src[3] as u32;
    if sa == 255 {
        return src;
    }
    if sa == 0 {
        return dst;
    }
    let da = dst[3] as u32 * (255 - sa) / 255;
    let out_a = sa + da;
    let channel = |i: usize| ((src[i] as u32 * sa + dst[i] as u32 * da) / out_a) as u8;
    [channel(0), channel(1), channel(2), out_a as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_presets_by_name() {
        assert_eq!(find("profile").unwrap().width, 800);
        let err = find("billboard").unwrap_err();
        assert!(err.starts_with("unknown preset \"billboard\""), "{err}");
        assert!(err.contains("youtube-banner"), "{err}");
    }

    #[test]
    fn fit_scale_uses_the_tighter_side_of_the_safe_area() {
        // Banner safe height 423 limits a 32x32 sprite to 13.
        assert_eq!(fit_scale(32, 32, find("youtube-banner").unwrap()), 13);
        // Profile keeps the sprite inside the circle: 566 / 32 = 17.
        assert_eq!(fit_scale(32, 32, find("profile").unwrap()), 17);
        // A4 keeps a 10% margin: (2480 * 4/5) / 32 = 62.
        assert_eq!(fit_scale(32, 36, find("a4").unwrap()), 62);
        assert_eq!(fit_scale(256, 256, find("x-header").unwrap()), 1);
    }

    #[test]
    fn compose_centres_the_frame_on_the_background() {
        let tiny = framed("tiny", 4, 3, "");
        let red = [255, 0, 0, 255];
        let bg = [0, 0, 255, 255];
        let out = compose(&red.repeat(2), 2, 1, &tiny, bg);
        assert_eq!(out.len(), 4 * 3 * 4);
        let px = |x: usize, y: usize| &out[(y * 4 + x) * 4..][..4];
        assert_eq!(px(1, 1), red);
        assert_eq!(px(2, 1), red);
        assert_eq!(px(0, 1), bg);
        assert_eq!(px(1, 0), bg);
    }

    #[test]
    fn compose_blends_see_through_pixels() {
        let one = framed("one", 1, 1, "");
        assert_eq!(
            compose(&[0, 0, 0, 0], 1, 1, &one, [9, 9, 9, 255]),
            [9, 9, 9, 255]
        );
        let half = compose(&[255, 255, 255, 128], 1, 1, &one, [0, 0, 0, 255]);
        assert_eq!(half, [128, 128, 128, 255]);
    }
}
