use spritegen::editor::Editor;
use spritegen::{render, spec, window};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
Usage:
  spritegen check  <spec.toml>
  spritegen render <spec.toml> -o <out.png>   [--scale N]   first frame
  spritegen sheet  <spec.toml> -o <sheet.png> [--scale N]   all frames in one row
  spritegen gif    <spec.toml> -o <anim.gif>  [--scale N]
  spritegen edit   <spec.toml>";

struct Args {
    command: String,
    spec: PathBuf,
    out: Option<PathBuf>,
    scale: usize,
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    if raw.is_empty() || raw.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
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
    let mut scale = 1;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-o" | "--out" => {
                out = Some(PathBuf::from(iter.next().ok_or("-o needs a file path")?));
            }
            "--scale" => {
                let value = iter.next().ok_or("--scale needs a number")?;
                scale = value
                    .parse()
                    .ok()
                    .filter(|n| (1..=64).contains(n))
                    .ok_or_else(|| format!("--scale must be 1 to 64, got \"{value}\""))?;
            }
            _ if arg.starts_with('-') => return Err(format!("unknown option {arg}\n\n{USAGE}")),
            _ if spec.is_none() => spec = Some(PathBuf::from(arg)),
            _ => return Err(format!("unexpected argument \"{arg}\"\n\n{USAGE}")),
        }
    }
    let spec = spec.ok_or_else(|| format!("{command} needs a spec file\n\n{USAGE}"))?;
    Ok(Args {
        command,
        spec,
        out,
        scale,
    })
}

fn run(args: Args) -> Result<(), String> {
    let sprite = spec::load(&args.spec)?;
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

fn out_path(args: &Args) -> Result<PathBuf, String> {
    args.out
        .clone()
        .ok_or_else(|| format!("{} needs -o <file>", args.command))
}
