use crate::views::timeline_nav::copy::{
    COPY_FOLLOW_OFF, COPY_FOLLOW_PAGE_TURN, COPY_FOLLOW_SMOOTH,
};
use crate::views::timeline_nav::state::TimelineNavError;

pub const DEFAULT_SMOOTH_ANCHOR_RATIO: f32 = 0.65;
pub const DEFAULT_SMOOTH_DAMPING_RATE: f32 = 12.0;
pub const DEFAULT_PAGE_TURN_TRIGGER_RATIO: f32 = 0.95;
pub const DEFAULT_PAGE_TURN_LEAD_RATIO: f32 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PlayheadFollowMode {
    #[default]
    SmoothScroll,
    PageTurn,
    Off,
}

impl PlayheadFollowMode {
    pub const ALL: [Self; 3] = [Self::SmoothScroll, Self::PageTurn, Self::Off];

    pub const fn index(self) -> usize {
        match self {
            Self::SmoothScroll => 0,
            Self::PageTurn => 1,
            Self::Off => 2,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::SmoothScroll,
            1 => Self::PageTurn,
            _ => Self::Off,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::SmoothScroll => COPY_FOLLOW_SMOOTH,
            Self::PageTurn => COPY_FOLLOW_PAGE_TURN,
            Self::Off => COPY_FOLLOW_OFF,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowConfig {
    pub smooth_anchor_ratio: f32,
    pub smooth_damping_rate: f32,
    pub page_turn_trigger_ratio: f32,
    pub page_turn_lead_ratio: f32,
}

impl Default for FollowConfig {
    fn default() -> Self {
        Self {
            smooth_anchor_ratio: DEFAULT_SMOOTH_ANCHOR_RATIO,
            smooth_damping_rate: DEFAULT_SMOOTH_DAMPING_RATE,
            page_turn_trigger_ratio: DEFAULT_PAGE_TURN_TRIGGER_RATIO,
            page_turn_lead_ratio: DEFAULT_PAGE_TURN_LEAD_RATIO,
        }
    }
}

impl FollowConfig {
    pub fn validate(&self) -> Result<(), TimelineNavError> {
        if !self.smooth_anchor_ratio.is_finite()
            || !(0.1..=0.95).contains(&self.smooth_anchor_ratio)
        {
            return Err(TimelineNavError::InvalidFollowConfig);
        }
        if !self.smooth_damping_rate.is_finite() || self.smooth_damping_rate <= 0.0 {
            return Err(TimelineNavError::InvalidFollowConfig);
        }
        if !self.page_turn_trigger_ratio.is_finite()
            || !(0.5..=1.0).contains(&self.page_turn_trigger_ratio)
        {
            return Err(TimelineNavError::InvalidFollowConfig);
        }
        if !self.page_turn_lead_ratio.is_finite()
            || !(0.0..=0.45).contains(&self.page_turn_lead_ratio)
        {
            return Err(TimelineNavError::InvalidFollowConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowStepResult {
    pub next_scroll_x_ticks: u64,
    pub viewport_moved: bool,
    pub page_turned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayheadFollowState {
    pub mode: PlayheadFollowMode,
    pub temporarily_paused: bool,
    pub config: FollowConfig,
}

impl Default for PlayheadFollowState {
    fn default() -> Self {
        Self {
            mode: PlayheadFollowMode::SmoothScroll,
            temporarily_paused: false,
            config: FollowConfig::default(),
        }
    }
}

impl PlayheadFollowState {
    pub fn with_config(
        mode: PlayheadFollowMode,
        config: FollowConfig,
    ) -> Result<Self, TimelineNavError> {
        config.validate()?;
        Ok(Self {
            mode,
            temporarily_paused: false,
            config,
        })
    }

    pub fn set_mode(&mut self, mode: PlayheadFollowMode) -> bool {
        let changed = self.mode != mode || self.temporarily_paused;
        self.mode = mode;
        self.temporarily_paused = false;
        changed
    }

    pub fn notify_manual_navigation(&mut self, is_playing: bool) -> bool {
        if is_playing && self.mode != PlayheadFollowMode::Off && !self.temporarily_paused {
            self.temporarily_paused = true;
            true
        } else {
            false
        }
    }

    pub fn resume_follow(&mut self) -> bool {
        if self.mode != PlayheadFollowMode::Off && self.temporarily_paused {
            self.temporarily_paused = false;
            true
        } else {
            false
        }
    }

    pub fn on_transport_stopped(&mut self) -> bool {
        if self.temporarily_paused {
            self.temporarily_paused = false;
            true
        } else {
            false
        }
    }

    pub const fn is_actively_following(&self) -> bool {
        !matches!(self.mode, PlayheadFollowMode::Off) && !self.temporarily_paused
    }

    pub const fn needs_resume_hint(&self) -> bool {
        !matches!(self.mode, PlayheadFollowMode::Off) && self.temporarily_paused
    }

    pub fn advance(
        &self,
        playhead_tick: u64,
        current_scroll_x_ticks: u64,
        visible_span_ticks: u64,
        is_playing: bool,
        dt_sec: f32,
    ) -> Result<FollowStepResult, TimelineNavError> {
        if !dt_sec.is_finite() || dt_sec < 0.0 {
            return Err(TimelineNavError::InvalidDeltaTime(dt_sec));
        }
        if !is_playing || !self.is_actively_following() || visible_span_ticks == 0 {
            return Ok(FollowStepResult {
                next_scroll_x_ticks: current_scroll_x_ticks,
                viewport_moved: false,
                page_turned: false,
            });
        }

        match self.mode {
            PlayheadFollowMode::Off => Ok(FollowStepResult {
                next_scroll_x_ticks: current_scroll_x_ticks,
                viewport_moved: false,
                page_turned: false,
            }),
            PlayheadFollowMode::SmoothScroll => {
                let anchor_offset = (visible_span_ticks as f64
                    * f64::from(self.config.smooth_anchor_ratio))
                .round() as u64;
                let lead_offset = (visible_span_ticks as f64 * 0.15).round() as u64;
                let anchor_tick = current_scroll_x_ticks.saturating_add(anchor_offset);

                let target_scroll = if playhead_tick > anchor_tick {
                    playhead_tick.saturating_sub(anchor_offset)
                } else if playhead_tick < current_scroll_x_ticks {
                    playhead_tick.saturating_sub(lead_offset)
                } else {
                    current_scroll_x_ticks
                };

                if target_scroll == current_scroll_x_ticks {
                    return Ok(FollowStepResult {
                        next_scroll_x_ticks: current_scroll_x_ticks,
                        viewport_moved: false,
                        page_turned: false,
                    });
                }

                let alpha = if dt_sec == 0.0 {
                    0.0
                } else {
                    (1.0 - (-f64::from(dt_sec) * f64::from(self.config.smooth_damping_rate)).exp())
                        .clamp(0.0, 1.0)
                };
                let diff = target_scroll as f64 - current_scroll_x_ticks as f64;
                let next_scroll = if diff.abs() <= 1.0 {
                    target_scroll
                } else {
                    let stepped = current_scroll_x_ticks as f64 + diff * alpha;
                    stepped.max(0.0).round() as u64
                };

                Ok(FollowStepResult {
                    next_scroll_x_ticks: next_scroll,
                    viewport_moved: next_scroll != current_scroll_x_ticks,
                    page_turned: false,
                })
            }
            PlayheadFollowMode::PageTurn => {
                let trigger_offset = (visible_span_ticks as f64
                    * f64::from(self.config.page_turn_trigger_ratio))
                .round() as u64;
                let trigger_tick = current_scroll_x_ticks.saturating_add(trigger_offset.max(1));
                let out_of_window =
                    playhead_tick >= trigger_tick || playhead_tick < current_scroll_x_ticks;
                if !out_of_window {
                    return Ok(FollowStepResult {
                        next_scroll_x_ticks: current_scroll_x_ticks,
                        viewport_moved: false,
                        page_turned: false,
                    });
                }
                let lead_offset = (visible_span_ticks as f64
                    * f64::from(self.config.page_turn_lead_ratio))
                .round() as u64;
                let next_scroll = playhead_tick.saturating_sub(lead_offset);
                Ok(FollowStepResult {
                    next_scroll_x_ticks: next_scroll,
                    viewport_moved: next_scroll != current_scroll_x_ticks,
                    page_turned: true,
                })
            }
        }
    }
}
