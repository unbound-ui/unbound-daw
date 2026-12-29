use crate::views::timeline_nav::state::TimelineNavError;
use crate::views::viewmodel::{
    DEFAULT_PIXELS_PER_TICK, DEFAULT_TRACK_HEIGHT_PX, MAX_PIXELS_PER_TICK, MIN_PIXELS_PER_TICK,
};

pub const MIN_TRACK_HEIGHT_PX: f32 = 28.0;
pub const MAX_TRACK_HEIGHT_PX: f32 = 160.0;
pub const DEFAULT_ZOOM_DAMPING_RATE: f32 = 16.0;
pub const ZOOM_STEP_FACTOR: f32 = 1.25;
pub const TRACK_HEIGHT_STEP_FACTOR: f32 = 1.2;
pub const DEFAULT_FIT_PADDING_RATIO: f32 = 0.04;
const CONVERGENCE_REL_EPSILON: f32 = 1e-4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomBounds {
    pub min_pixels_per_tick: f32,
    pub max_pixels_per_tick: f32,
    pub min_track_height_px: f32,
    pub max_track_height_px: f32,
}

impl Default for ZoomBounds {
    fn default() -> Self {
        Self {
            min_pixels_per_tick: MIN_PIXELS_PER_TICK,
            max_pixels_per_tick: MAX_PIXELS_PER_TICK,
            min_track_height_px: MIN_TRACK_HEIGHT_PX,
            max_track_height_px: MAX_TRACK_HEIGHT_PX,
        }
    }
}

impl ZoomBounds {
    pub fn validate(&self) -> Result<(), TimelineNavError> {
        if !self.min_pixels_per_tick.is_finite()
            || !self.max_pixels_per_tick.is_finite()
            || self.min_pixels_per_tick <= 0.0
            || self.min_pixels_per_tick >= self.max_pixels_per_tick
        {
            return Err(TimelineNavError::InvalidZoomBounds);
        }
        if !self.min_track_height_px.is_finite()
            || !self.max_track_height_px.is_finite()
            || self.min_track_height_px <= 0.0
            || self.min_track_height_px >= self.max_track_height_px
        {
            return Err(TimelineNavError::InvalidZoomBounds);
        }
        Ok(())
    }

    pub fn clamp_horizontal(&self, pixels_per_tick: f32) -> f32 {
        pixels_per_tick.clamp(self.min_pixels_per_tick, self.max_pixels_per_tick)
    }

