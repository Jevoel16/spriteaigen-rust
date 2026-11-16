# State machines

## Stroke
Owner: `src/editor.rs` (`next_stroke`). One undo step covers a whole press-to-release stroke.

| State | Event | Next |
|---|---|---|
| Idle | Press | Drawing |
| Drawing | Drag | Drawing |
| Drawing | Release | Idle |
| Idle | Drag or Release | ignored |
| Drawing | Press | ignored |

## Tool
Owner: `src/editor.rs` (`Tool` enum): Pencil, Eraser, Fill, Picker. Any tool can switch to any other with its key (B, E, F, I), so there is no table. The eraser does nothing when the palette has no transparent colour, and the window title says so.
