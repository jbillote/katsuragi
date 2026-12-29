use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TimerState {
    Stopped,
    Running,
    Paused,
}

pub struct Timer {
    state: TimerState,
    /// Time accumulated from previous running segments (before the last pause).
    accumulated: Duration,
    /// When the current running segment began. Only meaningful while `Running`.
    resumed_at: Instant,
}

impl Timer {
    pub fn new() -> Self {
        Self {
            state: TimerState::Stopped,
            accumulated: Duration::ZERO,
            resumed_at: Instant::now(),
        }
    }

    pub fn state(&self) -> TimerState {
        self.state
    }

    pub fn elapsed(&self) -> Duration {
        match self.state {
            TimerState::Running => self.accumulated + self.resumed_at.elapsed(),
            TimerState::Paused | TimerState::Stopped => self.accumulated,
        }
    }

    pub fn start(&mut self) {
        self.accumulated = Duration::ZERO;
        self.resumed_at = Instant::now();
        self.state = TimerState::Running;
    }

    pub fn stop(&mut self) {
        self.accumulated = self.elapsed();
        self.state = TimerState::Stopped;
    }

    pub fn pause(&mut self) {
        if self.state == TimerState::Running {
            self.accumulated = self.elapsed();
            self.state = TimerState::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.state == TimerState::Paused {
            self.resumed_at = Instant::now();
            self.state = TimerState::Running;
        }
    }
}
