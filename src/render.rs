use std::thread;

use crate::{camera::Camera, scene::Scene, tracer::trace, vec3::Vec3};

/// Display-ready sRGB pixels, in rows starting at the top of the image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 3]>,
}

impl Image {
    pub fn from_pixels(width: usize, height: usize, pixels: Vec<[u8; 3]>) -> Self {
        assert!(width > 0 && height > 0 && width.checked_mul(height) == Some(pixels.len()));
        Self {
            width,
            height,
            pixels,
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }
    pub fn pixels(&self) -> &[[u8; 3]] {
        &self.pixels
    }
    pub fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        self.pixels[y * self.width + x]
    }
}

/// One centered ray at AA 1, or one jittered ray per cell of an AA × AA grid.
pub fn render(scene: &Scene, camera: &Camera, width: usize, height: usize, aa: u32) -> Image {
    assert!(width > 0 && height > 0 && aa > 0);
    let count = width
        .checked_mul(height)
        .expect("image dimensions overflow");
    let mut pixels = vec![[0; 3]; count];
    let workers = thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min((count / 2048).max(1));
    let paint = |y_start, slice: &mut [[u8; 3]]| {
        for (row, line) in slice.chunks_mut(width).enumerate() {
            let y = y_start + row;
            for (x, pixel) in line.iter_mut().enumerate() {
                let sample = |dx: f64, dy: f64| {
                    let ray = camera.ray(
                        (x as f64 + dx) / width as f64,
                        (y as f64 + dy) / height as f64,
                    );
                    trace(scene, ray, 3)
                };
                let linear = if aa == 1 {
                    sample(0.5, 0.5)
                } else {
                    let mut state = 0x732b_1489
                        ^ (x as u32).wrapping_mul(0x9e37_79b9)
                        ^ (y as u32).wrapping_mul(0x85eb_ca6b);
                    let mut jitter = || {
                        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                        (state as f64 + 0.5) / 4294967296.0
                    };
                    let mut sum = Vec3::ZERO;
                    for j in 0..aa {
                        for i in 0..aa {
                            sum += sample(
                                (i as f64 + jitter()) / aa as f64,
                                (j as f64 + jitter()) / aa as f64,
                            );
                        }
                    }
                    sum / (aa as f64).powi(2)
                };
                *pixel = [linear.x, linear.y, linear.z].map(display_channel);
            }
        }
    };
    if workers == 1 {
        paint(0, &mut pixels);
    } else {
        let rows = height.div_ceil(workers);
        thread::scope(|scope| {
            for (i, band) in pixels.chunks_mut(rows * width).enumerate() {
                let paint = &paint;
                scope.spawn(move || paint(i * rows, band));
            }
        });
    }
    Image::from_pixels(width, height, pixels)
}

fn display_channel(linear: f64) -> u8 {
    let x = linear.max(0.0);
    // Filmic shoulder for bright lights, followed by the sRGB transfer function.
    let mapped = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0);
    let srgb = if mapped <= 0.0031308 {
        12.92 * mapped
    } else {
        1.055 * mapped.powf(1.0 / 2.4) - 0.055
    };
    (srgb * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Material, Object, Sphere};

    #[test]
    fn supersampling_mixes_silhouette_with_background_in_linear_light() {
        let mut scene = Scene::new(Vec3::ZERO);
        scene.ambient = Vec3::ONE;
        scene.objects.push(Object::Sphere(Sphere::new(
            Vec3::ZERO,
            0.45,
            Material::new(Vec3::ONE, 0.0, 8.0),
        )));
        let camera = Camera::look_at(Vec3::new(0.0, 0.0, 2.0), Vec3::ZERO, Vec3::UP, 60.0, 1.0);
        let center = render(&scene, &camera, 1, 1, 1).pixel(0, 0);
        let sampled = render(&scene, &camera, 1, 1, 8).pixel(0, 0);
        assert_eq!(center, [display_channel(1.0); 3]);
        assert!(sampled[0] > 0 && sampled[0] < center[0]);
        assert_eq!(sampled, render(&scene, &camera, 1, 1, 8).pixel(0, 0));
    }
}
