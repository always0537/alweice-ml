#[cfg(test)]
mod tests;

use std::time::Duration;

const PAUSE: Duration = Duration::from_secs(10);

/// More than the second between two ticks, because a tick can be late, but
/// little enough that a computer waking up does not count its sleep.
const MAX_STEP: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
pub struct Clock {
    last_touch: Option<Duration>,
    last_tick: Option<Duration>,
}

impl Clock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn touch(&mut self, now: Duration) {
        self.last_touch = Some(now);
    }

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
