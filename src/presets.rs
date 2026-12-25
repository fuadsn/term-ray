use std::f64::consts::TAU;

use crate::{
    camera::{orbit_position, Camera},
    scene::{Light, Material, Object, Pattern, Plane, Scene, Sphere},
    sky::Sky,
    vec3::Vec3,
};

pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    build: fn() -> Scene,
    target: Vec3,
    radius: f64,
    height: f64,
    vfov: f64,
}

impl Preset {
    pub fn scene(&self) -> Scene {
        (self.build)()
    }

    pub fn camera(&self, aspect: f64, angle_degrees: f64) -> Camera {
        let eye = orbit_position(self.target, self.radius, self.height, angle_degrees);
        Camera::look_at(eye, self.target, Vec3::UP, self.vfov, aspect)
    }
}

pub const PRESETS: [Preset; 4] = [
    Preset {
        name: "chrome-spheres",
        description: "A chrome mirror ball between cobalt and copper on a checkerboard.",
        build: chrome_spheres,
        target: Vec3::new(-0.12, 1.12, 0.0),
        radius: 8.0,
        height: 1.55,
        vfov: 32.0,
    },
    Preset {
        name: "neon-orbit",
        description: "Candy-colored satellites circle a dark mirror under a striped twilight sun.",
        build: neon_orbit,
        target: Vec3::new(0.0, 1.28, 0.0),
        radius: 7.7,
        height: 0.80,
        vfov: 35.0,
    },
    Preset {
        name: "glass-rings",
        description: "Two rings of sea-glass beads catch the light around a polished gold core.",
        build: glass_rings,
        target: Vec3::new(0.0, 0.58, 0.18),
        radius: 6.9,
        height: 5.3,
        vfov: 39.0,
    },
    Preset {
        name: "sunset-grid",
        description: "An avenue of bronze and steel throws long shadows across a copper grid.",
        build: sunset_grid,
        target: Vec3::new(0.0, 1.15, -0.6),
        radius: 8.1,
        height: 0.85,
        vfov: 36.0,
    },
];

pub fn find(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.name == name)
}

fn rgb(red: f64, green: f64, blue: f64) -> Vec3 {
    Vec3::new(red, green, blue)
}

fn stage(sky: Sky, ambient: Vec3, haze: f64) -> Scene {
    Scene {
        sky,
        ambient,
        haze,
        objects: Vec::new(),
        lights: Vec::new(),
    }
}

fn floor(scene: &mut Scene, spacing: f64, pattern: Pattern, a: Material, b: Material) {
    scene.objects.push(Object::Plane(Plane::new(
        Vec3::ZERO,
        Vec3::UP,
        spacing,
        pattern,
        [a, b],
    )));
}

fn orb(scene: &mut Scene, center: Vec3, radius: f64, material: Material) {
    scene
        .objects
        .push(Object::Sphere(Sphere::new(center, radius, material)));
}

fn chrome_spheres() -> Scene {
    let sky = Sky::gradient(rgb(0.72, 0.62, 0.50), rgb(0.055, 0.13, 0.23))
        .with_sun(
            Vec3::new(-0.7, 0.35, -1.0),
            rgb(1.6, 1.15, 0.72),
            2.0,
            false,
        )
        .with_panel(
            Vec3::new(-0.62, 0.85, 0.85),
            0.56,
            0.22,
            rgb(2.6, 2.1, 1.65),
        )
        .with_panel(Vec3::new(0.85, 0.52, 0.30), 0.12, 0.55, rgb(1.6, 2.1, 2.8));
    let mut scene = stage(sky, rgb(0.16, 0.19, 0.24), 0.025);
    floor(
        &mut scene,
        1.06,
        Pattern::Checker,
        Material::new(rgb(0.67, 0.69, 0.66), 0.10, 52.0),
        Material::new(rgb(0.032, 0.046, 0.058), 0.16, 58.0),
    );
    orb(
        &mut scene,
        Vec3::new(-0.50, 1.40, -0.35),
        1.40,
        Material::new(rgb(0.68, 0.72, 0.78), 0.93, 150.0),
    );
    orb(
        &mut scene,
        Vec3::new(-2.47, 0.85, 0.98),
        0.85,
        Material::new(rgb(0.77, 0.095, 0.028), 0.20, 95.0).with_fresnel(),
    );
    orb(
        &mut scene,
        Vec3::new(1.76, 1.02, 0.64),
        1.02,
        Material::new(rgb(0.015, 0.15, 0.60), 0.17, 115.0).with_fresnel(),
    );
    orb(
        &mut scene,
        Vec3::new(0.43, 0.40, 1.94),
        0.40,
        Material::new(rgb(0.93, 0.47, 0.065), 0.32, 92.0),
    );
    scene.lights = vec![
        Light::disk(Vec3::new(-3.8, 6.4, 3.3), rgb(72.0, 52.0, 38.0), 1.15, 8),
        Light::disk(Vec3::new(4.6, 4.7, -1.9), rgb(20.0, 39.0, 72.0), 0.85, 6),
    ];
    scene
}

