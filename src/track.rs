//! The looping circuit: a closed spline sampled into evenly spaced points.
use bevy::prelude::*;

/// Original layout (x, z) in metres. Start/finish is the first point, heading +X.
const CONTROL: [(f32, f32); 13] = [
    (0.0, 0.0),
    (300.0, -40.0),
    (600.0, -200.0),
    (780.0, -520.0),
    (700.0, -880.0),
    (420.0, -1100.0),
    (80.0, -1000.0),
    (-150.0, -780.0),
    (-420.0, -860.0),
    (-700.0, -700.0),
    (-780.0, -380.0),
    (-600.0, -80.0),
    (-300.0, 60.0),
];

#[derive(Resource)]
pub struct Track {
    pub pts: Vec<Vec2>,
    pub length: f32,
    pub spacing: f32,
}

pub struct Hit {
    /// Distance along the track (0..length).
    pub s: f32,
    /// Signed distance from the centre line (positive = right of travel direction).
    pub lateral: f32,
    pub closest: Vec2,
    pub tangent: Vec2,
}

/// Right-hand side of a travel direction on the XZ plane.
pub fn right(t: Vec2) -> Vec2 {
    Vec2::new(-t.y, t.x)
}

/// Yaw that makes a car's forward (-Z) point along `t`.
pub fn yaw_of(t: Vec2) -> f32 {
    (-t.x).atan2(-t.y)
}

fn catmull(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, t: f32) -> Vec2 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

impl Track {
    pub fn build() -> Self {
        let n = CONTROL.len();
        let c = |i: usize| {
            let (x, z) = CONTROL[i % n];
            Vec2::new(x, z)
        };
        let mut dense = Vec::new();
        for i in 0..n {
            let (p0, p1, p2, p3) = (c(i + n - 1), c(i), c(i + 1), c(i + 2));
            for k in 0..60 {
                dense.push(catmull(p0, p1, p2, p3, k as f32 / 60.0));
            }
        }
        let m = dense.len();
        let mut cum = vec![0.0_f32; m + 1];
        for i in 0..m {
            cum[i + 1] = cum[i] + dense[i].distance(dense[(i + 1) % m]);
        }
        let total = cum[m];
        let count = ((total / 8.0).round() as usize).max(8);
        let spacing = total / count as f32;

        let mut pts = Vec::with_capacity(count);
        let mut j = 0;
        for i in 0..count {
            let target = i as f32 * spacing;
            while j < m && cum[j + 1] < target {
                j += 1;
            }
            let seg = cum[j + 1] - cum[j];
            let t = if seg > 0.0 { (target - cum[j]) / seg } else { 0.0 };
            pts.push(dense[j % m].lerp(dense[(j + 1) % m], t));
        }
        Track {
            pts,
            length: total,
            spacing,
        }
    }

    /// Position and unit tangent at distance `s` (wraps around the loop).
    pub fn at(&self, s: f32) -> (Vec2, Vec2) {
        let n = self.pts.len();
        let f = s.rem_euclid(self.length) / self.spacing;
        let i = f.floor() as usize % n;
        let t = f - f.floor();
        let a = self.pts[i];
        let b = self.pts[(i + 1) % n];
        (a.lerp(b, t), (b - a).normalize_or_zero())
    }

    /// Closest point on the centre line to `p`.
    pub fn nearest(&self, p: Vec2) -> Hit {
        let n = self.pts.len();
        let mut best_d = f32::MAX;
        let mut best = Hit {
            s: 0.0,
            lateral: 0.0,
            closest: self.pts[0],
            tangent: Vec2::X,
        };
        for i in 0..n {
            let a = self.pts[i];
            let b = self.pts[(i + 1) % n];
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let c = a + ab * t;
            let d = p.distance_squared(c);
            if d < best_d {
                best_d = d;
                let tan = ab.normalize_or_zero();
                let off = p - c;
                best = Hit {
                    s: (i as f32 + t) * self.spacing,
                    lateral: off.dot(right(tan)),
                    closest: c,
                    tangent: tan,
                };
            }
        }
        best
    }
}

/// Start/finish line, facing down the road.
pub fn start_transform(track: &Track) -> Transform {
    let (p, t) = track.at(0.0);
    Transform::from_xyz(p.x, 0.6, p.y).with_rotation(Quat::from_rotation_y(yaw_of(t)))
}
