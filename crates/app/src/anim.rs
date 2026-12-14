//! Window-frame animation for the Notes board. Rune animates `WindowHandle::resize` on macOS only
//! (Windows resizes at once), so the coordinator steps the frame itself on a spring. Position and
//! size share one spring, so the move and the shrink start, travel and land together.

use std::time::{Duration, Instant};

/// The board's spring: mass 0.4, stiffness 320, damping 20 (damping ratio about 0.88, so it
/// lands with a hint of overshoot and settles in roughly a third of a second).
pub const MASS: f32 = 0.4;
pub const STIFFNESS: f32 = 320.0;
pub const DAMPING: f32 = 20.0;
/// About 60 steps a second.
pub const STEP: Duration = Duration::from_millis(16);
/// Settled once every channel is within half a point of its target and slower than 2 points a second.
const REST_DISTANCE: f32 = 0.5;
const REST_SPEED: f32 = 2.0;
/// Integration step inside one frame.
const SUBSTEP: f32 = 0.001;

/// `[x, y, width, height]` in logical points; x and y are the frame's top-left.
pub type Frame = [f32; 4];

/// One running frame spring. Retargeting keeps position and velocity, so a new target
/// mid-flight carries on smoothly.
#[derive(Clone, Copy, Debug)]
pub struct FrameSpring {
    pub pos: Frame,
    pub vel: Frame,
    pub to: Frame,
    pub last: Instant,
    /// Put the normal 320 x 220 minimum back when it settles (after an unpin).
    pub restore_limits: bool,
}

impl FrameSpring {
    pub fn new(from: Frame, to: Frame, now: Instant, restore_limits: bool) -> Self {
        FrameSpring { pos: from, vel: [0.0; 4], to, last: now, restore_limits }
    }

    /// Advances to `now`; returns the frame and whether it has settled (then exactly `to`).
    pub fn step(&mut self, now: Instant) -> (Frame, bool) {
        let mut dt = now.saturating_duration_since(self.last).as_secs_f32().min(0.1);
        self.last = now;
        while dt > 0.0 {
            let h = dt.min(SUBSTEP);
            dt -= h;
            for i in 0..4 {
                let force = -STIFFNESS * (self.pos[i] - self.to[i]) - DAMPING * self.vel[i];
                self.vel[i] += force / MASS * h;
                self.pos[i] += self.vel[i] * h;
            }
        }
        let settled = (0..4).all(|i| (self.pos[i] - self.to[i]).abs() < REST_DISTANCE && self.vel[i].abs() < REST_SPEED);
        if settled {
            self.pos = self.to;
            self.vel = [0.0; 4];
            return (self.to, true);
        }
        (self.pos, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_and_shrink_land_together_with_a_little_overshoot() {
        let t0 = Instant::now();
        let to = [24.0, 24.0, 240.0, 160.0];
        let mut s = FrameSpring::new([500.0, 300.0, 460.0, 520.0], to, t0, false);
        let mut min_w = f32::MAX;
        let mut settled_at = None;
        for i in 1..=120 {
            let (f, done) = s.step(t0 + STEP * i);
            min_w = min_w.min(f[2]);
            // Every channel covers the same share of its distance at the same moment.
            let share = |k: usize, from: f32| (from - f[k]) / (from - to[k]);
            assert!((share(0, 500.0) - share(2, 460.0)).abs() < 1e-3);
            if done {
                settled_at = Some(i);
                assert_eq!(f, to);
                break;
            }
        }
        let frames = settled_at.expect("settles within two seconds");
        assert!(frames < 60, "settles in under a second, took {frames} frames");
        assert!(min_w < 240.0 && min_w > 230.0, "overshoots slightly: {min_w}");
    }
}
