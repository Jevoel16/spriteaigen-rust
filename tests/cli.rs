use std::path::PathBuf;
use std::process::{Command, Output};

fn spritegen(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_spritegen"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap()
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("spritegen-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn check_accepts_the_examples() {
    for spec in ["examples/slime.toml", "examples/knight.toml"] {
        let out = spritegen(&["check", spec]);
        assert!(
            out.status.success(),
            "{spec}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).starts_with("ok: "));
    }
}

#[test]
fn render_sheet_and_gif_write_files() {
    let dir = temp_dir("render");
    let png = dir.join("knight.png");
    let sheet = dir.join("sheet.png");
    let gif = dir.join("knight.gif");
    let spec = "examples/knight.toml";
    for (cmd, path) in [("render", &png), ("sheet", &sheet), ("gif", &gif)] {
        let out = spritegen(&[cmd, spec, "-o", path.to_str().unwrap(), "--scale", "2"]);
        assert!(
            out.status.success(),
            "{cmd}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    assert!(std::fs::read(&png).unwrap().starts_with(b"\x89PNG"));
    assert!(std::fs::read(&sheet).unwrap().starts_with(b"\x89PNG"));
    assert!(std::fs::read(&gif).unwrap().starts_with(b"GIF89a"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_reports_bad_pixel_and_fails() {
    let dir = temp_dir("bad");
    let spec = dir.join("bad.toml");
    std::fs::write(
        &spec,
        "size = [2, 1]\n[palette]\n\"a\" = \"#000000\"\n[[frames]]\nname = \"one\"\nrows = \"az\"\n",
    )
    .unwrap();
    let out = spritegen(&["check", spec.to_str().unwrap()]);
    assert!(!out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).trim(),
        "error: frame \"one\", row 1, col 2: 'z' is not in the palette"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn render_without_output_path_fails() {
    let out = spritegen(&["render", "examples/slime.toml"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("render needs -o <file>"));
}

#[test]
fn rejects_bad_scale() {
    let out = spritegen(&[
        "render",
        "examples/slime.toml",
        "-o",
        "x.png",
        "--scale",
        "0",
    ]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--scale must be 1 to 64"));
}
