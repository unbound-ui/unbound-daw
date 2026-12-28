use unbound_app::prelude::{AppRuntime, Application};
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use unbound_ui::theme::ThemeKind;

use crate::views::mastering_rack::copy::{
    COPY_STATUS_CEILING_CLAMPED, COPY_STATUS_EQ_BAND_SELECTED, COPY_STATUS_EQ_BAND_TOGGLED,
    COPY_STATUS_EQ_PARAM_UPDATED, COPY_STATUS_MACRO_RESET, COPY_STATUS_MACRO_RESET_ALL,
    COPY_STATUS_MACRO_UPDATED, COPY_STATUS_PRESET_APPLIED, COPY_STATUS_READY,
    COPY_STATUS_SIDECHAIN_CLEARED, COPY_STATUS_SIDECHAIN_PARAM_UPDATED,
    COPY_STATUS_SIDECHAIN_SELF_BLOCKED, COPY_STATUS_SIDECHAIN_UPDATED,
};
use crate::views::mastering_rack::types::{
    DynamicEqBandKind, DynamicEqBandViewState, MACRO_SLOT_COUNT, MAX_EQ_DYN_THRESHOLD_DB,
    MAX_EQ_FREQ_HZ, MAX_EQ_MAX_RANGE_DB, MAX_EQ_Q, MAX_EQ_STATIC_GAIN_DB, MAX_SC_ATTACK_MS,
    MAX_SC_KNEE_DB, MAX_SC_RATIO, MAX_SC_RELEASE_MS, MAX_SC_THRESHOLD_DB, MAX_TARGET_LUFS,
    MIN_EQ_DYN_THRESHOLD_DB, MIN_EQ_FREQ_HZ, MIN_EQ_MAX_RANGE_DB, MIN_EQ_Q, MIN_EQ_STATIC_GAIN_DB,
    MIN_SC_ATTACK_MS, MIN_SC_KNEE_DB, MIN_SC_RATIO, MIN_SC_RELEASE_MS, MIN_SC_THRESHOLD_DB,
    MIN_TARGET_LUFS, MIN_TRUE_PEAK_CEILING_DBTP, MacroBindingViewState, MacroCurveKind,
    MacroSlotViewState, MasteringPresetKind, MasteringRackAction, MasteringRackError,
    SidechainCompressorViewState, SidechainSourceKind, SidechainSourceOption,
};

#[derive(Debug, Clone, PartialEq)]
pub struct MasteringPresetProfile {
    pub kind: MasteringPresetKind,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub sidechain_threshold_db: f64,
    pub sidechain_ratio: f64,
    pub sidechain_attack_ms: f64,
    pub sidechain_release_ms: f64,
    pub sidechain_knee_db: f64,
    pub sidechain_mix: f64,
    pub bands: Vec<DynamicEqBandViewState>,
}

