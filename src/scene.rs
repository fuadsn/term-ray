use crate::{ray::Ray, sky::Sky, vec3::Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub albedo: Vec3,
    pub shininess: f64,
    pub emission: Vec3,
    reflectivity: f64,
    fresnel: bool,
}

impl Material {
    pub fn new(albedo: Vec3, reflectivity: f64, shininess: f64) -> Self {
        let reflectivity = if reflectivity.is_nan() {
            0.0
        } else {
            reflectivity.clamp(0.0, 1.0)
        };
        Self {
            albedo,
            reflectivity,
            shininess: shininess.max(1.0),
            emission: Vec3::ZERO,
            fresnel: false,
        }
    }

    pub fn reflectivity(self) -> f64 {
        self.reflectivity
    }

    pub fn with_emission(mut self, color: Vec3) -> Self {
        self.emission = color;
        self
    }

    pub fn with_fresnel(mut self) -> Self {
        self.fresnel = true;
        self
    }

    pub fn reflectance(self, view_cosine: f64) -> f64 {
        if self.fresnel {
            self.reflectivity
                + (1.0 - self.reflectivity) * (1.0 - view_cosine.clamp(0.0, 1.0)).powi(5)
        } else {
            self.reflectivity
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub distance: f64,
    pub point: Vec3,
    /// Faces the incident ray, including when the ray starts inside a sphere.
    pub normal: Vec3,
    pub material: Material,
}

impl Hit {
    fn new(ray: Ray, distance: f64, outward: Vec3, material: Material) -> Self {
        let normal = if ray.direction.dot(outward) > 0.0 {
            -outward
        } else {
            outward
        };
        Self {
            distance,
            point: ray.at(distance),
            normal,
            material,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sphere {
    pub center: Vec3,
    pub radius: f64,
    pub material: Material,
}

impl Sphere {
    pub fn new(center: Vec3, radius: f64, material: Material) -> Self {
        assert!(radius > 0.0);
        Self {
            center,
            radius,
            material,
        }
    }

    pub fn intersect(&self, ray: Ray, min: f64, max: f64) -> Option<Hit> {
        let oc = ray.origin - self.center;
        let a = ray.direction.dot(ray.direction);
        let half_b = oc.dot(ray.direction);
        let c = oc.dot(oc) - self.radius * self.radius;
        let discriminant = half_b * half_b - a * c;
        if discriminant < 0.0 || a == 0.0 {
            return None;
        }
        let root = discriminant.sqrt();
        for distance in [(-half_b - root) / a, (-half_b + root) / a] {
            if (min..=max).contains(&distance) {
                let outward = (ray.at(distance) - self.center) / self.radius;
                return Some(Hit::new(ray, distance, outward, self.material));
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Pattern {
    Checker,
    Grid { line_width: f64 },
    Rings { line_width: f64 },
}

impl Pattern {
    fn tile(self, u: f64, v: f64) -> usize {
        // Distance to the nearest line, expressed as a fraction of the tile size.
        let edge = |t: f64| (t - t.round()).abs();
        match self {
            Self::Checker => (u.floor() + v.floor()).rem_euclid(2.0) as usize,
            Self::Grid { line_width } => usize::from(edge(u).min(edge(v)) < line_width * 0.5),
            Self::Rings { line_width } => {
                usize::from(edge((u * u + v * v).sqrt()) < line_width * 0.5)
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Plane {
    point: Vec3,
    normal: Vec3,
    u: Vec3,
    v: Vec3,
    cell_size: f64,
    tiles: [Material; 2],
    pattern: Pattern,
}

impl Plane {
    pub fn checkerboard(
        point: Vec3,
        normal: Vec3,
        cell_size: f64,
        even: Material,
        odd: Material,
    ) -> Self {
        Self::new(point, normal, cell_size, Pattern::Checker, [even, odd])
    }

    pub fn new(
        point: Vec3,
        normal: Vec3,
        cell_size: f64,
        pattern: Pattern,
        tiles: [Material; 2],
    ) -> Self {
        assert!(cell_size > 0.0 && normal.length() > 0.0);
        let normal = normal.normalized();
        let (u, v) = normal.tangent_axes();
        Self {
            point,
            normal,
            u,
            v,
            cell_size,
            tiles,
            pattern,
        }
    }

    pub fn intersect(&self, ray: Ray, min: f64, max: f64) -> Option<Hit> {
        let denominator = self.normal.dot(ray.direction);
        if denominator.abs() < 1e-10 {
            return None;
        }
        let distance = self.normal.dot(self.point - ray.origin) / denominator;
        if !(min..=max).contains(&distance) {
            return None;
        }
        let p = (ray.at(distance) - self.point) / self.cell_size;
        let tile = self.pattern.tile(p.dot(self.u), p.dot(self.v));
        Some(Hit::new(ray, distance, self.normal, self.tiles[tile]))
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Object {
    Sphere(Sphere),
    OrbitingSphere {
        sphere: Sphere,
        pivot: Vec3,
        offset: Vec3,
    },
    Plane(Plane),
}

impl Object {
    pub fn orbiting(sphere: Sphere, pivot: Vec3) -> Self {
        Self::OrbitingSphere {
            sphere,
            pivot,
            offset: sphere.center - pivot,
        }
    }

    fn intersect(&self, ray: Ray, min: f64, max: f64) -> Option<Hit> {
        match self {
            Self::Sphere(sphere) | Self::OrbitingSphere { sphere, .. } => {
                sphere.intersect(ray, min, max)
            }
            Self::Plane(plane) => plane.intersect(ray, min, max),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Light {
    pub position: Vec3,
    /// RGB radiant intensity. Irradiance falls off with squared distance.
    pub intensity: Vec3,
    pub(crate) samples: Vec<(f64, f64)>,
}

impl Light {
    pub fn point(position: Vec3, intensity: Vec3) -> Self {
        Self {
            position,
            intensity,
            samples: vec![(0.0, 0.0)],
        }
    }

    /// A disk facing the shaded point, sampled on a deterministic golden-angle spiral.
    pub fn disk(position: Vec3, intensity: Vec3, radius: f64, samples: usize) -> Self {
        assert!(radius >= 0.0 && samples > 0);
        if samples == 1 || radius == 0.0 {
            return Self::point(position, intensity);
        }
        let golden_angle = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
        let samples = (0..samples)
            .map(|i| {
                let r = radius * ((i as f64 + 0.5) / samples as f64).sqrt();
                let (sin, cos) = (i as f64 * golden_angle).sin_cos();
                (r * cos, r * sin)
            })
            .collect();
        Self {
            position,
            intensity,
            samples,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Scene {
    pub objects: Vec<Object>,
    pub lights: Vec<Light>,
    pub ambient: Vec3,
    pub sky: Sky,
    pub haze: f64,
}

impl Scene {
    pub fn new(background: Vec3) -> Self {
        Self {
            objects: Vec::new(),
            lights: Vec::new(),
            ambient: Vec3::ONE * 0.08,
            sky: Sky::gradient(background, background),
            haze: 0.0,
        }
    }

    pub fn intersect(&self, ray: Ray, min: f64, max: f64) -> Option<Hit> {
        let mut closest = max;
        let mut hit = None;
        for object in &self.objects {
            if let Some(candidate) = object.intersect(ray, min, closest) {
                closest = candidate.distance;
                hit = Some(candidate);
            }
        }
        hit
    }

    pub fn occluded(&self, ray: Ray, min: f64, max: f64) -> bool {
        self.objects
            .iter()
            .any(|object| object.intersect(ray, min, max).is_some())
    }

    /// Place satellites from their initial offsets so repeated orbits accumulate no drift.
    pub fn set_orbit_angle(&mut self, degrees: f64) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        for object in &mut self.objects {
            if let Object::OrbitingSphere {
                sphere,
                pivot,
                offset,
            } = object
            {
                sphere.center = *pivot
                    + Vec3::new(
                        cos * offset.x + sin * offset.z,
                        offset.y,
                        cos * offset.z - sin * offset.x,
                    );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresnel_weights_rise_towards_grazing_angles() {
        let m = Material::new(Vec3::ONE, 0.12, 80.0).with_fresnel();
        assert_eq!(m.reflectance(1.0), 0.12);
        assert_eq!(m.reflectance(0.0), 1.0);
        assert!(m.reflectance(0.2) > m.reflectance(0.8));
    }

    fn unit_sphere() -> Sphere {
        Sphere::new(Vec3::ZERO, 1.0, Material::new(Vec3::ONE, 0.0, 16.0))
    }

    #[test]
    fn sphere_hit_and_miss() {
        let forward = Vec3::new(0.0, 0.0, -1.0);
        let ray = Ray::new(Vec3::new(0.0, 0.0, 3.0), forward);
        let sphere = unit_sphere();
        let hit = sphere.intersect(ray, 0.0, 100.0).unwrap();
        assert_eq!(hit.distance, 2.0);
        assert_eq!(hit.normal, -forward);
        assert!(sphere.intersect(ray, 0.0, 1.9).is_none());
        let miss = Ray::new(Vec3::new(2.0, 0.0, 3.0), forward);
        assert!(sphere.intersect(miss, 0.0, 100.0).is_none());
    }

    #[test]
    fn tangent_and_inside_roots() {
        let sphere = unit_sphere();
        let tangent = Ray::new(Vec3::new(1.0, 0.0, 3.0), Vec3::new(0.0, 0.0, -1.0));
        assert_eq!(sphere.intersect(tangent, 0.0, 10.0).unwrap().distance, 3.0);
        let inside = Ray::new(Vec3::ZERO, Vec3::UP);
        let exit = sphere.intersect(inside, 0.0, 10.0).unwrap();
        assert_eq!(exit.distance, 1.0);
        assert_eq!(exit.normal, -Vec3::UP);
    }

    #[test]
    fn plane_hit_parallel_miss_and_negative_checker_coordinates() {
        let light = Material::new(Vec3::ONE, 0.0, 8.0);
        let dark = Material::new(Vec3::ZERO, 0.0, 8.0);
        let plane = Plane::checkerboard(Vec3::ZERO, Vec3::UP, 1.0, light, dark);
        for (x, expected) in [(0.5, light), (-0.5, dark), (-1.5, light)] {
            let ray = Ray::new(Vec3::new(x, 1.5, 0.5), -Vec3::UP);
            let hit = plane.intersect(ray, 0.0, 5.0).unwrap();
            assert_eq!(hit.distance, 1.5);
            assert_eq!(hit.material.albedo, expected.albedo);
            assert!(plane
                .intersect(Ray::new(ray.origin, Vec3::UP), 0.0, 5.0)
                .is_none());
        }
        let parallel = Ray::new(Vec3::UP, Vec3::new(1.0, 0.0, 0.0));
        assert!(plane.intersect(parallel, 0.0, 5.0).is_none());
    }
}
