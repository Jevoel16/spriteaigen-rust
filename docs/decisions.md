# Decisions

## Text spec in TOML
- Problem: Claude needs a format it can write and I can read and fix.
- Options: JSON, TOML, an image file.
- Choice: TOML. Multi-line strings show the pixel rows as a picture, and comments are allowed.
- Trade-off: one more crate (`toml`) than JSON through `serde_json` would need.

## Palette keeps file order
- Problem: the toml crate sorts table keys by default, which would reorder the colours and the 1 to 0 editor keys.
- Choice: turn on the crate's `preserve_order` feature.
- Trade-off: pulls in `indexmap`.

## Symmetric rows hold only the source half
- Problem: writing both halves of a symmetric sprite doubles the chance of a mismatch.
- Choice: rows hold the left or top half and the renderer mirrors it. The editor paints mirrored pixels too, so the saved half matches what's on screen.
- Trade-off: a symmetric sprite can't have a one-off asymmetric pixel. Switch to `none` for that.

## minifb for the editor
- Problem: the editor needs a window, a pixel buffer, keys and the mouse.
- Options: minifb, pixels with winit, a GUI toolkit.
- Choice: minifb. It's a software framebuffer with no GPU setup, and the CLI commands never open it.
- Trade-off: no text drawing, so the status goes in the window title. Closing with the X button can't be cancelled, so unsaved changes print a warning instead.

## Hand-written argument parsing
- Problem: five commands and two flags.
- Choice: `std::env::args` with a small match instead of `clap`.
- Trade-off: no generated help or shell completion.

## Saves rewrite the file
- Problem: editing TOML in place while keeping comments needs `toml_edit`.
- Choice: the editor writes a fresh spec with `spec::to_toml`.
- Trade-off: comments are lost on save.

## Errors are strings
- Problem: every error ends up printed once as `error: ...` and nothing branches on its kind.
- Choice: fallible functions return `Result<T, String>` with a message that names the file, frame, row or column.
- Trade-off: callers can't match on error types. Worth changing if something ever needs to recover from one kind.

## Presets scale by whole numbers and centre the sprite
- Problem: a 32x32 sprite has to fill a 2560x1440 banner or an A4 page.
- Options: smooth resize to the exact size, raise the 256 px spec limit, whole-number scale on a background.
- Choice: the largest whole-number scale that fits the preset's safe area, centred on the spec's `background`. Pixels stay square and sharp, and no image crate is needed.
- Trade-off: the sprite rarely fills the canvas exactly, and there is no scenery.

## Titles use fontdue with a bundled pixel font
- Problem: banners and posters need a name or title, and smooth text looks wrong next to pixel art.
- Options: a hand-drawn alphabet in the code, or a font crate with an open-licensed pixel font.
- Choice: `fontdue` with Silkscreen (SIL OFL) compiled into the binary. At 8 px every glyph pixel lands on a whole pixel, so the letters are as sharp as the sprite. Title and sprite share one scale, so their pixels match.
- Trade-off: one more crate and a 32 KB font in the binary. Only the characters Silkscreen has can be used.

## Clean-room build
rx (cloudhead/rx) is GPL-3.0. Only its public README and guide were allowed as a reference for ideas. None of its source was read or copied.
