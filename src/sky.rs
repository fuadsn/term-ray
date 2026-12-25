use crate::vec3::Vec3;

#[derive(Clone, Debug)]
struct Sun {
    direction: Vec3,
    radiance: Vec3,
    radius: f64,
    striped: bool,
}

#[derive(Clone, Debug)]
struct Panel {
    direction: Vec3,
    u: Vec3,
    v: Vec3,
    color: Vec3,
}

#[derive(Clone, Debug)]
pub struct Sky {
    pub horizon: Vec3,
    zenith: Vec3,
    sun: Option<Sun>,
    panels: Vec<Panel>,
}

impl Sky {
    pub fn gradient(horizon: Vec3, zenith: Vec3) -> Self {
        Self {
            horizon,
            zenith,
            sun: None,
            panels: Vec::new(),
        }
    }

    pub fn with_sun(
        mut self,
        direction: Vec3,
        color: Vec3,
        radius_degrees: f64,
        striped: bool,
    ) -> Self {
        self.sun = Some(Sun {
            direction: direction.normalized(),
            radiance: color,
            radius: 2.0 * (radius_degrees.to_radians() * 0.5).sin(),
            striped,
        });
        self
    }

    /// A rectangular studio light in the environment, visible in polished surfaces.
    pub fn with_panel(mut self, direction: Vec3, width: f64, height: f64, color: Vec3) -> Self {
        let direction = direction.normalized();
        let (u, v) = direction.tangent_axes();
        self.panels.push(Panel {
            direction,
            u: u / width,
            v: v / height,
            color,
        });
        self
    }

    pub fn sample(&self, direction: Vec3) -> Vec3 {
        let t = 1.0 - (-16.0 * direction.y.max(0.0)).exp();
        let mut color = self.horizon.lerp(self.zenith, t);
        if let Some(sun) = &self.sun {
            let d2 = (2.0 * (1.0 - direction.dot(sun.direction))).max(0.0) / sun.radius.powi(2);
            let mut disk = ((1.05 - d2) * 10.0).clamp(0.0, 1.0);
            let h = (direction.y - sun.direction.y) / sun.radius;
            if sun.striped && h < 0.15 && ((h + 1.0) * 3.8).rem_euclid(1.0) < 0.23 {
                disk = 0.0;
            }
            let glow = 0.22 * (-d2 / 3.0).exp() + 0.08 * (-d2 / 25.0).exp();
            color += sun.radiance * (disk + glow);
        }
        for panel in &self.panels {
            let depth = direction.dot(panel.direction);
            if depth > 0.0 {
                let edge = direction
                    .dot(panel.u)
                    .abs()
                    .max(direction.dot(panel.v).abs())
                    / depth;
                color += panel.color * ((1.0 - edge) * 12.0).clamp(0.0, 1.0);
            }
        }
        color
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glow_is_directional_and_zenith_differs_from_horizon() {
        let east = Vec3::new(1.0, 0.0, 0.0);
        let sky = Sky::gradient(Vec3::ONE * 0.3, Vec3::ZERO).with_sun(east, Vec3::ONE, 3.0, false);
        assert!(sky.sample(east).x > 1.0);
        assert!((sky.sample(-east).x - 0.3).abs() < 1e-10);
        assert!(sky.sample(Vec3::UP).x < 0.01);
    }
}
