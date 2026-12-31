//! Damped spring physics for smooth island morphing.

/// Slightly under-damped spring matching PixelPerch's tactile bounce.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    /// Angular frequency (rad/s). Higher = snappier.
    pub omega: f32,
    /// Damping ratio (0.82 = subtle overshoot, 1.0 = critically damped).
    pub damping: f32,
}

impl Spring {
    pub fn new(initial: f32, omega: f32, damping: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            omega,
            damping,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    #[allow(dead_code)]
    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.1 && self.velocity.abs() < 0.5
    }

    /// Advances the spring by `dt` seconds. Returns `true` if still moving.
    pub fn step(&mut self, dt: f32, pace: f32) -> bool {
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let dt = (dt / pace.max(0.25)).min(0.05);
        // Sub-step for numerical stability across frame drops.
        let steps = 4;
        let h = dt / steps as f32;
        let k = self.omega * self.omega;
        let c = 2.0 * self.damping * self.omega;
        for _ in 0..steps {
            let disp = self.value - self.target;
            let accel = -k * disp - c * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_converges_to_target() {
        let mut s = Spring::new(200.0, 22.0, 0.82);
        s.set_target(560.0);
        for _ in 0..240 {
            s.step(1.0 / 60.0, 1.0);
        }
        assert!((s.value - 560.0).abs() < 0.2);
    }
}
