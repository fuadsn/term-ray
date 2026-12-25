use crate::{ray::Ray, vec3::Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    eye: Vec3,
    forward: Vec3,
    horizontal: Vec3,
    vertical: Vec3,
}

impl Camera {
    pub fn look_at(eye: Vec3, target: Vec3, up: Vec3, vfov_degrees: f64, aspect: f64) -> Self {
        assert!(eye != target && aspect > 0.0);
        assert!(vfov_degrees > 0.0 && vfov_degrees < 180.0);
        let forward = (target - eye).normalized();
        let mut right = forward.cross(up);
        if right.length() < 1e-10 {
            right = forward.tangent_axes().0;
        }
        let right = right.normalized();
        let half_height = (vfov_degrees.to_radians() * 0.5).tan();
        Self {
            eye,
            forward,
            horizontal: right * (half_height * aspect),
            vertical: right.cross(forward) * half_height,
        }
    }

    /// Image coordinates run from the top left (0, 0) to the bottom right (1, 1).
    pub fn ray(&self, u: f64, v: f64) -> Ray {
        Ray::new(
            self.eye,
            self.forward + self.horizontal * (2.0 * u - 1.0) + self.vertical * (1.0 - 2.0 * v),
        )
    }
}

/// Azimuth zero lies on the positive Z axis. Height is relative to the target.
pub fn orbit_position(target: Vec3, radius: f64, height: f64, azimuth_degrees: f64) -> Vec3 {
    let (sin, cos) = azimuth_degrees.to_radians().sin_cos();
    target + Vec3::new(radius * sin, height, radius * cos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_looks_at_target_with_the_requested_fov() {
        let eye = orbit_position(Vec3::ZERO, 5.0, 0.0, 90.0);
        assert!((eye - Vec3::new(5.0, 0.0, 0.0)).length() < 1e-12);
        let camera = Camera::look_at(eye, Vec3::ZERO, Vec3::UP, 90.0, 2.0);
        let center = camera.ray(0.5, 0.5);
        assert!((center.at(5.0) - Vec3::ZERO).length() < 1e-12);
        assert!((camera.ray(0.5, 0.0).direction.y - 0.5_f64.sqrt()).abs() < 1e-12);
        assert!(camera.ray(1.0, 0.5).direction.z < -0.8);
    }
}
