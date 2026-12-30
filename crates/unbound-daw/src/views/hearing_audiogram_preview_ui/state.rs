pub const AUDIOGRAM_UI_BANDS: usize = 8;
pub const DEFAULT_MIN_SNR_DB: f32 = 12.0;
pub const DEFAULT_MIN_STI: f32 = 0.60;
pub const SNR_WARN_MARGIN_DB: f32 = 3.0;
pub const STI_WARN_MARGIN: f32 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudiogramPreviewModeTab {
    Bypass,
    SimulateLoss,
    ApplyCompensation,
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

struct AudiogramPreset {
    name_zh: &'static str,
    left_thresholds_db_hl: [f32; AUDIOGRAM_UI_BANDS],
    right_thresholds_db_hl: [f32; AUDIOGRAM_UI_BANDS],
    left_wdrc_gain_db: [f32; AUDIOGRAM_UI_BANDS],
    right_wdrc_gain_db: [f32; AUDIOGRAM_UI_BANDS],
    dialogue_snr_db: f32,
    estimated_sti: f32,
    applied_ducking_db: f32,
    tinnitus_notch_enabled: bool,
}

const AUDIOGRAM_PRESETS: [AudiogramPreset; 4] = [
    AudiogramPreset {
        name_zh: "轻中度高频听损",
        left_thresholds_db_hl: [15.0, 15.0, 20.0, 25.0, 35.0, 50.0, 55.0, 60.0],
        right_thresholds_db_hl: [10.0, 15.0, 20.0, 25.0, 30.0, 45.0, 50.0, 55.0],
        left_wdrc_gain_db: [2.0, 2.5, 4.0, 6.5, 10.0, 14.5, 16.0, 17.5],
        right_wdrc_gain_db: [1.5, 2.0, 3.5, 6.0, 8.5, 13.0, 14.5, 16.0],
        dialogue_snr_db: 14.5,
        estimated_sti: 0.72,
        applied_ducking_db: -6.0,
        tinnitus_notch_enabled: true,
    },
    AudiogramPreset {
        name_zh: "双耳老年性听损",
        left_thresholds_db_hl: [20.0, 25.0, 30.0, 40.0, 55.0, 65.0, 75.0, 80.0],
        right_thresholds_db_hl: [25.0, 25.0, 35.0, 45.0, 55.0, 70.0, 75.0, 85.0],
        left_wdrc_gain_db: [4.0, 5.5, 8.0, 11.5, 16.0, 19.5, 21.0, 22.0],
        right_wdrc_gain_db: [4.5, 6.0, 8.5, 12.0, 16.5, 20.5, 21.5, 23.0],
        dialogue_snr_db: 10.5,
        estimated_sti: 0.56,
        applied_ducking_db: -9.5,
        tinnitus_notch_enabled: true,
    },
    AudiogramPreset {
        name_zh: "单侧低频传导损",
        left_thresholds_db_hl: [45.0, 40.0, 35.0, 25.0, 20.0, 15.0, 15.0, 20.0],
        right_thresholds_db_hl: [10.0, 10.0, 15.0, 15.0, 15.0, 15.0, 20.0, 20.0],
        left_wdrc_gain_db: [13.5, 11.5, 9.5, 6.0, 4.0, 2.5, 2.5, 3.5],
        right_wdrc_gain_db: [1.0, 1.0, 2.0, 2.0, 2.0, 2.0, 3.0, 3.0],
        dialogue_snr_db: 13.0,
        estimated_sti: 0.68,
        applied_ducking_db: -4.5,
        tinnitus_notch_enabled: false,
    },
    AudiogramPreset {
        name_zh: "重度平坦型听损",
        left_thresholds_db_hl: [65.0, 70.0, 70.0, 75.0, 75.0, 80.0, 80.0, 85.0],
        right_thresholds_db_hl: [60.0, 65.0, 70.0, 70.0, 75.0, 75.0, 80.0, 80.0],
        left_wdrc_gain_db: [19.0, 20.5, 20.5, 22.0, 22.0, 23.5, 23.5, 24.0],
        right_wdrc_gain_db: [18.0, 19.0, 20.0, 20.5, 21.5, 22.0, 23.0, 23.5],
        dialogue_snr_db: 7.2,
        estimated_sti: 0.41,
        applied_ducking_db: -12.0,
        tinnitus_notch_enabled: true,
    },
];

impl Default for HearingAudiogramPreviewState {
    fn default() -> Self {
        let preset = &AUDIOGRAM_PRESETS[0];
        let intelligibility_lamp = evaluate_intelligibility_lamp(
            preset.dialogue_snr_db,
            DEFAULT_MIN_SNR_DB,
            preset.estimated_sti,
            DEFAULT_MIN_STI,
        );
        Self {
            active_profile_name_zh: preset.name_zh.to_owned(),
            mode_tab: AudiogramPreviewModeTab::ApplyCompensation,
            left_thresholds_db_hl: preset.left_thresholds_db_hl,
            right_thresholds_db_hl: preset.right_thresholds_db_hl,
            left_wdrc_gain_db: preset.left_wdrc_gain_db,
            right_wdrc_gain_db: preset.right_wdrc_gain_db,
            dialogue_snr_db: preset.dialogue_snr_db,
            estimated_sti: preset.estimated_sti,
            applied_ducking_db: preset.applied_ducking_db,
            tinnitus_notch_enabled: preset.tinnitus_notch_enabled,
            intelligibility_lamp,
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
    if dialogue_snr_db >= min_snr_db && estimated_sti >= min_sti {
        IntelligibilityLamp::Pass
    } else if dialogue_snr_db >= min_snr_db - SNR_WARN_MARGIN_DB
        && estimated_sti >= min_sti - STI_WARN_MARGIN
    {
        IntelligibilityLamp::Warning
    } else {
        IntelligibilityLamp::Fail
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
            let current_idx = AUDIOGRAM_PRESETS
                .iter()
                .position(|preset| preset.name_zh == state.active_profile_name_zh);
            let next_idx = match current_idx {
                Some(idx) => (idx + 1) % AUDIOGRAM_PRESETS.len(),
                None => 0,
            };
            let preset = &AUDIOGRAM_PRESETS[next_idx];
            state.active_profile_name_zh = preset.name_zh.to_owned();
            state.left_thresholds_db_hl = preset.left_thresholds_db_hl;
            state.right_thresholds_db_hl = preset.right_thresholds_db_hl;
            state.left_wdrc_gain_db = preset.left_wdrc_gain_db;
            state.right_wdrc_gain_db = preset.right_wdrc_gain_db;
            state.dialogue_snr_db = preset.dialogue_snr_db;
            state.estimated_sti = preset.estimated_sti;
            state.applied_ducking_db = preset.applied_ducking_db;
            state.tinnitus_notch_enabled = preset.tinnitus_notch_enabled;
            state.intelligibility_lamp = evaluate_intelligibility_lamp(
                state.dialogue_snr_db,
                DEFAULT_MIN_SNR_DB,
                state.estimated_sti,
                DEFAULT_MIN_STI,
            );
        }
    }
}

#[must_use]
pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}
