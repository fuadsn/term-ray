use std::io::{self, Write};
use std::str::FromStr;

use crate::render::Image;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Truecolor,
    Braille,
    Ascii,
}

impl Mode {
    pub fn pixels_per_cell(self) -> (usize, usize) {
        match self {
            Self::Truecolor => (1, 2),
            Self::Braille => (2, 4),
            Self::Ascii => (1, 1),
        }
    }
}

impl FromStr for Mode {
    type Err = &'static str;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "truecolor" => Ok(Self::Truecolor),
            "braille" => Ok(Self::Braille),
            "ascii" => Ok(Self::Ascii),
            _ => Err("choose truecolor, braille, or ascii"),
        }
    }
}

const RAMP: &[u8] = b" .:-=+*#%@";
const DOTS: [[u8; 2]; 4] = [[1, 8], [2, 16], [4, 32], [64, 128]];
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

fn luma([red, green, blue]: [u8; 3]) -> u32 {
    (54 * red as u32 + 183 * green as u32 + 19 * blue as u32 + 128) >> 8
}

fn set_color(out: &mut impl Write, plane: u8, [r, g, b]: [u8; 3]) -> io::Result<()> {
    write!(out, "\x1b[{plane};2;{r};{g};{b}m")
}

pub fn write_frame(
    out: &mut impl Write,
    image: &Image,
    mode: Mode,
    tint_braille: bool,
) -> io::Result<()> {
    let (step_x, step_y) = mode.pixels_per_cell();
    for y in (0..image.height()).step_by(step_y) {
        let mut foreground = None;
        let mut background = None;
        for x in (0..image.width()).step_by(step_x) {
            match mode {
                Mode::Truecolor => {
                    let top = image.pixel(x, y);
                    let bottom = image.pixel(x, (y + 1).min(image.height() - 1));
                    if foreground != Some(top) {
                        set_color(out, 38, top)?;
                        foreground = Some(top);
                    }
                    if background != Some(bottom) {
                        set_color(out, 48, bottom)?;
                        background = Some(bottom);
                    }
                    write!(out, "▀")?;
                }
                Mode::Braille => {
                    let (dots, color) = braille_cell(image, x, y);
                    if tint_braille && dots != 0 && foreground != Some(color) {
                        set_color(out, 38, color)?;
                        foreground = Some(color);
                    }
                    write!(out, "{}", char::from_u32(0x2800 + u32::from(dots)).unwrap())?;
                }
                Mode::Ascii => {
                    let index = (luma(image.pixel(x, y)) as usize * (RAMP.len() - 1) + 127) / 255;
                    out.write_all(&[RAMP[index]])?;
                }
            }
        }
        if foreground.is_some() {
            out.write_all(b"\x1b[0m")?;
        }
        out.write_all(b"\n")?;
    }
    Ok(())
}

fn braille_cell(image: &Image, x: usize, y: usize) -> (u8, [u8; 3]) {
    let mut mask = 0u8;
    let mut sum = [0u32; 3];
    for (dy, row) in DOTS.iter().enumerate().take(image.height() - y) {
        for (dx, &bit) in row.iter().enumerate().take(image.width() - x) {
            let pixel = image.pixel(x + dx, y + dy);
            let threshold = u32::from(BAYER[(y + dy) % 4][(x + dx) % 4]) * 16 + 8;
            if luma(pixel) > threshold {
                mask |= bit;
                for (channel, sample) in sum.iter_mut().zip(pixel) {
                    *channel += u32::from(sample);
                }
            }
        }
    }
    let count = mask.count_ones().max(1);
    (mask, sum.map(|c| (c / count) as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(image: &Image, mode: Mode, tint: bool) -> String {
        let mut bytes = Vec::new();
        write_frame(&mut bytes, image, mode, tint).unwrap();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn truecolor_sets_foreground_above_background_and_resets_each_row() {
        let image = Image::from_pixels(1, 3, vec![[1, 2, 3], [240, 128, 0], [0, 0, 7]]);
        assert_eq!(frame(&image, Mode::Truecolor, false),
            "\x1b[38;2;1;2;3m\x1b[48;2;240;128;0m▀\x1b[0m\n\x1b[38;2;0;0;7m\x1b[48;2;0;0;7m▀\x1b[0m\n");
    }

    #[test]
    fn braille_maps_each_white_subpixel_to_its_unicode_dot() {
        for (position, ch) in ['⠁', '⠈', '⠂', '⠐', '⠄', '⠠', '⡀', '⢀']
            .into_iter()
            .enumerate()
        {
            let mut pixels = vec![[0; 3]; 8];
            pixels[position] = [255; 3];
            let image = Image::from_pixels(2, 4, pixels);
            assert_eq!(frame(&image, Mode::Braille, false), format!("{ch}\n"));
        }
    }

    #[test]
    fn braille_tints_lit_dots_and_pads_partial_cells() {
        let white = Image::from_pixels(2, 4, vec![[255; 3]; 8]);
        assert_eq!(
            frame(&white, Mode::Braille, true),
            "\x1b[38;2;255;255;255m⣿\x1b[0m\n"
        );
        let color = Image::from_pixels(1, 1, vec![[10, 190, 92]]);
        assert_eq!(
            frame(&color, Mode::Braille, true),
            "\x1b[38;2;10;190;92m⠁\x1b[0m\n"
        );
    }

    #[test]
    fn ascii_emits_the_whole_luminance_ramp_without_escapes() {
        let pixels = (0..10).map(|i| [(i * 255 / 9) as u8; 3]).collect();
        let image = Image::from_pixels(10, 1, pixels);
        assert_eq!(frame(&image, Mode::Ascii, false), " .:-=+*#%@\n");
    }
}
