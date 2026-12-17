use crate::mirror::Input;
use std::time::{Duration, Instant};

// Slint delivers high-resolution X11 scroll deltas without a finger-up event.
const RELEASE_AFTER: Duration = Duration::from_millis(90);
const THRESHOLD: f32 = 9.0;

#[derive(Default)]
pub struct Swipe {
    last: Option<Instant>,
    pending: [f32; 2],
    axis: Option<usize>,
    point: [f32; 2],
    moved: bool,
}

impl Swipe {
    // Start one drag per scroll gesture. Keep the row under the pointer for
    // horizontal swipes, even if the touchpad reports a little vertical drift.
    pub fn push(
        &mut self,
        cursor: [f32; 2],
        delta: [f32; 2],
        size: [f32; 2],
        now: Instant,
    ) -> Option<Input> {
        self.last = Some(now);
        self.pending[0] += delta[0];
        self.pending[1] += delta[1];
        let mut start = None;
        let axis = match self.axis {
            Some(axis) => axis,
            None => {
                let [dx, dy] = self.pending.map(f32::abs);
                if dx.max(dy) < THRESHOLD {
                    return None;
                }
                let axis = usize::from(dy > dx);
                self.axis = Some(axis);
                self.point = cursor;
                // Leave enough room to turn a page, retaining edge starts
                // when swiping inwards from the iPhone's left edge.
                self.point[axis] = if self.pending[axis] < 0.0 {
                    cursor[axis].max(0.60)
                } else {
                    cursor[axis].min(0.40)
                };
                start = Some(Input::Touch("contact", self.point[0], self.point[1]));
                axis
            }
        };
        let next = (self.point[axis] + self.pending[axis] / size[axis]).clamp(0.0, 1.0);
        self.moved |= self.point[axis] != next;
        self.point[axis] = next;
        self.pending = [0.0; 2];
        start
    }

    // Coalesce trackpad updates to the UI frame rate without losing distance.
    pub fn tick(&mut self, now: Instant) -> Option<Input> {
        if std::mem::take(&mut self.moved) {
            return Some(Input::Touch("contact", self.point[0], self.point[1]));
        }
        if now.duration_since(self.last?) >= RELEASE_AFTER {
            return self.finish();
        }
        None
    }

    pub fn finish(&mut self) -> Option<Input> {
        let prev = std::mem::take(self);
        prev.axis?;
        Some(Input::Touch("release", prev.point[0], prev.point[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CENTER: [f32; 2] = [0.5, 0.5];
    const SIZE: [f32; 2] = [320.0, 720.0];

    #[test]
    fn small_motion_does_not_tap() {
        let mut swipe = Swipe::default();
        let now = Instant::now();
        assert!(swipe.push(CENTER, [6.0, -2.0], SIZE, now).is_none());
        assert!(swipe.tick(now + RELEASE_AFTER).is_none());
        assert!(swipe
            .push(CENTER, [6.0, -2.0], SIZE, now + RELEASE_AFTER)
            .is_none());
        assert!(swipe.finish().is_none());
    }

    #[test]
    fn accumulates_fractional_scroll_and_locks_direction() {
        let mut swipe = Swipe::default();
        let now = Instant::now();
        assert!(swipe.push(CENTER, [-5.5, 2.0], SIZE, now).is_none());
        assert!(matches!(
            swipe.push(CENTER, [-4.5, 1.0], SIZE, now),
            Some(Input::Touch("contact", 0.6, 0.5))
        ));
        assert!(swipe.push(CENTER, [-70.0, 80.0], SIZE, now).is_none());
        let Some(Input::Touch("contact", x, y)) = swipe.tick(now) else {
            panic!()
        };
        assert!((x - 0.35).abs() < 0.0001);
        assert_eq!(y, 0.5);
        assert!(swipe.tick(now + Duration::from_millis(50)).is_none());
        assert!(
            matches!(swipe.tick(now + RELEASE_AFTER), Some(Input::Touch("release", a, b)) if (a,b) == (x,y))
        );
        assert!(swipe.tick(now + RELEASE_AFTER).is_none());
    }

    #[test]
    fn edge_start_is_preserved_and_interruption_releases_once() {
        let mut swipe = Swipe::default();
        let now = Instant::now();
        assert!(matches!(
            swipe.push([0.01, 0.7], [720.0, 1.0], SIZE, now),
            Some(Input::Touch("contact", 0.01, 0.7))
        ));
        assert!(matches!(
            swipe.finish(),
            Some(Input::Touch("release", 1.0, 0.7))
        ));
        assert!(swipe.tick(now + RELEASE_AFTER).is_none());
    }
}
