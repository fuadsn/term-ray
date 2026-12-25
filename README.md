# term-ray

Watch a checkerboard bend around a chrome ball, right in your terminal. `term-ray` uses Rust’s standard library to trace the reflections, orbit the camera, and save stills as PNG or PPM.

## Quickstart

```sh
cargo build --release
export PATH="$PWD/target/release:$PATH"
term-ray play --scene neon-orbit
term-ray render --scene chrome-spheres --mode braille --aa 2
```

Press Ctrl-C to stop the orbit. For a short run, `term-ray play --frames 2` draws two frames and exits.

## Gallery

![Chrome, copper and cobalt spheres reflecting a checkerboard](examples/chrome-spheres.png)
![Cyan and magenta satellites beside a striped twilight sun](examples/neon-orbit.png)

| Preset | In the frame |
| --- | --- |
| `chrome-spheres` | Copper, cobalt and a big chrome mirror ball. Look for the little gold sphere in its reflection. |
| `neon-orbit` | Cyan, magenta and amber satellites circle a dark mirror while a striped sun hangs over their orbit tracks. |
| `glass-rings` | Two concentric rings of sea-glass beads around a golden core. Their rims catch the light at grazing angles. |
| `sunset-grid` | A low sun behind an avenue of metal spheres. Their shadows stretch across a copper grid. |

## In the terminal

Pick a preset with `--scene NAME` and a renderer with `--mode MODE`. The defaults are `chrome-spheres` and `truecolor`.

| Mode | One terminal cell |
| --- | --- |
| `truecolor` | Two RGB pixels. The foreground paints the top half of `▀` and the background paints the bottom. |
| `braille` | Eight dithered dots in a 2×4 grid. Each cell gets a truecolor tint. Use `--mono` for your terminal’s text color. |
| `ascii` | One brightness sample on the ramp ` .:-=+*#%@`. |

`--width W` and `--height H` count **columns and rows** on screen. The defaults use `COLUMNS` and `LINES` when set, leaving one line for the cursor, and fall back to 80×24. `--aa N` traces an N×N grid per pixel. The default is one centered ray. At `--aa 2`, four repeatable jittered samples smooth the silhouettes.

Use `render --angle DEG` to choose a viewpoint. Zero degrees gives the gallery view. Playback moves two degrees per frame. Set the pace with `play --fps F` (default 20) and the length with `--frames N`. Run `term-ray scenes` for the preset list or `term-ray -h` for the full command reference.

## Save a frame

With `--out`, width and height count **pixels** and default to 320×180. The extension selects RGB PNG or binary P6 PPM.

```sh
term-ray render --scene neon-orbit --width 320 --height 180 --aa 2 --out neon.png
term-ray render --scene sunset-grid --angle -25 --width 640 --height 360 --out dusk.ppm
```

Run `cargo test` to check the ray tracer, terminal glyphs, and image encoders. Both the build and the tests work offline.
