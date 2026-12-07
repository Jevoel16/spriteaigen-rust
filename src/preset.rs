use crate::spec::Sprite;
use crate::text::Mask;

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

// Blank sprite pixels between the sprite and its title.
const TITLE_GAP: usize = 3;

/// Where the sprite and title go on the canvas, in canvas pixels.
#[derive(Debug, PartialEq)]
pub struct Layout {
    pub scale: usize,
    pub sprite_at: (usize, usize),
    pub title_at: Option<(usize, usize)>,
}

/// Stacks the sprite over its title, picks the largest whole-number scale that
/// fits the safe area and centres the stack. Sprite and title share one scale,
/// so letter pixels match sprite pixels.
pub fn layout(
    sprite_w: usize,
    sprite_h: usize,
    title: Option<&Mask>,
    preset: &Preset,
) -> Result<Layout, String> {
    let (title_w, title_h) = title.map_or((0, 0), |m| (m.width, TITLE_GAP + m.height));
    let block_w = sprite_w.max(title_w);
    let block_h = sprite_h + title_h;
    if block_w > preset.safe_w || block_h > preset.safe_h {
        return Err(format!(
            "sprite and title need {block_w}x{block_h} pixels, but {} fits {}x{}: shorten the title",
            preset.name, preset.safe_w, preset.safe_h
        ));
    }
    let scale = (preset.safe_w / block_w).min(preset.safe_h / block_h);
    let left = (preset.width - block_w * scale) / 2;
    let top = (preset.height - block_h * scale) / 2;
    let centred = |w: usize| left + (block_w - w) / 2 * scale;
    Ok(Layout {
        scale,
        sprite_at: (centred(sprite_w), top),
        title_at: title.map(|m| (centred(m.width), top + (sprite_h + TITLE_GAP) * scale)),
    })
}

/// RGBA canvas for one frame, see-through pixels blended over the background.
pub fn png_canvas(
    sprite: &Sprite,
    frame: usize,
    title: Option<&Mask>,
    layout: &Layout,
    preset: &Preset,
) -> Vec<u8> {
    let mut canvas = vec![sprite.background; preset.width * preset.height];
    let pixels = &sprite.frames[frame].pixels;
    blit(
        &mut canvas,
        preset.width,
        layout.sprite_at,
        layout.scale,
        sprite.width,
        sprite.height,
        |dst, i| {
            *dst = over(sprite.palette[pixels[i] as usize].rgba, *dst);
        },
    );
    if let (Some(mask), Some(at)) = (title, layout.title_at) {
        blit(
            &mut canvas,
            preset.width,
            at,
            layout.scale,
            mask.width,
            mask.height,
            |dst, i| {
                if mask.bits[i] {
                    *dst = over(sprite.title_colour, *dst);
                }
            },
        );
    }
    canvas.into_iter().flatten().collect()
}

/// Indexed GIF frames for a preset: (colours, transparent index, frames).
pub struct GifCanvas {
    pub colours: Vec<[u8; 4]>,
    pub transparent: Option<usize>,
    pub frames: Vec<Vec<u8>>,
}

/// GIF pixels are on or off, so see-through sprite pixels show the background
/// and half-transparent colours aren't blended.
pub fn gif_canvas(
    sprite: &Sprite,
    title: Option<&Mask>,
    layout: &Layout,
    preset: &Preset,
) -> Result<GifCanvas, String> {
    let see_through = |c: [u8; 4]| c[3] < 128;
    let mut colours: Vec<[u8; 4]> = sprite.palette.iter().map(|s| s.rgba).collect();
    let mut slot = |colour: [u8; 4]| {
        let existing = colours
            .iter()
            .position(|&c| c == colour || see_through(c) && see_through(colour));
        existing.unwrap_or_else(|| {
            colours.push(colour);
            colours.len() - 1
        })
    };
    let background = slot(sprite.background);
    let title_index = title.map(|_| slot(sprite.title_colour));
    if colours.len() > 256 {
        return Err(format!(
            "a GIF holds 256 colours, but the palette plus background and title colour need {}",
            colours.len()
        ));
    }

    let frames = sprite
        .frames
        .iter()
        .map(|frame| {
            let mut canvas = vec![background as u8; preset.width * preset.height];
            blit(
                &mut canvas,
                preset.width,
                layout.sprite_at,
                layout.scale,
                sprite.width,
                sprite.height,
                |dst, i| {
                    let index = frame.pixels[i];
                    if !see_through(colours[index as usize]) {
                        *dst = index;
                    }
                },
            );
            if let (Some(mask), Some(at), Some(index)) = (title, layout.title_at, title_index) {
                blit(
                    &mut canvas,
                    preset.width,
                    at,
                    layout.scale,
                    mask.width,
                    mask.height,
                    |dst, i| {
                        if mask.bits[i] {
                            *dst = index as u8;
                        }
                    },
                );
            }
            canvas
        })
        .collect();
    Ok(GifCanvas {
        transparent: see_through(sprite.background).then_some(background),
        colours,
        frames,
    })
}

