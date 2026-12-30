use unbound_ui::math::Rect;

use crate::views::forensic_enf_timeline_view::copy::copy_by_key;

pub const FORENSIC_ENF_TIMELINE_DRAW2D_BUDGET: usize = 1150;
pub const FORENSIC_ENF_MAX_VISIBLE_POINTS: usize = 128;
pub const FORENSIC_ENF_MAX_VISIBLE_PINS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnfTimelinePointVm {
    pub time_sec: f32,
    pub extracted_offset_mhz: f32,
    pub reference_offset_mhz: f32,
    pub snr_db: f32,
    pub has_anomaly: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnfAnomalyPinVm {
    pub frame_index: u32,
    pub norm_x: f32,
    pub kind_label_zh: String,
    pub severity_0_100: u8,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ForensicEnfTimelineState {
    pub exhibit_label: String,
    pub grid_standard_label_zh: String,
    pub verdict_label_zh: String,
    pub verdict_tampered: bool,
    pub ncc_score: f32,
    pub mean_snr_db: f32,
    pub audition_mode_index: u8,
    pub selected_pin_index: Option<usize>,
    pub points: Vec<EnfTimelinePointVm>,
    pub anomaly_pins: Vec<EnfAnomalyPinVm>,
}

impl Default for ForensicEnfTimelineState {
    fn default() -> Self {
        Self {
            exhibit_label: String::from("待检验音频检材"),
            grid_standard_label_zh: String::from(copy_by_key("grid_50_label")),
            verdict_label_zh: String::from(copy_by_key("verdict_inconclusive")),
            verdict_tampered: false,
            ncc_score: 0.0,
            mean_snr_db: 0.0,
            audition_mode_index: 0,
            selected_pin_index: None,
            points: Vec::new(),
            anomaly_pins: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForensicEnfTimelineAction {
    SelectAnomalyPin(usize),
    SwitchAuditionMode(u8),
    ToggleGridStandard,
    RequestReanalyze,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForensicEnfTimelineRenderStats {
    pub primitive_count: usize,
    pub rendered_points: usize,
    pub rendered_pins: usize,
    pub within_budget: bool,
}

pub fn reduce_forensic_enf_timeline_action(
    state: &mut ForensicEnfTimelineState,
    action: ForensicEnfTimelineAction,
) {
    match action {
        ForensicEnfTimelineAction::SelectAnomalyPin(index) => {
            if index < state.anomaly_pins.len() {
                state.selected_pin_index = Some(index);
                for (idx, pin) in state.anomaly_pins.iter_mut().enumerate() {
                    pin.selected = idx == index;
                }
            }
        }
        ForensicEnfTimelineAction::SwitchAuditionMode(mode) => {
            state.audition_mode_index = mode.min(2);
        }
        ForensicEnfTimelineAction::ToggleGridStandard => {
            let label_50 = copy_by_key("grid_50_label");
            let label_60 = copy_by_key("grid_60_label");
            if state.grid_standard_label_zh == label_50 {
                state.grid_standard_label_zh = String::from(label_60);
            } else {
                state.grid_standard_label_zh = String::from(label_50);
            }
        }
        ForensicEnfTimelineAction::RequestReanalyze => {
            let has_anomaly = !state.anomaly_pins.is_empty()
                || state.points.iter().any(|point| point.has_anomaly);
            let ncc = sanitize_unit(state.ncc_score);
            let snr = sanitize_finite(state.mean_snr_db, 0.0);
            if has_anomaly {
                state.verdict_tampered = true;
                state.verdict_label_zh = String::from(copy_by_key("verdict_tampered"));
            } else if ncc >= 0.85 && snr >= 10.0 {
                state.verdict_tampered = false;
                state.verdict_label_zh = String::from(copy_by_key("verdict_authentic"));
            } else {
                state.verdict_tampered = false;
                state.verdict_label_zh = String::from(copy_by_key("verdict_inconclusive"));
            }
        }
    }
}

#[must_use]
pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[must_use]
pub fn sanitize_unit(value: f32) -> f32 {
    sanitize_finite(value, 0.0).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineLayout {
    pub root: Rect,
    pub header: Rect,
    pub verdict_banner: Rect,
    pub plot_card: Rect,
    pub plot_area: Rect,
    pub ncc_strip: Rect,
    pub legend_bar: Rect,
    pub audition_bar: Rect,
}

impl TimelineLayout {
    #[must_use]
    pub fn compute(viewport_w: f32, viewport_h: f32) -> Self {
        let w = sanitize_finite(viewport_w, 0.0).max(0.0);
        let h = sanitize_finite(viewport_h, 0.0).max(0.0);
        let pad = 12.0_f32.min(w * 0.05).min(h * 0.05);
        let inner_w = (w - pad * 2.0).max(0.0);
        let gap = 8.0_f32.min(h * 0.03);

        let header_h = 46.0_f32.min(h * 0.16);
        let verdict_h = 34.0_f32.min(h * 0.12);
        let ncc_h = 44.0_f32.min(h * 0.14);
        let legend_h = 26.0_f32.min(h * 0.09);
        let audition_h = 36.0_f32.min(h * 0.12);

        let used_chrome =
            pad * 2.0 + header_h + verdict_h + ncc_h + legend_h + audition_h + gap * 5.0;
        let plot_card_h = (h - used_chrome).max(40.0_f32.min(h));

        let mut y = pad;
        let header = Rect::new(pad, y, inner_w, header_h);
        y += header_h + gap;
        let verdict_banner = Rect::new(pad, y, inner_w, verdict_h);
        y += verdict_h + gap;
        let plot_card = Rect::new(pad, y, inner_w, plot_card_h);
        let plot_pad_x = 56.0_f32.min(inner_w * 0.14);
        let plot_pad_top = 18.0_f32.min(plot_card_h * 0.2);
        let plot_pad_bottom = 24.0_f32.min(plot_card_h * 0.25);
        let plot_area = Rect::new(
            plot_card.origin.x + plot_pad_x,
            plot_card.origin.y + plot_pad_top,
            (plot_card.size.x - plot_pad_x - 16.0_f32.min(inner_w * 0.05)).max(1.0),
            (plot_card.size.y - plot_pad_top - plot_pad_bottom).max(1.0),
        );
        y += plot_card_h + gap;
        let ncc_strip = Rect::new(pad, y, inner_w, ncc_h);
        y += ncc_h + gap;
        let legend_bar = Rect::new(pad, y, inner_w, legend_h);
        y += legend_h + gap;
        let audition_bar = Rect::new(pad, y, inner_w, audition_h);

        Self {
            root: Rect::new(0.0, 0.0, w, h),
            header,
            verdict_banner,
            plot_card,
            plot_area,
            ncc_strip,
            legend_bar,
            audition_bar,
        }
    }
}
