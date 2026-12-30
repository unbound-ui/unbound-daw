use unbound_ui::math::{Rect, Vec2};

use crate::views::spectral_eq_resonance_ui::copy::{
    COPY_CHANNEL_LEFT, COPY_CHANNEL_MID, COPY_CHANNEL_RIGHT, COPY_CHANNEL_SIDE, COPY_CHANNEL_STEREO,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const SPECTRAL_EQ_RESONANCE_MAX_PRIMITIVES: usize = 1300;
pub const SPECTRUM_BIN_COUNT: usize = 64;
pub const COLLISION_BAND_COUNT: usize = 32;
pub const MAX_EQ_NODES: usize = 12;
pub const RESONANCE_WEIGHT_ANCHOR_COUNT: usize = 4;

pub const MIN_FREQ_HZ: f32 = 20.0;
pub const MAX_FREQ_HZ: f32 = 20_000.0;
pub const MIN_EQ_DB: f32 = -24.0;
pub const MAX_EQ_DB: f32 = 24.0;
pub const MIN_SPEC_DB: f32 = -90.0;
pub const MAX_SPEC_DB: f32 = 0.0;

pub const LOG_FREQ_TICKS_HZ: [f32; 10] = [
    30.0, 60.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16_000.0,
];

pub const LOG_FREQ_TICK_LABELS: [&str; 10] = [
    "30", "60", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

pub const EQ_DB_TICKS: [f32; 9] = [24.0, 18.0, 12.0, 6.0, 0.0, -6.0, -12.0, -18.0, -24.0];

pub const WEIGHT_ANCHOR_FREQS_HZ: [f32; RESONANCE_WEIGHT_ANCHOR_COUNT] =
    [180.0, 820.0, 3200.0, 8400.0];

#[derive(Debug, Clone, PartialEq)]
pub struct EqNodeDisplayVm {
    pub node_id: u8,
    pub enabled: bool,
    pub solo: bool,
    pub selected: bool,
    pub freq_hz: f32,
    pub static_gain_db: f32,
    pub live_dynamic_offset_db: f32,
    pub dynamic_range_db: f32,
    pub channel_label_zh: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectralEqResonanceUiState {
    pub theme_id: DawThemeId,
    pub main_spectrum_db: [f32; 64],
    pub sidechain_spectrum_db: [f32; 64],
    pub collision_severity: [f32; 32],
    pub resonance_reduction_db: [f32; 64],
    pub static_eq_curve_db: [f32; 64],
    pub dynamic_eq_curve_db: [f32; 64],
    pub eq_nodes: Vec<EqNodeDisplayVm>,
    pub resonance_enabled: bool,
    pub resonance_soft_mode: bool,
    pub resonance_depth_norm: f32,
    pub resonance_sharpness_norm: f32,
    pub resonance_selectivity_norm: f32,
    pub show_sidechain_overlay: bool,
    pub show_collision_heatmap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpectralEqResonanceRenderStats {
    pub total_primitives: usize,
    pub spectrum_primitives: usize,
    pub overlay_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResonanceWeightAnchorVm {
    pub anchor_index: u8,
    pub freq_hz: f32,
    pub weight_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpectralEqHitTarget {
    EqNode(u8),
    WeightAnchor(u8),
    ResonanceToggle,
    ResonanceModeToggle,
    SidechainToggle,
    CollisionToggle,
    DepthSlider,
    SharpnessSlider,
    SelectivitySlider,
    DynamicRangeSlider,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpectralEqUiAction {
    SelectNode(u8),
    DragNode {
        node_id: u8,
        freq_hz: f32,
        static_gain_db: f32,
    },
    AdjustNodeDynamicRange {
        node_id: u8,
        dynamic_range_db: f32,
    },
    ToggleNodeSolo(u8),
    ToggleNodeEnabled(u8),
    ToggleResonanceEnabled,
    ToggleResonanceSoftMode,
    SetResonanceDepth(f32),
    SetResonanceSharpness(f32),
    SetResonanceSelectivity(f32),
    AdjustWeightAnchor {
        anchor_index: u8,
        delta_norm: f32,
    },
    ToggleSidechainOverlay,
    ToggleCollisionHeatmap,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralEqResonanceLayout {
    pub root_rect: Rect,
    pub top_bar_rect: Rect,
    pub canvas_frame_rect: Rect,
    pub plot_rect: Rect,
    pub inspector_rect: Rect,
    pub resonance_toggle_rect: Rect,
    pub mode_toggle_rect: Rect,
    pub depth_slider_rect: Rect,
    pub sharpness_slider_rect: Rect,
    pub selectivity_slider_rect: Rect,
    pub sidechain_toggle_rect: Rect,
    pub collision_toggle_rect: Rect,
    pub dyn_range_slider_rect: Rect,
}

#[must_use]
pub fn sanitize_f32(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

#[must_use]
pub fn freq_to_norm(freq_hz: f32) -> f32 {
    let f = sanitize_f32(freq_hz, 1000.0, MIN_FREQ_HZ, MAX_FREQ_HZ);
    let log_min = MIN_FREQ_HZ.ln();
    let log_max = MAX_FREQ_HZ.ln();
    ((f.ln() - log_min) / (log_max - log_min)).clamp(0.0, 1.0)
}

#[must_use]
pub fn norm_to_freq(norm: f32) -> f32 {
    let t = sanitize_f32(norm, 0.5, 0.0, 1.0);
    let log_min = MIN_FREQ_HZ.ln();
    let log_max = MAX_FREQ_HZ.ln();
    (log_min + t * (log_max - log_min))
        .exp()
        .clamp(MIN_FREQ_HZ, MAX_FREQ_HZ)
}

#[must_use]
pub fn freq_to_x(freq_hz: f32, plot_rect: Rect) -> f32 {
    plot_rect.origin.x + freq_to_norm(freq_hz) * plot_rect.size.x
}

#[must_use]
pub fn x_to_freq(x: f32, plot_rect: Rect) -> f32 {
    if plot_rect.size.x <= 1.0 {
        return 1000.0;
    }
    let norm = ((x - plot_rect.origin.x) / plot_rect.size.x).clamp(0.0, 1.0);
    norm_to_freq(norm)
}

#[must_use]
pub fn eq_db_to_y(db: f32, plot_rect: Rect) -> f32 {
    let safe = sanitize_f32(db, 0.0, MIN_EQ_DB, MAX_EQ_DB);
    let norm = (MAX_EQ_DB - safe) / (MAX_EQ_DB - MIN_EQ_DB);
    plot_rect.origin.y + norm * plot_rect.size.y
}

#[must_use]
pub fn y_to_eq_db(y: f32, plot_rect: Rect) -> f32 {
    if plot_rect.size.y <= 1.0 {
        return 0.0;
    }
    let norm = ((y - plot_rect.origin.y) / plot_rect.size.y).clamp(0.0, 1.0);
    (MAX_EQ_DB - norm * (MAX_EQ_DB - MIN_EQ_DB)).clamp(MIN_EQ_DB, MAX_EQ_DB)
}

#[must_use]
pub fn spectrum_db_to_y(db: f32, plot_rect: Rect) -> f32 {
    let safe = sanitize_f32(db, MIN_SPEC_DB, MIN_SPEC_DB, MAX_SPEC_DB);
    let norm = (MAX_SPEC_DB - safe) / (MAX_SPEC_DB - MIN_SPEC_DB);
    plot_rect.origin.y + norm * plot_rect.size.y
}

#[must_use]
pub fn bin_index_to_freq(index: usize, count: usize) -> f32 {
    if count <= 1 {
        return 1000.0;
    }
    let norm = (index as f32) / ((count - 1) as f32);
    norm_to_freq(norm)
}

impl SpectralEqResonanceLayout {
    #[must_use]
    pub fn compute(width_px: f32, height_px: f32) -> Self {
        let w = sanitize_f32(width_px, 1280.0, 640.0, 4096.0);
        let h = sanitize_f32(height_px, 800.0, 420.0, 2160.0);
        let pad = 12.0_f32;
        let top_h = 64.0_f32;
        let inspector_h = 58.0_f32;
        let gap = 10.0_f32;

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let top_bar_rect = Rect::new(pad, pad, (w - pad * 2.0).max(320.0), top_h);
        let canvas_y = top_bar_rect.origin.y + top_bar_rect.size.y + gap;
        let inspector_y = (h - pad - inspector_h).max(canvas_y + 180.0);
        let canvas_h = (inspector_y - gap - canvas_y).max(160.0);
        let canvas_frame_rect = Rect::new(pad, canvas_y, (w - pad * 2.0).max(320.0), canvas_h);
        let inspector_rect = Rect::new(pad, inspector_y, (w - pad * 2.0).max(320.0), inspector_h);

        let left_axis_w = 46.0_f32;
        let right_margin = 16.0_f32;
        let top_margin = 26.0_f32;
        let bottom_axis_h = 26.0_f32;
        let plot_rect = Rect::new(
            canvas_frame_rect.origin.x + left_axis_w,
            canvas_frame_rect.origin.y + top_margin,
            (canvas_frame_rect.size.x - left_axis_w - right_margin).max(120.0),
            (canvas_frame_rect.size.y - top_margin - bottom_axis_h).max(80.0),
        );

        let bar_y = top_bar_rect.origin.y + 16.0;
        let pill_h = 30.0_f32;
        let right_edge = top_bar_rect.origin.x + top_bar_rect.size.x - 10.0;
        let collision_w = 112.0_f32;
        let sidechain_w = 88.0_f32;
        let slider_w = if w >= 1160.0 { 112.0 } else { 88.0 };
        let mode_w = 82.0_f32;
        let res_w = 94.0_f32;
        let ctrl_gap = 8.0_f32;

        let collision_toggle_rect = Rect::new(right_edge - collision_w, bar_y, collision_w, pill_h);
        let sidechain_toggle_rect = Rect::new(
            collision_toggle_rect.origin.x - ctrl_gap - sidechain_w,
            bar_y,
            sidechain_w,
            pill_h,
        );
        let selectivity_slider_rect = Rect::new(
            sidechain_toggle_rect.origin.x - ctrl_gap - slider_w,
            bar_y,
            slider_w,
            pill_h,
        );
        let sharpness_slider_rect = Rect::new(
            selectivity_slider_rect.origin.x - ctrl_gap - slider_w,
            bar_y,
            slider_w,
            pill_h,
        );
        let depth_slider_rect = Rect::new(
            sharpness_slider_rect.origin.x - ctrl_gap - slider_w,
            bar_y,
            slider_w,
            pill_h,
        );
        let mode_toggle_rect = Rect::new(
            depth_slider_rect.origin.x - ctrl_gap - mode_w,
            bar_y,
            mode_w,
            pill_h,
        );
        let resonance_toggle_rect = Rect::new(
            mode_toggle_rect.origin.x - ctrl_gap - res_w,
            bar_y,
            res_w,
            pill_h,
        );

        let dyn_slider_w = 172.0_f32;
        let dyn_range_slider_rect = Rect::new(
            inspector_rect.origin.x + inspector_rect.size.x - dyn_slider_w - 14.0,
            inspector_rect.origin.y + 15.0,
            dyn_slider_w,
            28.0,
        );

        Self {
            root_rect,
            top_bar_rect,
            canvas_frame_rect,
            plot_rect,
            inspector_rect,
            resonance_toggle_rect,
            mode_toggle_rect,
            depth_slider_rect,
            sharpness_slider_rect,
            selectivity_slider_rect,
            sidechain_toggle_rect,
            collision_toggle_rect,
            dyn_range_slider_rect,
        }
    }
}

impl SpectralEqResonanceUiState {
    #[must_use]
    pub fn resonance_weight_anchors(
        &self,
    ) -> [ResonanceWeightAnchorVm; RESONANCE_WEIGHT_ANCHOR_COUNT] {
        let depth = sanitize_f32(self.resonance_depth_norm, 0.62, 0.0, 1.0);
        let sharp = sanitize_f32(self.resonance_sharpness_norm, 0.55, 0.0, 1.0);
        let sel = sanitize_f32(self.resonance_selectivity_norm, 0.68, 0.0, 1.0);
        [
            ResonanceWeightAnchorVm {
                anchor_index: 0,
                freq_hz: WEIGHT_ANCHOR_FREQS_HZ[0],
                weight_db: (-4.0 + depth * 6.0).clamp(-12.0, 12.0),
            },
            ResonanceWeightAnchorVm {
                anchor_index: 1,
                freq_hz: WEIGHT_ANCHOR_FREQS_HZ[1],
                weight_db: (-2.0 + sharp * 7.5).clamp(-12.0, 12.0),
            },
            ResonanceWeightAnchorVm {
                anchor_index: 2,
                freq_hz: WEIGHT_ANCHOR_FREQS_HZ[2],
                weight_db: (1.5 + depth * 9.0).clamp(-12.0, 12.0),
            },
            ResonanceWeightAnchorVm {
                anchor_index: 3,
                freq_hz: WEIGHT_ANCHOR_FREQS_HZ[3],
                weight_db: (-1.0 + sel * 8.0).clamp(-12.0, 12.0),
            },
        ]
    }

    #[must_use]
    pub fn selected_node(&self) -> Option<&EqNodeDisplayVm> {
        self.eq_nodes
            .iter()
            .find(|n| n.selected)
            .or_else(|| self.eq_nodes.first())
    }

    #[must_use]
    pub fn studio_showcase(theme_id: DawThemeId) -> Self {
        let mut main_spectrum_db = [-72.0_f32; SPECTRUM_BIN_COUNT];
        let mut sidechain_spectrum_db = [-78.0_f32; SPECTRUM_BIN_COUNT];
        let mut resonance_reduction_db = [0.0_f32; SPECTRUM_BIN_COUNT];
        let mut static_eq_curve_db = [0.0_f32; SPECTRUM_BIN_COUNT];
        let mut dynamic_eq_curve_db = [0.0_f32; SPECTRUM_BIN_COUNT];
        let mut collision_severity = [0.0_f32; COLLISION_BAND_COUNT];

        let eq_nodes = vec![
            EqNodeDisplayVm {
                node_id: 1,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 36.0,
                static_gain_db: -4.2,
                live_dynamic_offset_db: -0.6,
                dynamic_range_db: -3.0,
                channel_label_zh: COPY_CHANNEL_MID,
            },
            EqNodeDisplayVm {
                node_id: 2,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 82.0,
                static_gain_db: 2.8,
                live_dynamic_offset_db: -3.1,
                dynamic_range_db: -6.5,
                channel_label_zh: COPY_CHANNEL_STEREO,
            },
            EqNodeDisplayVm {
                node_id: 3,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 165.0,
                static_gain_db: -2.4,
                live_dynamic_offset_db: -1.8,
                dynamic_range_db: -4.5,
                channel_label_zh: COPY_CHANNEL_MID,
            },
            EqNodeDisplayVm {
                node_id: 4,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 340.0,
                static_gain_db: -3.2,
                live_dynamic_offset_db: -2.2,
                dynamic_range_db: -5.5,
                channel_label_zh: COPY_CHANNEL_STEREO,
            },
            EqNodeDisplayVm {
                node_id: 5,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 680.0,
                static_gain_db: 1.4,
                live_dynamic_offset_db: 0.9,
                dynamic_range_db: 3.5,
                channel_label_zh: COPY_CHANNEL_SIDE,
            },
            EqNodeDisplayVm {
                node_id: 6,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 1250.0,
                static_gain_db: 2.2,
                live_dynamic_offset_db: -1.4,
                dynamic_range_db: -4.0,
                channel_label_zh: COPY_CHANNEL_STEREO,
            },
            EqNodeDisplayVm {
                node_id: 7,
                enabled: true,
                solo: true,
                selected: true,
                freq_hz: 2650.0,
                static_gain_db: 3.6,
                live_dynamic_offset_db: -4.8,
                dynamic_range_db: -8.5,
                channel_label_zh: COPY_CHANNEL_MID,
            },
            EqNodeDisplayVm {
                node_id: 8,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 4100.0,
                static_gain_db: -2.8,
                live_dynamic_offset_db: -3.4,
                dynamic_range_db: -7.0,
                channel_label_zh: COPY_CHANNEL_STEREO,
            },
            EqNodeDisplayVm {
                node_id: 9,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 6400.0,
                static_gain_db: -1.9,
                live_dynamic_offset_db: -2.7,
                dynamic_range_db: -6.0,
                channel_label_zh: COPY_CHANNEL_LEFT,
            },
            EqNodeDisplayVm {
                node_id: 10,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 9200.0,
                static_gain_db: 3.4,
                live_dynamic_offset_db: 1.8,
                dynamic_range_db: 5.0,
                channel_label_zh: COPY_CHANNEL_SIDE,
            },
            EqNodeDisplayVm {
                node_id: 11,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 12_800.0,
                static_gain_db: 4.5,
                live_dynamic_offset_db: 1.2,
                dynamic_range_db: 4.0,
                channel_label_zh: COPY_CHANNEL_RIGHT,
            },
            EqNodeDisplayVm {
                node_id: 12,
                enabled: true,
                solo: false,
                selected: false,
                freq_hz: 16_500.0,
                static_gain_db: -2.0,
                live_dynamic_offset_db: -0.9,
                dynamic_range_db: -3.0,
                channel_label_zh: COPY_CHANNEL_STEREO,
            },
        ];

        for i in 0..SPECTRUM_BIN_COUNT {
            let t = i as f32 / (SPECTRUM_BIN_COUNT - 1) as f32;
            let freq = bin_index_to_freq(i, SPECTRUM_BIN_COUNT);
            let log_f = freq.ln();

            let pink_tilt = -24.0 - t * 24.0;
            let low_bump = 11.0 * (-((log_f - 85.0_f32.ln()) / 0.45).powi(2)).exp();
            let vocal_pres = 10.5 * (-((log_f - 2600.0_f32.ln()) / 0.42).powi(2)).exp();
            let sibilance_peak = 9.0 * (-((log_f - 6600.0_f32.ln()) / 0.25).powi(2)).exp();
            let ripple = 3.2 * (t * 28.0).sin() + 1.8 * (t * 53.0).cos();
            main_spectrum_db[i] =
                (pink_tilt + low_bump + vocal_pres + sibilance_peak + ripple).clamp(-86.0, -4.0);

            let sc_low = 12.0 * (-((log_f - 78.0_f32.ln()) / 0.38).powi(2)).exp();
            let sc_mid = 11.5 * (-((log_f - 2450.0_f32.ln()) / 0.36).powi(2)).exp();
            let sc_ripple = 2.6 * (t * 21.0 + 0.8).cos();
            sidechain_spectrum_db[i] =
                (-30.0 - t * 22.0 + sc_low + sc_mid + sc_ripple).clamp(-88.0, -6.0);

            let res_a = 8.4 * (-((log_f - 3150.0_f32.ln()) / 0.22).powi(2)).exp();
            let res_b = 6.2 * (-((log_f - 6700.0_f32.ln()) / 0.18).powi(2)).exp();
            let res_c = 4.1 * (-((log_f - 410.0_f32.ln()) / 0.26).powi(2)).exp();
            resonance_reduction_db[i] = -(res_a + res_b + res_c).clamp(0.0, 18.0);

            let mut stat = 0.0_f32;
            let mut dyn_off = 0.0_f32;
            for node in &eq_nodes {
                if !node.enabled {
                    continue;
                }
                let dist = (log_f - node.freq_hz.ln()) / 0.34;
                let bell = (-dist * dist).exp();
                stat += node.static_gain_db * bell;
                dyn_off += node.live_dynamic_offset_db * bell;
            }
            static_eq_curve_db[i] = stat.clamp(MIN_EQ_DB, MAX_EQ_DB);
            dynamic_eq_curve_db[i] = (stat + dyn_off).clamp(MIN_EQ_DB, MAX_EQ_DB);
        }

        for (b, slot) in collision_severity.iter_mut().enumerate() {
            let freq = bin_index_to_freq(b, COLLISION_BAND_COUNT);
            let log_f = freq.ln();
            let low_clash = 0.92 * (-((log_f - 82.0_f32.ln()) / 0.28).powi(2)).exp();
            let mid_clash = 0.88 * (-((log_f - 2550.0_f32.ln()) / 0.26).powi(2)).exp();
            let upper_clash = 0.45 * (-((log_f - 6200.0_f32.ln()) / 0.22).powi(2)).exp();
            *slot = (low_clash + mid_clash + upper_clash).clamp(0.0, 1.0);
        }

        Self {
            theme_id,
            main_spectrum_db,
            sidechain_spectrum_db,
            collision_severity,
            resonance_reduction_db,
            static_eq_curve_db,
            dynamic_eq_curve_db,
            eq_nodes,
            resonance_enabled: true,
            resonance_soft_mode: true,
            resonance_depth_norm: 0.68,
            resonance_sharpness_norm: 0.56,
            resonance_selectivity_norm: 0.72,
            show_sidechain_overlay: true,
            show_collision_heatmap: true,
        }
    }

    pub fn recompute_curves_from_nodes(&mut self) {
        for i in 0..SPECTRUM_BIN_COUNT {
            let freq = bin_index_to_freq(i, SPECTRUM_BIN_COUNT);
            let log_f = freq.ln();
            let mut stat = 0.0_f32;
            let mut dyn_off = 0.0_f32;
            for node in &self.eq_nodes {
                if !node.enabled {
                    continue;
                }
                let dist = (log_f
                    - sanitize_f32(node.freq_hz, 1000.0, MIN_FREQ_HZ, MAX_FREQ_HZ).ln())
                    / 0.34;
                let bell = (-dist * dist).exp();
                stat += sanitize_f32(node.static_gain_db, 0.0, MIN_EQ_DB, MAX_EQ_DB) * bell;
                dyn_off +=
                    sanitize_f32(node.live_dynamic_offset_db, 0.0, MIN_EQ_DB, MAX_EQ_DB) * bell;
            }
            self.static_eq_curve_db[i] = stat.clamp(MIN_EQ_DB, MAX_EQ_DB);
            self.dynamic_eq_curve_db[i] = (stat + dyn_off).clamp(MIN_EQ_DB, MAX_EQ_DB);
        }
    }
}

#[must_use]
fn rect_contains(rect: Rect, pos: Vec2) -> bool {
    pos.x >= rect.origin.x
        && pos.x <= rect.origin.x + rect.size.x
        && pos.y >= rect.origin.y
        && pos.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_spectral_eq(
    state: &SpectralEqResonanceUiState,
    width_px: f32,
    height_px: f32,
    pointer_pos: Vec2,
) -> Option<SpectralEqHitTarget> {
    if !pointer_pos.x.is_finite() || !pointer_pos.y.is_finite() {
        return None;
    }
    let layout = SpectralEqResonanceLayout::compute(width_px, height_px);

    if rect_contains(layout.resonance_toggle_rect, pointer_pos) {
        return Some(SpectralEqHitTarget::ResonanceToggle);
    }
    if rect_contains(layout.mode_toggle_rect, pointer_pos) {
        return Some(SpectralEqHitTarget::ResonanceModeToggle);
    }
    if rect_contains(layout.depth_slider_rect, pointer_pos) {
        return Some(SpectralEqHitTarget::DepthSlider);
    }
    if rect_contains(layout.sharpness_slider_rect, pointer_pos) {
        return Some(SpectralEqHitTarget::SharpnessSlider);
    }
    if rect_contains(layout.selectivity_slider_rect, pointer_pos) {
        return Some(SpectralEqHitTarget::SelectivitySlider);
    }
    if rect_contains(layout.sidechain_toggle_rect, pointer_pos) {
        return Some(SpectralEqHitTarget::SidechainToggle);
    }
    if rect_contains(layout.collision_toggle_rect, pointer_pos) {
        return Some(SpectralEqHitTarget::CollisionToggle);
    }
    if rect_contains(layout.dyn_range_slider_rect, pointer_pos) {
        return Some(SpectralEqHitTarget::DynamicRangeSlider);
    }

    for node in state.eq_nodes.iter().take(MAX_EQ_NODES) {
        let nx = freq_to_x(node.freq_hz, layout.plot_rect);
        let ny = eq_db_to_y(node.static_gain_db, layout.plot_rect);
        let dx = pointer_pos.x - nx;
        let dy = pointer_pos.y - ny;
        if dx * dx + dy * dy <= 16.0 * 16.0 {
            return Some(SpectralEqHitTarget::EqNode(node.node_id));
        }
    }

    if state.resonance_enabled {
        for anchor in state.resonance_weight_anchors() {
            let ax = freq_to_x(anchor.freq_hz, layout.plot_rect);
            let ay = eq_db_to_y(anchor.weight_db, layout.plot_rect);
            let dx = pointer_pos.x - ax;
            let dy = pointer_pos.y - ay;
            if dx * dx + dy * dy <= 14.0 * 14.0 {
                return Some(SpectralEqHitTarget::WeightAnchor(anchor.anchor_index));
            }
        }
    }

    None
}

#[must_use]
pub fn handle_pointer_event(
    state: &SpectralEqResonanceUiState,
    width_px: f32,
    height_px: f32,
    pointer_pos: Vec2,
    phase: PointerPhase,
) -> Option<SpectralEqUiAction> {
    if !pointer_pos.x.is_finite() || !pointer_pos.y.is_finite() {
        return None;
    }
    let layout = SpectralEqResonanceLayout::compute(width_px, height_px);

    match phase {
        PointerPhase::Up => None,
        PointerPhase::Move => {
            if rect_contains(layout.plot_rect, pointer_pos) {
                let selected = state.selected_node()?;
                let freq_hz = x_to_freq(pointer_pos.x, layout.plot_rect);
                let static_gain_db = y_to_eq_db(pointer_pos.y, layout.plot_rect);
                return Some(SpectralEqUiAction::DragNode {
                    node_id: selected.node_id,
                    freq_hz,
                    static_gain_db,
                });
            }
            None
        }
        PointerPhase::Down => {
            match hit_test_spectral_eq(state, width_px, height_px, pointer_pos)? {
                SpectralEqHitTarget::EqNode(id) => Some(SpectralEqUiAction::SelectNode(id)),
                SpectralEqHitTarget::WeightAnchor(idx) => {
                    let db = y_to_eq_db(pointer_pos.y, layout.plot_rect);
                    let delta_norm = (db / 24.0).clamp(-0.5, 0.5);
                    Some(SpectralEqUiAction::AdjustWeightAnchor {
                        anchor_index: idx,
                        delta_norm,
                    })
                }
                SpectralEqHitTarget::ResonanceToggle => {
                    Some(SpectralEqUiAction::ToggleResonanceEnabled)
                }
                SpectralEqHitTarget::ResonanceModeToggle => {
                    Some(SpectralEqUiAction::ToggleResonanceSoftMode)
                }
                SpectralEqHitTarget::SidechainToggle => {
                    Some(SpectralEqUiAction::ToggleSidechainOverlay)
                }
                SpectralEqHitTarget::CollisionToggle => {
                    Some(SpectralEqUiAction::ToggleCollisionHeatmap)
                }
                SpectralEqHitTarget::DepthSlider => {
                    let norm = ((pointer_pos.x - layout.depth_slider_rect.origin.x)
                        / layout.depth_slider_rect.size.x.max(1.0))
                    .clamp(0.0, 1.0);
                    Some(SpectralEqUiAction::SetResonanceDepth(norm))
                }
                SpectralEqHitTarget::SharpnessSlider => {
                    let norm = ((pointer_pos.x - layout.sharpness_slider_rect.origin.x)
                        / layout.sharpness_slider_rect.size.x.max(1.0))
                    .clamp(0.0, 1.0);
                    Some(SpectralEqUiAction::SetResonanceSharpness(norm))
                }
                SpectralEqHitTarget::SelectivitySlider => {
                    let norm = ((pointer_pos.x - layout.selectivity_slider_rect.origin.x)
                        / layout.selectivity_slider_rect.size.x.max(1.0))
                    .clamp(0.0, 1.0);
                    Some(SpectralEqUiAction::SetResonanceSelectivity(norm))
                }
                SpectralEqHitTarget::DynamicRangeSlider => {
                    let selected = state.selected_node()?;
                    let norm = ((pointer_pos.x - layout.dyn_range_slider_rect.origin.x)
                        / layout.dyn_range_slider_rect.size.x.max(1.0))
                    .clamp(0.0, 1.0);
                    let range_db = (norm * 48.0 - 24.0).clamp(MIN_EQ_DB, MAX_EQ_DB);
                    Some(SpectralEqUiAction::AdjustNodeDynamicRange {
                        node_id: selected.node_id,
                        dynamic_range_db: range_db,
                    })
                }
            }
        }
    }
}

pub fn apply_spectral_eq_action(
    state: &mut SpectralEqResonanceUiState,
    action: &SpectralEqUiAction,
) {
    match *action {
        SpectralEqUiAction::SelectNode(node_id) => {
            for node in &mut state.eq_nodes {
                node.selected = node.node_id == node_id;
            }
        }
        SpectralEqUiAction::DragNode {
            node_id,
            freq_hz,
            static_gain_db,
        } => {
            let safe_freq = sanitize_f32(freq_hz, 1000.0, MIN_FREQ_HZ, MAX_FREQ_HZ);
            let safe_gain = sanitize_f32(static_gain_db, 0.0, MIN_EQ_DB, MAX_EQ_DB);
            for node in &mut state.eq_nodes {
                if node.node_id == node_id {
                    node.freq_hz = safe_freq;
                    node.static_gain_db = safe_gain;
                    node.selected = true;
                } else {
                    node.selected = false;
                }
            }
            state.recompute_curves_from_nodes();
        }
        SpectralEqUiAction::AdjustNodeDynamicRange {
            node_id,
            dynamic_range_db,
        } => {
            let safe_range = sanitize_f32(dynamic_range_db, 0.0, MIN_EQ_DB, MAX_EQ_DB);
            for node in &mut state.eq_nodes {
                if node.node_id == node_id {
                    node.dynamic_range_db = safe_range;
                    node.live_dynamic_offset_db = (safe_range * 0.55).clamp(MIN_EQ_DB, MAX_EQ_DB);
                }
            }
            state.recompute_curves_from_nodes();
        }
        SpectralEqUiAction::ToggleNodeSolo(node_id) => {
            for node in &mut state.eq_nodes {
                if node.node_id == node_id {
                    node.solo = !node.solo;
                }
            }
        }
        SpectralEqUiAction::ToggleNodeEnabled(node_id) => {
            for node in &mut state.eq_nodes {
                if node.node_id == node_id {
                    node.enabled = !node.enabled;
                }
            }
            state.recompute_curves_from_nodes();
        }
        SpectralEqUiAction::ToggleResonanceEnabled => {
            state.resonance_enabled = !state.resonance_enabled;
        }
        SpectralEqUiAction::ToggleResonanceSoftMode => {
            state.resonance_soft_mode = !state.resonance_soft_mode;
        }
        SpectralEqUiAction::SetResonanceDepth(norm) => {
            state.resonance_depth_norm = sanitize_f32(norm, 0.5, 0.0, 1.0);
        }
        SpectralEqUiAction::SetResonanceSharpness(norm) => {
            state.resonance_sharpness_norm = sanitize_f32(norm, 0.5, 0.0, 1.0);
        }
        SpectralEqUiAction::SetResonanceSelectivity(norm) => {
            state.resonance_selectivity_norm = sanitize_f32(norm, 0.5, 0.0, 1.0);
        }
        SpectralEqUiAction::AdjustWeightAnchor {
            anchor_index,
            delta_norm,
        } => {
            let safe_delta = sanitize_f32(delta_norm, 0.0, -0.5, 0.5);
            match anchor_index % 4 {
                0 | 2 => {
                    state.resonance_depth_norm =
                        (state.resonance_depth_norm + safe_delta).clamp(0.0, 1.0);
                }
                1 => {
                    state.resonance_sharpness_norm =
                        (state.resonance_sharpness_norm + safe_delta).clamp(0.0, 1.0);
                }
                _ => {
                    state.resonance_selectivity_norm =
                        (state.resonance_selectivity_norm + safe_delta).clamp(0.0, 1.0);
                }
            }
        }
        SpectralEqUiAction::ToggleSidechainOverlay => {
            state.show_sidechain_overlay = !state.show_sidechain_overlay;
        }
        SpectralEqUiAction::ToggleCollisionHeatmap => {
            state.show_collision_heatmap = !state.show_collision_heatmap;
        }
    }
}
