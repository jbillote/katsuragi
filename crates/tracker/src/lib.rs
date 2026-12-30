pub mod exp_table;

use std::time::Duration;

use katsuragi_capture::ExpReading;

use crate::exp_table::EXP_TO_NEXT_LEVEL;

const SECONDS_PER_HOUR: f64 = 3600.;

/// Information for the current training session.
pub struct Session {
    total_exp: u64,
    starting_level: u32,
    current_level: u32,
    /// EXP within `current_level` at the last reading.
    last_exp: u64,
    elapsed: Duration,
}

impl Session {
    pub fn new(reading: ExpReading) -> Self {
        Self {
            total_exp: 0,
            starting_level: reading.level,
            current_level: reading.level,
            last_exp: reading.exp,
            elapsed: Duration::new(0, 0),
        }
    }

    /// Update EXP based on information from an `ExpReading`.
    pub fn update_session(&mut self, reading: ExpReading, elapsed: Duration) -> (u64, f64) {
        self.total_exp += self.exp_gained(&reading);
        self.current_level = reading.level;
        self.last_exp = reading.exp;
        self.elapsed = elapsed;

        (self.exp_per_hr(), self.percent_per_hr())
    }

    /// EXP gained between the last reading and `reading`.
    fn exp_gained(&self, reading: &ExpReading) -> u64 {
        // Levels never go down, so a lower one is a misread.
        if reading.level < self.current_level {
            return 0;
        }

        let level_up_exp: u64 = EXP_TO_NEXT_LEVEL
            .iter()
            .skip(self.current_level.saturating_sub(1) as usize)
            .take((reading.level - self.current_level) as usize)
            .sum();
        
        // EXP drops on death, which counts as no gain.
        (level_up_exp + reading.exp).saturating_sub(self.last_exp)
    }

    /// Average EXP gained per hour since the session started.
    pub fn exp_per_hr(&self) -> u64 {
        let hours = self.elapsed.as_secs_f64() / SECONDS_PER_HOUR;
        if hours == 0. {
            return 0;
        }
        (self.total_exp as f64 / hours) as u64
    }

    /// Average percent EXP to next level since the session started.
    pub fn percent_per_hr(&self) -> f64 {
        let current_exp_rate = self.exp_per_hr() as f64;
        let exp_to_next = (self.current_level as usize)
            .checked_sub(1)
            .and_then(|level| EXP_TO_NEXT_LEVEL.get(level));
        match exp_to_next {
            Some(&exp) => current_exp_rate / exp as f64 * 100.,
            None => 0.,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;

    fn reading(level: u32, exp: u64) -> ExpReading {
        ExpReading {
            timestamp: SystemTime::now(),
            level,
            exp,
        }
    }

    #[test]
    fn adds_only_exp_gained_since_last_reading() {
        let mut session = Session::new(reading(10, 500));
        session.update_session(reading(10, 600), Duration::from_secs(1));
        session.update_session(reading(10, 600), Duration::from_secs(2));
        session.update_session(reading(10, 650), Duration::from_secs(3));
        assert_eq!(session.total_exp, 150);
    }

    #[test]
    fn level_up_adds_rest_of_previous_level() {
        // Level 10 takes 1716 EXP.
        let mut session = Session::new(reading(10, 1700));
        session.update_session(reading(11, 20), Duration::from_secs(1));
        assert_eq!(session.total_exp, 16 + 20);
        session.update_session(reading(11, 50), Duration::from_secs(2));
        assert_eq!(session.total_exp, 16 + 50);
    }

    #[test]
    fn multiple_level_ups_add_skipped_levels() {
        // Level 10 takes 1716 EXP and level 11 takes 2360.
        let mut session = Session::new(reading(10, 1700));
        session.update_session(reading(12, 20), Duration::from_secs(1));
        assert_eq!(session.total_exp, 16 + 2360 + 20);
    }

    #[test]
    fn reaching_level_cap_adds_rest_of_level_99() {
        let mut session = Session::new(reading(99, 9_482_161_500));
        session.update_session(reading(100, 0), Duration::from_secs(1));
        assert_eq!(session.total_exp, 48);
    }

    #[test]
    fn lower_level_adds_nothing() {
        let mut session = Session::new(reading(10, 500));
        session.update_session(reading(1, 600), Duration::from_secs(1));
        assert_eq!(session.total_exp, 0);
    }

    #[test]
    fn losing_exp_does_not_reduce_total() {
        let mut session = Session::new(reading(10, 500));
        session.update_session(reading(10, 400), Duration::from_secs(1));
        session.update_session(reading(10, 450), Duration::from_secs(2));
        assert_eq!(session.total_exp, 50);
    }

    #[test]
    fn exp_per_hr_averages_over_session() {
        let mut session = Session::new(reading(10, 0));
        session.update_session(reading(10, 1000), Duration::from_secs(1800));
        assert_eq!(session.exp_per_hr(), 2000);
        // No EXP gained in the second half hour, so the average halves.
        session.update_session(reading(10, 1000), Duration::from_secs(3600));
        assert_eq!(session.exp_per_hr(), 1000);
    }

    #[test]
    fn exp_per_hr_is_zero_before_any_time_passes() {
        let mut session = Session::new(reading(10, 0));
        assert_eq!(session.exp_per_hr(), 0);
        session.update_session(reading(10, 1000), Duration::ZERO);
        assert_eq!(session.exp_per_hr(), 0);
    }
    #[test]
    fn percent_per_hr_is_share_of_level_gained_per_hour() {
        // Level 10 takes 1716 EXP.
        let mut session = Session::new(reading(10, 0));
        session.update_session(reading(10, 429), Duration::from_secs(1800));
        assert_eq!(session.percent_per_hr(), 50.);
    }

    #[test]
    fn percent_per_hr_can_exceed_one_level() {
        // Level 10 takes 1716 EXP.
        let mut session = Session::new(reading(10, 0));
        session.update_session(reading(10, 1287), Duration::from_secs(1800));
        assert_eq!(session.percent_per_hr(), 150.);
    }

    #[test]
    fn percent_per_hr_uses_current_level_after_level_up() {
        // Level 10 takes 1716 EXP and level 11 takes 2360, so this gains 16 + 574 = 590.
        let mut session = Session::new(reading(10, 1700));
        session.update_session(reading(11, 574), Duration::from_secs(1800));
        assert_eq!(session.percent_per_hr(), 50.);
    }

    #[test]
    fn percent_per_hr_is_zero_before_any_time_passes() {
        let mut session = Session::new(reading(10, 0));
        assert_eq!(session.percent_per_hr(), 0.);
        session.update_session(reading(10, 1000), Duration::ZERO);
        assert_eq!(session.percent_per_hr(), 0.);
    }

    #[test]
    fn percent_per_hr_is_zero_at_level_cap() {
        // Level 100 has no next level.
        let mut session = Session::new(reading(99, 9_482_161_500));
        session.update_session(reading(100, 0), Duration::from_secs(1800));
        assert_eq!(session.percent_per_hr(), 0.);
    }
}