pub fn preset_profile(kind: MasteringPresetKind) -> MasteringPresetProfile {
    match kind {
        MasteringPresetKind::StreamingBalanced => MasteringPresetProfile {
            kind,
            target_lufs: -14.0,
            true_peak_ceiling_dbtp: MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
            sidechain_threshold_db: -18.0,
            sidechain_ratio: 3.0,
            sidechain_attack_ms: 12.0,
            sidechain_release_ms: 140.0,
            sidechain_knee_db: 6.0,
            sidechain_mix: 0.75,
            bands: vec![
                DynamicEqBandViewState {
                    id: 1,
                    label: "低频收束".to_string(),
                    kind: DynamicEqBandKind::LowShelf,
                    enabled: true,
                    frequency_hz: 90.0,
                    q: 0.75,
                    static_gain_db: 0.5,
                    dynamic_threshold_db: -22.0,
                    max_dynamic_range_db: -3.5,
                },
                DynamicEqBandViewState {
                    id: 2,
                    label: "中低浑浊".to_string(),
                    kind: DynamicEqBandKind::Bell,
                    enabled: true,
                    frequency_hz: 320.0,
                    q: 1.8,
                    static_gain_db: -0.5,
                    dynamic_threshold_db: -24.0,
                    max_dynamic_range_db: -3.0,
                },
                DynamicEqBandViewState {
                    id: 3,
                    label: "人声临场".to_string(),
                    kind: DynamicEqBandKind::Bell,
                    enabled: true,
                    frequency_hz: 2800.0,
                    q: 1.2,
                    static_gain_db: 1.0,
                    dynamic_threshold_db: -20.0,
                    max_dynamic_range_db: -2.5,
                },
                DynamicEqBandViewState {
                    id: 4,
                    label: "高频空气".to_string(),
                    kind: DynamicEqBandKind::HighShelf,
                    enabled: true,
                    frequency_hz: 10500.0,
                    q: 0.7,
                    static_gain_db: 1.2,
                    dynamic_threshold_db: -26.0,
                    max_dynamic_range_db: -2.0,
                },
            ],
        },
        MasteringPresetKind::WarmTape => MasteringPresetProfile {
            kind,
            target_lufs: -12.5,
            true_peak_ceiling_dbtp: -1.2,
            sidechain_threshold_db: -16.0,
            sidechain_ratio: 3.5,
            sidechain_attack_ms: 18.0,
            sidechain_release_ms: 180.0,
            sidechain_knee_db: 9.0,
            sidechain_mix: 0.85,
            bands: vec![
                DynamicEqBandViewState {
                    id: 1,
                    label: "低频厚实".to_string(),
                    kind: DynamicEqBandKind::LowShelf,
                    enabled: true,
                    frequency_hz: 110.0,
                    q: 0.7,
                    static_gain_db: 1.5,
                    dynamic_threshold_db: -20.0,
                    max_dynamic_range_db: -4.0,
                },
                DynamicEqBandViewState {
                    id: 2,
                    label: "温暖中频".to_string(),
                    kind: DynamicEqBandKind::Bell,
                    enabled: true,
                    frequency_hz: 450.0,
                    q: 1.4,
                    static_gain_db: 0.8,
                    dynamic_threshold_db: -21.0,
                    max_dynamic_range_db: -2.5,
                },
                DynamicEqBandViewState {
                    id: 3,
                    label: "毛刺抑制".to_string(),
                    kind: DynamicEqBandKind::Bell,
                    enabled: true,
                    frequency_hz: 3600.0,
                    q: 2.2,
                    static_gain_db: -0.8,
                    dynamic_threshold_db: -23.0,
                    max_dynamic_range_db: -3.5,
                },
                DynamicEqBandViewState {
                    id: 4,
                    label: "丝滑高架".to_string(),
                    kind: DynamicEqBandKind::HighShelf,
                    enabled: true,
                    frequency_hz: 9000.0,
                    q: 0.65,
                    static_gain_db: -0.5,
                    dynamic_threshold_db: -24.0,
                    max_dynamic_range_db: -2.5,
                },
            ],
        },
        MasteringPresetKind::HighDynamicAcoustic => MasteringPresetProfile {
            kind,
            target_lufs: -18.0,
            true_peak_ceiling_dbtp: -1.5,
            sidechain_threshold_db: -24.0,
            sidechain_ratio: 1.8,
            sidechain_attack_ms: 28.0,
            sidechain_release_ms: 240.0,
            sidechain_knee_db: 12.0,
            sidechain_mix: 0.45,
            bands: vec![
                DynamicEqBandViewState {
                    id: 1,
                    label: "超低整理".to_string(),
                    kind: DynamicEqBandKind::HighPass,
                    enabled: true,
                    frequency_hz: 34.0,
                    q: 0.71,
                    static_gain_db: 0.0,
                    dynamic_threshold_db: -30.0,
                    max_dynamic_range_db: 0.0,
                },
                DynamicEqBandViewState {
                    id: 2,
                    label: "箱体共鸣".to_string(),
                    kind: DynamicEqBandKind::Bell,
                    enabled: true,
                    frequency_hz: 240.0,
                    q: 2.4,
                    static_gain_db: -0.5,
                    dynamic_threshold_db: -26.0,
                    max_dynamic_range_db: -2.0,
                },
                DynamicEqBandViewState {
                    id: 3,
                    label: "泛音通透".to_string(),
                    kind: DynamicEqBandKind::Bell,
                    enabled: true,
                    frequency_hz: 4200.0,
                    q: 1.1,
                    static_gain_db: 0.6,
                    dynamic_threshold_db: -24.0,
                    max_dynamic_range_db: -1.5,
                },
                DynamicEqBandViewState {
                    id: 4,
                    label: "空间细节".to_string(),
                    kind: DynamicEqBandKind::HighShelf,
                    enabled: true,
                    frequency_hz: 12000.0,
                    q: 0.7,
                    static_gain_db: 0.8,
                    dynamic_threshold_db: -28.0,
                    max_dynamic_range_db: -1.0,
                },
            ],
        },
    }
}

