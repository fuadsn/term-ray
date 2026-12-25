use crate::{
    ray::Ray,
    scene::{Hit, Scene},
    vec3::Vec3,
};

const BIAS: f64 = 1e-5;

/// Returns linear RGB radiance. At the bounce limit a mirror sees the environment.
pub fn trace(scene: &Scene, ray: Ray, bounces: u8) -> Vec3 {
    let Some(hit) = scene.intersect(ray, BIAS, f64::INFINITY) else {
        return scene.sky.sample(ray.direction);
    };
    let origin = hit.point + hit.normal * BIAS;
    let reflectivity = hit.material.reflectance(-ray.direction.dot(hit.normal));
    let local = if reflectivity < 1.0 {
        illuminate(scene, ray, hit, origin)
    } else {
        Vec3::ZERO
    };
    let surface = if reflectivity > 0.0 {
        let mirror = Ray::new(origin, ray.direction.reflect(hit.normal));
        let reflected = if bounces == 0 {
            scene.sky.sample(mirror.direction)
        } else {
            trace(scene, mirror, bounces - 1)
        };
        local.lerp(reflected, reflectivity)
    } else {
        local
    };
    let radiance = surface + hit.material.emission;
    if scene.haze > 0.0 {
        let transmission = (-(scene.haze * hit.distance).powi(2)).exp();
        return scene.sky.horizon.lerp(radiance, transmission);
    }
    radiance
}

fn illuminate(scene: &Scene, ray: Ray, hit: Hit, origin: Vec3) -> Vec3 {
    let material = hit.material;
    let mut color = scene.ambient * material.albedo;
    for light in &scene.lights {
        let axis = (light.position - origin).normalized();
        let (u, v) = axis.tangent_axes();
        let mut sum = Vec3::ZERO;
        for &(x, y) in &light.samples {
            let to_light = light.position + u * x + v * y - origin;
            let distance = to_light.length();
            if distance <= BIAS {
                continue;
            }
            let direction = to_light / distance;
            let cosine = hit.normal.dot(direction);
            let shadow = Ray { origin, direction };
            if cosine <= 0.0 || scene.occluded(shadow, BIAS, distance - BIAS) {
                continue;
            }
            let halfway = (direction - ray.direction).normalized();
            let lobe = hit.normal.dot(halfway).max(0.0).powf(material.shininess);
            let specular = lobe * 0.16 * (material.shininess + 8.0) / 8.0;
            sum += (material.albedo + Vec3::ONE * specular) * (cosine / (distance * distance));
        }
        color += sum * light.intensity / light.samples.len() as f64;
    }
    color
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Light, Material, Object, Plane, Sphere};

    fn floor_scene(material: Material) -> Scene {
        let mut scene = Scene::new(Vec3::new(0.0, 0.0, 1.0));
        scene.objects.push(Object::Plane(Plane::checkerboard(
            Vec3::ZERO,
            Vec3::UP,
            1.0,
            material,
            material,
        )));
        scene
    }

    #[test]
    fn reflectivity_partitions_local_and_reflected_energy() {
        let red = Vec3::new(1.0, 0.0, 0.0);
        for (input, weight) in [
            (-0.5, 0.0),
            (0.25, 0.25),
            (1.0, 1.0),
            (1.8, 1.0),
            (f64::NAN, 0.0),
        ] {
            let mut scene = floor_scene(Material::new(red, input, 32.0));
            scene.ambient = Vec3::ONE;
            let ray = Ray::new(Vec3::UP, -Vec3::UP);
            assert_eq!(trace(&scene, ray, 3), Vec3::new(1.0 - weight, 0.0, weight));
        }
    }

    #[test]
    fn mirror_stops_at_bounce_limit() {
        let mut scene = floor_scene(Material::new(Vec3::ONE, 1.0, 64.0));
        let green = Vec3::new(0.0, 1.0, 0.0);
        scene.ambient = Vec3::ONE;
        scene.objects.push(Object::Sphere(Sphere::new(
            Vec3::UP * 3.0,
            0.5,
            Material::new(green, 0.0, 16.0),
        )));
        let down = Ray::new(Vec3::UP, -Vec3::UP);
        assert_eq!(trace(&scene, down, 0), scene.sky.sample(Vec3::UP));
        assert_eq!(trace(&scene, down, 1), green);
    }

    #[test]
    fn shadow_rays_end_at_the_light_and_disk_lights_make_penumbrae() {
        let material = Material::new(Vec3::ONE, 0.0, 8.0);
        let mut scene = floor_scene(material);
        scene.ambient = Vec3::ZERO;
        let light = Vec3::new(0.0, 4.0, 0.0);
        scene.lights.push(Light::point(light, Vec3::ONE * 16.0));
        let ray = Ray::new(Vec3::new(2.0, 2.0, 0.0), Vec3::new(-1.0, -1.0, 0.0));
        let clear = trace(&scene, ray, 0).x;
        assert!(clear > 0.9);
        scene
            .objects
            .push(Object::Sphere(Sphere::new(Vec3::UP * 6.0, 0.4, material)));
        assert_eq!(trace(&scene, ray, 0).x, clear);
        scene
            .objects
            .push(Object::Sphere(Sphere::new(Vec3::UP * 2.0, 0.4, material)));
        assert_eq!(trace(&scene, ray, 0), Vec3::ZERO);
        scene.lights[0] = Light::disk(light, Vec3::ONE * 16.0, 1.5, 24);
        let penumbra = trace(&scene, ray, 0).x;
        assert!(penumbra > 0.0 && penumbra < clear);
    }
}
