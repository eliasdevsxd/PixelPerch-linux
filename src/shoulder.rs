//! Curved "shoulders" where a hanging notch meets the top screen edge.

use std::f32::consts::FRAC_PI_2;

use crate::curves::Point;

/// Generates a closed polygon for a `s`×`s` concave shoulder at the top edge.
pub fn shoulder_points(s: f32, left: bool) -> Vec<Point> {
    const ARC_STEPS: usize = 24;
    let mirror = |x: f32| if left { x } else { s - x };
    let mut pts = Vec::with_capacity(ARC_STEPS + 3);
    pts.push(Point { x: mirror(0.0), y: 0.0 });
    pts.push(Point { x: mirror(s), y: 0.0 });
    pts.push(Point { x: mirror(s), y: s });
    for i in 1..ARC_STEPS {
        let t = -FRAC_PI_2 * i as f32 / ARC_STEPS as f32;
        pts.push(Point {
            x: mirror(s * t.cos()),
            y: s + s * t.sin(),
        });
    }
    pts
}
