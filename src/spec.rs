use serde::Deserialize;
use std::fmt::Write as _;
use std::path::Path;

pub const MAX_SIDE: usize = 256;
// GIF palettes hold 256 entries; one slot stays free for the transparent index.
pub const MAX_COLOURS: usize = 255;
pub const DEFAULT_FPS: u16 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Symmetry {
    #[default]
    None,
    Horizontal,
    Vertical,
    Both,
}

impl Symmetry {
    pub fn mirrors_x(self) -> bool {
        matches!(self, Symmetry::Horizontal | Symmetry::Both)
    }

    pub fn mirrors_y(self) -> bool {
        matches!(self, Symmetry::Vertical | Symmetry::Both)
    }

    fn name(self) -> &'static str {
        match self {
            Symmetry::None => "none",
            Symmetry::Horizontal => "horizontal",
            Symmetry::Vertical => "vertical",
            Symmetry::Both => "both",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Swatch {
    pub key: char,
    pub rgba: [u8; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub name: String,
    /// Palette indices, `width * height` long, row by row.
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sprite {
    pub width: usize,
    pub height: usize,
    pub symmetry: Symmetry,
    pub fps: Option<u16>,
    /// Canvas colour around the sprite when rendering to a preset size.
    pub background: [u8; 4],
    /// Text drawn under the sprite in preset renders.
    pub title: Option<String>,
    pub title_colour: [u8; 4],
    pub palette: Vec<Swatch>,
    pub frames: Vec<Frame>,
}

pub const DEFAULT_TITLE_COLOUR: [u8; 4] = [255, 255, 255, 255];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSpec {
    size: [usize; 2],
    #[serde(default)]
    symmetry: Symmetry,
    fps: Option<u16>,
    background: Option<String>,
    title: Option<String>,
    title_colour: Option<String>,
    palette: toml::Table,
    frames: Vec<RawFrame>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFrame {
    name: Option<String>,
    rows: String,
}

pub fn load(path: &Path) -> Result<Sprite, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
    parse(&text)
}

pub fn parse(text: &str) -> Result<Sprite, String> {
    let raw: RawSpec = toml::from_str(text).map_err(|e| e.to_string().trim_end().to_owned())?;
    let [width, height] = raw.size;
    if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
        return Err(format!(
            "size {width}x{height} is out of range: each side must be 1 to {MAX_SIDE}"
        ));
    }
    if raw.fps == Some(0) {
        return Err("fps must be 1 or more".into());
    }

    let background = optional_colour("background", &raw.background, [0, 0, 0, 0])?;
    let title_colour = optional_colour("title_colour", &raw.title_colour, DEFAULT_TITLE_COLOUR)?;
    let palette = parse_palette(&raw.palette)?;
    if raw.frames.is_empty() {
        return Err("add at least one [[frames]] entry".into());
    }

    let (src_w, src_h) = source_size(width, height, raw.symmetry);
    let mut frames = Vec::with_capacity(raw.frames.len());
    for (i, raw_frame) in raw.frames.iter().enumerate() {
        let name = raw_frame
            .name
            .clone()
            .unwrap_or_else(|| format!("frame-{}", i + 1));
        let source = parse_rows(&name, &raw_frame.rows, src_w, src_h, &palette)?;
        let pixels = expand(&source, width, height, raw.symmetry);
        frames.push(Frame { name, pixels });
    }

    Ok(Sprite {
        width,
        height,
        symmetry: raw.symmetry,
        fps: raw.fps,
        background,
        title: raw.title,
        title_colour,
        palette,
        frames,
    })
}

fn optional_colour(
    field: &str,
    text: &Option<String>,
    default: [u8; 4],
) -> Result<[u8; 4], String> {
    match text {
        Some(text) => parse_colour(text).ok_or_else(|| {
            format!("{field}: \"{text}\" isn't a colour. Use \"#rrggbb\", \"#rrggbbaa\" or \"transparent\"")
        }),
        None => Ok(default),
    }
}

/// Size of the part the rows describe; the rest is mirrored.
pub fn source_size(width: usize, height: usize, symmetry: Symmetry) -> (usize, usize) {
    let w = if symmetry.mirrors_x() {
        width.div_ceil(2)
    } else {
        width
    };
    let h = if symmetry.mirrors_y() {
        height.div_ceil(2)
    } else {
        height
    };
    (w, h)
}

fn parse_palette(table: &toml::Table) -> Result<Vec<Swatch>, String> {
    if table.is_empty() {
        return Err("palette is empty: add at least one colour".into());
    }
    if table.len() > MAX_COLOURS {
        return Err(format!(
            "palette has {} colours, the limit is {MAX_COLOURS}",
            table.len()
        ));
    }
    let mut palette = Vec::with_capacity(table.len());
    for (key, value) in table {
        let mut chars = key.chars();
        let key_char = match (chars.next(), chars.next()) {
            (Some(c), None) => c,
            _ => {
                return Err(format!(
                    "palette key \"{key}\" must be exactly one character"
                ));
            }
        };
        if key_char.is_whitespace() || matches!(key_char, '"' | '\'' | '\\') {
            return Err(format!(
                "palette key \"{key}\" can't be used: pick a visible character other than quotes or \\"
            ));
        }
        let text = value.as_str().ok_or_else(|| {
            format!("palette \"{key}\": colour must be a string like \"#1a1c2c\"")
        })?;
        let rgba = parse_colour(text)
            .ok_or_else(|| format!("palette \"{key}\": \"{text}\" isn't a colour. Use \"#rrggbb\", \"#rrggbbaa\" or \"transparent\""))?;
        palette.push(Swatch {
            key: key_char,
            rgba,
        });
    }
    Ok(palette)
}

pub fn parse_colour(text: &str) -> Option<[u8; 4]> {
    if text.eq_ignore_ascii_case("transparent") {
        return Some([0, 0, 0, 0]);
    }
    let hex = text.strip_prefix('#')?;
    if !(hex.len() == 6 || hex.len() == 8) || !hex.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    let alpha = if hex.len() == 8 { byte(6)? } else { 255 };
    Some([byte(0)?, byte(2)?, byte(4)?, alpha])
}

fn parse_rows(
    name: &str,
    rows: &str,
    src_w: usize,
    src_h: usize,
    palette: &[Swatch],
) -> Result<Vec<u8>, String> {
    let lines: Vec<&str> = rows
        .lines()
        .map(str::trim)
        .skip_while(|l| l.is_empty())
        .collect();
    let lines: Vec<&str> = match lines.iter().rposition(|l| !l.is_empty()) {
        Some(last) => lines[..=last].to_vec(),
        None => Vec::new(),
    };
    if lines.len() != src_h {
        return Err(format!(
            "frame \"{name}\": expected {src_h} rows, found {}",
            lines.len()
        ));
    }
    let mut out = Vec::with_capacity(src_w * src_h);
    for (y, line) in lines.iter().enumerate() {
        let count = line.chars().count();
        if count != src_w {
            return Err(format!(
                "frame \"{name}\", row {}: expected {src_w} pixels, found {count}",
                y + 1
            ));
        }
        for (x, c) in line.chars().enumerate() {
            let index = palette.iter().position(|s| s.key == c).ok_or_else(|| {
                format!(
                    "frame \"{name}\", row {}, col {}: '{c}' is not in the palette",
                    y + 1,
                    x + 1
                )
            })?;
            out.push(index as u8);
        }
    }
    Ok(out)
}

fn expand(source: &[u8], width: usize, height: usize, symmetry: Symmetry) -> Vec<u8> {
    let (src_w, _) = source_size(width, height, symmetry);
    let mut out = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let (sx, sy) = source_coord(x, y, width, height, symmetry);
            out.push(source[sy * src_w + sx]);
        }
    }
    out
}

/// Where pixel (x, y) comes from in the written rows.
pub fn source_coord(
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    symmetry: Symmetry,
) -> (usize, usize) {
    let (src_w, src_h) = source_size(width, height, symmetry);
    let sx = if x >= src_w { width - 1 - x } else { x };
    let sy = if y >= src_h { height - 1 - y } else { y };
    (sx, sy)
}

/// Writes the sprite back as a spec. Comments from the original file are not kept.
pub fn to_toml(sprite: &Sprite) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "size = [{}, {}]", sprite.width, sprite.height);
    if sprite.symmetry != Symmetry::None {
        let _ = writeln!(out, "symmetry = \"{}\"", sprite.symmetry.name());
    }
    if let Some(fps) = sprite.fps {
        let _ = writeln!(out, "fps = {fps}");
    }
    if sprite.background[3] != 0 {
        let _ = writeln!(out, "background = \"{}\"", colour_text(sprite.background));
    }
    if let Some(title) = &sprite.title {
        let _ = writeln!(out, "title = \"{}\"", escape(title));
    }
    if sprite.title_colour != DEFAULT_TITLE_COLOUR {
        let _ = writeln!(
            out,
            "title_colour = \"{}\"",
            colour_text(sprite.title_colour)
        );
    }

    out.push_str("\n[palette]\n");
    for swatch in &sprite.palette {
        let _ = writeln!(out, "\"{}\" = \"{}\"", swatch.key, colour_text(swatch.rgba));
    }

    let (src_w, src_h) = source_size(sprite.width, sprite.height, sprite.symmetry);
    for frame in &sprite.frames {
        out.push_str("\n[[frames]]\n");
        let _ = writeln!(out, "name = \"{}\"", escape(&frame.name));
        out.push_str("rows = \"\"\"\n");
        for y in 0..src_h {
            for x in 0..src_w {
                let index = frame.pixels[y * sprite.width + x] as usize;
                out.push(sprite.palette[index].key);
            }
            out.push('\n');
        }
        out.push_str("\"\"\"\n");
    }
    out
}

