use crate::spec::{self, Sprite};
use std::path::Path;

const MAX_UNDO: usize = 200;
pub const MAX_ZOOM: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Pencil,
    Eraser,
    Fill,
    Picker,
}

impl Tool {
    pub fn name(self) -> &'static str {
        match self {
            Tool::Pencil => "Pencil",
            Tool::Eraser => "Eraser",
            Tool::Fill => "Fill",
            Tool::Picker => "Picker",
        }
    }
}

/// Mouse stroke: one undo step covers everything from press to release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stroke {
    Idle,
    Drawing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokeEvent {
    Press,
    Drag,
    Release,
}

/// Stroke transition table. `None` means the event is ignored in that state.
pub fn next_stroke(state: Stroke, event: StrokeEvent) -> Option<Stroke> {
    match (state, event) {
        (Stroke::Idle, StrokeEvent::Press) => Some(Stroke::Drawing),
        (Stroke::Drawing, StrokeEvent::Drag) => Some(Stroke::Drawing),
        (Stroke::Drawing, StrokeEvent::Release) => Some(Stroke::Idle),
        _ => None,
    }
}

struct Snapshot {
    frame: usize,
    pixels: Vec<u8>,
}

pub struct Editor {
    pub sprite: Sprite,
    pub frame: usize,
    pub tool: Tool,
    pub colour: u8,
    pub zoom: usize,
    pub grid: bool,
    pub onion: bool,
    pub dirty: bool,
    stroke: Stroke,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl Editor {
    pub fn new(sprite: Sprite, zoom: usize) -> Self {
        let colour = sprite
            .palette
            .iter()
            .position(|s| s.rgba[3] > 0)
            .unwrap_or(0) as u8;
        Editor {
            sprite,
            frame: 0,
            tool: Tool::Pencil,
            colour,
            zoom: zoom.clamp(1, MAX_ZOOM),
            grid: true,
            onion: false,
            dirty: false,
            stroke: Stroke::Idle,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn stroke(&self) -> Stroke {
        self.stroke
    }

    pub fn pixel(&self, x: usize, y: usize) -> u8 {
        self.sprite.frames[self.frame].pixels[y * self.sprite.width + x]
    }

    pub fn transparent_index(&self) -> Option<u8> {
        self.sprite
            .palette
            .iter()
            .position(|s| s.rgba[3] == 0)
            .map(|i| i as u8)
    }

    pub fn select_colour(&mut self, index: usize) {
        if index < self.sprite.palette.len() {
            self.colour = index as u8;
        }
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
    }

    pub fn zoom_in(&mut self) {
        self.zoom = (self.zoom + 1).min(MAX_ZOOM);
    }

    pub fn zoom_out(&mut self) {
        self.zoom = self.zoom.saturating_sub(1).max(1);
    }

    pub fn next_frame(&mut self) {
        self.frame = (self.frame + 1) % self.sprite.frames.len();
    }

    pub fn prev_frame(&mut self) {
        let count = self.sprite.frames.len();
        self.frame = (self.frame + count - 1) % count;
    }

    /// The frame shown under the current one when onion skin is on.
    pub fn onion_frame(&self) -> Option<usize> {
        let count = self.sprite.frames.len();
        (self.onion && count > 1).then(|| (self.frame + count - 1) % count)
    }

    /// Mouse button went down on canvas pixel (x, y).
    pub fn press(&mut self, x: usize, y: usize) {
        let Some(next) = next_stroke(self.stroke, StrokeEvent::Press) else {
            return;
        };
        self.stroke = next;
        match self.tool {
            Tool::Picker => self.colour = self.pixel(x, y),
            Tool::Fill => {
                self.push_undo();
                self.fill(x, y);
            }
            Tool::Pencil | Tool::Eraser => {
                self.push_undo();
                self.paint(x, y);
            }
        }
    }

    /// Mouse moved with the button down.
    pub fn drag(&mut self, x: usize, y: usize) {
        let Some(next) = next_stroke(self.stroke, StrokeEvent::Drag) else {
            return;
        };
        self.stroke = next;
        if matches!(self.tool, Tool::Pencil | Tool::Eraser) {
            self.paint(x, y);
        }
    }

    pub fn release(&mut self) {
        if let Some(next) = next_stroke(self.stroke, StrokeEvent::Release) {
            self.stroke = next;
        }
    }

    pub fn undo(&mut self) {
        self.swap_history(true);
    }

    pub fn redo(&mut self) {
        self.swap_history(false);
    }

    pub fn save(&mut self, path: &Path) -> Result<(), String> {
        std::fs::write(path, spec::to_toml(&self.sprite))
            .map_err(|e| format!("couldn't save {}: {e}", path.display()))?;
        self.dirty = false;
        Ok(())
    }

    fn paint(&mut self, x: usize, y: usize) {
        let colour = match self.tool {
            Tool::Eraser => match self.transparent_index() {
                Some(t) => t,
                None => return,
            },
            _ => self.colour,
        };
        self.set_mirrored(x, y, colour);
    }

    fn fill(&mut self, x: usize, y: usize) {
        let target = self.pixel(x, y);
        if target == self.colour {
            return;
        }
        let (w, h) = (self.sprite.width, self.sprite.height);
        let mut stack = vec![(x, y)];
        while let Some((cx, cy)) = stack.pop() {
            if self.pixel(cx, cy) != target {
                continue;
            }
            self.set_mirrored(cx, cy, self.colour);
            if cx > 0 {
                stack.push((cx - 1, cy));
            }
            if cx + 1 < w {
                stack.push((cx + 1, cy));
            }
            if cy > 0 {
                stack.push((cx, cy - 1));
            }
            if cy + 1 < h {
                stack.push((cx, cy + 1));
            }
        }
    }

    /// Paints (x, y) and its mirror images, so the saved half stays in sync.
    fn set_mirrored(&mut self, x: usize, y: usize, colour: u8) {
        let (w, h) = (self.sprite.width, self.sprite.height);
        let symmetry = self.sprite.symmetry;
        let xs = [x, w - 1 - x];
        let ys = [y, h - 1 - y];
        let xs = if symmetry.mirrors_x() {
            &xs[..]
        } else {
            &xs[..1]
        };
        let ys = if symmetry.mirrors_y() {
            &ys[..]
        } else {
            &ys[..1]
        };
        let pixels = &mut self.sprite.frames[self.frame].pixels;
        for &py in ys {
            for &px in xs {
                if pixels[py * w + px] != colour {
                    pixels[py * w + px] = colour;
                    self.dirty = true;
                }
            }
        }
    }

    fn push_undo(&mut self) {
        self.undo.push(Snapshot {
            frame: self.frame,
            pixels: self.sprite.frames[self.frame].pixels.clone(),
        });
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn swap_history(&mut self, is_undo: bool) {
        let (from, to) = if is_undo {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some(snapshot) = from.pop() else {
            return;
        };
        let pixels = &mut self.sprite.frames[snapshot.frame].pixels;
        to.push(Snapshot {
            frame: snapshot.frame,
            pixels: std::mem::replace(pixels, snapshot.pixels),
        });
        self.frame = snapshot.frame;
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::parse;

    fn editor(symmetry: &str) -> Editor {
        let spec = format!(
            r##"
size = [4, 2]
symmetry = "{symmetry}"
[palette]
"." = "transparent"
"r" = "#ff0000"
"b" = "#0000ff"
[[frames]]
name = "a"
rows = """
{rows}
"""
[[frames]]
name = "b"
rows = """
{rows}
"""
"##,
            rows = if symmetry == "horizontal" {
                "..\nrr"
            } else {
                "....\nrrrr"
            }
        );
        Editor::new(parse(&spec).unwrap(), 4)
    }

    fn row(e: &Editor, y: usize) -> Vec<u8> {
        (0..e.sprite.width).map(|x| e.pixel(x, y)).collect()
    }

    #[test]
    fn stroke_table_allows_press_drag_release() {
        assert_eq!(
            next_stroke(Stroke::Idle, StrokeEvent::Press),
            Some(Stroke::Drawing)
        );
        assert_eq!(
            next_stroke(Stroke::Drawing, StrokeEvent::Drag),
            Some(Stroke::Drawing)
        );
        assert_eq!(
            next_stroke(Stroke::Drawing, StrokeEvent::Release),
            Some(Stroke::Idle)
        );
    }

    #[test]
    fn stroke_table_rejects_drag_and_release_while_idle() {
        assert_eq!(next_stroke(Stroke::Idle, StrokeEvent::Drag), None);
        assert_eq!(next_stroke(Stroke::Idle, StrokeEvent::Release), None);
        assert_eq!(next_stroke(Stroke::Drawing, StrokeEvent::Press), None);
    }

    #[test]
    fn drag_without_press_does_nothing() {
        let mut e = editor("none");
        e.drag(0, 0);
        assert_eq!(row(&e, 0), vec![0, 0, 0, 0]);
        assert!(!e.dirty);
    }

    #[test]
    fn pencil_paints_a_stroke_as_one_undo_step() {
        let mut e = editor("none");
        e.select_colour(2);
        e.press(0, 0);
        e.drag(1, 0);
        e.release();
        assert_eq!(row(&e, 0), vec![2, 2, 0, 0]);
        assert_eq!(e.stroke(), Stroke::Idle);
        e.undo();
        assert_eq!(row(&e, 0), vec![0, 0, 0, 0]);
        e.redo();
        assert_eq!(row(&e, 0), vec![2, 2, 0, 0]);
    }

    #[test]
    fn eraser_paints_transparent() {
        let mut e = editor("none");
        e.set_tool(Tool::Eraser);
        e.press(2, 1);
        e.release();
        assert_eq!(row(&e, 1), vec![1, 1, 0, 1]);
    }

    #[test]
    fn fill_stays_inside_the_region() {
        let mut e = editor("none");
        e.set_tool(Tool::Fill);
        e.select_colour(2);
        e.press(0, 0);
        e.release();
        assert_eq!(row(&e, 0), vec![2, 2, 2, 2]);
        assert_eq!(row(&e, 1), vec![1, 1, 1, 1]);
    }

    #[test]
    fn picker_only_picks_palette_colours() {
        let mut e = editor("none");
        e.set_tool(Tool::Picker);
        e.press(1, 1);
        e.release();
        assert_eq!(e.colour, 1);
        e.select_colour(9);
        assert_eq!(e.colour, 1);
        assert!(!e.dirty);
    }

    #[test]
    fn horizontal_symmetry_mirrors_paint() {
        let mut e = editor("horizontal");
        e.select_colour(2);
        e.press(0, 0);
        e.release();
        assert_eq!(row(&e, 0), vec![2, 0, 0, 2]);
    }

    #[test]
    fn undo_returns_to_the_edited_frame() {
        let mut e = editor("none");
        e.next_frame();
        e.press(0, 0);
        e.release();
        e.prev_frame();
        e.undo();
        assert_eq!(e.frame, 1);
        assert_eq!(row(&e, 0), vec![0, 0, 0, 0]);
    }

    #[test]
    fn frames_wrap_and_onion_shows_previous() {
        let mut e = editor("none");
        e.prev_frame();
        assert_eq!(e.frame, 1);
        assert_eq!(e.onion_frame(), None);
        e.onion = true;
        assert_eq!(e.onion_frame(), Some(0));
    }

    #[test]
    fn zoom_is_clamped() {
        let mut e = editor("none");
        for _ in 0..10 {
            e.zoom_out();
        }
        assert_eq!(e.zoom, 1);
        e.zoom = MAX_ZOOM;
        e.zoom_in();
        assert_eq!(e.zoom, MAX_ZOOM);
    }

    #[test]
    fn save_writes_a_spec_that_parses_back() {
        let mut e = editor("horizontal");
        e.select_colour(2);
        e.press(1, 0);
        e.release();
        let path = std::env::temp_dir().join(format!("spritegen-save-{}.toml", std::process::id()));
        e.save(&path).unwrap();
        assert!(!e.dirty);
        let saved = spec::load(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(saved, e.sprite);
    }
}
