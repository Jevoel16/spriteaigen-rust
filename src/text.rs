use fontdue::{Font, FontSettings};

const FONT: &[u8] = include_bytes!("../assets/fonts/Silkscreen-Regular.ttf");
// Silkscreen's own grid: at 8 px every glyph pixel lands on a whole pixel, no anti-aliasing.
const PX: f32 = 8.0;
const ASCENT: i32 = 8;
const DESCENT: i32 = 2;

/// One-bit picture of a line of text, cropped to the inked pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub width: usize,
    pub height: usize,
    /// `width * height` long, row by row.
    pub bits: Vec<bool>,
}

pub fn title_mask(text: &str) -> Result<Mask, String> {
    let font = Font::from_bytes(FONT, FontSettings::default()).map_err(str::to_owned)?;
    let line_h = (ASCENT + DESCENT) as usize;
    let mut glyphs = Vec::new();
    let mut pen = 0i32;
    for c in text.chars() {
        if c != ' ' && font.lookup_glyph_index(c) == 0 {
            return Err(format!("title: the pixel font has no '{c}'"));
        }
        let (m, coverage) = font.rasterize(c, PX);
        glyphs.push((pen + m.xmin, ASCENT - m.ymin - m.height as i32, m, coverage));
        pen += m.advance_width.round() as i32;
    }

    let line_w = pen.max(0) as usize;
    let mut bits = vec![false; line_w * line_h];
    for (gx, gy, m, coverage) in &glyphs {
        for (i, &c) in coverage.iter().enumerate() {
            let x = gx + (i % m.width) as i32;
            let y = gy + (i / m.width) as i32;
            if c > 127 && (0..line_w as i32).contains(&x) && (0..line_h as i32).contains(&y) {
                bits[y as usize * line_w + x as usize] = true;
            }
        }
    }
    crop(line_w, line_h, &bits).ok_or_else(|| "title has nothing to draw".into())
}

fn crop(width: usize, height: usize, bits: &[bool]) -> Option<Mask> {
    let inked = |x: usize, y: usize| bits[y * width + x];
    let rows: Vec<usize> = (0..height)
        .filter(|&y| (0..width).any(|x| inked(x, y)))
        .collect();
    let cols: Vec<usize> = (0..width)
        .filter(|&x| (0..height).any(|y| inked(x, y)))
        .collect();
    let (&top, &bottom) = (rows.first()?, rows.last()?);
    let (&left, &right) = (cols.first()?, cols.last()?);
    let (w, h) = (right - left + 1, bottom - top + 1);
    let mut out = Vec::with_capacity(w * h);
    for y in top..=bottom {
        for x in left..=right {
            out.push(inked(x, y));
        }
    }
    Some(Mask {
        width: w,
        height: h,
        bits: out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(mask: &Mask) -> Vec<String> {
        mask.bits
            .chunks(mask.width)
            .map(|row| row.iter().map(|&b| if b { '#' } else { '.' }).collect())
            .collect()
    }

    #[test]
    fn draws_crisp_capitals_cropped_to_the_ink() {
        let mask = title_mask("E").unwrap();
        assert_eq!(picture(&mask), ["###", "#..", "###", "#..", "###"]);
    }

    #[test]
    fn spaces_and_letters_advance_the_pen() {
        let one = title_mask("E").unwrap();
        let two = title_mask("E E").unwrap();
        assert_eq!(two.height, one.height);
        assert!(two.width > one.width * 2, "{}", two.width);
    }

    #[test]
    fn rejects_missing_glyphs_and_blank_titles() {
        assert_eq!(
            title_mask("hi ☃").unwrap_err(),
            "title: the pixel font has no '☃'"
        );
        assert_eq!(title_mask("   ").unwrap_err(), "title has nothing to draw");
    }
}
