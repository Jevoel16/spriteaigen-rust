<a id="top"></a>

<h1 align="center">spritegen</h1>
<p align="center">Pixel sprites from a text file: render to PNG, sheet or GIF, then touch them up by hand.</p>

<p align="center">
  <a href="https://github.com/Jevoel16/spriteaigen-rust/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Jevoel16/spriteaigen-rust/ci.yml?branch=main&label=CI&style=flat" alt="CI"></a>
  <img src="https://img.shields.io/badge/version-0.1.0-informational?style=flat" alt="Version 0.1.0">
  <img src="https://img.shields.io/badge/platform-Windows-blue?style=flat" alt="Platform: Windows">
  <img src="https://img.shields.io/badge/Rust-1.100-orange?style=flat" alt="Rust 1.100">
</p>

<p align="center"><img src="docs/images/editor.png" width="320" alt="The spritegen editor with a knight sprite on a checkerboard and the palette strip below"></p>

<p align="center">
  <a href="#about">About</a> · <a href="#screenshots">Screenshots</a> · <a href="#features">Features</a> · <a href="#tech-stack">Tech Stack</a> · <a href="#architecture">Architecture</a> · <a href="#getting-started">Getting Started</a> · <a href="#usage">Usage</a>
</p>

---

## About

spritegen turns a small TOML file (size, palette, frames as rows of characters, symmetry) into game sprites. I built it so Claude can write sprites for my game projects as plain text that I can read, diff and fix, instead of using online generators. The editor opens the same file, so Claude and I edit one source. Design choices are in [docs/decisions.md](docs/decisions.md).

## Screenshots

<details><summary><b>Screenshots</b></summary>

<table>
  <tr>
    <td width="50%" align="center"><b>Knight sheet</b><br><a href="docs/images/knight-sheet.png"><img src="docs/images/knight-sheet.png" width="100%" alt="Two-frame knight walk cycle side by side"></a></td>
    <td width="50%" align="center"><b>Slime GIF</b><br><a href="docs/images/slime.gif"><img src="docs/images/slime.gif" width="100%" alt="Green slime bouncing between two frames"></a></td>
  </tr>
</table>

</details>

## Features

- Write a sprite as text: one character per pixel, one palette line per colour
- Mirror the left half, the top half or both with `symmetry`
- Export one frame, a sprite sheet of every frame, or a looping GIF
- Render to ready-made sizes: YouTube banner and thumbnail, profile picture, social posts, wallpaper, A4, A3 and poster, as a PNG or an animated GIF
- Add a pixel-font title under the sprite for banners and posters
- `check` points at the exact frame, row and column of a mistake
- Touch up in a window with pencil, eraser, fill, picker, zoom, grid and onion skin
- Saves back to the same spec file, so the text stays the source

## Tech Stack

| Layer | Tools |
|---|---|
| Language | Rust 1.100.0 (edition 2024) |
| Spec | serde 1.0.229, toml 1.2.1 |
| Output | png 0.18.1, gif 0.14.2 |
| Titles | fontdue 0.9.5, Silkscreen font (OFL) |
| Editor window | minifb 0.29.0 |

## Architecture

```mermaid
flowchart LR
  Spec[spec.toml] --> Parse[spec.rs: parse and check]
  Parse --> Render[render.rs]
  Render --> PNG[PNG or sheet]
  Render --> GIF[GIF]
  Render --> Preset[preset.rs: banner, avatar, poster sizes] --> PNG
  Preset --> GIF
  Text[text.rs: pixel-font title] --> Preset
  Parse --> Editor[editor.rs: tools and undo]
  Editor --> Window[window.rs: minifb]
  Window --> Render
  Editor -->|save| Spec
```

## Getting Started

Needs Rust (`winget install Rustlang.Rustup`) and the Visual Studio C++ Build Tools on Windows.

```bash
git clone https://github.com/Jevoel16/spriteaigen-rust.git
cd spriteaigen-rust
cargo install --path .
spritegen check examples/knight.toml
```

`cargo install` puts `spritegen.exe` in `%USERPROFILE%\.cargo\bin`.

## Usage

```bash
spritegen render examples/slime.toml -o slime.png --scale 8
spritegen sheet  examples/knight.toml -o knight-sheet.png --scale 8
spritegen gif    examples/knight.toml -o knight.gif --scale 8
spritegen edit   examples/knight.toml
spritegen render examples/spruce.toml -o banner.png --preset youtube-banner
spritegen gif    examples/spruce.toml -o avatar.gif --preset profile
spritegen presets
```

`render` writes the first frame. With `--preset` it scales the sprite to fit the chosen size and fills the rest with the spec's `background` colour, with the spec's `title` underneath. The spec format is in [docs/spec.md](docs/spec.md).

<details><summary><b>Editor keys</b></summary>

| Key | Action |
|---|---|
| B, E, F, I | Pencil, eraser, fill, picker |
| 1 to 9, 0, or click the strip | Pick a palette colour |
| + and - | Zoom |
| G | Grid |
| O | Onion skin (previous frame) |
| Left and Right | Previous and next frame |
| Ctrl+Z, then Ctrl+Y or Ctrl+Shift+Z | Undo, redo |
| Ctrl+S | Save to the spec |
| Esc | Quit (press twice when there are unsaved changes) |

</details>

<details><summary><b>Scripts</b></summary>

| Task | Command |
|---|---|
| Run | `cargo run -- <command> <spec>` |
| Build | `cargo build --release` |
| Test | `cargo test` |
| Lint | `cargo clippy --all-targets -- -D warnings` |
| Format | `cargo fmt` |

</details>

<p align="right"><a href="#top">Back to top</a></p>
