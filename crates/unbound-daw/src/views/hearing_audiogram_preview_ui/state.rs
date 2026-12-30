pub const AUDIOGRAM_UI_BANDS: usize = 8;

pub const AUDIOGRAM_BAND_LABELS: [&str; AUDIOGRAM_UI_BANDS] =
    ["125", "250", "500", "1千", "2千", "4千", "6千", "8千"];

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

struct PresetSnapshot {
    name_zh: &'static str,
    left_thresholds: [f32; AUDIOGRAM_UI_BANDS],
    right_thresholds: [f32; AUDIOGRAM_UI_BANDS],
    left_gains: [f32; AUDIOGRAM_UI_BANDS],
    right_gains: [f32; AUDIOGRAM_UI_BANDS],
    snr_db: f32,
    sti: f32,
    ducking_db: f32,
    notch_enabled: bool,
}

const PRESET_SNAPSHOTS: [PresetSnapshot; 5] = [
    PresetSnapshot {
        name_zh: "正常听力参考",
        left_thresholds: [5.0, 5.0, 10.0, 10.0, 10.0, 15.0, 15.0, 20.0],
        right_thresholds: [5.0, 5.0, 10.0, 10.0, 10.0, 15.0, 15.0, 15.0],
        left_gains: [0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 2.0, 3.0],
        right_gains: [0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 2.0, 2.0],
        snr_db: 15.5,
        sti: 0.78,
        ducking_db: -6.0,
        notch_enabled: false,
    },
    PresetSnapshot {
        name_zh: "轻度老年高频听损",
        left_thresholds: [10.0, 15.0, 20.0, 25.0, 35.0, 45.0, 55.0, 60.0],
        right_thresholds: [10.0, 15.0, 15.0, 25.0, 30.0, 40.0, 50.0, 55.0],
        left_gains: [0.0, 2.0, 4.0, 6.5, 10.5, 14.5, 17.5, 19.0],
        right_gains: [0.0, 2.0, 3.0, 6.5, 9.0, 13.0, 16.0, 17.5],
        snr_db: 13.0,
        sti: 0.66,
        ducking_db: -9.0,
        notch_enabled: false,
    },
    PresetSnapshot {
        name_zh: "中度感音神经性听损",
        left_thresholds: [25.0, 30.0, 40.0, 45.0, 55.0, 60.0, 65.0, 70.0],
        right_thresholds: [25.0, 30.0, 40.0, 50.0, 55.0, 60.0, 65.0, 70.0],
        left_gains: [5.5, 8.0, 12.0, 14.5, 18.0, 20.5, 22.0, 24.0],
        right_gains: [5.5, 8.0, 12.0, 16.0, 18.0, 20.5, 22.0, 24.0],
        snr_db: 10.5,
        sti: 0.56,
        ducking_db: -12.0,
        notch_enabled: false,
    },
    PresetSnapshot {
        name_zh: "非对称单耳听损",
        left_thresholds: [10.0, 10.0, 10.0, 15.0, 15.0, 20.0, 20.0, 25.0],
        right_thresholds: [40.0, 45.0, 55.0, 60.0, 65.0, 70.0, 75.0, 80.0],
        left_gains: [0.0, 0.0, 0.0, 1.5, 1.5, 3.0, 3.0, 4.5],
        right_gains: [12.0, 14.5, 18.5, 21.0, 23.0, 25.0, 26.5, 28.0],
        snr_db: 12.5,
        sti: 0.63,
        ducking_db: -10.5,
        notch_enabled: false,
    },
    PresetSnapshot {
        name_zh: "耳鸣陷波保护方案",
        left_thresholds: [15.0, 15.0, 20.0, 30.0, 40.0, 55.0, 50.0, 45.0],
        right_thresholds: [15.0, 15.0, 20.0, 25.0, 35.0, 50.0, 45.0, 40.0],
        left_gains: [1.0, 1.0, 3.5, 7.5, 11.5, 16.5, 14.5, 12.0],
        right_gains: [1.0, 1.0, 3.5, 6.0, 10.0, 15.0, 13.0, 11.0],
        snr_db: 7.5,
        sti: 0.44,
        ducking_db: -15.0,
        notch_enabled: true,
    },
];

impl Default for HearingAudiogramPreviewState {
    fn default() -> Self {
        let preset = &PRESET_SNAPSHOTS[0];
        let lamp = evaluate_intelligibility_lamp(preset.snr_db, 12.0, preset.sti, 0.60);
        Self {
            active_profile_name_zh: String::from(preset.name_zh),
            mode_tab: AudiogramPreviewModeTab::ApplyCompensation,
            left_thresholds_db_hl: preset.left_thresholds,
            right_thresholds_db_hl: preset.right_thresholds,
            left_wdrc_gain_db: preset.left_gains,
            right_wdrc_gain_db: preset.right_gains,
            dialogue_snr_db: preset.snr_db,
            estimated_sti: preset.sti,
            applied_ducking_db: preset.ducking_db,
            tinnitus_notch_enabled: preset.notch_enabled,
            intelligibility_lamp: lamp,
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
    } else if dialogue_snr_db >= min_snr_db - 3.0 && estimated_sti >= min_sti - 0.10 {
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
            let mut next_index = 0usize;
            let mut i = 0usize;
            while i < PRESET_SNAPSHOTS.len() {
                if PRESET_SNAPSHOTS[i].name_zh == state.active_profile_name_zh.as_str() {
                    next_index = (i + 1) % PRESET_SNAPSHOTS.len();
                    break;
                }
                i += 1;
            }
            let preset = &PRESET_SNAPSHOTS[next_index];
            state.active_profile_name_zh = String::from(preset.name_zh);
            state.left_thresholds_db_hl = preset.left_thresholds;
            state.right_thresholds_db_hl = preset.right_thresholds;
            state.left_wdrc_gain_db = preset.left_gains;
            state.right_wdrc_gain_db = preset.right_gains;
            state.dialogue_snr_db = preset.snr_db;
            state.estimated_sti = preset.sti;
            state.applied_ducking_db = preset.ducking_db;
            state.tinnitus_notch_enabled = preset.notch_enabled;
            state.intelligibility_lamp =
                evaluate_intelligibility_lamp(preset.snr_db, 12.0, preset.sti, 0.60);
        }
    }
}