fn neon_orbit() -> Scene {
    let sky = Sky::gradient(rgb(0.35, 0.032, 0.21), rgb(0.006, 0.008, 0.085))
        .with_sun(
            Vec3::new(0.36, 0.092, -1.0),
            rgb(2.8, 0.68, 0.10),
            4.2,
            true,
        )
        .with_panel(Vec3::new(-0.85, 0.48, 0.4), 0.11, 0.52, rgb(0.01, 1.3, 1.7))
        .with_panel(
            Vec3::new(0.93, 0.40, 0.1),
            0.12,
            0.48,
            rgb(1.65, 0.01, 0.45),
        );
    let mut scene = stage(sky, rgb(0.10, 0.10, 0.21), 0.021);
    floor(
        &mut scene,
        1.22,
        Pattern::Rings { line_width: 0.028 },
        Material::new(rgb(0.025, 0.014, 0.058), 0.34, 72.0),
        Material::new(rgb(0.12, 0.023, 0.16), 0.23, 64.0).with_emission(rgb(0.24, 0.015, 0.22)),
    );
    let cyan =
        Material::new(rgb(0.005, 0.58, 0.70), 0.12, 96.0).with_emission(rgb(0.0, 0.082, 0.12));
    let rose =
        Material::new(rgb(0.74, 0.012, 0.29), 0.14, 100.0).with_emission(rgb(0.13, 0.001, 0.04));
    let amber =
        Material::new(rgb(0.95, 0.34, 0.016), 0.13, 84.0).with_emission(rgb(0.19, 0.050, 0.002));
    let core = Vec3::new(0.0, 1.26, -0.20);
    orb(
        &mut scene,
        core,
        1.22,
        Material::new(rgb(0.021, 0.017, 0.04), 0.82, 150.0),
    );
    for (center, radius, finish) in [
        (Vec3::new(-2.03, 1.10, 0.62), 0.68, cyan),
        (Vec3::new(2.05, 0.92, 0.56), 0.67, rose),
        (Vec3::new(1.18, 2.42, -1.60), 0.42, amber),
        (Vec3::new(-1.54, 2.21, -1.40), 0.30, rose),
        (Vec3::new(0.47, 0.47, 1.82), 0.32, amber),
    ] {
        scene
            .objects
            .push(Object::orbiting(Sphere::new(center, radius, finish), core));
    }
    scene.lights = vec![
        Light::disk(Vec3::new(-3.4, 3.4, 2.6), rgb(1.2, 25.0, 37.0), 0.62, 5),
        Light::disk(Vec3::new(3.2, 3.0, 1.7), rgb(35.0, 1.0, 10.0), 0.55, 5),
        Light::point(Vec3::new(0.8, 4.0, -2.8), rgb(21.0, 7.0, 2.0)),
    ];
    scene
}