/// Draws a `src_w` x `src_h` source at `at`, each source pixel as a
/// `scale` x `scale` block. `put` gets the canvas pixel and the source index.
fn blit<T>(
    canvas: &mut [T],
    canvas_w: usize,
    at: (usize, usize),
    scale: usize,
    src_w: usize,
    src_h: usize,
    mut put: impl FnMut(&mut T, usize),
) {
    for y in 0..src_h * scale {
        for x in 0..src_w * scale {
            let source = (y / scale) * src_w + x / scale;
            put(&mut canvas[(at.1 + y) * canvas_w + at.0 + x], source);
        }
    }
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
    use crate::spec::parse;
    use crate::text::title_mask;

    fn dot(background: &str) -> Sprite {
        parse(&format!(
            "size = [2, 1]\nbackground = \"{background}\"\n[palette]\n\".\" = \"transparent\"\n\"r\" = \"#ff0000\"\n\"h\" = \"#ffffff80\"\n[[frames]]\nrows = \"rh\"\n[[frames]]\nrows = \".r\"\n"
        ))
        .unwrap()
    }

    #[test]
    fn finds_presets_by_name() {
        assert_eq!(find("profile").unwrap().width, 800);
        let err = find("billboard").unwrap_err();
        assert!(err.starts_with("unknown preset \"billboard\""), "{err}");
        assert!(err.contains("youtube-banner"), "{err}");
    }

    #[test]
    fn layout_uses_the_tighter_side_of_the_safe_area() {
        let scale = |w, h, name| layout(w, h, None, find(name).unwrap()).unwrap().scale;
        // Banner safe height 423 limits a 32x32 sprite to 13.
        assert_eq!(scale(32, 32, "youtube-banner"), 13);
        // Profile keeps the sprite inside the circle: 566 / 32 = 17.
        assert_eq!(scale(32, 32, "profile"), 17);
        // A4 keeps a 10% margin: (2480 * 4/5) / 32 = 62.
        assert_eq!(scale(32, 36, "a4"), 62);
        assert_eq!(scale(256, 256, "x-header"), 1);
    }

    #[test]
    fn layout_centres_sprite_and_puts_the_title_under_it() {
        let canvas = framed("box", 100, 100, "");
        let title = Mask {
            width: 6,
            height: 2,
            bits: vec![true; 12],
        };
        // Stack is 6 wide and 4 + 3 + 2 = 9 tall, so scale 80 / 9 = 8.
        let lay = layout(4, 4, Some(&title), &canvas).unwrap();
        assert_eq!(lay.scale, 8);
        assert_eq!(lay.sprite_at, (26 + 8, 14));
        assert_eq!(lay.title_at, Some((26, 14 + 7 * 8)));
    }

    #[test]
    fn layout_rejects_a_title_wider_than_the_safe_area() {
        let long = title_mask(&"W".repeat(120)).unwrap();
        let err = layout(16, 16, Some(&long), find("profile").unwrap()).unwrap_err();
        assert!(err.contains("shorten the title"), "{err}");
    }

    #[test]
    fn png_canvas_blends_over_the_background() {
        let sprite = dot("#000000");
        let canvas = framed("tiny", 4, 3, "");
        let lay = Layout {
            scale: 1,
            sprite_at: (1, 1),
            title_at: None,
        };
        let out = png_canvas(&sprite, 0, None, &lay, &canvas);
        let px = |x: usize, y: usize| &out[(y * 4 + x) * 4..][..4];
        assert_eq!(px(1, 1), [255, 0, 0, 255]);
        assert_eq!(px(2, 1), [128, 128, 128, 255]);
        assert_eq!(px(0, 0), [0, 0, 0, 255]);
    }

    #[test]
    fn gif_canvas_adds_background_and_title_colours() {
        let sprite = dot("#123456");
        let canvas = framed("tiny", 4, 3, "");
        let title = Mask {
            width: 1,
            height: 1,
            bits: vec![true],
        };
        let lay = Layout {
            scale: 1,
            sprite_at: (0, 0),
            title_at: Some((3, 2)),
        };
        let gif = gif_canvas(&sprite, Some(&title), &lay, &canvas).unwrap();
        // Palette has 3 colours; background and white title get slots 3 and 4.
        assert_eq!(gif.colours.len(), 5);
        assert_eq!(gif.transparent, None);
        // Frame 2: the see-through pixel shows the background, the red one is drawn.
        assert_eq!(gif.frames[1][..2], [3, 1]);
        assert_eq!(gif.frames[1][11], 4);
    }

    #[test]
    fn gif_canvas_reuses_the_transparent_slot() {
        let sprite = dot("transparent");
        let canvas = framed("tiny", 2, 1, "");
        let lay = Layout {
            scale: 1,
            sprite_at: (0, 0),
            title_at: None,
        };
        let gif = gif_canvas(&sprite, None, &lay, &canvas).unwrap();
        assert_eq!(gif.colours.len(), 3);
        assert_eq!(gif.transparent, Some(0));
    }
}
