#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipeCorrelatorTab {
    CorrelationCurve,
    PipelineSegmentMap,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PipeCorrelatorViewport {
    pub width: f32,
    pub height: f32,
}

impl Default for PipeCorrelatorViewport {
    fn default() -> Self {
        Self {
            width: 1280.0,
            height: 760.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipeSegmentBarVm {
    pub segment_id: u16,
    pub label_zh: String,
    pub material_label_zh: String,
    pub length_ratio: f32,
    pub effective_speed_m_s: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipeLeakCorrelatorViewState {
    pub corridor_name_zh: String,
    pub active_tab: PipeCorrelatorTab,
    pub span_length_m: f32,
    pub measured_tdoa_ms: f32,
    pub effective_wave_speed_m_s: f32,
    pub leak_distance_m: f32,
    pub uncertainty_half_width_m: f32,
    pub peak_coherence: f32,
    pub peak_to_sidelobe_db: f32,
    pub leak_alert_active: bool,
    pub correlation_curve_norm: Vec<f32>,
    pub peak_bin_index: usize,
    pub segments: Vec<PipeSegmentBarVm>,
}

impl PipeLeakCorrelatorViewState {
    pub fn empty() -> Self {
        Self {
            corridor_name_zh: String::from("待接入输水管廊"),
            active_tab: PipeCorrelatorTab::CorrelationCurve,
            span_length_m: 0.0,
            measured_tdoa_ms: 0.0,
            effective_wave_speed_m_s: 0.0,
            leak_distance_m: 0.0,
            uncertainty_half_width_m: 0.0,
            peak_coherence: 0.0,
            peak_to_sidelobe_db: 0.0,
            leak_alert_active: false,
            correlation_curve_norm: Vec::new(),
            peak_bin_index: 0,
            segments: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipeCorrelatorRenderStats {
    pub total_commands: usize,
    pub curve_points_rendered: usize,
    pub segments_rendered: usize,
    pub within_budget: bool,
}
