use crate::editor::{Editor, Tool};
use crate::render;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use std::path::Path;

const STRIP_H: usize = 40;
const SWATCH: usize = 28;
const SWATCH_GAP: usize = 4;
const VIEWPORT: usize = 512;
const BACKGROUND: u32 = 0x2b2b30;
const CHECKER: [u32; 2] = [0xcfcfd4, 0xeeeef2];
const GRID: u32 = 0x1a1c2c;

/// Opens the editor window and runs until it is closed.
pub fn run(path: &Path, editor: Editor) -> Result<(), String> {
    let mut editor = editor;
    let sprite_w = editor.sprite.width;
    let sprite_h = editor.sprite.height;
    let start_w = (sprite_w * editor.zoom + 32)
        .max(strip_width(editor.sprite.palette.len()))
        .max(320);
    let start_h = sprite_h * editor.zoom + 32 + STRIP_H;
    let mut window = Window::new(
        &title(path, &editor, ""),
        start_w,
        start_h,
        WindowOptions {
            resize: true,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| format!("couldn't open the editor window: {e}"))?;
    window.set_target_fps(60);

    let mut buffer = Vec::new();
    let mut was_down = false;
    let mut last_cell: Option<(usize, usize)> = None;
    let mut confirm_quit = false;
    let mut notice = String::new();
    let mut shown_title = String::new();

    while window.is_open() {
        let (win_w, win_h) = window.get_size();
        if win_w == 0 || win_h <= STRIP_H {
            window.update();
            continue;
        }
        let layout = Layout::new(&editor, win_w, win_h);

        let ctrl = window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl);
        let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
        for key in window.get_keys_pressed(KeyRepeat::Yes) {
            if key != Key::Escape {
                confirm_quit = false;
            }
            notice.clear();
            match (key, ctrl) {
                (Key::Z, true) if shift => editor.redo(),
                (Key::Z, true) => editor.undo(),
                (Key::Y, true) => editor.redo(),
                (Key::S, true) => match editor.save(path) {
                    Ok(()) => notice = "saved".into(),
                    Err(e) => notice = e,
                },
                (Key::B, false) => editor.set_tool(Tool::Pencil),
                (Key::E, false) => {
                    editor.set_tool(Tool::Eraser);
                    if editor.transparent_index().is_none() {
                        notice = "no transparent colour in the palette".into();
                    }
                }
                (Key::F, false) => editor.set_tool(Tool::Fill),
                (Key::I, false) => editor.set_tool(Tool::Picker),
                (Key::G, false) => editor.grid = !editor.grid,
                (Key::O, false) => editor.onion = !editor.onion,
                (Key::Equal | Key::NumPadPlus, false) => editor.zoom_in(),
                (Key::Minus | Key::NumPadMinus, false) => editor.zoom_out(),
                (Key::Right | Key::Period, false) => editor.next_frame(),
                (Key::Left | Key::Comma, false) => editor.prev_frame(),
                (Key::Escape, _) if editor.dirty && !confirm_quit => {
                    confirm_quit = true;
                    notice = "unsaved changes: Esc again to quit, Ctrl+S to save".into();
                }
                (Key::Escape, _) => return Ok(()),
                (key, false) => {
                    if let Some(index) = number_key(key) {
                        editor.select_colour(index);
                    }
                }
                _ => {}
            }
        }

        let down = window.get_mouse_down(MouseButton::Left);
        let mouse = window
            .get_mouse_pos(MouseMode::Discard)
            .map(|(x, y)| (x as usize, y as usize));
        let cell = mouse.and_then(|(x, y)| layout.cell_at(x, y, &editor));
        if down && !was_down {
            if let Some(index) = mouse.and_then(|(x, y)| layout.swatch_at(x, y, &editor)) {
                editor.select_colour(index);
            } else if let Some((x, y)) = cell {
                editor.press(x, y);
            }
        } else if down {
            if let (Some(from), Some(to)) = (last_cell, cell) {
                for (x, y) in line(from, to) {
                    editor.drag(x, y);
                }
            }
        } else if was_down {
            editor.release();
        }
        was_down = down;
        last_cell = cell;

        let next_title = title(path, &editor, &notice);
        if next_title != shown_title {
            window.set_title(&next_title);
            shown_title = next_title;
        }

        buffer.resize(win_w * win_h, 0);
        draw(&mut buffer, win_w, win_h, &layout, &editor);
        window
            .update_with_buffer(&buffer, win_w, win_h)
            .map_err(|e| format!("couldn't draw the editor window: {e}"))?;
    }
    if editor.dirty {
        eprintln!(
            "closed with unsaved changes; {} was not updated",
            path.display()
        );
    }
    Ok(())
}