fn colour_text([r, g, b, a]: [u8; 4]) -> String {
    match a {
        0 => "transparent".into(),
        255 => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => format!("#{r:02x}{g:02x}{b:02x}{a:02x}"),
    }
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLIME: &str = r##"
size = [4, 3]

[palette]
"." = "transparent"
"g" = "#38b764"

[[frames]]
name = "idle"
rows = """
.gg.
gggg
g..g
"""
"##;

    #[test]
    fn parses_a_valid_spec() {
        let sprite = parse(SLIME).unwrap();
        assert_eq!((sprite.width, sprite.height), (4, 3));
        assert_eq!(sprite.palette[1].rgba, [0x38, 0xb7, 0x64, 255]);
        assert_eq!(sprite.frames[0].name, "idle");
        assert_eq!(
            sprite.frames[0].pixels,
            vec![0, 1, 1, 0, 1, 1, 1, 1, 1, 0, 0, 1]
        );
    }

    #[test]
    fn keeps_palette_order_from_the_file() {
        let spec = SLIME.replace(
            "\".\" = \"transparent\"\n\"g\" = \"#38b764\"",
            "\"g\" = \"#38b764\"\n\".\" = \"transparent\"",
        );
        let sprite = parse(&spec).unwrap();
        assert_eq!(sprite.palette[0].key, 'g');
    }

    #[test]
    fn names_unnamed_frames_by_position() {
        let sprite = parse(&SLIME.replace("name = \"idle\"\n", "")).unwrap();
        assert_eq!(sprite.frames[0].name, "frame-1");
    }

    #[test]
    fn rejects_unknown_palette_key_with_position() {
        let err = parse(&SLIME.replace("g..g", "g.xg")).unwrap_err();
        assert_eq!(
            err,
            "frame \"idle\", row 3, col 3: 'x' is not in the palette"
        );
    }

    #[test]
    fn rejects_short_row() {
        let err = parse(&SLIME.replace("gggg", "ggg")).unwrap_err();
        assert_eq!(err, "frame \"idle\", row 2: expected 4 pixels, found 3");
    }

    #[test]
    fn rejects_wrong_row_count() {
        let err = parse(&SLIME.replace("g..g\n", "")).unwrap_err();
        assert_eq!(err, "frame \"idle\": expected 3 rows, found 2");
    }

    #[test]
    fn rejects_bad_colour() {
        let err = parse(&SLIME.replace("#38b764", "green")).unwrap_err();
        assert!(
            err.starts_with("palette \"g\": \"green\" isn't a colour"),
            "{err}"
        );
    }

    #[test]
    fn rejects_multi_character_key() {
        let err = parse(&SLIME.replace("\"g\" =", "\"gg\" =")).unwrap_err();
        assert_eq!(err, "palette key \"gg\" must be exactly one character");
    }

    #[test]
    fn rejects_out_of_range_size() {
        let err = parse(&SLIME.replace("[4, 3]", "[0, 3]")).unwrap_err();
        assert!(err.starts_with("size 0x3 is out of range"), "{err}");
    }

    #[test]
    fn rejects_missing_frames_and_unknown_fields() {
        let no_frames = format!("frames = []\n{}", SLIME.split("[[frames]]").next().unwrap());
        assert_eq!(
            parse(&no_frames).unwrap_err(),
            "add at least one [[frames]] entry"
        );
        assert!(
            parse(&format!("scale = 2\n{SLIME}"))
                .unwrap_err()
                .contains("scale")
        );
    }

    #[test]
    fn rejects_zero_fps() {
        let err = parse(&format!("fps = 0\n{SLIME}")).unwrap_err();
        assert_eq!(err, "fps must be 1 or more");
    }

    #[test]
    fn parses_background_and_defaults_to_transparent() {
        assert_eq!(parse(SLIME).unwrap().background, [0, 0, 0, 0]);
        let sprite = parse(&format!("background = \"#102030\"\n{SLIME}")).unwrap();
        assert_eq!(sprite.background, [0x10, 0x20, 0x30, 255]);
        let err = parse(&format!("background = \"blue\"\n{SLIME}")).unwrap_err();
        assert!(
            err.starts_with("background: \"blue\" isn't a colour"),
            "{err}"
        );
    }

    #[test]
    fn parses_title_with_white_default() {
        let sprite = parse(&format!("title = \"Slime\"\n{SLIME}")).unwrap();
        assert_eq!(sprite.title.as_deref(), Some("Slime"));
        assert_eq!(sprite.title_colour, DEFAULT_TITLE_COLOUR);
        let err = parse(&format!("title_colour = \"red\"\n{SLIME}")).unwrap_err();
        assert!(
            err.starts_with("title_colour: \"red\" isn't a colour"),
            "{err}"
        );
    }

    #[test]
    fn round_trips_background_and_title() {
        let sprite = parse(&format!(
            "background = \"#102030\"\ntitle = \"Say \\\"hi\\\"\"\ntitle_colour = \"#ffcd75\"\n{SLIME}"
        ))
        .unwrap();
        assert_eq!(sprite.title.as_deref(), Some("Say \"hi\""));
        assert_eq!(parse(&to_toml(&sprite)).unwrap(), sprite);
    }

    #[test]
    fn parses_colours() {
        assert_eq!(parse_colour("#ff000080"), Some([255, 0, 0, 128]));
        assert_eq!(parse_colour("Transparent"), Some([0, 0, 0, 0]));
        assert_eq!(parse_colour("#fff"), None);
        assert_eq!(parse_colour("ff0000"), None);
    }

    #[test]
    fn expands_horizontal_symmetry_with_odd_width() {
        let spec = r##"
size = [5, 1]
symmetry = "horizontal"
[palette]
"a" = "#000000"
"b" = "#ffffff"
"c" = "#ff0000"
[[frames]]
rows = "abc"
"##;
        let sprite = parse(spec).unwrap();
        assert_eq!(sprite.frames[0].pixels, vec![0, 1, 2, 1, 0]);
    }

    #[test]
    fn expands_both_symmetry() {
        let spec = r##"
size = [4, 4]
symmetry = "both"
[palette]
"a" = "#000000"
"b" = "#ffffff"
[[frames]]
rows = """
ab
bb
"""
"##;
        let pixels = parse(spec).unwrap().frames[0].pixels.clone();
        assert_eq!(pixels, vec![0, 1, 1, 0, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 1, 0]);
    }

    #[test]
    fn round_trips_through_to_toml() {
        let spec = format!(
            "symmetry = \"vertical\"\nfps = 4\n{}",
            SLIME.replace("[4, 3]", "[4, 5]")
        );
        let sprite = parse(&spec).unwrap();
        let again = parse(&to_toml(&sprite)).unwrap();
        assert_eq!(sprite, again);
    }
}