pub fn default_sidechain_sources(target_bus_id: u64) -> Vec<SidechainSourceOption> {
    vec![
        SidechainSourceOption {
            id: target_bus_id,
            kind: SidechainSourceKind::GroupBus,
            label: "母带总输出".to_string(),
            is_self: true,
        },
        SidechainSourceOption {
            id: 101,
            kind: SidechainSourceKind::Track,
            label: "底鼓轨道".to_string(),
            is_self: false,
        },
        SidechainSourceOption {
            id: 102,
            kind: SidechainSourceKind::Track,
            label: "军鼓轨道".to_string(),
            is_self: false,
        },
        SidechainSourceOption {
            id: 201,
            kind: SidechainSourceKind::GroupBus,
            label: "节奏鼓组".to_string(),
            is_self: false,
        },
        SidechainSourceOption {
            id: 202,
            kind: SidechainSourceKind::GroupBus,
            label: "人声编组".to_string(),
            is_self: false,
        },
    ]
}

pub fn default_macro_slots() -> [MacroSlotViewState; MACRO_SLOT_COUNT] {
    [
        MacroSlotViewState {
            index: 0,
            name: "温暖度".to_string(),
            value: 0.35,
            default_value: 0.35,
            bindings: vec![
                MacroBindingViewState {
                    target_param: "tape_drive".to_string(),
                    target_label: "磁带激励".to_string(),
                    min_value: 0.0,
                    max_value: 6.0,
                    curve: MacroCurveKind::Linear,
                },
                MacroBindingViewState {
                    target_param: "low_shelf_gain".to_string(),
                    target_label: "低架增益".to_string(),
                    min_value: -1.0,
                    max_value: 3.0,
                    curve: MacroCurveKind::Bipolar,
                },
            ],
        },
        MacroSlotViewState {
            index: 1,
            name: "明亮度".to_string(),
            value: 0.5,
            default_value: 0.5,
            bindings: vec![
                MacroBindingViewState {
                    target_param: "high_shelf_gain".to_string(),
                    target_label: "高架增益".to_string(),
                    min_value: -3.0,
                    max_value: 3.0,
                    curve: MacroCurveKind::Bipolar,
                },
                MacroBindingViewState {
                    target_param: "air_band_range".to_string(),
                    target_label: "空气频段幅度".to_string(),
                    min_value: -4.0,
                    max_value: 2.0,
                    curve: MacroCurveKind::Linear,
                },
            ],
        },
        MacroSlotViewState {
            index: 2,
            name: "冲力感".to_string(),
            value: 0.4,
            default_value: 0.4,
            bindings: vec![
                MacroBindingViewState {
                    target_param: "sc_threshold".to_string(),
                    target_label: "侧链阈值".to_string(),
                    min_value: -36.0,
                    max_value: -6.0,
                    curve: MacroCurveKind::Linear,
                },
                MacroBindingViewState {
                    target_param: "sc_attack_ms".to_string(),
                    target_label: "起音时间".to_string(),
                    min_value: 1.0,
                    max_value: 60.0,
                    curve: MacroCurveKind::Logarithmic,
                },
            ],
        },
        MacroSlotViewState {
            index: 3,
            name: "粘合度".to_string(),
            value: 0.55,
            default_value: 0.55,
            bindings: vec![
                MacroBindingViewState {
                    target_param: "sc_ratio".to_string(),
                    target_label: "压缩比".to_string(),
                    min_value: 1.2,
                    max_value: 8.0,
                    curve: MacroCurveKind::Logarithmic,
                },
                MacroBindingViewState {
                    target_param: "sc_mix".to_string(),
                    target_label: "干湿比例".to_string(),
                    min_value: 0.0,
                    max_value: 1.0,
                    curve: MacroCurveKind::Linear,
                },
            ],
        },
        MacroSlotViewState {
            index: 4,
            name: "低频收紧".to_string(),
            value: 0.45,
            default_value: 0.45,
            bindings: vec![MacroBindingViewState {
                target_param: "low_dyn_range".to_string(),
                target_label: "低频动态幅度".to_string(),
                min_value: -8.0,
                max_value: 0.0,
                curve: MacroCurveKind::Linear,
            }],
        },
        MacroSlotViewState {
            index: 5,
            name: "人声聚焦".to_string(),
            value: 0.5,
            default_value: 0.5,
            bindings: vec![MacroBindingViewState {
                target_param: "presence_gain".to_string(),
                target_label: "临场增益".to_string(),
                min_value: -2.5,
                max_value: 2.5,
                curve: MacroCurveKind::Bipolar,
            }],
        },
        MacroSlotViewState {
            index: 6,
            name: "立体声宽度".to_string(),
            value: 0.5,
            default_value: 0.5,
            bindings: vec![MacroBindingViewState {
                target_param: "stereo_width".to_string(),
                target_label: "侧声道增益".to_string(),
                min_value: 0.5,
                max_value: 1.5,
                curve: MacroCurveKind::Bipolar,
            }],
        },
        MacroSlotViewState {
            index: 7,
            name: "限幅余量".to_string(),
            value: 0.6,
            default_value: 0.6,
            bindings: vec![MacroBindingViewState {
                target_param: "limiter_drive".to_string(),
                target_label: "限幅驱动".to_string(),
                min_value: 0.0,
                max_value: 6.0,
                curve: MacroCurveKind::Logarithmic,
            }],
        },
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasteringRackViewState {
    pub active_preset: MasteringPresetKind,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub sidechain: SidechainCompressorViewState,
    pub sidechain_sources: Vec<SidechainSourceOption>,
    pub eq_bands: Vec<DynamicEqBandViewState>,
    pub selected_eq_band_id: u32,
    pub macros: [MacroSlotViewState; MACRO_SLOT_COUNT],
    pub theme: ThemeKind,
    pub status_message: String,
    pub revision: u64,
}

impl Default for MasteringRackViewState {
    fn default() -> Self {
        Self::new(MasteringPresetKind::StreamingBalanced, 1, ThemeKind::Dark)
    }
}

impl MasteringRackViewState {
    pub fn new(preset: MasteringPresetKind, target_bus_id: u64, theme: ThemeKind) -> Self {
        let profile = preset_profile(preset);
        let selected_eq_band_id = profile.bands.first().map_or(1, |b| b.id);
        let sources = default_sidechain_sources(target_bus_id);
        Self {
            active_preset: preset,
            target_lufs: profile.target_lufs,
            true_peak_ceiling_dbtp: profile.true_peak_ceiling_dbtp.clamp(
                MIN_TRUE_PEAK_CEILING_DBTP,
                MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
            ),
            sidechain: SidechainCompressorViewState {
                target_bus_id,
                source_id: Some(101),
                threshold_db: profile.sidechain_threshold_db,
                ratio: profile.sidechain_ratio,
                attack_ms: profile.sidechain_attack_ms,
                release_ms: profile.sidechain_release_ms,
                knee_db: profile.sidechain_knee_db,
                mix: profile.sidechain_mix,
            },
            sidechain_sources: sources,
            eq_bands: profile.bands,
            selected_eq_band_id,
            macros: default_macro_slots(),
            theme,
            status_message: COPY_STATUS_READY.to_string(),
            revision: 0,
        }
    }

    pub fn selected_eq_band(&self) -> Option<&DynamicEqBandViewState> {
        self.eq_bands
            .iter()
            .find(|b| b.id == self.selected_eq_band_id)
    }

    pub fn selected_sidechain_source(&self) -> Option<&SidechainSourceOption> {
        let source_id = self.sidechain.source_id?;
        self.sidechain_sources.iter().find(|s| s.id == source_id)
    }

    pub fn apply_action(
        &mut self,
        action: MasteringRackAction,
    ) -> Result<bool, MasteringRackError> {
        let changed = match action {
            MasteringRackAction::SelectPreset(kind) => {
                let profile = preset_profile(kind);
                self.active_preset = kind;
                self.target_lufs = profile.target_lufs;
                self.true_peak_ceiling_dbtp = profile.true_peak_ceiling_dbtp.clamp(
                    MIN_TRUE_PEAK_CEILING_DBTP,
                    MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
                );
                self.sidechain.threshold_db = profile.sidechain_threshold_db;
                self.sidechain.ratio = profile.sidechain_ratio;
                self.sidechain.attack_ms = profile.sidechain_attack_ms;
                self.sidechain.release_ms = profile.sidechain_release_ms;
                self.sidechain.knee_db = profile.sidechain_knee_db;
                self.sidechain.mix = profile.sidechain_mix;
                self.eq_bands = profile.bands;
                self.selected_eq_band_id = self.eq_bands.first().map_or(1, |b| b.id);
                self.status_message = COPY_STATUS_PRESET_APPLIED.to_string();
                true
            }
            MasteringRackAction::SetTruePeakCeiling(value) => {
                if !value.is_finite() {
                    return Err(MasteringRackError::NonFiniteValue);
                }
                if value > MAX_MASTERING_TRUE_PEAK_CEILING_DBTP {
                    self.status_message = COPY_STATUS_CEILING_CLAMPED.to_string();
                    return Err(MasteringRackError::TruePeakCeilingAboveLimit {
                        value,
                        max_allowed: MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
                    });
                }
                let clamped = value.clamp(
                    MIN_TRUE_PEAK_CEILING_DBTP,
                    MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
                );
                let changed = (self.true_peak_ceiling_dbtp - clamped).abs() > f64::EPSILON;
                self.true_peak_ceiling_dbtp = clamped;
                self.status_message = COPY_STATUS_PRESET_APPLIED.to_string();
                changed
            }
            MasteringRackAction::SetTargetLufs(value) => {
                if !value.is_finite() {
                    return Err(MasteringRackError::NonFiniteValue);
                }
                if !(MIN_TARGET_LUFS..=MAX_TARGET_LUFS).contains(&value) {
                    return Err(MasteringRackError::TargetLufsOutOfRange(value));
                }
                let changed = (self.target_lufs - value).abs() > f64::EPSILON;
                self.target_lufs = value;
                changed
            }
            MasteringRackAction::SelectSidechainSource(source_id) => {
                let option = self
                    .sidechain_sources
                    .iter()
                    .find(|opt| opt.id == source_id)
                    .ok_or(MasteringRackError::SidechainSourceNotFound(source_id))?;
                if option.is_self || option.id == self.sidechain.target_bus_id {
                    self.status_message = COPY_STATUS_SIDECHAIN_SELF_BLOCKED.to_string();
                    return Err(MasteringRackError::SidechainSelfLoop(source_id));
                }
                let changed = self.sidechain.source_id != Some(source_id);
                self.sidechain.source_id = Some(source_id);
                self.status_message = COPY_STATUS_SIDECHAIN_UPDATED.to_string();
                changed
            }
            MasteringRackAction::ClearSidechainSource => {
                let changed = self.sidechain.source_id.is_some();
                self.sidechain.source_id = None;
                self.status_message = COPY_STATUS_SIDECHAIN_CLEARED.to_string();
                changed
            }
            MasteringRackAction::SetSidechainThreshold(value) => Self::update_clamped(
                &mut self.sidechain.threshold_db,
                value,
                MIN_SC_THRESHOLD_DB,
                MAX_SC_THRESHOLD_DB,
                &mut self.status_message,
                COPY_STATUS_SIDECHAIN_PARAM_UPDATED,
            )?,
            MasteringRackAction::SetSidechainRatio(value) => Self::update_clamped(
                &mut self.sidechain.ratio,
                value,
                MIN_SC_RATIO,
                MAX_SC_RATIO,
                &mut self.status_message,
                COPY_STATUS_SIDECHAIN_PARAM_UPDATED,
            )?,
            MasteringRackAction::SetSidechainAttack(value) => Self::update_clamped(
                &mut self.sidechain.attack_ms,
                value,
                MIN_SC_ATTACK_MS,
                MAX_SC_ATTACK_MS,
                &mut self.status_message,
                COPY_STATUS_SIDECHAIN_PARAM_UPDATED,
            )?,
            MasteringRackAction::SetSidechainRelease(value) => Self::update_clamped(
                &mut self.sidechain.release_ms,
                value,
                MIN_SC_RELEASE_MS,
                MAX_SC_RELEASE_MS,
                &mut self.status_message,
                COPY_STATUS_SIDECHAIN_PARAM_UPDATED,
            )?,
            MasteringRackAction::SetSidechainKnee(value) => Self::update_clamped(
                &mut self.sidechain.knee_db,
                value,
                MIN_SC_KNEE_DB,
                MAX_SC_KNEE_DB,
                &mut self.status_message,
                COPY_STATUS_SIDECHAIN_PARAM_UPDATED,
            )?,
            MasteringRackAction::SetSidechainMix(value) => Self::update_clamped(
                &mut self.sidechain.mix,
                value,
                0.0,
                1.0,
                &mut self.status_message,
                COPY_STATUS_SIDECHAIN_PARAM_UPDATED,
            )?,
            MasteringRackAction::SelectEqBand(band_id) => {
                if !self.eq_bands.iter().any(|b| b.id == band_id) {
                    return Err(MasteringRackError::EqBandNotFound(band_id));
                }
                let changed = self.selected_eq_band_id != band_id;
                self.selected_eq_band_id = band_id;
                self.status_message = COPY_STATUS_EQ_BAND_SELECTED.to_string();
                changed
            }
            MasteringRackAction::ToggleEqBand(band_id) => {
                let band = self
                    .eq_bands
                    .iter_mut()
                    .find(|b| b.id == band_id)
                    .ok_or(MasteringRackError::EqBandNotFound(band_id))?;
                band.enabled = !band.enabled;
                self.status_message = COPY_STATUS_EQ_BAND_TOGGLED.to_string();
                true
            }
            MasteringRackAction::SetEqBandFrequency {
                band_id,
                frequency_hz,
            } => {
                let band = self
                    .eq_bands
                    .iter_mut()
                    .find(|b| b.id == band_id)
                    .ok_or(MasteringRackError::EqBandNotFound(band_id))?;
                Self::update_clamped(
                    &mut band.frequency_hz,
                    frequency_hz,
                    MIN_EQ_FREQ_HZ,
                    MAX_EQ_FREQ_HZ,
                    &mut self.status_message,
                    COPY_STATUS_EQ_PARAM_UPDATED,
                )?
            }
            MasteringRackAction::SetEqBandQ { band_id, q } => {
                let band = self
                    .eq_bands
                    .iter_mut()
                    .find(|b| b.id == band_id)
                    .ok_or(MasteringRackError::EqBandNotFound(band_id))?;
                Self::update_clamped(
                    &mut band.q,
                    q,
                    MIN_EQ_Q,
                    MAX_EQ_Q,
                    &mut self.status_message,
                    COPY_STATUS_EQ_PARAM_UPDATED,
                )?
            }
            MasteringRackAction::SetEqBandStaticGain {
                band_id,
                static_gain_db,
            } => {
                let band = self
                    .eq_bands
                    .iter_mut()
                    .find(|b| b.id == band_id)
                    .ok_or(MasteringRackError::EqBandNotFound(band_id))?;
                Self::update_clamped(
                    &mut band.static_gain_db,
                    static_gain_db,
                    MIN_EQ_STATIC_GAIN_DB,
                    MAX_EQ_STATIC_GAIN_DB,
                    &mut self.status_message,
                    COPY_STATUS_EQ_PARAM_UPDATED,
                )?
            }
            MasteringRackAction::SetEqBandDynamicThreshold {
                band_id,
                threshold_db,
            } => {
                let band = self
                    .eq_bands
                    .iter_mut()
                    .find(|b| b.id == band_id)
                    .ok_or(MasteringRackError::EqBandNotFound(band_id))?;
                Self::update_clamped(
                    &mut band.dynamic_threshold_db,
                    threshold_db,
                    MIN_EQ_DYN_THRESHOLD_DB,
                    MAX_EQ_DYN_THRESHOLD_DB,
                    &mut self.status_message,
                    COPY_STATUS_EQ_PARAM_UPDATED,
                )?
            }
            MasteringRackAction::SetEqBandMaxRange {
                band_id,
                max_range_db,
            } => {
                let band = self
                    .eq_bands
                    .iter_mut()
                    .find(|b| b.id == band_id)
                    .ok_or(MasteringRackError::EqBandNotFound(band_id))?;
                Self::update_clamped(
                    &mut band.max_dynamic_range_db,
                    max_range_db,
                    MIN_EQ_MAX_RANGE_DB,
                    MAX_EQ_MAX_RANGE_DB,
                    &mut self.status_message,
                    COPY_STATUS_EQ_PARAM_UPDATED,
                )?
            }
            MasteringRackAction::SetMacroValue { slot_index, value } => {
                if !value.is_finite() {
                    return Err(MasteringRackError::NonFiniteValue);
                }
                if !(0.0..=1.0).contains(&value) {
                    return Err(MasteringRackError::MacroValueOutOfRange(value));
                }
                let slot = self
                    .macros
                    .get_mut(usize::from(slot_index))
                    .ok_or(MasteringRackError::MacroSlotOutOfRange(slot_index))?;
                let changed = (slot.value - value).abs() > f64::EPSILON;
                slot.value = value;
                self.status_message = COPY_STATUS_MACRO_UPDATED.to_string();
                changed
            }
            MasteringRackAction::ResetMacroSlot(slot_index) => {
                let slot = self
                    .macros
                    .get_mut(usize::from(slot_index))
                    .ok_or(MasteringRackError::MacroSlotOutOfRange(slot_index))?;
                let changed = (slot.value - slot.default_value).abs() > f64::EPSILON;
                slot.value = slot.default_value;
                self.status_message = COPY_STATUS_MACRO_RESET.to_string();
                changed
            }
            MasteringRackAction::ResetAllMacros => {
                let mut changed = false;
                for slot in &mut self.macros {
                    if (slot.value - 0.0).abs() > f64::EPSILON {
                        slot.value = 0.0;
                        changed = true;
                    }
                }
                self.status_message = COPY_STATUS_MACRO_RESET_ALL.to_string();
                changed
            }
            MasteringRackAction::SetTheme(theme) => {
                let changed = self.theme != theme;
                self.theme = theme;
                changed
            }
        };

        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(changed)
    }

    fn update_clamped(
        slot: &mut f64,
        value: f64,
        min: f64,
        max: f64,
        status: &mut String,
        ok_msg: &str,
    ) -> Result<bool, MasteringRackError> {
        if !value.is_finite() {
            return Err(MasteringRackError::NonFiniteValue);
        }
        let clamped = value.clamp(min, max);
        let changed = (*slot - clamped).abs() > f64::EPSILON;
        *slot = clamped;
        *status = ok_msg.to_string();
        Ok(changed)
    }
}

pub fn apply_mastering_action<A: Application>(
    state: &mut MasteringRackViewState,
    runtime: &mut AppRuntime<A>,
    action: MasteringRackAction,
) -> Result<bool, MasteringRackError> {
    let result = state.apply_action(action);
    if matches!(result, Ok(true)) || result.is_err() {
        runtime.invalidate();
    }
    result
}