    pub fn clamp_vertical(&self, track_height_px: f32) -> f32 {
        track_height_px.clamp(self.min_track_height_px, self.max_track_height_px)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomAnchor {
    pub screen_x_px: f32,
    pub anchor_tick: f64,
    pub screen_y_px: f32,
    pub anchor_track_units: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmoothBidirectionalZoom {
    pub current_pixels_per_tick: f32,
    pub target_pixels_per_tick: f32,
    pub current_track_height_px: f32,
    pub target_track_height_px: f32,
    pub damping_rate: f32,
    pub bounds: ZoomBounds,
    pub active_anchor: Option<ZoomAnchor>,
}

impl Default for SmoothBidirectionalZoom {
    fn default() -> Self {
        Self {
            current_pixels_per_tick: DEFAULT_PIXELS_PER_TICK,
            target_pixels_per_tick: DEFAULT_PIXELS_PER_TICK,
            current_track_height_px: DEFAULT_TRACK_HEIGHT_PX,
            target_track_height_px: DEFAULT_TRACK_HEIGHT_PX,
            damping_rate: DEFAULT_ZOOM_DAMPING_RATE,
            bounds: ZoomBounds::default(),
            active_anchor: None,
        }
    }
}

impl SmoothBidirectionalZoom {
    pub fn new(
        pixels_per_tick: f32,
        track_height_px: f32,
        damping_rate: f32,
        bounds: ZoomBounds,
    ) -> Result<Self, TimelineNavError> {
        bounds.validate()?;
        if !pixels_per_tick.is_finite() || pixels_per_tick <= 0.0 {
            return Err(TimelineNavError::InvalidZoomFactor(pixels_per_tick));
        }
        if !track_height_px.is_finite() || track_height_px <= 0.0 {
            return Err(TimelineNavError::InvalidZoomFactor(track_height_px));
        }
        if !damping_rate.is_finite() || damping_rate <= 0.0 {
            return Err(TimelineNavError::InvalidZoomFactor(damping_rate));
        }
        let clamped_x = bounds.clamp_horizontal(pixels_per_tick);
        let clamped_y = bounds.clamp_vertical(track_height_px);
        Ok(Self {
            current_pixels_per_tick: clamped_x,
            target_pixels_per_tick: clamped_x,
            current_track_height_px: clamped_y,
            target_track_height_px: clamped_y,
            damping_rate,
            bounds,
            active_anchor: None,
        })
    }

    pub fn is_animating(&self) -> bool {
        let rx = (self.target_pixels_per_tick - self.current_pixels_per_tick).abs()
            / self.target_pixels_per_tick.max(1e-6);
        let ry = (self.target_track_height_px - self.current_track_height_px).abs()
            / self.target_track_height_px.max(1e-6);
        rx > CONVERGENCE_REL_EPSILON || ry > CONVERGENCE_REL_EPSILON
    }

    pub fn sync_immediate(
        &mut self,
        pixels_per_tick: f32,
        track_height_px: f32,
    ) -> Result<(), TimelineNavError> {
        if !pixels_per_tick.is_finite() || pixels_per_tick <= 0.0 {
            return Err(TimelineNavError::InvalidZoomFactor(pixels_per_tick));
        }
        if !track_height_px.is_finite() || track_height_px <= 0.0 {
            return Err(TimelineNavError::InvalidZoomFactor(track_height_px));
        }
        let clamped_x = self.bounds.clamp_horizontal(pixels_per_tick);
        let clamped_y = self.bounds.clamp_vertical(track_height_px);
        self.current_pixels_per_tick = clamped_x;
        self.target_pixels_per_tick = clamped_x;
        self.current_track_height_px = clamped_y;
        self.target_track_height_px = clamped_y;
        self.active_anchor = None;
        Ok(())
    }

    pub fn request_horizontal_zoom(
        &mut self,
        factor: f32,
        anchor_screen_x_px: f32,
        scroll_x_ticks: u64,
        scroll_y_px: f32,
    ) -> Result<bool, TimelineNavError> {
        self.request_bidirectional_zoom(
            factor,
            1.0,
            anchor_screen_x_px,
            0.0,
            scroll_x_ticks,
            scroll_y_px,
        )
    }

    pub fn request_vertical_zoom(
        &mut self,
        factor: f32,
        anchor_screen_y_px: f32,
        scroll_x_ticks: u64,
        scroll_y_px: f32,
    ) -> Result<bool, TimelineNavError> {
        self.request_bidirectional_zoom(
            1.0,
            factor,
            0.0,
            anchor_screen_y_px,
            scroll_x_ticks,
            scroll_y_px,
        )
    }

    pub fn request_bidirectional_zoom(
        &mut self,
        horizontal_factor: f32,
        vertical_factor: f32,
        anchor_screen_x_px: f32,
        anchor_screen_y_px: f32,
        scroll_x_ticks: u64,
        scroll_y_px: f32,
    ) -> Result<bool, TimelineNavError> {
        if !horizontal_factor.is_finite() || horizontal_factor <= 0.0 {
            return Err(TimelineNavError::InvalidZoomFactor(horizontal_factor));
        }
        if !vertical_factor.is_finite() || vertical_factor <= 0.0 {
            return Err(TimelineNavError::InvalidZoomFactor(vertical_factor));
        }
        if !anchor_screen_x_px.is_finite() || anchor_screen_x_px < 0.0 {
            return Err(TimelineNavError::InvalidCoordinate(anchor_screen_x_px));
        }
        if !anchor_screen_y_px.is_finite() || anchor_screen_y_px < 0.0 {
            return Err(TimelineNavError::InvalidCoordinate(anchor_screen_y_px));
        }
        if !scroll_y_px.is_finite() || scroll_y_px < 0.0 {
            return Err(TimelineNavError::InvalidCoordinate(scroll_y_px));
        }

        let next_target_x = self
            .bounds
            .clamp_horizontal(self.target_pixels_per_tick * horizontal_factor);
        let next_target_y = self
            .bounds
            .clamp_vertical(self.target_track_height_px * vertical_factor);

        let changed = (next_target_x - self.target_pixels_per_tick).abs() > f32::EPSILON
            || (next_target_y - self.target_track_height_px).abs() > f32::EPSILON;

        let anchor_tick = (scroll_x_ticks as f64
            + f64::from(anchor_screen_x_px) / f64::from(self.current_pixels_per_tick))
        .max(0.0);
        let anchor_track_units = (f64::from(scroll_y_px) + f64::from(anchor_screen_y_px))
            / f64::from(self.current_track_height_px);

        self.target_pixels_per_tick = next_target_x;
        self.target_track_height_px = next_target_y;
        self.active_anchor = Some(ZoomAnchor {
            screen_x_px: anchor_screen_x_px,
            anchor_tick,
            screen_y_px: anchor_screen_y_px,
            anchor_track_units,
        });
        Ok(changed)
    }

    pub fn step(
        &mut self,
        dt_sec: f32,
        scroll_x_ticks: &mut u64,
        scroll_y_px: &mut f32,
    ) -> Result<bool, TimelineNavError> {
        if !dt_sec.is_finite() || dt_sec < 0.0 {
            return Err(TimelineNavError::InvalidDeltaTime(dt_sec));
        }
        if !self.is_animating() || dt_sec == 0.0 {
            return Ok(false);
        }

        let alpha = (1.0 - (-dt_sec * self.damping_rate).exp()).clamp(0.0, 1.0);
        let prev_x = self.current_pixels_per_tick;
        let prev_y = self.current_track_height_px;

        let next_x = interpolate_log(
            self.current_pixels_per_tick,
            self.target_pixels_per_tick,
            alpha,
        );
        let next_y = interpolate_log(
            self.current_track_height_px,
            self.target_track_height_px,
            alpha,
        );

        self.current_pixels_per_tick = if (self.target_pixels_per_tick - next_x).abs()
            / self.target_pixels_per_tick.max(1e-6)
            <= CONVERGENCE_REL_EPSILON
        {
            self.target_pixels_per_tick
        } else {
            self.bounds.clamp_horizontal(next_x)
        };

        self.current_track_height_px = if (self.target_track_height_px - next_y).abs()
            / self.target_track_height_px.max(1e-6)
            <= CONVERGENCE_REL_EPSILON
        {
            self.target_track_height_px
        } else {
            self.bounds.clamp_vertical(next_y)
        };

        if let Some(anchor) = self.active_anchor {
            if (self.current_pixels_per_tick - prev_x).abs() > f32::EPSILON {
                let desired_scroll_x = anchor.anchor_tick
                    - f64::from(anchor.screen_x_px) / f64::from(self.current_pixels_per_tick);
                *scroll_x_ticks = if desired_scroll_x <= 0.0 {
                    0
                } else {
                    desired_scroll_x.round() as u64
                };
            }
            if (self.current_track_height_px - prev_y).abs() > f32::EPSILON {
                let desired_scroll_y = anchor.anchor_track_units
                    * f64::from(self.current_track_height_px)
                    - f64::from(anchor.screen_y_px);
                *scroll_y_px = desired_scroll_y.max(0.0) as f32;
            }
        }

        if !self.is_animating() {
            self.active_anchor = None;
        }

        Ok((self.current_pixels_per_tick - prev_x).abs() > f32::EPSILON
            || (self.current_track_height_px - prev_y).abs() > f32::EPSILON)
    }

    pub fn snap_to_target(&mut self, scroll_x_ticks: &mut u64, scroll_y_px: &mut f32) -> bool {
        let changed = self.is_animating();
        let prev_x = self.current_pixels_per_tick;
        let prev_y = self.current_track_height_px;
        self.current_pixels_per_tick = self.target_pixels_per_tick;
        self.current_track_height_px = self.target_track_height_px;

        if let Some(anchor) = self.active_anchor.take() {
            if (self.current_pixels_per_tick - prev_x).abs() > f32::EPSILON {
                let desired_scroll_x = anchor.anchor_tick
                    - f64::from(anchor.screen_x_px) / f64::from(self.current_pixels_per_tick);
                *scroll_x_ticks = if desired_scroll_x <= 0.0 {
                    0
                } else {
                    desired_scroll_x.round() as u64
                };
            }
            if (self.current_track_height_px - prev_y).abs() > f32::EPSILON {
                let desired_scroll_y = anchor.anchor_track_units
                    * f64::from(self.current_track_height_px)
                    - f64::from(anchor.screen_y_px);
                *scroll_y_px = desired_scroll_y.max(0.0) as f32;
            }
        }
        changed
    }

    pub fn fit_to_range(
        &mut self,
        start_tick: u64,
        end_tick: u64,
        viewport_width_px: f32,
        padding_ratio: f32,
        scroll_x_ticks: &mut u64,
    ) -> Result<bool, TimelineNavError> {
        if end_tick <= start_tick {
            return Err(TimelineNavError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        if !viewport_width_px.is_finite() || viewport_width_px <= 0.0 {
            return Err(TimelineNavError::InvalidViewportSize {
                width_px: viewport_width_px,
                height_px: 1.0,
            });
        }
        if !padding_ratio.is_finite() || !(0.0..0.45).contains(&padding_ratio) {
            return Err(TimelineNavError::InvalidZoomFactor(padding_ratio));
        }

        let span_ticks = end_tick - start_tick;
        let usable_width = viewport_width_px * (1.0 - 2.0 * padding_ratio);
        let desired_ppt = (f64::from(usable_width) / span_ticks as f64) as f32;
        let clamped_ppt = self.bounds.clamp_horizontal(desired_ppt);
        let pad_ticks =
            (f64::from(viewport_width_px * padding_ratio) / f64::from(clamped_ppt)).round() as u64;
        let target_scroll = start_tick.saturating_sub(pad_ticks);

        let changed = (clamped_ppt - self.current_pixels_per_tick).abs() > f32::EPSILON
            || (clamped_ppt - self.target_pixels_per_tick).abs() > f32::EPSILON
            || *scroll_x_ticks != target_scroll;

        self.current_pixels_per_tick = clamped_ppt;
        self.target_pixels_per_tick = clamped_ppt;
        self.active_anchor = None;
        *scroll_x_ticks = target_scroll;
        Ok(changed)
    }
}

fn interpolate_log(current: f32, target: f32, alpha: f32) -> f32 {
    let ln_cur = current.max(1e-6).ln();
    let ln_tgt = target.max(1e-6).ln();
    (ln_cur + (ln_tgt - ln_cur) * alpha).exp()
}
