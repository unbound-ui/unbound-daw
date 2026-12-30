use unbound_app::ViewBuilder;
use unbound_app::prelude::{ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::audio_widgets::AudioWidgetAction;
use crate::views::audio_widgets::copy::{
    COPY_ACC_METER_CLIP_RESET, COPY_METER_CHANNEL_LEFT, COPY_METER_CHANNEL_MONO,
    COPY_METER_CHANNEL_RIGHT, COPY_METER_CLIP_LAMP_ACTIVE, COPY_METER_CLIP_LAMP_IDLE,
    format_decibel, format_meter_accessible_name,
};

pub const LED_METER_DEFAULT_FLOOR_DBFS: f32 = -60.0;
pub const LED_METER_YELLOW_THRESHOLD_DBFS: f32 = -12.0;
pub const LED_METER_RED_THRESHOLD_DBFS: f32 = -3.0;
pub const LED_METER_CLIP_THRESHOLD_DBFS: f32 = 0.0;
pub const LED_METER_IEC_TICKS_DBFS: [f32; 5] = [-60.0, -24.0, -12.0, -6.0, 0.0];

const IEC_SCALE_KNOTS: [(f32, f32); 5] = [
    (-60.0, 0.0),
    (-24.0, 0.35),
    (-12.0, 0.65),
    (-6.0, 0.825),
    (0.0, 1.0),
];

fn iec_dbfs_to_norm_standard(dbfs: f32) -> f32 {
    if !dbfs.is_finite() || dbfs <= -60.0 {
        return 0.0;
    }
    if dbfs >= 0.0 {
        return 1.0;
    }
    for pair in IEC_SCALE_KNOTS.windows(2) {
        if dbfs >= pair[0].0 && dbfs <= pair[1].0 {
            let t = (dbfs - pair[0].0) / (pair[1].0 - pair[0].0);
            return (pair[0].1 + t * (pair[1].1 - pair[0].1)).clamp(0.0, 1.0);
        }
    }
    0.0
}

fn iec_norm_to_dbfs_standard(norm: f32) -> f32 {
    if !norm.is_finite() || norm <= 0.0 {
        return -60.0;
    }
    if norm >= 1.0 {
        return 0.0;
    }
    for pair in IEC_SCALE_KNOTS.windows(2) {
        if norm >= pair[0].1 && norm <= pair[1].1 {
            let t = (norm - pair[0].1) / (pair[1].1 - pair[0].1);
            return pair[0].0 + t * (pair[1].0 - pair[0].0);
        }
    }
    -60.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterOrientation {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterChannelMode {
    Mono,
    Stereo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LedSegmentZone {
    Green,
    Yellow,
    Red,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LedMeterError {
    InvalidSegmentCount(usize),
    InvalidThresholds,
    InvalidTiming,
    InvalidRmsAlpha(f32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct LedMeterSpec {
    pub id: u64,
    pub label: String,
    pub orientation: MeterOrientation,
    pub channel_mode: MeterChannelMode,
    pub segment_count: usize,
    pub floor_dbfs: f32,
    pub yellow_threshold_dbfs: f32,
    pub red_threshold_dbfs: f32,
    pub clip_threshold_dbfs: f32,
    pub peak_hold_secs: f32,
    pub peak_falloff_db_per_sec: f32,
    pub rms_smoothing_alpha: f32,
}

impl LedMeterSpec {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u64,
        label: impl Into<String>,
        orientation: MeterOrientation,
        channel_mode: MeterChannelMode,
        segment_count: usize,
        floor_dbfs: f32,
        yellow_threshold_dbfs: f32,
        red_threshold_dbfs: f32,
        clip_threshold_dbfs: f32,
        peak_hold_secs: f32,
        peak_falloff_db_per_sec: f32,
        rms_smoothing_alpha: f32,
    ) -> Result<Self, LedMeterError> {
        if !(8..=64).contains(&segment_count) {
            return Err(LedMeterError::InvalidSegmentCount(segment_count));
        }
        if !floor_dbfs.is_finite()
            || !yellow_threshold_dbfs.is_finite()
            || !red_threshold_dbfs.is_finite()
            || !clip_threshold_dbfs.is_finite()
            || !(floor_dbfs < yellow_threshold_dbfs
                && yellow_threshold_dbfs < red_threshold_dbfs
                && red_threshold_dbfs <= clip_threshold_dbfs)
        {
            return Err(LedMeterError::InvalidThresholds);
        }
        if !peak_hold_secs.is_finite()
            || peak_hold_secs < 0.0
            || !peak_falloff_db_per_sec.is_finite()
            || peak_falloff_db_per_sec <= 0.0
        {
            return Err(LedMeterError::InvalidTiming);
        }
        if !rms_smoothing_alpha.is_finite() || !(0.0..=1.0).contains(&rms_smoothing_alpha) {
            return Err(LedMeterError::InvalidRmsAlpha(rms_smoothing_alpha));
        }
        Ok(Self {
            id,
            label: label.into(),
            orientation,
            channel_mode,
            segment_count,
            floor_dbfs,
            yellow_threshold_dbfs,
            red_threshold_dbfs,
            clip_threshold_dbfs,
            peak_hold_secs,
            peak_falloff_db_per_sec,
            rms_smoothing_alpha,
        })
    }

    pub fn segment_zone(&self, segment_dbfs: f32) -> LedSegmentZone {
        if segment_dbfs >= self.red_threshold_dbfs {
            LedSegmentZone::Red
        } else if segment_dbfs >= self.yellow_threshold_dbfs {
            LedSegmentZone::Yellow
        } else {
            LedSegmentZone::Green
        }
    }

    pub fn dbfs_to_norm(&self, dbfs: f32) -> f32 {
        if !dbfs.is_finite() || dbfs <= self.floor_dbfs {
            return 0.0;
        }
        if dbfs >= self.clip_threshold_dbfs {
            return 1.0;
        }
        let span = self.clip_threshold_dbfs - self.floor_dbfs;
        let linear = ((dbfs - self.floor_dbfs) / span).clamp(0.0, 1.0);
        let mapped_db = -60.0 + linear * 60.0;
        iec_dbfs_to_norm_standard(mapped_db)
    }

    pub fn norm_to_dbfs(&self, norm: f32) -> f32 {
        if !norm.is_finite() || norm <= 0.0 {
            return self.floor_dbfs;
        }
        if norm >= 1.0 {
            return self.clip_threshold_dbfs;
        }
        let mapped_db = iec_norm_to_dbfs_standard(norm);
        let linear = ((mapped_db + 60.0) / 60.0).clamp(0.0, 1.0);
        self.floor_dbfs + linear * (self.clip_threshold_dbfs - self.floor_dbfs)
    }

    pub fn segment_threshold_dbfs(&self, segment_index: usize) -> f32 {
        let frac = (segment_index + 1) as f32 / self.segment_count as f32;
        self.norm_to_dbfs(frac)
    }

    pub fn lit_segment_count(&self, dbfs: f32) -> usize {
        if !dbfs.is_finite() || dbfs <= self.floor_dbfs {
            return 0;
        }
        let mut count = 0;
        for idx in 0..self.segment_count {
            if dbfs >= self.segment_threshold_dbfs(idx) - 1e-4 {
                count = idx + 1;
            }
        }
        count
    }
}

pub fn linear_amplitude_to_dbfs(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= 1e-6 {
        return f32::NEG_INFINITY;
    }
    (20.0 * linear.log10()).min(6.0)
}

pub fn clip_lamp_rect(spec: &LedMeterSpec, canvas_size: Vec2) -> Rect {
    let w = canvas_size.x.max(44.0);
    let h = canvas_size.y.max(44.0);
    let pad = 6.0;
    match spec.orientation {
        MeterOrientation::Vertical => {
            let clip_h = 8.0;
            Rect::new(pad, pad, (w - pad * 2.0).max(12.0), clip_h)
        }
        MeterOrientation::Horizontal => {
            let label_w = 14.0;
            let clip_w = 10.0;
            let bar_left = pad + label_w + 2.0;
            let bar_right = (w - pad - clip_w - 4.0).max(bar_left + 16.0);
            Rect::new(bar_right + 4.0, pad, clip_w, (h - pad * 2.0).max(12.0))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelMeterState {
    pub peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub hold_dbfs: f32,
    pub hold_timer_secs: f32,
    pub clipped: bool,
}

impl Default for ChannelMeterState {
    fn default() -> Self {
        Self {
            peak_dbfs: f32::NEG_INFINITY,
            rms_dbfs: f32::NEG_INFINITY,
            hold_dbfs: f32::NEG_INFINITY,
            hold_timer_secs: 0.0,
            clipped: false,
        }
    }
}

impl ChannelMeterState {
    pub fn update(&mut self, peak_linear: f32, rms_linear: f32, dt_secs: f32, spec: &LedMeterSpec) {
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs
        } else {
            0.0
        };
        let incoming_peak = linear_amplitude_to_dbfs(peak_linear);
        let incoming_rms = linear_amplitude_to_dbfs(rms_linear);

        self.peak_dbfs = incoming_peak;
        if incoming_rms.is_finite() && incoming_rms > spec.floor_dbfs {
            if self.rms_dbfs.is_finite() && self.rms_dbfs > spec.floor_dbfs {
                let a = spec.rms_smoothing_alpha;
                self.rms_dbfs = self.rms_dbfs * (1.0 - a) + incoming_rms * a;
            } else {
                self.rms_dbfs = incoming_rms;
            }
        } else {
            self.rms_dbfs = f32::NEG_INFINITY;
        }

        if incoming_peak >= spec.clip_threshold_dbfs {
            self.clipped = true;
        }

        if incoming_peak > spec.floor_dbfs && incoming_peak >= self.hold_dbfs {
            self.hold_dbfs = incoming_peak.min(spec.clip_threshold_dbfs);
            self.hold_timer_secs = spec.peak_hold_secs;
            return;
        }

        if !self.hold_dbfs.is_finite() || self.hold_dbfs <= spec.floor_dbfs {
            self.hold_dbfs = f32::NEG_INFINITY;
            self.hold_timer_secs = 0.0;
            return;
        }

        if self.hold_timer_secs > 0.0 {
            let remaining = self.hold_timer_secs - dt;
            if remaining >= 0.0 {
                self.hold_timer_secs = remaining;
                return;
            }
            self.hold_timer_secs = 0.0;
            self.hold_dbfs -= spec.peak_falloff_db_per_sec * (-remaining);
        } else {
            self.hold_dbfs -= spec.peak_falloff_db_per_sec * dt;
        }

        if self.hold_dbfs <= spec.floor_dbfs {
            self.hold_dbfs = f32::NEG_INFINITY;
        }
    }

    pub fn reset_clip(&mut self) -> bool {
        let was_clipped = self.clipped;
        self.clipped = false;
        was_clipped
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LedMeterState {
    pub spec: LedMeterSpec,
    pub left: ChannelMeterState,
    pub right: ChannelMeterState,
    pub revision: u64,
}

impl LedMeterState {
    pub fn new(spec: LedMeterSpec) -> Self {
        Self {
            spec,
            left: ChannelMeterState::default(),
            right: ChannelMeterState::default(),
            revision: 0,
        }
    }

    pub fn update_stereo(
        &mut self,
        left_peak: f32,
        right_peak: f32,
        left_rms: f32,
        right_rms: f32,
        dt_secs: f32,
    ) {
        self.left.update(left_peak, left_rms, dt_secs, &self.spec);
        self.right
            .update(right_peak, right_rms, dt_secs, &self.spec);
        self.revision = self.revision.saturating_add(1);
    }

    pub fn update_mono(&mut self, peak: f32, rms: f32, dt_secs: f32) {
        self.left.update(peak, rms, dt_secs, &self.spec);
        self.right = self.left;
        self.revision = self.revision.saturating_add(1);
    }

    pub fn is_clipped(&self) -> bool {
        match self.spec.channel_mode {
            MeterChannelMode::Mono => self.left.clipped,
            MeterChannelMode::Stereo => self.left.clipped || self.right.clipped,
        }
    }

    pub fn reset_clip(&mut self) -> bool {
        let changed_l = self.left.reset_clip();
        let changed_r = self.right.reset_clip();
        if changed_l || changed_r {
            self.revision = self.revision.saturating_add(1);
            true
        } else {
            false
        }
    }

    pub fn hit_test_clip_lamp(&self, point: Vec2, canvas_size: Vec2) -> bool {
        if !point.x.is_finite() || !point.y.is_finite() {
            return false;
        }
        let rect = clip_lamp_rect(&self.spec, canvas_size);
        point.x >= rect.origin.x
            && point.x <= rect.origin.x + rect.size.x
            && point.y >= rect.origin.y
            && point.y <= rect.origin.y + rect.size.y
    }

    pub fn click_at(&mut self, point: Vec2, canvas_size: Vec2) -> bool {
        if self.hit_test_clip_lamp(point, canvas_size) {
            self.reset_clip()
        } else {
            false
        }
    }
}

fn zone_colors(zone: LedSegmentZone, dark: bool) -> (Draw2dColor, Draw2dColor, Draw2dColor) {
    match zone {
        LedSegmentZone::Green => {
            let lit = if dark {
                Draw2dColor::Rgba([46, 214, 118, 255])
            } else {
                Draw2dColor::Rgba([28, 174, 92, 255])
            };
            let rms = Draw2dColor::Rgba([144, 255, 190, 255]);
            let dim = if dark {
                Draw2dColor::Rgba([20, 44, 32, 255])
            } else {
                Draw2dColor::Rgba([202, 220, 210, 255])
            };
            (lit, rms, dim)
        }
        LedSegmentZone::Yellow => {
            let lit = if dark {
                Draw2dColor::Rgba([248, 198, 52, 255])
            } else {
                Draw2dColor::Rgba([218, 158, 18, 255])
            };
            let rms = Draw2dColor::Rgba([255, 232, 148, 255]);
            let dim = if dark {
                Draw2dColor::Rgba([54, 44, 20, 255])
            } else {
                Draw2dColor::Rgba([228, 220, 196, 255])
            };
            (lit, rms, dim)
        }
        LedSegmentZone::Red => {
            let lit = if dark {
                Draw2dColor::Rgba([244, 72, 72, 255])
            } else {
                Draw2dColor::Rgba([216, 44, 44, 255])
            };
            let rms = Draw2dColor::Rgba([255, 168, 168, 255]);
            let dim = if dark {
                Draw2dColor::Rgba([56, 22, 24, 255])
            } else {
                Draw2dColor::Rgba([228, 202, 204, 255])
            };
            (lit, rms, dim)
        }
    }
}

pub fn build_led_meter_draw_commands(
    state: &LedMeterState,
    dark: bool,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(44.0);
    let h = canvas_size.y.max(44.0);

    let bg = if dark {
        Draw2dColor::Rgba([16, 20, 28, 255])
    } else {
        Draw2dColor::Rgba([234, 238, 245, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([52, 60, 76, 255])
    } else {
        Draw2dColor::Rgba([188, 196, 210, 255])
    };
    let hold_color = if dark {
        Draw2dColor::Rgba([244, 248, 255, 255])
    } else {
        Draw2dColor::Rgba([24, 30, 42, 255])
    };
    let label_color = if dark {
        Draw2dColor::Rgba([164, 174, 192, 255])
    } else {
        Draw2dColor::Rgba([64, 72, 88, 255])
    };
    let tick_color = if dark {
        Draw2dColor::Rgba([92, 104, 126, 200])
    } else {
        Draw2dColor::Rgba([128, 138, 156, 200])
    };

    let channels: Vec<(&str, &ChannelMeterState)> = match state.spec.channel_mode {
        MeterChannelMode::Mono => vec![(COPY_METER_CHANNEL_MONO, &state.left)],
        MeterChannelMode::Stereo => vec![
            (COPY_METER_CHANNEL_LEFT, &state.left),
            (COPY_METER_CHANNEL_RIGHT, &state.right),
        ],
    };

    let mut cmds = Vec::with_capacity(state.spec.segment_count * channels.len() + 32);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [5.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    match state.spec.orientation {
        MeterOrientation::Vertical => {
            let pad = 6.0;
            let clip_h = 8.0;
            let footer_h = 14.0;
            let bar_top = pad + clip_h + 4.0;
            let bar_bottom = (h - pad - footer_h).max(bar_top + 16.0);
            let bar_h = bar_bottom - bar_top;
            let gap_x = 5.0;
            let inner_w =
                (w - pad * 2.0 - gap_x * (channels.len().saturating_sub(1) as f32)).max(12.0);
            let ch_w = inner_w / channels.len() as f32;
            let seg_gap = 2.0;
            let seg_count = state.spec.segment_count;
            let seg_h = ((bar_h - seg_gap * (seg_count.saturating_sub(1) as f32))
                / seg_count as f32)
                .max(2.0);

            for tick_db in LED_METER_IEC_TICKS_DBFS {
                let tick_y = bar_bottom - state.spec.dbfs_to_norm(tick_db) * bar_h;
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(1.5, tick_y),
                    end: Vec2::new(pad - 1.0, tick_y),
                    color: tick_color,
                    width: 1.0,
                    opacity: 0.9,
                });
            }

            for (ch_idx, (ch_label, ch)) in channels.iter().enumerate() {
                let x = pad + ch_idx as f32 * (ch_w + gap_x);

                let clip_fill = if ch.clipped {
                    Draw2dColor::Rgba([255, 56, 68, 255])
                } else if dark {
                    Draw2dColor::Rgba([58, 24, 28, 255])
                } else {
                    Draw2dColor::Rgba([222, 198, 202, 255])
                };
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(x, pad, ch_w, clip_h),
                    radii: [2.0; 4],
                    fill: clip_fill,
                    stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });

                let lit_peak = state.spec.lit_segment_count(ch.peak_dbfs);
                let lit_rms = state.spec.lit_segment_count(ch.rms_dbfs);

                for seg_idx in 0..seg_count {
                    let seg_db = state.spec.segment_threshold_dbfs(seg_idx);
                    let zone = state.spec.segment_zone(seg_db);
                    let (lit_c, rms_c, dim_c) = zone_colors(zone, dark);
                    let is_peak_lit = seg_idx < lit_peak;
                    let is_rms_lit = seg_idx < lit_rms;
                    let y = bar_bottom - (seg_idx as f32 + 1.0) * seg_h - seg_idx as f32 * seg_gap;

                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: Rect::new(x, y, ch_w, seg_h),
                        radii: [1.5; 4],
                        fill: if is_peak_lit { lit_c } else { dim_c },
                        stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
                        stroke_width: 0.0,
                        opacity: 1.0,
                    });

                    if is_rms_lit {
                        let rms_w = (ch_w * 0.36).max(2.0);
                        cmds.push(Draw2dCommand::Rect {
                            rect: Rect::new(
                                x + (ch_w - rms_w) * 0.5,
                                y + 0.5,
                                rms_w,
                                (seg_h - 1.0).max(1.0),
                            ),
                            fill: rms_c,
                            stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
                            stroke_width: 0.0,
                            opacity: 0.9,
                        });
                    }
                }

                if ch.hold_dbfs.is_finite() && ch.hold_dbfs > state.spec.floor_dbfs {
                    let hold_norm = state.spec.dbfs_to_norm(ch.hold_dbfs);
                    let hold_y = bar_bottom - hold_norm * bar_h;
                    cmds.push(Draw2dCommand::Line {
                        start: Vec2::new(x, hold_y),
                        end: Vec2::new(x + ch_w, hold_y),
                        color: hold_color,
                        width: 2.0,
                        opacity: 1.0,
                    });
                }

                cmds.push(Draw2dCommand::text(
                    Rect::new(x, bar_bottom + 2.0, ch_w, footer_h),
                    *ch_label,
                    9.5,
                    label_color,
                ));
            }
        }
        MeterOrientation::Horizontal => {
            let pad = 6.0;
            let label_w = 14.0;
            let clip_w = 10.0;
            let bar_left = pad + label_w + 2.0;
            let bar_right = (w - pad - clip_w - 4.0).max(bar_left + 16.0);
            let bar_w = bar_right - bar_left;
            let gap_y = 5.0;
            let inner_h =
                (h - pad * 2.0 - gap_y * (channels.len().saturating_sub(1) as f32)).max(12.0);
            let ch_h = inner_h / channels.len() as f32;
            let seg_gap = 2.0;
            let seg_count = state.spec.segment_count;
            let seg_w = ((bar_w - seg_gap * (seg_count.saturating_sub(1) as f32))
                / seg_count as f32)
                .max(2.0);

            for tick_db in LED_METER_IEC_TICKS_DBFS {
                let tick_x = bar_left + state.spec.dbfs_to_norm(tick_db) * bar_w;
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(tick_x, 1.5),
                    end: Vec2::new(tick_x, pad - 1.0),
                    color: tick_color,
                    width: 1.0,
                    opacity: 0.9,
                });
            }

            for (ch_idx, (ch_label, ch)) in channels.iter().enumerate() {
                let y = pad + ch_idx as f32 * (ch_h + gap_y);

                cmds.push(Draw2dCommand::text(
                    Rect::new(pad, y, label_w, ch_h),
                    *ch_label,
                    9.5,
                    label_color,
                ));

                let lit_peak = state.spec.lit_segment_count(ch.peak_dbfs);
                let lit_rms = state.spec.lit_segment_count(ch.rms_dbfs);

                for seg_idx in 0..seg_count {
                    let seg_db = state.spec.segment_threshold_dbfs(seg_idx);
                    let zone = state.spec.segment_zone(seg_db);
                    let (lit_c, rms_c, dim_c) = zone_colors(zone, dark);
                    let is_peak_lit = seg_idx < lit_peak;
                    let is_rms_lit = seg_idx < lit_rms;
                    let x = bar_left + seg_idx as f32 * (seg_w + seg_gap);

                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: Rect::new(x, y, seg_w, ch_h),
                        radii: [1.5; 4],
                        fill: if is_peak_lit { lit_c } else { dim_c },
                        stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
                        stroke_width: 0.0,
                        opacity: 1.0,
                    });

                    if is_rms_lit {
                        let rms_h = (ch_h * 0.38).max(2.0);
                        cmds.push(Draw2dCommand::Rect {
                            rect: Rect::new(
                                x + 0.5,
                                y + (ch_h - rms_h) * 0.5,
                                (seg_w - 1.0).max(1.0),
                                rms_h,
                            ),
                            fill: rms_c,
                            stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
                            stroke_width: 0.0,
                            opacity: 0.9,
                        });
                    }
                }

                if ch.hold_dbfs.is_finite() && ch.hold_dbfs > state.spec.floor_dbfs {
                    let hold_norm = state.spec.dbfs_to_norm(ch.hold_dbfs);
                    let hold_x = bar_left + hold_norm * bar_w;
                    cmds.push(Draw2dCommand::Line {
                        start: Vec2::new(hold_x, y),
                        end: Vec2::new(hold_x, y + ch_h),
                        color: hold_color,
                        width: 2.0,
                        opacity: 1.0,
                    });
                }

                let clip_fill = if ch.clipped {
                    Draw2dColor::Rgba([255, 56, 68, 255])
                } else if dark {
                    Draw2dColor::Rgba([58, 24, 28, 255])
                } else {
                    Draw2dColor::Rgba([222, 198, 202, 255])
                };
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(bar_right + 4.0, y, clip_w, ch_h),
                    radii: [2.0; 4],
                    fill: clip_fill,
                    stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        }
    }

    cmds
}

pub fn build_led_meter_widget(
    state: &LedMeterState,
    dark: bool,
    canvas_size: Vec2,
    view: &mut ViewBuilder<'_>,
) {
    let widget_id = state.spec.id;
    let clipped = state.is_clipped();
    let acc_name = format_meter_accessible_name(&state.spec.label, clipped);
    let container_w = canvas_size.x.max(44.0);

    let col_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(container_w))
        .gap(4.0);
    view.container(widget_id, col_desc, |col| {
        col.text(
            widget_id ^ 0x4D45_5452_0001,
            state.spec.label.clone(),
            TextStyle::sized(11.0),
        );

        let clip_lamp_label = if clipped {
            COPY_METER_CLIP_LAMP_ACTIVE
        } else {
            COPY_METER_CLIP_LAMP_IDLE
        };
        let clip_lamp_btn = ButtonDesc::new(Rect::ZERO, clip_lamp_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_METER_CLIP_RESET);
        col.button_action(
            widget_id ^ 0x4D45_5452_0004,
            clip_lamp_btn,
            AudioWidgetAction::ResetMeterClip { widget_id },
        );

        let cmds = build_led_meter_draw_commands(state, dark, canvas_size);
        let canvas_key = widget_id ^ 0x4D45_5452_0002;
        col.canvas_draw_list(canvas_key, Some(canvas_size), cmds);
        col.declare_semantic(canvas_key, Role::Meter, acc_name);

        let readout = match state.spec.channel_mode {
            MeterChannelMode::Mono => format_decibel(
                f64::from(state.left.peak_dbfs),
                f64::from(state.spec.floor_dbfs),
            ),
            MeterChannelMode::Stereo => format!(
                "{} {} / {} {}",
                COPY_METER_CHANNEL_LEFT,
                format_decibel(
                    f64::from(state.left.peak_dbfs),
                    f64::from(state.spec.floor_dbfs)
                ),
                COPY_METER_CHANNEL_RIGHT,
                format_decibel(
                    f64::from(state.right.peak_dbfs),
                    f64::from(state.spec.floor_dbfs)
                ),
            ),
        };
        col.text(
            widget_id ^ 0x4D45_5452_0003,
            readout,
            TextStyle::sized(10.0),
        );
    });
}
