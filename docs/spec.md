# Sprite spec format

A spec is a TOML file. This one is cut down from `examples/slime.toml`:

```toml
size = [12, 10]          # width, height in pixels, 1 to 256 each
symmetry = "horizontal"  # optional: none (default), horizontal, vertical, both
fps = 4                  # optional, GIF speed, default 8
background = "#1a1c2c"   # optional, canvas colour for --preset, default transparent
title = "Slime King"     # optional, text under the sprite in --preset output
title_colour = "#ffcd75" # optional, default white

[palette]                # one character per colour, in the order you want
"." = "transparent"
"k" = "#1a1c2c"          # #rrggbb or #rrggbbaa
"g" = "#38b764"

[[frames]]
name = "idle"            # optional, defaults to frame-1, frame-2...
rows = """
......
....kk
"""
```

## Rules

- Each palette key is one visible character. Quotes and `\` aren't allowed. Up to 255 colours.
- Every row has exactly as many characters as the frame is wide, and there are as many rows as it is tall.
- Spaces around a row are ignored, so rows can be indented. Blank lines before the first row and after the last are ignored.
- All frames share the size and palette.

## Symmetry

With symmetry the rows hold only the part that gets mirrored:

| symmetry | rows describe |
|---|---|
| `none` | the whole sprite |
| `horizontal` | the left half (width rounded up), mirrored to the right |
| `vertical` | the top half (height rounded up), mirrored to the bottom |
| `both` | the top-left quarter |

For an odd width the middle column is shared, so a 5-wide sprite has 3-character rows.

## Output notes

- `render` writes the first frame. `sheet` puts every frame in one row, left to right.
- GIF pixels are either opaque or see-through, so colours with alpha below 128 become transparent in GIFs. PNGs keep the alpha.
- `--scale N` (1 to 64) draws each pixel as an N x N block.

## Presets

`render --preset NAME` writes the first frame on a fixed-size canvas, and `gif --preset NAME` writes every frame, for animated avatars. spritegen picks the largest whole-number scale that fits the preset's safe area, centres the sprite and fills the rest with `background`. `spritegen presets` prints the list. `--preset` can't be combined with `--scale`, and doesn't work with `sheet` or `edit`.

With `title`, the text goes under the sprite, 3 sprite pixels below it. Sprite and title share one scale, so the letters are drawn in the same pixel size as the sprite. A title too long for the preset is an error. The font is [Silkscreen](https://github.com/googlefonts/silkscreen) (SIL Open Font License, in `assets/fonts/`), which covers Latin letters, digits and common punctuation. `title` is ignored without `--preset`.

Preset GIFs use the palette plus `background` and `title_colour`, so a palette with more than 254 colours doesn't fit. As in any GIF, see-through pixels show the background and half-transparent colours are not blended.

| preset | canvas | sprite fits in |
|---|---|---|
| `youtube-banner` | 2560x1440 | 1546x423, the part every device shows |
| `youtube-thumbnail` | 1280x720 | 80% of the canvas |
| `profile` | 800x800 | 566x566, inside the circle crop |
| `instagram-square` | 1080x1080 | 80% of the canvas |
| `instagram-portrait` | 1080x1350 | 80% of the canvas |
| `x-header` | 1500x500 | 80% of the canvas |
| `wallpaper` | 1080x1920 | 80% of the canvas |
| `a4` | 2480x3508 (300 dpi) | 80% of the canvas |
| `a3` | 3508x4961 (300 dpi) | 80% of the canvas |
| `poster` | 2700x3600 (18x24 in, 150 dpi) | 80% of the canvas |

## Editor saves

`spritegen edit` writes the spec back in this layout. Comments in the file are not kept, and colours are written in lowercase hex.
