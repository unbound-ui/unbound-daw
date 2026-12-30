use unbound_ui::math::Rect;

use crate::views::foley_timeline_canvas_ui::copy::{
    COPY_DEFAULT_ASSET_BODY, COPY_DEFAULT_ASSET_ONSET, COPY_DEFAULT_ASSET_SUB,
    COPY_DEFAULT_ASSET_TAIL, COPY_LAYER_BODY, COPY_LAYER_ONSET, COPY_LAYER_SUB_IMPACT,
    COPY_LAYER_TAIL,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const FOLEY_LAYER_COUNT: usize = 4;
pub const FOLEY_WAVEFORM_PEAK_COUNT: usize = 48;
pub const FOLEY_COMPOSITE_PEAK_COUNT: usize = 64;
pub const FOLEY_OFFSET_MIN_MS: f32 = -250.0;
pub const FOLEY_OFFSET_MAX_MS: f32 = 500.0;
pub const FOLEY_MIN_DURATION_MS: f32 = 20.0;
pub const FOLEY_MAX_DURATION_MS: f32 = 4000.0;
pub const FOLEY_SNAP_THRESHOLD_MS: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoleyLayerDragHandle {
    ClipBodyOffset,
    FadeInHandle,
    FadeOutHandle,
    SyncAnchorLine,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoleyLayerLaneVm {
    pub layer_index: u8,
    pub role_label_zh: String,
    pub asset_name_zh: String,
    pub enabled: bool,
    pub muted: bool,
    pub soloed: bool,
    pub seed_locked: bool,
    pub polarity_invert: bool,
    pub offset_ms: f32,
    pub duration_ms: f32,
    pub fade_in_ms: f32,
    pub fade_out_ms: f32,
    pub gain_db: f32,
    pub peak_level_norm: f32,
    pub waveform_peaks: [f32; FOLEY_WAVEFORM_PEAK_COUNT],
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoleyTimelineCanvasState {
    pub theme_id: DawThemeId,
    pub view_start_ms: f32,
    pub view_end_ms: f32,
    pub anchor_ms: f32,
    pub transient_snap_enabled: bool,
    pub selected_layer_index: u8,
    pub playhead_ms: Option<f32>,
    pub layers: [FoleyLayerLaneVm; FOLEY_LAYER_COUNT],
    pub composite_envelope_peaks: [f32; FOLEY_COMPOSITE_PEAK_COUNT],
    pub composite_true_peak_dbtp: f32,
    pub limiter_gr_db: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FoleyTimelineCanvasAction {
    SelectLayer(u8),
    ToggleLayerMute(u8),
    ToggleLayerSolo(u8),
    ToggleLayerPolarity(u8),
    ToggleTransientSnap(bool),
    DragLayerOffsetMs {
        layer_index: u8,
        offset_ms: f32,
    },
    DragLayerFadeMs {
        layer_index: u8,
        is_fade_in: bool,
        duration_ms: f32,
    },
    AutoAlignLayerPhase(u8),
    TriggerAuditionComposite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FoleyTimelineRenderStats {
    pub total_primitives: usize,
    pub ruler_primitives: usize,
    pub layers_primitives: usize,
    pub composite_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoleyLaneGeometry {
    pub row_rect: Rect,
    pub header_rect: Rect,
    pub timeline_rect: Rect,
    pub solo_btn: Rect,
    pub mute_btn: Rect,
    pub polarity_btn: Rect,
    pub align_btn: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FoleyTimelineLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub header_width: f32,
    pub ruler_rect: Rect,
    pub snap_btn_rect: Rect,
    pub audition_btn_rect: Rect,
    pub timeline_x: f32,
    pub timeline_w: f32,
    pub lanes_top: f32,
    pub lane_height: f32,
    pub lane_gap: f32,
    pub lanes: [FoleyLaneGeometry; FOLEY_LAYER_COUNT],
    pub composite_rect: Rect,
    pub composite_info_rect: Rect,
    pub composite_wave_rect: Rect,
}

impl FoleyTimelineLayoutMetrics {
    #[must_use]
    pub fn compute(width_px: f32, height_px: f32) -> Self {
        let width = sanitize_finite(width_px, 960.0).max(560.0);
        let height = sanitize_finite(height_px, 520.0).max(360.0);
        let pad = 10.0;
        let ruler_h = 44.0;
        let composite_h = (height * 0.22).clamp(84.0, 124.0);
        let header_w = (width * 0.24).clamp(176.0, 236.0);
        let timeline_x = pad + header_w + 8.0;
        let timeline_w = (width - timeline_x - pad).max(260.0);
        let ruler_rect = Rect::new(pad, pad, width - pad * 2.0, ruler_h);
        let snap_btn_rect = Rect::new(pad + 8.0, pad + 18.0, 74.0, 20.0);
        let audition_btn_rect = Rect::new(pad + 88.0, pad + 18.0, 76.0, 20.0);

        let lanes_top = pad + ruler_h + 6.0;
        let composite_y = height - pad - composite_h;
        let lanes_avail_h = (composite_y - lanes_top - 8.0).max(160.0);
        let lane_gap = 6.0;
        let lane_height = ((lanes_avail_h - lane_gap * 3.0) / 4.0).max(36.0);

        let mut lanes = [FoleyLaneGeometry {
            row_rect: Rect::ZERO,
            header_rect: Rect::ZERO,
            timeline_rect: Rect::ZERO,
            solo_btn: Rect::ZERO,
            mute_btn: Rect::ZERO,
            polarity_btn: Rect::ZERO,
            align_btn: Rect::ZERO,
        }; FOLEY_LAYER_COUNT];

        for (idx, slot) in lanes.iter_mut().enumerate() {
            let y = lanes_top + idx as f32 * (lane_height + lane_gap);
            let row_rect = Rect::new(pad, y, width - pad * 2.0, lane_height);
            let header_rect = Rect::new(pad, y, header_w, lane_height);
            let timeline_rect = Rect::new(timeline_x, y, timeline_w, lane_height);
            let btn_y = y + (lane_height - 20.0).max(2.0);
            let btn_w = 22.0;
            let btn_h = 18.0;
            let bx0 = pad + 8.0;
            let solo_btn = Rect::new(bx0, btn_y, btn_w, btn_h);
            let mute_btn = Rect::new(bx0 + 26.0, btn_y, btn_w, btn_h);
            let polarity_btn = Rect::new(bx0 + 52.0, btn_y, btn_w, btn_h);
            let align_btn = Rect::new(bx0 + 78.0, btn_y, btn_w, btn_h);
            *slot = FoleyLaneGeometry {
                row_rect,
                header_rect,
                timeline_rect,
                solo_btn,
                mute_btn,
                polarity_btn,
                align_btn,
            };
        }

        let composite_rect = Rect::new(pad, composite_y, width - pad * 2.0, composite_h);
        let composite_info_rect = Rect::new(pad, composite_y, header_w, composite_h);
        let composite_wave_rect = Rect::new(timeline_x, composite_y, timeline_w, composite_h);

        Self {
            width,
            height,
            header_width: header_w,
            ruler_rect,
            snap_btn_rect,
            audition_btn_rect,
            timeline_x,
            timeline_w,
            lanes_top,
            lane_height,
            lane_gap,
            lanes,
            composite_rect,
            composite_info_rect,
            composite_wave_rect,
        }
    }

    #[must_use]
    pub fn ms_to_x(&self, state: &FoleyTimelineCanvasState, ms: f32) -> f32 {
        let (start, span) = state.valid_time_window();
        let t = (sanitize_finite(ms, 0.0) - start) / span;
        self.timeline_x + t * self.timeline_w
    }

    #[must_use]
    pub fn x_to_ms(&self, state: &FoleyTimelineCanvasState, x: f32) -> f32 {
        let (start, span) = state.valid_time_window();
        let t = (sanitize_finite(x, self.timeline_x) - self.timeline_x) / self.timeline_w.max(1.0);
        start + t * span
    }

    #[must_use]
    pub fn clip_rect(&self, state: &FoleyTimelineCanvasState, lane_index: usize) -> Rect {
        let lane = &state.layers[lane_index % FOLEY_LAYER_COUNT];
        let geom = self.lanes[lane_index % FOLEY_LAYER_COUNT];
        let dur = sanitize_finite(lane.duration_ms, 120.0)
            .clamp(FOLEY_MIN_DURATION_MS, FOLEY_MAX_DURATION_MS);
        let off =
            sanitize_finite(lane.offset_ms, 0.0).clamp(FOLEY_OFFSET_MIN_MS, FOLEY_OFFSET_MAX_MS);
        let raw_x0 = self.ms_to_x(state, state.anchor_ms + off);
        let raw_x1 = self.ms_to_x(state, state.anchor_ms + off + dur);
        let min_x = geom.timeline_rect.origin.x;
        let max_x = geom.timeline_rect.origin.x + geom.timeline_rect.size.x;
        let x0 = raw_x0.clamp(min_x, max_x - 8.0);
        let x1 = raw_x1.clamp(x0 + 8.0, max_x);
        Rect::new(
            x0,
            geom.timeline_rect.origin.y + 4.0,
            (x1 - x0).max(8.0),
            (geom.timeline_rect.size.y - 8.0).max(16.0),
        )
    }

    #[must_use]
    pub fn fade_in_handle_rect(&self, state: &FoleyTimelineCanvasState, lane_index: usize) -> Rect {
        let lane = &state.layers[lane_index % FOLEY_LAYER_COUNT];
        let clip = self.clip_rect(state, lane_index);
        let dur = sanitize_finite(lane.duration_ms, 120.0)
            .clamp(FOLEY_MIN_DURATION_MS, FOLEY_MAX_DURATION_MS);
        let fade_in = sanitize_finite(lane.fade_in_ms, 0.0).clamp(0.0, dur * 0.5);
        let frac = (fade_in / dur).clamp(0.0, 0.5);
        let cx = clip.origin.x + clip.size.x * frac;
        let cy = clip.origin.y + 6.0;
        Rect::new(cx - 7.0, cy - 6.0, 14.0, 14.0)
    }

    #[must_use]
    pub fn fade_out_handle_rect(
        &self,
        state: &FoleyTimelineCanvasState,
        lane_index: usize,
    ) -> Rect {
        let lane = &state.layers[lane_index % FOLEY_LAYER_COUNT];
        let clip = self.clip_rect(state, lane_index);
        let dur = sanitize_finite(lane.duration_ms, 120.0)
            .clamp(FOLEY_MIN_DURATION_MS, FOLEY_MAX_DURATION_MS);
        let fade_out = sanitize_finite(lane.fade_out_ms, 0.0).clamp(0.0, dur * 0.5);
        let frac = (fade_out / dur).clamp(0.0, 0.5);
        let cx = clip.origin.x + clip.size.x * (1.0 - frac);
        let cy = clip.origin.y + 6.0;
        Rect::new(cx - 7.0, cy - 6.0, 14.0, 14.0)
    }
}

impl FoleyTimelineCanvasState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        let onset_peaks = synth_envelope_peaks(0.95, 0.14, 0.9);
        let body_peaks = synth_envelope_peaks(0.84, 0.35, 1.4);
        let tail_peaks = synth_envelope_peaks(0.62, 0.62, 2.1);
        let sub_peaks = synth_envelope_peaks(0.92, 0.48, 0.6);
        let layers = [
            FoleyLayerLaneVm {
                layer_index: 0,
                role_label_zh: COPY_LAYER_ONSET.to_string(),
                asset_name_zh: COPY_DEFAULT_ASSET_ONSET.to_string(),
                enabled: true,
                muted: false,
                soloed: false,
                seed_locked: true,
                polarity_invert: false,
                offset_ms: 0.0,
                duration_ms: 140.0,
                fade_in_ms: 6.0,
                fade_out_ms: 28.0,
                gain_db: 0.0,
                peak_level_norm: 0.88,
                waveform_peaks: onset_peaks,
            },
            FoleyLayerLaneVm {
                layer_index: 1,
                role_label_zh: COPY_LAYER_BODY.to_string(),
                asset_name_zh: COPY_DEFAULT_ASSET_BODY.to_string(),
                enabled: true,
                muted: false,
                soloed: false,
                seed_locked: false,
                polarity_invert: false,
                offset_ms: 12.5,
                duration_ms: 290.0,
                fade_in_ms: 18.0,
                fade_out_ms: 65.0,
                gain_db: -1.5,
                peak_level_norm: 0.78,
                waveform_peaks: body_peaks,
            },
            FoleyLayerLaneVm {
                layer_index: 2,
                role_label_zh: COPY_LAYER_TAIL.to_string(),
                asset_name_zh: COPY_DEFAULT_ASSET_TAIL.to_string(),
                enabled: true,
                muted: false,
                soloed: false,
                seed_locked: false,
                polarity_invert: false,
                offset_ms: 48.0,
                duration_ms: 420.0,
                fade_in_ms: 45.0,
                fade_out_ms: 140.0,
                gain_db: -4.2,
                peak_level_norm: 0.56,
                waveform_peaks: tail_peaks,
            },
            FoleyLayerLaneVm {
                layer_index: 3,
                role_label_zh: COPY_LAYER_SUB_IMPACT.to_string(),
                asset_name_zh: COPY_DEFAULT_ASSET_SUB.to_string(),
                enabled: true,
                muted: false,
                soloed: false,
                seed_locked: false,
                polarity_invert: false,
                offset_ms: -4.0,
                duration_ms: 340.0,
                fade_in_ms: 4.0,
                fade_out_ms: 110.0,
                gain_db: -0.8,
                peak_level_norm: 0.86,
                waveform_peaks: sub_peaks,
            },
        ];

        let mut state = Self {
            theme_id,
            view_start_ms: -80.0,
            view_end_ms: 520.0,
            anchor_ms: 0.0,
            transient_snap_enabled: true,
            selected_layer_index: 0,
            playhead_ms: Some(36.0),
            layers,
            composite_envelope_peaks: [0.0; FOLEY_COMPOSITE_PEAK_COUNT],
            composite_true_peak_dbtp: -1.1,
            limiter_gr_db: 1.8,
        };
        state.recompute_composite_envelope();
        state
    }

    #[must_use]
    pub fn valid_time_window(&self) -> (f32, f32) {
        let start = sanitize_finite(self.view_start_ms, -80.0);
        let end = sanitize_finite(self.view_end_ms, 520.0);
        if end > start + 20.0 {
            (start, end - start)
        } else {
            (-80.0, 600.0)
        }
    }

    #[must_use]
    pub fn any_layer_soloed(&self) -> bool {
        self.layers.iter().any(|l| l.soloed)
    }

    #[must_use]
    pub fn is_layer_audible(&self, layer_index: usize) -> bool {
        let Some(layer) = self.layers.get(layer_index) else {
            return false;
        };
        if !layer.enabled || layer.muted {
            return false;
        }
        if self.any_layer_soloed() {
            layer.soloed
        } else {
            true
        }
    }

    pub fn recompute_composite_envelope(&mut self) {
        let (start, span) = self.valid_time_window();
        let mut peaks = [0.0_f32; FOLEY_COMPOSITE_PEAK_COUNT];
        for (bin, slot) in peaks.iter_mut().enumerate() {
            let t_ms = start + (bin as f32 + 0.5) / FOLEY_COMPOSITE_PEAK_COUNT as f32 * span;
            let mut sum = 0.0_f32;
            for idx in 0..FOLEY_LAYER_COUNT {
                if !self.is_layer_audible(idx) {
                    continue;
                }
                let layer = &self.layers[idx];
                let layer_start = self.anchor_ms + layer.offset_ms;
                let dur = layer
                    .duration_ms
                    .clamp(FOLEY_MIN_DURATION_MS, FOLEY_MAX_DURATION_MS);
                if t_ms < layer_start || t_ms > layer_start + dur {
                    continue;
                }
                let local_ms = t_ms - layer_start;
                let norm_pos = (local_ms / dur).clamp(0.0, 0.999);
                let peak_idx = ((norm_pos * FOLEY_WAVEFORM_PEAK_COUNT as f32) as usize)
                    .min(FOLEY_WAVEFORM_PEAK_COUNT - 1);
                let mut amp = sanitize_finite(layer.waveform_peaks[peak_idx], 0.0).clamp(0.0, 1.0);
                if layer.fade_in_ms > 0.01 && local_ms < layer.fade_in_ms {
                    amp *= (local_ms / layer.fade_in_ms).clamp(0.0, 1.0);
                }
                let remain = dur - local_ms;
                if layer.fade_out_ms > 0.01 && remain < layer.fade_out_ms {
                    amp *= (remain / layer.fade_out_ms).clamp(0.0, 1.0);
                }
                let gain_lin = 10.0_f32.powf(layer.gain_db.clamp(-60.0, 12.0) / 20.0);
                sum += amp * gain_lin * 0.52;
            }
            *slot = sum.clamp(0.0, 1.0);
        }
        self.composite_envelope_peaks = peaks;
    }

    pub fn apply_action(&mut self, action: FoleyTimelineCanvasAction) {
        match action {
            FoleyTimelineCanvasAction::SelectLayer(idx) => {
                if (idx as usize) < FOLEY_LAYER_COUNT {
                    self.selected_layer_index = idx;
                }
            }
            FoleyTimelineCanvasAction::ToggleLayerMute(idx) => {
                if let Some(layer) = self.layers.get_mut(idx as usize) {
                    layer.muted = !layer.muted;
                    self.recompute_composite_envelope();
                }
            }
            FoleyTimelineCanvasAction::ToggleLayerSolo(idx) => {
                if let Some(layer) = self.layers.get_mut(idx as usize) {
                    layer.soloed = !layer.soloed;
                    self.recompute_composite_envelope();
                }
            }
            FoleyTimelineCanvasAction::ToggleLayerPolarity(idx) => {
                if let Some(layer) = self.layers.get_mut(idx as usize) {
                    layer.polarity_invert = !layer.polarity_invert;
                }
            }
            FoleyTimelineCanvasAction::ToggleTransientSnap(enabled) => {
                self.transient_snap_enabled = enabled;
            }
            FoleyTimelineCanvasAction::DragLayerOffsetMs {
                layer_index,
                offset_ms,
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index as usize) {
                    let mut next = sanitize_finite(offset_ms, layer.offset_ms)
                        .clamp(FOLEY_OFFSET_MIN_MS, FOLEY_OFFSET_MAX_MS);
                    if self.transient_snap_enabled && next.abs() <= FOLEY_SNAP_THRESHOLD_MS {
                        next = 0.0;
                    }
                    layer.offset_ms = (next * 100.0).round() / 100.0;
                    self.selected_layer_index = layer_index;
                    self.recompute_composite_envelope();
                }
            }
            FoleyTimelineCanvasAction::DragLayerFadeMs {
                layer_index,
                is_fade_in,
                duration_ms,
            } => {
                if let Some(layer) = self.layers.get_mut(layer_index as usize) {
                    let max_fade = layer
                        .duration_ms
                        .clamp(FOLEY_MIN_DURATION_MS, FOLEY_MAX_DURATION_MS)
                        * 0.5;
                    let clamped = sanitize_finite(duration_ms, 0.0).clamp(0.0, max_fade);
                    let rounded = (clamped * 10.0).round() / 10.0;
                    if is_fade_in {
                        layer.fade_in_ms = rounded;
                    } else {
                        layer.fade_out_ms = rounded;
                    }
                    self.selected_layer_index = layer_index;
                    self.recompute_composite_envelope();
                }
            }
            FoleyTimelineCanvasAction::AutoAlignLayerPhase(idx) => {
                if let Some(layer) = self.layers.get_mut(idx as usize) {
                    layer.offset_ms = 0.0;
                    layer.polarity_invert = false;
                    self.selected_layer_index = idx;
                    self.recompute_composite_envelope();
                }
            }
            FoleyTimelineCanvasAction::TriggerAuditionComposite => {
                self.playhead_ms = Some(self.anchor_ms);
            }
        }
    }
}

impl Default for FoleyTimelineCanvasState {
    fn default() -> Self {
        Self::new(DawThemeId::Dark)
    }
}

#[must_use]
pub fn sanitize_finite(val: f32, fallback: f32) -> f32 {
    if val.is_finite() { val } else { fallback }
}

#[must_use]
fn synth_envelope_peaks(
    peak: f32,
    attack_pos: f32,
    mod_freq: f32,
) -> [f32; FOLEY_WAVEFORM_PEAK_COUNT] {
    let mut out = [0.0_f32; FOLEY_WAVEFORM_PEAK_COUNT];
    for (i, slot) in out.iter_mut().enumerate() {
        let t = i as f32 / (FOLEY_WAVEFORM_PEAK_COUNT - 1) as f32;
        let env = if t < attack_pos {
            (t / attack_pos.max(0.02)).powf(0.6)
        } else {
            (-3.2 * (t - attack_pos)).exp()
        };
        let ripple = 0.78 + 0.22 * (t * mod_freq * 18.0).sin().abs();
        *slot = (peak * env * ripple).clamp(0.04, 1.0);
    }
    out
}
