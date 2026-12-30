use super::AUDIOGRAM_UI_BANDS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudiogramPreviewModeTab {
    Bypass,
    SimulateLoss,
    ApplyCompensation,
}

impl AudiogramPreviewModeTab {
    pub const ALL: [Self; 3] = [Self::Bypass, Self::SimulateLoss, Self::ApplyCompensation];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntelligibilityLamp {
    Pass,
    Warning,
    Fail,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HearingAudiogramPreviewState {
    pub active_profile_name_zh: String,
    pub mode_tab: AudiogramPreviewModeTab,
    pub left_thresholds_db_hl: [f32; AUDIOGRAM_UI_BANDS],
    pub right_thresholds_db_hl: [f32; AUDIOGRAM_UI_BANDS],
    pub left_wdrc_gain_db: [f32; AUDIOGRAM_UI_BANDS],
    pub right_wdrc_gain_db: [f32; AUDIOGRAM_UI_BANDS],
    pub dialogue_snr_db: f32,
    pub estimated_sti: f32,
    pub applied_ducking_db: f32,
    pub tinnitus_notch_enabled: bool,
    pub intelligibility_lamp: IntelligibilityLamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HearingPreviewAction {
    SelectMode(AudiogramPreviewModeTab),
    ToggleTinnitusNotch,
    CyclePresetNext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudiogramPreviewRenderReport {
    pub primitive_count: usize,
    pub within_budget: bool,
}

struct HearingPresetTemplate {
    name_zh: &'static str,
    left_thresholds_db_hl: [f32; AUDIOGRAM_UI_BANDS],
    right_thresholds_db_hl: [f32; AUDIOGRAM_UI_BANDS],
    left_wdrc_gain_db: [f32; AUDIOGRAM_UI_BANDS],
    right_wdrc_gain_db: [f32; AUDIOGRAM_UI_BANDS],
    tinnitus_notch_enabled: bool,
}

const PRESET_TEMPLATES: [HearingPresetTemplate; 5] = [
    HearingPresetTemplate {
        name_zh: "正常听力基准",
        left_thresholds_db_hl: [10.0, 10.0, 10.0, 10.0, 10.0, 15.0, 15.0, 15.0],
        right_thresholds_db_hl: [10.0, 10.0, 10.0, 10.0, 10.0, 15.0, 15.0, 15.0],
        left_wdrc_gain_db: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        right_wdrc_gain_db: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        tinnitus_notch_enabled: false,
    },
    HearingPresetTemplate {
        name_zh: "轻度老年高频听损",
        left_thresholds_db_hl: [15.0, 18.0, 22.0, 28.0, 38.0, 48.0, 55.0, 60.0],
        right_thresholds_db_hl: [15.0, 18.0, 20.0, 26.0, 36.0, 46.0, 52.0, 58.0],
        left_wdrc_gain_db: [1.5, 2.5, 4.0, 7.0, 11.0, 15.0, 18.0, 20.0],
        right_wdrc_gain_db: [1.5, 2.5, 3.5, 6.5, 10.0, 14.0, 17.0, 19.0],
        tinnitus_notch_enabled: false,
    },
    HearingPresetTemplate {
        name_zh: "中度感音神经性听损",
        left_thresholds_db_hl: [25.0, 30.0, 40.0, 50.0, 58.0, 65.0, 70.0, 72.0],
        right_thresholds_db_hl: [25.0, 32.0, 42.0, 52.0, 60.0, 66.0, 70.0, 75.0],
        left_wdrc_gain_db: [6.0, 8.0, 12.0, 16.0, 20.0, 22.0, 24.0, 24.0],
        right_wdrc_gain_db: [6.0, 8.5, 13.0, 17.0, 21.0, 23.0, 24.0, 25.0],
        tinnitus_notch_enabled: false,
    },
    HearingPresetTemplate {
        name_zh: "非对称单耳听损",
        left_thresholds_db_hl: [12.0, 12.0, 15.0, 15.0, 18.0, 20.0, 22.0, 25.0],
        right_thresholds_db_hl: [35.0, 40.0, 50.0, 60.0, 68.0, 74.0, 78.0, 80.0],
        left_wdrc_gain_db: [0.0, 0.0, 1.0, 1.5, 2.5, 3.5, 4.0, 5.0],
        right_wdrc_gain_db: [10.0, 12.0, 16.0, 20.0, 23.0, 25.0, 26.0, 26.0],
        tinnitus_notch_enabled: false,
    },
    HearingPresetTemplate {
        name_zh: "耳鸣陷波保护监听",
        left_thresholds_db_hl: [20.0, 22.0, 28.0, 35.0, 42.0, 55.0, 50.0, 48.0],
        right_thresholds_db_hl: [20.0, 22.0, 28.0, 35.0, 42.0, 55.0, 50.0, 48.0],
        left_wdrc_gain_db: [3.0, 4.0, 6.5, 10.0, 13.0, 12.0, 14.0, 13.0],
        right_wdrc_gain_db: [3.0, 4.0, 6.5, 10.0, 13.0, 12.0, 14.0, 13.0],
        tinnitus_notch_enabled: true,
    },
];

impl Default for HearingAudiogramPreviewState {
    fn default() -> Self {
        let preset = &PRESET_TEMPLATES[1];
        let dialogue_snr_db = 14.5;
        let estimated_sti = 0.68;
        Self {
            active_profile_name_zh: preset.name_zh.to_string(),
            mode_tab: AudiogramPreviewModeTab::ApplyCompensation,
            left_thresholds_db_hl: preset.left_thresholds_db_hl,
            right_thresholds_db_hl: preset.right_thresholds_db_hl,
            left_wdrc_gain_db: preset.left_wdrc_gain_db,
            right_wdrc_gain_db: preset.right_wdrc_gain_db,
            dialogue_snr_db,
            estimated_sti,
            applied_ducking_db: -12.0,
            tinnitus_notch_enabled: preset.tinnitus_notch_enabled,
            intelligibility_lamp: evaluate_intelligibility_lamp(
                dialogue_snr_db,
                12.0,
                estimated_sti,
                0.60,
            ),
        }
    }
}

pub fn reduce_hearing_preview_action(
    state: &mut HearingAudiogramPreviewState,
    action: HearingPreviewAction,
) {
    match action {
        HearingPreviewAction::SelectMode(mode) => {
            state.mode_tab = mode;
        }
        HearingPreviewAction::ToggleTinnitusNotch => {
            state.tinnitus_notch_enabled = !state.tinnitus_notch_enabled;
        }
        HearingPreviewAction::CyclePresetNext => {
            let current_idx = PRESET_TEMPLATES
                .iter()
                .position(|p| p.name_zh == state.active_profile_name_zh);
            let next_idx = match current_idx {
                Some(idx) => (idx + 1) % PRESET_TEMPLATES.len(),
                None => 0,
            };
            let next = &PRESET_TEMPLATES[next_idx];
            state.active_profile_name_zh = next.name_zh.to_string();
            state.left_thresholds_db_hl = next.left_thresholds_db_hl;
            state.right_thresholds_db_hl = next.right_thresholds_db_hl;
            state.left_wdrc_gain_db = next.left_wdrc_gain_db;
            state.right_wdrc_gain_db = next.right_wdrc_gain_db;
            state.tinnitus_notch_enabled = next.tinnitus_notch_enabled;
        }
    }
}

#[must_use]
pub fn evaluate_intelligibility_lamp(
    dialogue_snr_db: f32,
    min_snr_db: f32,
    estimated_sti: f32,
    min_sti: f32,
) -> IntelligibilityLamp {
    if !dialogue_snr_db.is_finite()
        || !min_snr_db.is_finite()
        || !estimated_sti.is_finite()
        || !min_sti.is_finite()
    {
        return IntelligibilityLamp::Fail;
    }
    let snr_ok = dialogue_snr_db >= min_snr_db;
    let sti_ok = estimated_sti >= min_sti;
    if snr_ok && sti_ok {
        IntelligibilityLamp::Pass
    } else if snr_ok
        || sti_ok
        || (dialogue_snr_db >= min_snr_db - 3.0 && estimated_sti >= min_sti - 0.10)
    {
        IntelligibilityLamp::Warning
    } else {
        IntelligibilityLamp::Fail
    }
}
