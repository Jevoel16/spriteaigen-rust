use spritegen::editor::Editor;
use spritegen::{preset, render, spec, text, window};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
Usage:
  spritegen check  <spec.toml>
  spritegen render <spec.toml> -o <out.png>   [--scale N | --preset NAME]   first frame
  spritegen sheet  <spec.toml> -o <sheet.png> [--scale N]   all frames in one row
  spritegen gif    <spec.toml> -o <anim.gif>  [--scale N | --preset NAME]
  spritegen edit   <spec.toml>
  spritegen presets                           list the --preset sizes";

struct Args {
    command: String,
    spec: PathBuf,
    out: Option<PathBuf>,
    scale: usize,
    preset: Option<&'static preset::Preset>,
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.is_empty() || raw.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if raw[0] == "presets" {
        print_presets();
        return ExitCode::SUCCESS;
    }
    match parse_args(raw).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn parse_args(raw: Vec<String>) -> Result<Args, String> {
    let mut iter = raw.into_iter();
    let command = iter.next().unwrap_or_default();
    let mut spec = None;
    let mut out = None;
    let mut scale = None;
    let mut preset = None;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-o" | "--out" => {
                out = Some(PathBuf::from(iter.next().ok_or("-o needs a file path")?));
            }
            "--scale" => {
                let value = iter.next().ok_or("--scale needs a number")?;
                let n = value
                    .parse()
                    .ok()
                    .filter(|n| (1..=64).contains(n))
                    .ok_or_else(|| format!("--scale must be 1 to 64, got \"{value}\""))?;
                scale = Some(n);
            }
            "--preset" => {
                let name = iter
                    .next()
                    .ok_or("--preset needs a name, see `spritegen presets`")?;
                preset = Some(preset::find(&name)?);
            }
            _ if arg.starts_with('-') => return Err(format!("unknown option {arg}\n\n{USAGE}")),
            _ if spec.is_none() => spec = Some(PathBuf::from(arg)),
            _ => return Err(format!("unexpected argument \"{arg}\"\n\n{USAGE}")),
        }
    }
    let spec = spec.ok_or_else(|| format!("{command} needs a spec file\n\n{USAGE}"))?;
    if preset.is_some() {
        if scale.is_some() {
            return Err("use --preset or --scale, not both: the preset picks the scale".into());
        }
        if command != "render" && command != "gif" {
            return Err(format!("--preset works with render and gif, not {command}"));
        }
    }
    Ok(Args {
        command,
        spec,
        out,
        scale: scale.unwrap_or(1),
        preset,
    })
}

fn run(args: Args) -> Result<(), String> {
    let sprite = spec::load(&args.spec)?;
    if let Some(canvas) = args.preset {
        return run_preset(&args, &sprite, canvas);
    }
    match args.command.as_str() {
        "check" => {
            println!(
                "ok: {}x{}, {} frame(s), {} colour(s)",
                sprite.width,
                sprite.height,
                sprite.frames.len(),
                sprite.palette.len()
            );
            Ok(())
        }
        "render" => {
            let out = out_path(&args)?;
            let rgba = render::frame_rgba(&sprite, 0, args.scale);
            render::write_png(
                &out,
                sprite.width * args.scale,
                sprite.height * args.scale,
                &rgba,
            )?;
            println!("wrote {}", out.display());
            Ok(())
        }
        "sheet" => {
            let out = out_path(&args)?;
            let (w, h, rgba) = render::sheet_rgba(&sprite, args.scale);
            render::write_png(&out, w, h, &rgba)?;
            println!("wrote {} ({} frames)", out.display(), sprite.frames.len());
            Ok(())
        }
        "gif" => {
            let out = out_path(&args)?;
            render::write_gif(&out, &sprite, args.scale)?;
            println!("wrote {} ({} frames)", out.display(), sprite.frames.len());
            Ok(())
        }
        "edit" => {
            let zoom = window::fit_zoom(sprite.width, sprite.height);
            window::run(&args.spec, Editor::new(sprite, zoom))
        }
        other => Err(format!("unknown command \"{other}\"\n\n{USAGE}")),
    }
}

fn run_preset(args: &Args, sprite: &spec::Sprite, canvas: &preset::Preset) -> Result<(), String> {
    let out = out_path(args)?;
    let title = sprite.title.as_deref().map(text::title_mask).transpose()?;
    let layout = preset::layout(sprite.width, sprite.height, title.as_ref(), canvas)?;
    let size = (canvas.width, canvas.height);
    if args.command == "gif" {
        let gif = preset::gif_canvas(sprite, title.as_ref(), &layout, canvas)?;
        render::write_gif_frames(
            &out,
            size,
            &gif.colours,
            gif.transparent,
            sprite.fps,
            &gif.frames,
        )?;
    } else {
        let rgba = preset::png_canvas(sprite, 0, title.as_ref(), &layout, canvas);
        render::write_png(&out, canvas.width, canvas.height, &rgba)?;
    }
    println!(
        "wrote {} ({}x{}, scale {})",
        out.display(),
        canvas.width,
        canvas.height,
        layout.scale
    );
    Ok(())
}

fn print_presets() {
    for p in preset::PRESETS {
        let size = format!("{}x{}", p.width, p.height);
        println!("{:<20}{size:<11}{}", p.name, p.note);
    }
}

fn out_path(args: &Args) -> Result<PathBuf, String> {
    args.out
        .clone()
        .ok_or_else(|| format!("{} needs -o <file>", args.command))
}
