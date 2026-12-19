use std::time::{Duration, Instant};

pub const CONFIRM_TIMEOUT: Duration = Duration::from_millis(750);

pub const RETRY_AFTER: Duration = Duration::from_millis(1000);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Gated,

    Legacy,
}

impl Mode {
    pub fn from_env() -> Mode {
        match std::env::var("CORDIAL_STACKING_GATE").as_deref() {
            Ok("off") | Ok("0") | Ok("legacy") => Mode::Legacy,
            _ => Mode::Gated,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Idle,

    Arm,

    Lower,

    GiveUp { attempt: u32 },

    Cancel,

    Raise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Above,
    Arming { since: Instant },
    Below,
}

#[derive(Debug)]
pub struct Gate {
    mode: Mode,
    state: State,

    attempts: u32,

    retry_at: Option<Instant>,
}

impl Gate {
    pub fn new(mode: Mode) -> Gate {
        Gate {
            mode,
            state: State::Above,
            attempts: 0,
            retry_at: None,
        }
    }

    pub fn is_arming(&self) -> bool {
        matches!(self.state, State::Arming { .. })
    }

    pub fn is_below(&self) -> bool {
        self.state == State::Below
    }

    pub fn poll(&mut self, want_below: bool, now: Instant, frame_committed: bool) -> Step {
        match self.state {
            State::Above if want_below => {
                if self.mode == Mode::Legacy {
                    self.state = State::Below;
                    return Step::Lower;
                }
                if self.retry_at.is_some_and(|t| now < t) {
                    return Step::Idle;
                }
                self.state = State::Arming { since: now };
                Step::Arm
            }
            State::Above => Step::Idle,
            State::Arming { .. } if !want_below => {
                self.state = State::Above;
                Step::Cancel
            }
            State::Arming { since } => {
                if frame_committed {
                    self.state = State::Below;
                    self.attempts = 0;
                    self.retry_at = None;
                    Step::Lower
                } else if now.duration_since(since) >= CONFIRM_TIMEOUT {
                    self.state = State::Above;
                    self.attempts += 1;
                    self.retry_at = Some(now + RETRY_AFTER);
                    Step::GiveUp {
                        attempt: self.attempts,
                    }
                } else {
                    Step::Idle
                }
            }
            State::Below if want_below => Step::Idle,
            State::Below => {
                self.state = State::Above;
                self.retry_at = None;
                Step::Raise
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> Instant {
        Instant::now()
    }

    #[test]
    fn the_canvas_is_never_lowered_while_no_gtk_frame_has_been_committed() {
        let mut gate = Gate::new(Mode::Gated);
        let start = t0();

        for i in 0..400u64 {
            let now = start + Duration::from_millis(i * 50);
            let step = gate.poll(true, now, false);
            assert_ne!(
                step,
                Step::Lower,
                "lowered at tick {i} with no committed frame"
            );
            assert!(!gate.is_below());
        }
    }

    #[test]
    fn control_the_legacy_mode_lowers_regardless_of_any_frame() {
        let mut gate = Gate::new(Mode::Legacy);
        assert_eq!(gate.poll(true, t0(), false), Step::Lower);
        assert!(gate.is_below());
    }

    #[test]
    fn a_committed_frame_lowers_it() {
        let mut gate = Gate::new(Mode::Gated);
        let now = t0();
        assert_eq!(gate.poll(true, now, false), Step::Arm);
        assert!(gate.is_arming());
        assert_eq!(
            gate.poll(true, now + Duration::from_millis(50), false),
            Step::Idle
        );
        assert_eq!(
            gate.poll(true, now + Duration::from_millis(100), true),
            Step::Lower
        );
        assert!(gate.is_below());
        assert!(!gate.is_arming());
    }

    #[test]
    fn a_frame_arriving_at_the_deadline_beats_the_deadline() {
        let mut gate = Gate::new(Mode::Gated);
        let now = t0();
        gate.poll(true, now, false);
        assert_eq!(gate.poll(true, now + CONFIRM_TIMEOUT, true), Step::Lower);
    }

    #[test]
    fn no_frame_in_time_gives_up_and_leaves_the_canvas_above() {
        let mut gate = Gate::new(Mode::Gated);
        let now = t0();
        assert_eq!(gate.poll(true, now, false), Step::Arm);
        assert_eq!(
            gate.poll(true, now + CONFIRM_TIMEOUT, false),
            Step::GiveUp { attempt: 1 }
        );
        assert!(!gate.is_below());
        assert!(!gate.is_arming());
    }

    #[test]
    fn it_retries_after_the_pause_and_a_late_frame_then_lowers() {
        let mut gate = Gate::new(Mode::Gated);
        let now = t0();
        gate.poll(true, now, false);
        let failed = now + CONFIRM_TIMEOUT;
        assert_eq!(gate.poll(true, failed, false), Step::GiveUp { attempt: 1 });

        assert_eq!(
            gate.poll(true, failed + Duration::from_millis(500), false),
            Step::Idle
        );
        let again = failed + RETRY_AFTER;
        assert_eq!(gate.poll(true, again, false), Step::Arm);
        assert_eq!(
            gate.poll(true, again + Duration::from_millis(30), true),
            Step::Lower
        );
    }

    #[test]
    fn repeated_failures_count_up_and_a_success_resets_the_count() {
        let mut gate = Gate::new(Mode::Gated);
        let mut now = t0();
        for expected in 1..=3u32 {
            assert_eq!(gate.poll(true, now, false), Step::Arm);
            now += CONFIRM_TIMEOUT;
            assert_eq!(
                gate.poll(true, now, false),
                Step::GiveUp { attempt: expected }
            );
            now += RETRY_AFTER;
        }
        assert_eq!(gate.poll(true, now, false), Step::Arm);
        assert_eq!(
            gate.poll(true, now + Duration::from_millis(20), true),
            Step::Lower
        );

        assert_eq!(
            gate.poll(false, now + Duration::from_secs(1), false),
            Step::Raise
        );
        let later = now + Duration::from_secs(2);
        assert_eq!(gate.poll(true, later, false), Step::Arm);
        assert_eq!(
            gate.poll(true, later + CONFIRM_TIMEOUT, false),
            Step::GiveUp { attempt: 1 }
        );
    }

    #[test]
    fn wanting_it_back_while_arming_cancels_rather_than_raising() {
        let mut gate = Gate::new(Mode::Gated);
        let now = t0();
        gate.poll(true, now, false);
        assert_eq!(
            gate.poll(false, now + Duration::from_millis(20), false),
            Step::Cancel
        );
        assert!(!gate.is_arming());

        assert_eq!(
            gate.poll(true, now + Duration::from_millis(40), false),
            Step::Arm
        );
    }

    #[test]
    fn a_lowered_canvas_is_raised_when_nothing_wants_it_lowered() {
        let mut gate = Gate::new(Mode::Gated);
        let now = t0();
        gate.poll(true, now, false);
        gate.poll(true, now + Duration::from_millis(10), true);
        assert!(gate.is_below());
        assert_eq!(
            gate.poll(true, now + Duration::from_millis(60), false),
            Step::Idle
        );
        assert_eq!(
            gate.poll(false, now + Duration::from_millis(70), false),
            Step::Raise
        );
        assert!(!gate.is_below());
        assert_eq!(
            gate.poll(false, now + Duration::from_millis(80), false),
            Step::Idle
        );
    }

    #[test]
    fn raising_is_not_gated() {
        let mut gate = Gate::new(Mode::Gated);
        let now = t0();
        gate.poll(true, now, false);
        gate.poll(true, now + Duration::from_millis(10), true);
        assert_eq!(
            gate.poll(false, now + Duration::from_millis(20), false),
            Step::Raise
        );
    }

    #[test]
    fn nothing_happens_when_nothing_is_wanted() {
        let mut gate = Gate::new(Mode::Gated);
        let now = t0();
        for i in 0..10u64 {
            assert_eq!(
                gate.poll(false, now + Duration::from_millis(i * 50), true),
                Step::Idle
            );
        }
    }
}
