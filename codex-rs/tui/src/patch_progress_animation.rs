//! Animation state for live apply_patch line-count counters.
//!
//! Each side tracks either the additions or removals counter. New deltas pulse
//! in as a floating value, drain into the committed total, and then fade out.
//! Deltas that arrive while an animation is running are coalesced without
//! jumping the committed value.

use std::time::Duration;
use std::time::Instant;

use ratatui::style::Color;
use ratatui::style::Modifier;
use ratatui::style::Style;
use ratatui::style::Stylize;

pub(crate) const PATCH_PROGRESS_FRAME_MS: u64 = 50;

const PULSE_IN_MS: u64 = 180;
const FADE_OUT_MS: u64 = 150;
const STEP_MS: u64 = 60;
const DRAIN_CAP_MS: u64 = 800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PatchCounterKind {
    Added,
    Removed,
}

impl PatchCounterKind {
    pub(crate) fn sigil(self) -> char {
        match self {
            PatchCounterKind::Added => '+',
            PatchCounterKind::Removed => '-',
        }
    }

    pub(crate) fn normal_style(self) -> Style {
        match self {
            PatchCounterKind::Added => Style::default().green(),
            PatchCounterKind::Removed => Style::default().red(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PatchCounterAnim {
    kind: PatchCounterKind,
    base: usize,
    target: usize,
    pulse_in_end: Instant,
    drain_start: Instant,
    drain_end: Instant,
    fade_out_end: Option<Instant>,
}

impl PatchCounterAnim {
    pub(crate) fn start(kind: PatchCounterKind, base: usize, delta: usize, now: Instant) -> Self {
        let pulse_in_end = now + Duration::from_millis(PULSE_IN_MS);
        let drain_start = pulse_in_end;
        let drain_end = drain_start + drain_duration_for(delta);
        Self {
            kind,
            base,
            target: base.saturating_add(delta),
            pulse_in_end,
            drain_start,
            drain_end,
            fade_out_end: None,
        }
    }

    pub(crate) fn kind(&self) -> PatchCounterKind {
        self.kind
    }

    pub(crate) fn add_delta(&mut self, delta: usize, now: Instant) {
        let current = self.committed(now);
        self.base = current;
        self.target = self.target.saturating_add(delta);
        self.drain_start = now.max(self.pulse_in_end);
        self.drain_end = self.drain_start + drain_duration_for(self.target.saturating_sub(current));
        self.fade_out_end = None;
    }

    pub(crate) fn committed(&self, now: Instant) -> usize {
        if now <= self.drain_start || self.target == self.base {
            return self.base;
        }
        if now >= self.drain_end {
            return self.target;
        }

        let total = self
            .drain_end
            .saturating_duration_since(self.drain_start)
            .as_secs_f64()
            .max(f64::EPSILON);
        let elapsed = now
            .saturating_duration_since(self.drain_start)
            .as_secs_f64();
        let span = self.target.saturating_sub(self.base) as f64;
        let value = self.base as f64 + span * (elapsed / total);
        value.round().clamp(self.base as f64, self.target as f64) as usize
    }

    pub(crate) fn floating(&self, now: Instant) -> usize {
        self.target.saturating_sub(self.committed(now))
    }

    #[cfg(test)]
    fn target(&self) -> usize {
        self.target
    }

    pub(crate) fn is_active(&self, now: Instant) -> bool {
        match self.fade_out_end(now) {
            Some(end) => now < end,
            None => true,
        }
    }

    pub(crate) fn floating_style(&self, now: Instant) -> Style {
        if now < self.pulse_in_end {
            return self.kind.normal_style().add_modifier(Modifier::BOLD);
        }
        if let Some(end) = self.fade_out_end(now)
            && now >= end - Duration::from_millis(FADE_OUT_MS)
        {
            return Style::default()
                .fg(Color::DarkGray)
                .add_modifier(Modifier::DIM);
        }
        self.kind.normal_style()
    }

    fn fade_out_end(&self, now: Instant) -> Option<Instant> {
        self.fade_out_end.or_else(|| {
            (self.committed(now) == self.target)
                .then(|| self.drain_end + Duration::from_millis(FADE_OUT_MS))
        })
    }
}

pub(crate) fn update_counter_anim(
    animation: &mut Option<PatchCounterAnim>,
    kind: PatchCounterKind,
    current_value: usize,
    next_value: usize,
    had_existing_changes: bool,
    animations_enabled: bool,
    now: Instant,
) {
    if current_value == next_value {
        return;
    }

    if !animations_enabled || !had_existing_changes || next_value <= current_value {
        *animation = None;
        return;
    }

    let delta = next_value - current_value;
    match animation {
        Some(anim) if anim.is_active(now) => anim.add_delta(delta, now),
        _ => {
            *animation = Some(PatchCounterAnim::start(kind, current_value, delta, now));
        }
    }
}

fn drain_duration_for(delta: usize) -> Duration {
    let ms = STEP_MS
        .saturating_mul(delta as u64)
        .clamp(STEP_MS, DRAIN_CAP_MS);
    Duration::from_millis(ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn t0() -> Instant {
        Instant::now()
    }

    #[test]
    fn committed_starts_at_base() {
        let now = t0();
        let anim = PatchCounterAnim::start(
            PatchCounterKind::Added,
            /*base*/ 20,
            /*delta*/ 5,
            now,
        );

        assert_eq!(anim.committed(now), 20);
        assert_eq!(anim.floating(now), 5);
    }

    #[test]
    fn committed_reaches_target_after_drain() {
        let now = t0();
        let anim = PatchCounterAnim::start(
            PatchCounterKind::Added,
            /*base*/ 20,
            /*delta*/ 5,
            now,
        );
        let after = now + Duration::from_millis(/*millis*/ PULSE_IN_MS + DRAIN_CAP_MS + 10);

        assert_eq!(anim.committed(after), 25);
        assert_eq!(anim.floating(after), 0);
    }

    #[test]
    fn coalesce_keeps_committed_continuous_and_extends_target() {
        let now = t0();
        let mut anim = PatchCounterAnim::start(
            PatchCounterKind::Added,
            /*base*/ 20,
            /*delta*/ 5,
            now,
        );
        let mid = now + Duration::from_millis(/*millis*/ PULSE_IN_MS + 150);
        let before = anim.committed(mid);

        anim.add_delta(/*delta*/ 3, mid);

        assert_eq!(anim.committed(mid), before);
        assert_eq!(anim.target(), 28);
        let later = mid + Duration::from_millis(/*millis*/ DRAIN_CAP_MS + 10);
        assert_eq!(anim.committed(later), 28);
    }

    #[test]
    fn active_until_fade_out_finishes() {
        let now = t0();
        let anim = PatchCounterAnim::start(
            PatchCounterKind::Added,
            /*base*/ 0,
            /*delta*/ 2,
            now,
        );
        let after_drain =
            now + Duration::from_millis(/*millis*/ PULSE_IN_MS + STEP_MS * 2 + 10);
        let after_fade = after_drain + Duration::from_millis(/*millis*/ FADE_OUT_MS + 200);

        assert!(anim.is_active(after_drain));
        assert!(!anim.is_active(after_fade));
    }

    #[test]
    fn update_counter_anim_skips_baseline_and_decreases() {
        let now = t0();
        let mut anim = None;

        update_counter_anim(
            &mut anim,
            PatchCounterKind::Added,
            /*current_value*/ 0,
            /*next_value*/ 5,
            /*had_existing_changes*/ false,
            /*animations_enabled*/ true,
            now,
        );
        assert!(anim.is_none());

        update_counter_anim(
            &mut anim,
            PatchCounterKind::Added,
            /*current_value*/ 5,
            /*next_value*/ 4,
            /*had_existing_changes*/ true,
            /*animations_enabled*/ true,
            now,
        );
        assert!(anim.is_none());
    }

    #[test]
    fn update_counter_anim_coalesces_active_animation() {
        let now = t0();
        let mut anim = None;

        update_counter_anim(
            &mut anim,
            PatchCounterKind::Added,
            /*current_value*/ 5,
            /*next_value*/ 8,
            /*had_existing_changes*/ true,
            /*animations_enabled*/ true,
            now,
        );
        let mid = now + Duration::from_millis(/*millis*/ PULSE_IN_MS + 100);
        update_counter_anim(
            &mut anim,
            PatchCounterKind::Added,
            /*current_value*/ 8,
            /*next_value*/ 10,
            /*had_existing_changes*/ true,
            /*animations_enabled*/ true,
            mid,
        );

        let anim = anim.expect("active animation");
        assert_eq!(anim.target(), 10);
        assert!(anim.committed(mid) >= 5);
    }
}
