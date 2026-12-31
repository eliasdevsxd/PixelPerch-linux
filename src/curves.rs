//! Pure geometry for the animated seek wave and smoothed curves.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// Points of a sine wave from `x0` to `x1` around `cy`, shifted by `phase`
/// (radians) so it can travel. Eases to zero over `taper` logical pixels.
pub fn wave_points(
    x0: f32,
    x1: f32,
    cy: f32,
    amp: f32,
    wavelength: f32,
    phase: f32,
    taper: f32,
) -> Vec<Point> {
    const STEP: f32 = 1.5;
    if x1 <= x0 {
        return Vec::new();
    }
    let n = ((x1 - x0) / STEP).ceil() as usize;
    let k = std::f32::consts::TAU / wavelength.max(1.0);
    (0..=n)
        .map(|i| {
            let x = (x0 + i as f32 * STEP).min(x1);
            let t = ((x1 - x) / taper.max(f32::EPSILON)).clamp(0.0, 1.0);
            let ease = t * t * (3.0 - 2.0 * t);
            let y = if amp == 0.0 {
                cy
            } else {
                cy - amp * ease * ((x - x0) * k - phase).sin()
            };
            Point { x, y }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_meets_centre_line_at_end() {
        let pts = wave_points(0.0, 100.0, 10.0, 3.0, 20.0, 1.2, 8.0);
        let last = pts.last().unwrap();
        assert_eq!(last.x, 100.0);
        assert!((last.y - 10.0).abs() < 1e-3);
    }
}