/// Starting zoom so the sprite fills about a 512px square.
pub fn fit_zoom(width: usize, height: usize) -> usize {
    (VIEWPORT / width.max(height)).max(1)
}

struct Layout {
    canvas_x: isize,
    canvas_y: isize,
    strip_y: usize,
}

impl Layout {
    fn new(editor: &Editor, win_w: usize, win_h: usize) -> Self {
        let canvas_w = (editor.sprite.width * editor.zoom) as isize;
        let canvas_h = (editor.sprite.height * editor.zoom) as isize;
        let area_h = (win_h - STRIP_H) as isize;
        Layout {
            canvas_x: (win_w as isize - canvas_w) / 2,
            canvas_y: (area_h - canvas_h) / 2,
            strip_y: win_h - STRIP_H,
        }
    }

    fn cell_at(&self, x: usize, y: usize, editor: &Editor) -> Option<(usize, usize)> {
        if y >= self.strip_y {
            return None;
        }
        let cx = (x as isize - self.canvas_x).div_euclid(editor.zoom as isize);
        let cy = (y as isize - self.canvas_y).div_euclid(editor.zoom as isize);
        let inside = (0..editor.sprite.width as isize).contains(&cx)
            && (0..editor.sprite.height as isize).contains(&cy);
        inside.then_some((cx as usize, cy as usize))
    }

    fn swatch_at(&self, x: usize, y: usize, editor: &Editor) -> Option<usize> {
        let top = self.strip_y + (STRIP_H - SWATCH) / 2;
        if !(top..top + SWATCH).contains(&y) || x < SWATCH_GAP * 2 {
            return None;
        }
        let rel = x - SWATCH_GAP * 2;
        let index = rel / (SWATCH + SWATCH_GAP);
        (rel % (SWATCH + SWATCH_GAP) < SWATCH && index < editor.sprite.palette.len())
            .then_some(index)
    }
}

fn draw(buffer: &mut [u32], win_w: usize, win_h: usize, layout: &Layout, editor: &Editor) {
    buffer.fill(BACKGROUND);
    let zoom = editor.zoom;
    let (sprite_w, sprite_h) = (editor.sprite.width, editor.sprite.height);
    let current = render::frame_rgba(&editor.sprite, editor.frame, 1);
    let onion = editor
        .onion_frame()
        .map(|f| render::frame_rgba(&editor.sprite, f, 1));
    let checker_size = (zoom / 2).max(4);

    for sy in 0..layout.strip_y {
        let py = sy as isize - layout.canvas_y;
        if py < 0 || py >= (sprite_h * zoom) as isize {
            continue;
        }
        let py = py as usize;
        for sx in 0..win_w {
            let px = sx as isize - layout.canvas_x;
            if px < 0 || px >= (sprite_w * zoom) as isize {
                continue;
            }
            let px = px as usize;
            let i = ((py / zoom) * sprite_w + px / zoom) * 4;
            let mut colour = CHECKER[(px / checker_size + py / checker_size) % 2];
            if let Some(onion) = &onion {
                colour = blend(colour, &onion[i..i + 4], 0.35);
            }
            colour = blend(colour, &current[i..i + 4], 1.0);
            if editor.grid && zoom >= 6 && (px.is_multiple_of(zoom) || py.is_multiple_of(zoom)) {
                colour = mix(colour, GRID, 0.2);
            }
            buffer[sy * win_w + sx] = colour;
        }
    }

    let top = layout.strip_y + (STRIP_H - SWATCH) / 2;
    for (index, swatch) in editor.sprite.palette.iter().enumerate() {
        let left = SWATCH_GAP * 2 + index * (SWATCH + SWATCH_GAP);
        if left + SWATCH > win_w {
            break;
        }
        let selected = index == editor.colour as usize;
        for y in 0..SWATCH {
            for x in 0..SWATCH {
                let edge = x < 2 || y < 2 || x >= SWATCH - 2 || y >= SWATCH - 2;
                let colour = if selected && edge {
                    if x == 0 || y == 0 || x == SWATCH - 1 || y == SWATCH - 1 {
                        0x000000
                    } else {
                        0xffffff
                    }
                } else {
                    blend(CHECKER[(x / 7 + y / 7) % 2], &swatch.rgba, 1.0)
                };
                let (bx, by) = (left + x, top + y);
                if by < win_h {
                    buffer[by * win_w + bx] = colour;
                }
            }
        }
    }
}

