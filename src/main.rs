use std::{
    env,
    ffi::OsString,
    io::{self, BufWriter, IsTerminal, Write},
    num::{NonZeroU32, NonZeroU64, NonZeroUsize},
    process::ExitCode,
    str::FromStr,
    thread,
    time::{Duration, Instant},
};

use term_ray::{
    export::OutputFile,
    presets::{self, Preset, PRESETS},
    render::render,
    terminal::{write_frame, Mode},
};

const HELP: &str = "\
term-ray — a ray tracer for the terminal

USAGE
  term-ray scenes
  term-ray render [--scene NAME] [--width W] [--height H] [--mode MODE]
                  [--aa N] [--mono] [--angle DEG] [--out FILE.png|FILE.ppm]
  term-ray play   [--scene NAME] [--width W] [--height H] [--mode MODE]
                  [--aa N] [--mono] [--frames N] [--fps F]
  term-ray --help | -h

OPTIONS
  --scene NAME   Choose a preset (default chrome-spheres).
  --width W      Columns on screen, pixels in an exported image.
  --height H     Rows on screen, pixels in an exported image.
  --mode MODE    truecolor (default), braille, or ascii.
  --aa N         Trace N × N rays per pixel (default 1).
  --mono         Draw Braille dots in the terminal's own text color.
  --angle DEG    Orbit the camera by this many degrees (default 0).
  --out FILE     Write a PNG or binary PPM to this path.
  --frames N     Stop playback after N frames (default continuous).
  --fps F        Playback frame rate (default 20).
";

struct Options {
    preset: &'static Preset,
    mode: Mode,
    width: Option<usize>,
    height: Option<usize>,
    aa: u32,
    mono: bool,
    angle: f64,
    out: Option<OutputFile>,
    frames: Option<u64>,
    period: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            preset: &PRESETS[0],
            mode: Mode::Truecolor,
            width: None,
            height: None,
            aa: 1,
            mono: false,
            angle: 0.0,
            out: None,
            frames: None,
            period: Duration::from_millis(50),
        }
    }
}

enum Command {
    Help,
    Scenes,
    Render(Options),
    Play(Options),
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn number<T: FromStr>(flag: &str, raw: OsString) -> io::Result<T> {
    raw.to_str()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| invalid(format!("invalid value {raw:?} for {flag}")))
}

fn parse(mut args: impl Iterator<Item = OsString>) -> io::Result<Command> {
    let Some(command) = args.next() else {
        return Ok(Command::Help);
    };
    let play = match command.to_str() {
        Some("--help" | "-h") => return Ok(Command::Help),
        Some("scenes") => {
            return match args.next() {
                None => Ok(Command::Scenes),
                Some(flag) if flag == "--help" || flag == "-h" => Ok(Command::Help),
                Some(flag) => Err(invalid(format!("unexpected argument {flag:?} for scenes"))),
            }
        }
        Some("render") => false,
        Some("play") => true,
        _ => {
            return Err(invalid(format!(
                "unknown command {command:?}. Try term-ray --help"
            )))
        }
    };
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        let flag = arg
            .to_str()
            .ok_or_else(|| invalid("expected an option name"))?;
        let mut value = || {
            args.next()
                .ok_or_else(|| invalid(format!("{flag} needs a value")))
        };
        match flag {
            "-h" | "--help" => return Ok(Command::Help),
            "--mono" => options.mono = true,
            "--scene" => {
                let name = value()?;
                options.preset = name.to_str().and_then(presets::find).ok_or_else(|| {
                    invalid(format!("unknown scene {name:?}. Try term-ray scenes"))
                })?;
            }
            "--mode" => {
                let name = value()?;
                options.mode = name
                    .to_str()
                    .unwrap_or("")
                    .parse()
                    .map_err(|hint| invalid(format!("unknown mode {name:?}, {hint}")))?;
            }
            "--width" => options.width = Some(number::<NonZeroUsize>(flag, value()?)?.get()),
            "--height" => options.height = Some(number::<NonZeroUsize>(flag, value()?)?.get()),
            "--aa" => options.aa = number::<NonZeroU32>(flag, value()?)?.get(),
            "--out" if !play => options.out = Some(OutputFile::new(value()?.into())?),
            "--angle" if !play => {
                options.angle = number(flag, value()?)?;
                if !options.angle.is_finite() {
                    return Err(invalid("--angle needs a finite number of degrees"));
                }
                options.angle = options.angle.rem_euclid(360.0);
            }
            "--frames" if play => {
                options.frames = Some(number::<NonZeroU64>(flag, value()?)?.get())
            }
            "--fps" if play => {
                let fps: f64 = number(flag, value()?)?;
                if !fps.is_finite() || fps <= 0.0 {
                    return Err(invalid("--fps needs a positive finite rate"));
                }
                options.period = Duration::try_from_secs_f64(1.0 / fps)
                    .map_err(|_| invalid("--fps is too small"))?;
            }
            _ => return Err(invalid(format!("unknown option {flag:?} for {command:?}"))),
        }
    }
    Ok(if play {
        Command::Play(options)
    } else {
        Command::Render(options)
    })
}

