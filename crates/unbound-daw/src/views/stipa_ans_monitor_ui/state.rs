pub const STIPA_ANS_MONITOR_DRAW2D_BUDGET: usize = 950;
pub const VOICEALARM_COMBINED_DRAW2D_BUDGET: usize = 2100;
pub const STIPA_MONITOR_BAND_COUNT: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StipaOctaveBarVm {
    pub octave_hz: f32,
    pub mtf_low: f32,
    pub mtf_high: f32,
    pub transmission_index: f32,
    pub compliant: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StipaAnsMonitorState {
    pub venue_name: String,
    pub active_zone_name: String,
    pub sti_score: f32,
    pub cis_score: f32,
    pub grade_label_zh: String,
    pub min_required_sti: f32,
    pub compliant: bool,
    pub ambient_noise_dba: f32,
    pub applied_ans_boost_db: f32,
    pub ans_enabled: bool,
    pub ans_frozen_on_paging: bool,
    pub test_signal_active: bool,
    pub selected_band: Option<usize>,
    pub octave_bars: Vec<StipaOctaveBarVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StipaAnsMonitorAction {
    SelectOctaveBand(usize),
    ToggleAnsTracking,
    ToggleTestSignal,
    RequestExportReport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StipaAnsMonitorRenderStats {
    pub primitive_count: usize,
    pub rendered_bands: usize,
    pub within_budget: bool,
}

pub fn reduce_stipa_ans_monitor_action(
    state: &mut StipaAnsMonitorState,
    action: StipaAnsMonitorAction,
) {
    match action {
        StipaAnsMonitorAction::SelectOctaveBand(index) => {
            let max_visible = state.octave_bars.len().min(STIPA_MONITOR_BAND_COUNT);
            if index < max_visible {
                if state.selected_band == Some(index) {
                    state.selected_band = None;
                } else {
                    state.selected_band = Some(index);
                }
            }
        }
        StipaAnsMonitorAction::ToggleAnsTracking => {
            state.ans_enabled = !state.ans_enabled;
            if !state.ans_enabled {
                state.ans_frozen_on_paging = false;
            }
        }
        StipaAnsMonitorAction::ToggleTestSignal => {
            state.test_signal_active = !state.test_signal_active;
        }
        StipaAnsMonitorAction::RequestExportReport => {}
    }
}

pub fn sample_stipa_ans_monitor_state() -> StipaAnsMonitorState {
    let freqs = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];
    let lows = [0.64, 0.68, 0.72, 0.75, 0.71, 0.66, 0.60];
    let highs = [0.58, 0.62, 0.65, 0.69, 0.64, 0.59, 0.54];
    let tis = [0.61, 0.65, 0.68, 0.72, 0.67, 0.62, 0.57];
    let mut octave_bars = Vec::with_capacity(STIPA_MONITOR_BAND_COUNT);
    for idx in 0..STIPA_MONITOR_BAND_COUNT {
        octave_bars.push(StipaOctaveBarVm {
            octave_hz: freqs[idx],
            mtf_low: lows[idx],
            mtf_high: highs[idx],
            transmission_index: tis[idx],
            compliant: tis[idx] >= 0.50,
        });
    }
    StipaAnsMonitorState {
        venue_name: String::from("主航站楼出发大厅"),
        active_zone_name: String::from("值机岛东区"),
        sti_score: 0.64,
        cis_score: 0.80,
        grade_label_zh: String::from("良好"),
        min_required_sti: 0.50,
        compliant: true,
        ambient_noise_dba: 62.5,
        applied_ans_boost_db: 6.5,
        ans_enabled: true,
        ans_frozen_on_paging: false,
        test_signal_active: false,
        selected_band: Some(3),
        octave_bars,
    }
}