fn blend(under: u32, rgba: &[u8], strength: f32) -> u32 {
    let alpha = rgba[3] as f32 / 255.0 * strength;
    let over = (rgba[0] as u32) << 16 | (rgba[1] as u32) << 8 | rgba[2] as u32;
    mix(under, over, alpha)
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let channel = |shift: u32| {
        let ca = ((a >> shift) & 0xff) as f32;
        let cb = ((b >> shift) & 0xff) as f32;
        ((ca + (cb - ca) * t).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// Cells from `from` to `to`, so fast mouse moves don't leave gaps.
fn line(from: (usize, usize), to: (usize, usize)) -> Vec<(usize, usize)> {
    let (x0, y0) = (from.0 as isize, from.1 as isize);
    let (x1, y1) = (to.0 as isize, to.1 as isize);
    let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
    (1..=steps)
        .map(|i| {
            let x = x0 + (x1 - x0) * i / steps;
            let y = y0 + (y1 - y0) * i / steps;
            (x as usize, y as usize)
        })
        .collect()
}

fn number_key(key: Key) -> Option<usize> {
    let keys = [
        Key::Key1,
        Key::Key2,
        Key::Key3,
        Key::Key4,
        Key::Key5,
        Key::Key6,
        Key::Key7,
        Key::Key8,
        Key::Key9,
        Key::Key0,
    ];
    keys.iter().position(|&k| k == key)
}

fn strip_width(colours: usize) -> usize {
    SWATCH_GAP * 4 + colours * (SWATCH + SWATCH_GAP)
}

fn title(path: &Path, editor: &Editor, notice: &str) -> String {
    let file = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let frame = &editor.sprite.frames[editor.frame];
    let key = editor.sprite.palette[editor.colour as usize].key;
    let mut text = format!(
        "{file}{} | {} | colour '{key}' | frame {}/{} {} | {}x{}{}",
        if editor.dirty { "*" } else { "" },
        editor.tool.name(),
        editor.frame + 1,
        editor.sprite.frames.len(),
        frame.name,
        editor.zoom,
        if editor.onion { " | onion" } else { "" },
        if editor.grid { "" } else { " | no grid" },
    );
    if !notice.is_empty() {
        text.push_str(" | ");
        text.push_str(notice);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_fills_gaps_between_cells() {
        assert_eq!(line((0, 0), (3, 0)), vec![(1, 0), (2, 0), (3, 0)]);
        assert_eq!(line((2, 2), (2, 2)), vec![(2, 2)]);
        assert_eq!(line((0, 0), (2, 2)), vec![(1, 1), (2, 2)]);
    }

    #[test]
    fn blend_respects_alpha() {
        assert_eq!(blend(0x000000, &[255, 255, 255, 255], 1.0), 0xffffff);
        assert_eq!(blend(0x123456, &[255, 255, 255, 0], 1.0), 0x123456);
        assert_eq!(mix(0x000000, 0xffffff, 0.5), 0x808080);
    }

    #[test]
    fn fit_zoom_targets_the_viewport() {
        assert_eq!(fit_zoom(16, 16), 32);
        assert_eq!(fit_zoom(12, 16), 32);
        assert_eq!(fit_zoom(1000, 4), 1);
    }
}
