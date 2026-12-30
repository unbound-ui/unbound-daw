pub const MAX_CINEMA_SPL_STRIPS: usize = 12;
pub const MIN_TRIM_DB: f32 = -12.0;
pub const MAX_TRIM_DB: f32 = 12.0;
pub const DEFAULT_SPL_TOLERANCE_DBC: f32 = 1.0;

#[derive(Debug, Clone, PartialEq)]
pub struct CinemaSplChannelStripVm {
    pub channel_label_zh: String,
    pub target_spl_dbc: f32,
    pub measured_spl_dbc: f32,
    pub trim_db: f32,
    pub total_delay_ms: f32,
    pub is_lfe: bool,
    pub noise_active: bool,
    pub compliant: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CinemaBChainSplConsoleState {
    pub theater_name: String,
    pub hall_number: String,
    pub layout_label_zh: String,
    pub seat_spread_db: f32,
    pub lfe_inband_offset_db: f32,
    pub certified_pass: bool,
    pub active_noise_channel: Option<usize>,
    pub selected_channel: Option<usize>,
    pub strips: Vec<CinemaSplChannelStripVm>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CinemaSplConsoleAction {
    SelectChannel(usize),
    ToggleChannelNoise(usize),
    StopAllNoise,
    AdjustChannelTrimDb { channel_index: usize, trim_db: f32 },
    RequestExportCertification,
}

fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

fn sync_noise_flags(state: &mut CinemaBChainSplConsoleState) {
    let active = state
        .active_noise_channel
        .filter(|&idx| idx < state.strips.len());
    state.active_noise_channel = active;
    for (idx, strip) in state.strips.iter_mut().enumerate() {
        strip.noise_active = active == Some(idx);
    }
}

fn recompute_certification(state: &mut CinemaBChainSplConsoleState) {
    if state.strips.is_empty() {
        state.certified_pass = false;
        return;
    }
    let all_channels_ok = state.strips.iter().all(|strip| strip.compliant);
    let lfe_ok =
        state.lfe_inband_offset_db.is_finite() && (state.lfe_inband_offset_db - 10.0).abs() <= 1.5;
    state.certified_pass = all_channels_ok && lfe_ok;
}

pub fn reduce_cinema_spl_console_action(
    state: &mut CinemaBChainSplConsoleState,
    action: CinemaSplConsoleAction,
) {
    match action {
        CinemaSplConsoleAction::SelectChannel(index) => {
            if index < state.strips.len() {
                state.selected_channel = Some(index);
            }
        }
        CinemaSplConsoleAction::ToggleChannelNoise(index) => {
            if index < state.strips.len() {
                if state.active_noise_channel == Some(index) {
                    state.active_noise_channel = None;
                } else {
                    state.active_noise_channel = Some(index);
                }
                sync_noise_flags(state);
            }
        }
        CinemaSplConsoleAction::StopAllNoise => {
            state.active_noise_channel = None;
            sync_noise_flags(state);
        }
        CinemaSplConsoleAction::AdjustChannelTrimDb {
            channel_index,
            trim_db,
        } => {
            if let Some(strip) = state.strips.get_mut(channel_index) {
                let next_trim = clamp_finite(trim_db, MIN_TRIM_DB, MAX_TRIM_DB, strip.trim_db);
                let delta = next_trim - strip.trim_db;
                strip.trim_db = next_trim;
                if strip.measured_spl_dbc.is_finite() && delta.is_finite() {
                    strip.measured_spl_dbc += delta;
                }
                strip.compliant = strip.measured_spl_dbc.is_finite()
                    && strip.target_spl_dbc.is_finite()
                    && (strip.measured_spl_dbc - strip.target_spl_dbc).abs()
                        <= DEFAULT_SPL_TOLERANCE_DBC;
                recompute_certification(state);
            }
        }
        CinemaSplConsoleAction::RequestExportCertification => {
            recompute_certification(state);
        }
    }
}

#[must_use]
pub fn sample_714_fixture() -> CinemaBChainSplConsoleState {
    let specs: [(&str, f32, f32, f32, f32, bool); 12] = [
        ("左银幕", 85.0, 85.1, 0.0, 0.0, false),
        ("中银幕", 85.0, 84.9, 0.1, 0.0, false),
        ("右银幕", 85.0, 85.2, -0.2, 0.0, false),
        ("超低音", 95.0, 95.0, 0.0, 4.5, true),
        ("左环绕", 82.0, 82.1, -0.1, 18.0, false),
        ("右环绕", 82.0, 81.8, 0.2, 18.2, false),
        ("左后环", 82.0, 82.3, -0.3, 21.5, false),
        ("右后环", 82.0, 81.9, 0.1, 21.6, false),
        ("左前顶", 82.0, 82.0, 0.0, 14.0, false),
        ("右前顶", 82.0, 82.2, -0.2, 14.1, false),
        ("左后顶", 82.0, 81.7, 0.3, 19.5, false),
        ("右后顶", 82.0, 82.1, -0.1, 19.7, false),
    ];

    let strips = specs
        .iter()
        .map(
            |&(label, target, measured, trim, delay, is_lfe)| CinemaSplChannelStripVm {
                channel_label_zh: label.to_string(),
                target_spl_dbc: target,
                measured_spl_dbc: measured,
                trim_db: trim,
                total_delay_ms: delay,
                is_lfe,
                noise_active: false,
                compliant: (measured - target).abs() <= DEFAULT_SPL_TOLERANCE_DBC,
            },
        )
        .collect();

    CinemaBChainSplConsoleState {
        theater_name: "星辰巨幕影城".to_string(),
        hall_number: "一号厅".to_string(),
        layout_label_zh: "七点一点四全景声".to_string(),
        seat_spread_db: 1.4,
        lfe_inband_offset_db: 10.0,
        certified_pass: true,
        active_noise_channel: None,
        selected_channel: Some(0),
        strips,
    }
}