fn env_size(name: &str) -> Option<usize> {
    env::var(name)
        .ok()?
        .parse::<NonZeroUsize>()
        .ok()
        .map(NonZeroUsize::get)
}

struct Viewport {
    width: usize,
    height: usize,
    aspect: f64,
    rows: usize,
}

fn viewport(options: &Options) -> io::Result<Viewport> {
    let (columns, rows, (sx, sy), cell_height) = if options.out.is_some() {
        (
            options.width.unwrap_or(320),
            options.height.unwrap_or(180),
            (1, 1),
            1.0,
        )
    } else {
        let columns = options.width.or_else(|| env_size("COLUMNS")).unwrap_or(80);
        let rows = options
            .height
            .or_else(|| env_size("LINES").map(|n| n.saturating_sub(1).max(1)))
            .unwrap_or(24);
        (columns, rows, options.mode.pixels_per_cell(), 2.0)
    };
    let too_large = || invalid("image dimensions are too large");
    let width = columns.checked_mul(sx).ok_or_else(too_large)?;
    let height = rows.checked_mul(sy).ok_or_else(too_large)?;
    width
        .checked_mul(height)
        .filter(|&pixels| pixels <= isize::MAX as usize / 3)
        .ok_or_else(too_large)?;
    Ok(Viewport {
        width,
        height,
        aspect: columns as f64 / (cell_height * rows as f64),
        rows,
    })
}

fn draw(options: Options, play: bool, tty: bool, out: &mut impl Write) -> io::Result<()> {
    let size = viewport(&options)?;
    let mut scene = options.preset.scene();
    let mut angle = options.angle;
    let mut frames = 0;
    loop {
        let start = Instant::now();
        let camera = options.preset.camera(size.aspect, angle);
        let image = render(&scene, &camera, size.width, size.height, options.aa);
        if let Some(file) = &options.out {
            return file.save(&image);
        }
        if tty && frames > 0 {
            write!(out, "\x1b[{}F", size.rows)?;
        }
        write_frame(out, &image, options.mode, !options.mono)?;
        out.flush()?;
        frames += 1;
        if !play || options.frames == Some(frames) {
            return Ok(());
        }
        angle = (angle + 2.0) % 360.0;
        scene.set_orbit_angle(-((frames % 360) as f64));
        thread::sleep(options.period.saturating_sub(start.elapsed()));
    }
}

fn run() -> io::Result<()> {
    let command = parse(env::args_os().skip(1))?;
    let stdout = io::stdout();
    let tty = stdout.is_terminal();
    let mut out = BufWriter::new(stdout.lock());
    match command {
        Command::Help => out.write_all(HELP.as_bytes())?,
        Command::Scenes => {
            for preset in &PRESETS {
                writeln!(out, "{:<15} {}", preset.name, preset.description)?;
            }
        }
        Command::Render(options) => draw(options, false, tty, &mut out)?,
        Command::Play(options) => draw(options, true, tty, &mut out)?,
    }
    out.flush()
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("term-ray: {e}");
            if e.kind() == io::ErrorKind::InvalidInput {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> io::Result<Command> {
        parse(line.split_whitespace().map(OsString::from))
    }

    #[test]
    fn cell_geometry_preserves_projection_across_modes() {
        for (mode, pixels) in [
            ("ascii", (12, 5)),
            ("truecolor", (12, 10)),
            ("braille", (24, 20)),
        ] {
            let Command::Render(opts) =
                args(&format!("render --width 12 --height 5 --mode {mode}")).unwrap()
            else {
                panic!()
            };
            let size = viewport(&opts).unwrap();
            assert_eq!((size.width, size.height), pixels);
            assert_eq!(size.aspect, 1.2);
        }
    }

    #[test]
    fn file_dimensions_are_pixels_in_every_mode() {
        let Command::Render(opts) =
            args("render --mode braille --width 19 --height 7 --out frame.PNG").unwrap()
        else {
            panic!()
        };
        let size = viewport(&opts).unwrap();
        assert_eq!((size.width, size.height), (19, 7));
        assert_eq!(size.aspect, 19.0 / 7.0);
        assert!(args("render --out frame.jpg").is_err());
    }

    #[test]
    fn rejects_unknown_presets_invalid_numbers_and_wrong_command_flags() {
        for line in [
            "render --scene none",
            "render --width 0",
            "play --fps NaN",
            "play --frames -1",
            "render --angle inf",
            "render --aa",
            "play --out frame.png",
            "render --frames 2",
        ] {
            assert!(args(line).is_err(), "{line}");
        }
    }
}
