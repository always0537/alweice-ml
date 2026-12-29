#[cfg(test)]
mod tests;

use std::time::Duration;

/// How long the time keeps counting after the user did something.
const PAUSE: Duration = Duration::from_secs(10);

/// More than the second between two ticks, because a tick can be late, but
/// little enough that a computer waking up does not count its sleep.
const MAX_STEP: Duration = Duration::from_secs(2);

/// Finds out how much time the user spends working. Never looks at the time
/// itself: each `now` is the time since the app started.
#[derive(Debug, Default)]
pub struct Clock {
    last_touch: Option<Duration>,
    last_tick: Option<Duration>,
}

impl Clock {
    pub fn new() -> Self {
        Self::default()
    }

    /// The user did something.
    pub fn touch(&mut self, now: Duration) {
        self.last_touch = Some(now);
    }

    /// Call it every second. Returns the time to count since the last call.
    pub fn tick(&mut self, now: Duration) -> Duration {
        let step = self
            .last_tick
            .replace(now)
            .map_or(Duration::ZERO, |last| now.saturating_sub(last));
        let is_working = self
            .last_touch
            .is_some_and(|touch| now.saturating_sub(touch) < PAUSE);
        if is_working {
            step.min(MAX_STEP)
        } else {
            Duration::ZERO
        }
    }
}