fn glass_rings() -> Scene {
    let sky = Sky::gradient(rgb(0.62, 0.84, 0.76), rgb(0.06, 0.27, 0.34))
        .with_sun(Vec3::new(-0.6, 0.5, 1.0), rgb(1.7, 1.5, 1.19), 3.0, false)
        .with_panel(Vec3::new(-0.8, 0.9, 0.4), 0.62, 0.19, rgb(2.0, 2.5, 2.5))
        .with_panel(Vec3::new(0.65, 0.4, 0.8), 0.14, 0.48, rgb(2.0, 1.6, 1.2));
    let mut scene = stage(sky, rgb(0.20, 0.26, 0.25), 0.024);
    let porcelain = Material::new(rgb(0.18, 0.29, 0.28), 0.20, 72.0);
    floor(
        &mut scene,
        1.42,
        Pattern::Rings { line_width: 0.018 },
        porcelain,
        Material::new(rgb(0.28, 0.39, 0.35), 0.31, 85.0),
    );
    let gold = Material::new(rgb(0.98, 0.43, 0.045), 0.32, 128.0).with_fresnel();
    orb(&mut scene, Vec3::new(0.0, 1.0, 0.0), 1.0, gold);
    let jade = Material::new(rgb(0.024, 0.40, 0.34), 0.28, 150.0).with_fresnel();
    let opal = Material::new(rgb(0.24, 0.69, 0.71), 0.24, 135.0).with_fresnel();
    for (count, radius, bead, phase) in [(8, 1.76, 0.39, 0.18), (14, 2.83, 0.28, 0.0)] {
        for i in 0..count {
            let (s, c) = (TAU * i as f64 / count as f64 + phase).sin_cos();
            let material = if i % 2 == 0 { jade } else { opal };
            orb(
                &mut scene,
                Vec3::new(radius * s, bead, radius * c),
                bead,
                material,
            );
        }
    }
    scene.lights = vec![
        Light::disk(Vec3::new(-3.5, 6.8, 2.4), rgb(59.0, 62.0, 59.0), 1.25, 8),
        Light::disk(Vec3::new(3.4, 4.0, -2.6), rgb(42.0, 34.0, 21.0), 0.8, 5),
    ];
    scene
}

fn sunset_grid() -> Scene {
    let sun = Vec3::new(-0.33, 0.12, -1.0).normalized();
    let sky = Sky::gradient(rgb(0.96, 0.23, 0.074), rgb(0.14, 0.041, 0.21)).with_sun(
        sun,
        rgb(4.5, 1.8, 0.48),
        3.9,
        false,
    );
    let mut scene = stage(sky, rgb(0.22, 0.13, 0.22), 0.027);
    floor(
        &mut scene,
        1.0,
        Pattern::Grid { line_width: 0.038 },
        Material::new(rgb(0.27, 0.13, 0.16), 0.13, 42.0),
        Material::new(rgb(0.85, 0.36, 0.14), 0.08, 52.0).with_emission(rgb(0.24, 0.040, 0.015)),
    );
    let bronze = Material::new(rgb(0.74, 0.32, 0.086), 0.42, 100.0).with_fresnel();
    let steel = Material::new(rgb(0.16, 0.115, 0.24), 0.64, 130.0).with_fresnel();
    for (x, z, radius, finish) in [
        (2.10, -0.30, 1.34, steel),
        (-1.74, -2.5, 1.04, bronze),
        (0.66, 1.15, 0.40, bronze),
        (2.25, -5.10, 0.94, bronze),
        (-2.2, -8.3, 0.80, steel),
        (2.40, -11.5, 0.72, steel),
        (-2.1, -15.0, 0.58, bronze),
        (2.3, -18.0, 0.52, bronze),
    ] {
        orb(&mut scene, Vec3::new(x, radius, z), radius, finish);
    }
    scene.lights = vec![
        Light::disk(sun * 52.0, rgb(10500.0, 4550.0, 1630.0), 0.78, 8),
        Light::disk(Vec3::new(1.6, 5.6, 4.6), rgb(7.0, 6.0, 14.0), 1.0, 4),
    ];
    scene
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::render;
    use std::collections::HashSet;

    #[test]
    fn neon_satellites_orbit_and_return_to_the_gallery_view() {
        let preset = find("neon-orbit").unwrap();
        let camera = preset.camera(2.0, 0.0);
        let mut scene = preset.scene();
        let still = render(&scene, &camera, 32, 16, 1);
        scene.set_orbit_angle(90.0);
        assert_ne!(still, render(&scene, &camera, 32, 16, 1));
        scene.set_orbit_angle(0.0);
        assert_eq!(still, render(&scene, &camera, 32, 16, 1));
    }

    #[test]
    fn all_four_presets_render_distinct_nonuniform_frames() {
        let mut frames = HashSet::new();
        for name in ["chrome-spheres", "neon-orbit", "glass-rings", "sunset-grid"] {
            let preset = find(name).unwrap();
            let image = render(&preset.scene(), &preset.camera(2.0, 0.0), 32, 16, 1);
            assert!(
                image.pixels().iter().collect::<HashSet<_>>().len() > 50,
                "{name}"
            );
            assert!(frames.insert(image.pixels().to_vec()), "{name}");
        }
        assert_eq!(PRESETS.len(), 4);
        assert!(find("missing").is_none());
    }
}
