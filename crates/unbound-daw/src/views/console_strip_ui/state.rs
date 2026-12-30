use unbound_ui::math::Vec2;

use crate::views::console_strip_ui::copy::{
    COPY_BAND_HF, COPY_BAND_HMF, COPY_BAND_LF, COPY_BAND_LMF, COPY_COMP_FET, COPY_COMP_OPTICAL,
    COPY_COMP_VCA, COPY_FET_RATIO_4, COPY_FET_RATIO_8, COPY_FET_RATIO_12, COPY_FET_RATIO_20,
    COPY_FET_RATIO_ALL, COPY_NOTICE_COPIED_TO_A, COPY_NOTICE_COPIED_TO_B,
    COPY_NOTICE_RESET_DEFAULT, COPY_ORDER_DYN_FIRST, COPY_ORDER_EQ_FIRST, COPY_SHAPE_BELL,
    COPY_SHAPE_SHELF, COPY_STATUS_READY, COPY_TOPO_AMERICAN_NAME, COPY_TOPO_AMERICAN_SUBTITLE,
    COPY_TOPO_BRITISH_NAME, COPY_TOPO_BRITISH_SUBTITLE, COPY_TOPO_CLASSIC_NAME,
    COPY_TOPO_CLASSIC_SUBTITLE,
};
use crate::views::console_strip_ui::layered_knob::{
    KnobHitZone, apply_vertical_drag, apply_wheel_step, snap_stepped_detent,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const CONSOLE_STRIP_MAX_FRAME_PRIMITIVES: usize = 1250;
pub const GR_HISTORY_LEN: usize = 48;
pub const MAX_UNDO_HISTORY: usize = 32;

pub const fn console_strip_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const fn indexed_console_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_CONSOLE_ROOT: u64 = console_strip_key("daw_console_strip_root");
pub const KEY_CONSOLE_TOP_BAR: u64 = console_strip_key("daw_console_strip_top_bar");
pub const KEY_CONSOLE_TOOLBAR_A: u64 = console_strip_key("daw_console_strip_toolbar_a");
pub const KEY_CONSOLE_TOOLBAR_B: u64 = console_strip_key("daw_console_strip_toolbar_b");
pub const KEY_CONSOLE_EQ_GR_CANVAS: u64 = console_strip_key("daw_console_strip_eq_gr_canvas");
pub const KEY_CONSOLE_STRIP_CANVAS: u64 = console_strip_key("daw_console_strip_rack_canvas");
pub const KEY_CONSOLE_TOPO_BTN_BASE: u64 = console_strip_key("daw_console_strip_topo_btn");
pub const KEY_CONSOLE_COMP_BTN_BASE: u64 = console_strip_key("daw_console_strip_comp_btn");
pub const KEY_CONSOLE_ORDER_BTN: u64 = console_strip_key("daw_console_strip_order_btn");
pub const KEY_CONSOLE_SLOT_A_BTN: u64 = console_strip_key("daw_console_strip_slot_a_btn");
pub const KEY_CONSOLE_SLOT_B_BTN: u64 = console_strip_key("daw_console_strip_slot_b_btn");
pub const KEY_CONSOLE_COPY_SLOT_BTN: u64 = console_strip_key("daw_console_strip_copy_slot_btn");
pub const KEY_CONSOLE_DELTA_BTN: u64 = console_strip_key("daw_console_strip_delta_btn");
pub const KEY_CONSOLE_BYPASS_BTN: u64 = console_strip_key("daw_console_strip_bypass_btn");
pub const KEY_CONSOLE_CALIB_BTN: u64 = console_strip_key("daw_console_strip_calib_btn");
pub const KEY_CONSOLE_SYMMETRY_BTN: u64 = console_strip_key("daw_console_strip_symmetry_btn");
pub const KEY_CONSOLE_PHASE_BTN: u64 = console_strip_key("daw_console_strip_phase_btn");

pub const CLASSIC_1073_LF_STEPS: [f32; 4] = [35.0, 60.0, 110.0, 220.0];
pub const CLASSIC_1073_LMF_STEPS: [f32; 5] = [360.0, 700.0, 1_600.0, 3_200.0, 4_800.0];
pub const CLASSIC_1073_HMF_STEPS: [f32; 4] = [1_600.0, 3_200.0, 4_800.0, 7_200.0];
pub const CLASSIC_1073_HF_STEPS: [f32; 3] = [8_000.0, 12_000.0, 16_000.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleTopologyKind {
    #[default]
    British4000,
    Classic1073,
    AmericanApi,
}

impl ConsoleTopologyKind {
    pub const ALL: [Self; 3] = [Self::British4000, Self::Classic1073, Self::AmericanApi];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::British4000 => COPY_TOPO_BRITISH_NAME,
            Self::Classic1073 => COPY_TOPO_CLASSIC_NAME,
            Self::AmericanApi => COPY_TOPO_AMERICAN_NAME,
        }
    }

    #[must_use]
    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::British4000 => COPY_TOPO_BRITISH_SUBTITLE,
            Self::Classic1073 => COPY_TOPO_CLASSIC_SUBTITLE,
            Self::AmericanApi => COPY_TOPO_AMERICAN_SUBTITLE,
        }
    }

    #[must_use]
    pub const fn default_eq_topology(self) -> ConsoleEqTopology {
        match self {
            Self::British4000 => ConsoleEqTopology::BritishBlack,
            Self::Classic1073 => ConsoleEqTopology::Inductor1073,
            Self::AmericanApi => ConsoleEqTopology::ProportionalQ,
        }
    }

    #[must_use]
    pub const fn default_comp_mode(self) -> ConsoleCompMode {
        match self {
            Self::British4000 => ConsoleCompMode::Vca,
            Self::Classic1073 => ConsoleCompMode::Optical,
            Self::AmericanApi => ConsoleCompMode::Fet,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleEqTopology {
    #[default]
    BritishBlack,
    Inductor1073,
    ProportionalQ,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleSignalOrder {
    #[default]
    PreFilterEqDyn,
    PreFilterDynEq,
}

impl ConsoleSignalOrder {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::PreFilterEqDyn => Self::PreFilterDynEq,
            Self::PreFilterDynEq => Self::PreFilterEqDyn,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PreFilterEqDyn => COPY_ORDER_EQ_FIRST,
            Self::PreFilterDynEq => COPY_ORDER_DYN_FIRST,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleCompMode {
    #[default]
    Vca,
    Optical,
    Fet,
}

impl ConsoleCompMode {
    pub const ALL: [Self; 3] = [Self::Vca, Self::Optical, Self::Fet];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Vca => COPY_COMP_VCA,
            Self::Optical => COPY_COMP_OPTICAL,
            Self::Fet => COPY_COMP_FET,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FetRatioStep {
    #[default]
    Ratio4,
    Ratio8,
    Ratio12,
    Ratio20,
    AllButtons,
}

impl FetRatioStep {
    pub const ALL: [Self; 5] = [
        Self::Ratio4,
        Self::Ratio8,
        Self::Ratio12,
        Self::Ratio20,
        Self::AllButtons,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Ratio4 => 0,
            Self::Ratio8 => 1,
            Self::Ratio12 => 2,
            Self::Ratio20 => 3,
            Self::AllButtons => 4,
        }
    }

    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Ratio4,
            1 => Self::Ratio8,
            2 => Self::Ratio12,
            3 => Self::Ratio20,
            _ => Self::AllButtons,
        }
    }

    #[must_use]
    pub const fn ratio_value(self) -> f32 {
        match self {
            Self::Ratio4 => 4.0,
            Self::Ratio8 => 8.0,
            Self::Ratio12 => 12.0,
            Self::Ratio20 => 20.0,
            Self::AllButtons => 28.0,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ratio4 => COPY_FET_RATIO_4,
            Self::Ratio8 => COPY_FET_RATIO_8,
            Self::Ratio12 => COPY_FET_RATIO_12,
            Self::Ratio20 => COPY_FET_RATIO_20,
            Self::AllButtons => COPY_FET_RATIO_ALL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqBandIndex {
    Low,
    LowMid,
    HighMid,
    High,
}

impl EqBandIndex {
    pub const ALL: [Self; 4] = [Self::Low, Self::LowMid, Self::HighMid, Self::High];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Low => 0,
            Self::LowMid => 1,
            Self::HighMid => 2,
            Self::High => 3,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => COPY_BAND_LF,
            Self::LowMid => COPY_BAND_LMF,
            Self::HighMid => COPY_BAND_HMF,
            Self::High => COPY_BAND_HF,
        }
    }

    #[must_use]
    pub const fn freq_bounds(self) -> (f32, f32) {
        match self {
            Self::Low => (30.0, 450.0),
            Self::LowMid => (160.0, 2_500.0),
            Self::HighMid => (600.0, 7_500.0),
            Self::High => (1_500.0, 18_000.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqBandShape {
    Shelf,
    Bell,
}

impl EqBandShape {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Shelf => COPY_SHAPE_SHELF,
            Self::Bell => COPY_SHAPE_BELL,
        }
    }

    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Shelf => Self::Bell,
            Self::Bell => Self::Shelf,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompareSlot {
    #[default]
    SlotA,
    SlotB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalibrationRef {
    RefMinus20,
    #[default]
    RefMinus18,
    RefMinus14,
    RefMinus12,
}

impl CalibrationRef {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::RefMinus20 => Self::RefMinus18,
            Self::RefMinus18 => Self::RefMinus14,
            Self::RefMinus14 => Self::RefMinus12,
            Self::RefMinus12 => Self::RefMinus20,
        }
    }

    #[must_use]
    pub const fn dbfs(self) -> i32 {
        match self {
            Self::RefMinus20 => -20,
            Self::RefMinus18 => -18,
            Self::RefMinus14 => -14,
            Self::RefMinus12 => -12,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::RefMinus20 => "-20 dBFS",
            Self::RefMinus18 => "-18 dBFS",
            Self::RefMinus14 => "-14 dBFS",
            Self::RefMinus12 => "-12 dBFS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleKnobId {
    PreampDrive,
    FiltersHpfLpf,
    EqLow,
    EqLowMid,
    EqHighMid,
    EqHigh,
    CompThresholdMakeup,
    CompRatioStepped,
    CompAttackRelease,
    CompSidechainMix,
    OutputCrosstalk,
}

impl ConsoleKnobId {
    #[must_use]
    pub const fn undo_label(self) -> &'static str {
        match self {
            Self::PreampDrive => "前级与驱动",
            Self::FiltersHpfLpf => "高低通滤波",
            Self::EqLow => "低频均衡",
            Self::EqLowMid => "低中频均衡",
            Self::EqHighMid => "高中频均衡",
            Self::EqHigh => "高频均衡",
            Self::CompThresholdMakeup => "压限阈值",
            Self::CompRatioStepped => "压缩比例",
            Self::CompAttackRelease => "启动与释放",
            Self::CompSidechainMix => "侧链与混合",
            Self::OutputCrosstalk => "输出与串扰",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqBandState {
    pub band: EqBandIndex,
    pub enabled: bool,
    pub shape: EqBandShape,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q: f32,
    pub default_freq_hz: f32,
    pub default_gain_db: f32,
    pub default_q: f32,
}

impl EqBandState {
    #[must_use]
    pub const fn default_for(band: EqBandIndex) -> Self {
        match band {
            EqBandIndex::Low => Self {
                band,
                enabled: true,
                shape: EqBandShape::Shelf,
                freq_hz: 100.0,
                gain_db: 0.0,
                q: 0.72,
                default_freq_hz: 100.0,
                default_gain_db: 0.0,
                default_q: 0.72,
            },
            EqBandIndex::LowMid => Self {
                band,
                enabled: true,
                shape: EqBandShape::Bell,
                freq_hz: 480.0,
                gain_db: 0.0,
                q: 1.1,
                default_freq_hz: 480.0,
                default_gain_db: 0.0,
                default_q: 1.1,
            },
            EqBandIndex::HighMid => Self {
                band,
                enabled: true,
                shape: EqBandShape::Bell,
                freq_hz: 2_800.0,
                gain_db: 0.0,
                q: 1.2,
                default_freq_hz: 2_800.0,
                default_gain_db: 0.0,
                default_q: 1.2,
            },
            EqBandIndex::High => Self {
                band,
                enabled: true,
                shape: EqBandShape::Shelf,
                freq_hz: 10_000.0,
                gain_db: 0.0,
                q: 0.72,
                default_freq_hz: 10_000.0,
                default_gain_db: 0.0,
                default_q: 0.72,
            },
        }
    }

    #[must_use]
    pub fn freq_norm(self) -> f32 {
        let (min_f, max_f) = self.band.freq_bounds();
        ((self.freq_hz.clamp(min_f, max_f) / min_f).ln() / (max_f / min_f).ln()).clamp(0.0, 1.0)
    }

    pub fn set_freq_norm(&mut self, norm: f32) {
        let (min_f, max_f) = self.band.freq_bounds();
        let t = norm.clamp(0.0, 1.0);
        self.freq_hz = min_f * (max_f / min_f).powf(t);
    }

    #[must_use]
    pub fn gain_norm(self) -> f32 {
        ((self.gain_db.clamp(-18.0, 18.0) + 18.0) / 36.0).clamp(0.0, 1.0)
    }

    pub fn set_gain_norm(&mut self, norm: f32) {
        self.gain_db = (norm.clamp(0.0, 1.0) * 36.0 - 18.0).clamp(-18.0, 18.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreampFilterState {
    pub input_gain_db: f32,
    pub transformer_drive: f32,
    pub phase_invert: bool,
    pub crosstalk_depth: f32,
    pub hpf_enabled: bool,
    pub hpf_freq_hz: f32,
    pub lpf_enabled: bool,
    pub lpf_freq_hz: f32,
    pub filters_bypassed: bool,
}

impl Default for PreampFilterState {
    fn default() -> Self {
        Self {
            input_gain_db: 0.0,
            transformer_drive: 0.35,
            phase_invert: false,
            crosstalk_depth: 0.25,
            hpf_enabled: true,
            hpf_freq_hz: 45.0,
            lpf_enabled: true,
            lpf_freq_hz: 18_500.0,
            filters_bypassed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicsState {
    pub mode: ConsoleCompMode,
    pub enabled: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub fet_ratio_step: FetRatioStep,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub auto_release: bool,
    pub sidechain_hpf_hz: f32,
    pub mix_pct: f32,
    pub makeup_db: f32,
    pub soft_knee: bool,
}

impl Default for DynamicsState {
    fn default() -> Self {
        Self {
            mode: ConsoleCompMode::Vca,
            enabled: true,
            threshold_db: -16.0,
            ratio: 4.0,
            fet_ratio_step: FetRatioStep::Ratio4,
            attack_ms: 8.0,
            release_ms: 180.0,
            auto_release: false,
            sidechain_hpf_hz: 90.0,
            mix_pct: 100.0,
            makeup_db: 2.5,
            soft_knee: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConsoleStripSnapshot {
    pub topology: ConsoleTopologyKind,
    pub eq_topology: ConsoleEqTopology,
    pub signal_order: ConsoleSignalOrder,
    pub preamp: PreampFilterState,
    pub eq_bands: [EqBandState; 4],
    pub dynamics: DynamicsState,
    pub output_trim_db: f32,
    pub calibration: CalibrationRef,
    pub tolerance_drift_enabled: bool,
}

impl Default for ConsoleStripSnapshot {
    fn default() -> Self {
        Self {
            topology: ConsoleTopologyKind::British4000,
            eq_topology: ConsoleEqTopology::BritishBlack,
            signal_order: ConsoleSignalOrder::PreFilterEqDyn,
            preamp: PreampFilterState::default(),
            eq_bands: [
                EqBandState::default_for(EqBandIndex::Low),
                EqBandState::default_for(EqBandIndex::LowMid),
                EqBandState::default_for(EqBandIndex::HighMid),
                EqBandState::default_for(EqBandIndex::High),
            ],
            dynamics: DynamicsState::default(),
            output_trim_db: 0.0,
            calibration: CalibrationRef::RefMinus18,
            tolerance_drift_enabled: true,
        }
    }
}

impl ConsoleStripSnapshot {
    #[must_use]
    pub fn sample_mix_bus() -> Self {
        let mut snap = Self::default();
        snap.preamp.input_gain_db = 3.5;
        snap.preamp.transformer_drive = 0.58;
        snap.preamp.hpf_freq_hz = 38.0;
        snap.preamp.lpf_freq_hz = 19_200.0;
        snap.preamp.crosstalk_depth = 0.34;
        snap.eq_bands[0].freq_hz = 85.0;
        snap.eq_bands[0].gain_db = 2.8;
        snap.eq_bands[1].freq_hz = 340.0;
        snap.eq_bands[1].gain_db = -2.4;
        snap.eq_bands[1].q = 1.4;
        snap.eq_bands[2].freq_hz = 3_200.0;
        snap.eq_bands[2].gain_db = 3.6;
        snap.eq_bands[2].q = 1.25;
        snap.eq_bands[3].freq_hz = 11_500.0;
        snap.eq_bands[3].gain_db = 2.2;
        snap.dynamics.threshold_db = -14.5;
        snap.dynamics.ratio = 4.0;
        snap.dynamics.attack_ms = 10.0;
        snap.dynamics.release_ms = 160.0;
        snap.dynamics.sidechain_hpf_hz = 110.0;
        snap.dynamics.mix_pct = 85.0;
        snap.dynamics.makeup_db = 3.0;
        snap.output_trim_db = -0.5;
        snap
    }

    #[must_use]
    pub fn sample_vocal_classic() -> Self {
        let mut snap = Self {
            topology: ConsoleTopologyKind::Classic1073,
            eq_topology: ConsoleEqTopology::Inductor1073,
            signal_order: ConsoleSignalOrder::PreFilterDynEq,
            ..Self::default()
        };
        snap.preamp.input_gain_db = 5.0;
        snap.preamp.transformer_drive = 0.72;
        snap.preamp.hpf_freq_hz = 80.0;
        snap.eq_bands[0].freq_hz = 110.0;
        snap.eq_bands[0].gain_db = 1.5;
        snap.eq_bands[1].freq_hz = 700.0;
        snap.eq_bands[1].gain_db = -1.8;
        snap.eq_bands[2].freq_hz = 3_200.0;
        snap.eq_bands[2].gain_db = 4.2;
        snap.eq_bands[3].freq_hz = 12_000.0;
        snap.eq_bands[3].gain_db = 3.5;
        snap.dynamics.mode = ConsoleCompMode::Optical;
        snap.dynamics.threshold_db = -18.0;
        snap.dynamics.ratio = 3.5;
        snap
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsoleStripTelemetry {
    pub input_peak_db: f32,
    pub output_peak_db: f32,
    pub gain_reduction_db: f32,
    pub peak_gr_db: f32,
    pub transformer_saturation: f32,
    pub gr_history_db: [f32; GR_HISTORY_LEN],
}

impl Default for ConsoleStripTelemetry {
    fn default() -> Self {
        let mut gr_history_db = [0.0_f32; GR_HISTORY_LEN];
        for (idx, slot) in gr_history_db.iter_mut().enumerate() {
            let phase = idx as f32 * 0.28;
            let wave = (phase.sin() * 0.5 + 0.5) * 4.8 + ((phase * 0.37).cos() * 0.5 + 0.5) * 2.4;
            *slot = -wave;
        }
        Self {
            input_peak_db: -9.4,
            output_peak_db: -7.8,
            gain_reduction_db: -4.6,
            peak_gr_db: -7.2,
            transformer_saturation: 0.62,
            gr_history_db,
        }
    }
}

impl ConsoleStripTelemetry {
    pub fn push_gr_sample(&mut self, gr_db: f32) {
        if !gr_db.is_finite() {
            return;
        }
        let clamped = gr_db.clamp(-24.0, 0.0);
        self.gr_history_db.rotate_left(1);
        self.gr_history_db[GR_HISTORY_LEN - 1] = clamped;
        self.gain_reduction_db = clamped;
        if clamped < self.peak_gr_db {
            self.peak_gr_db = clamped;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoTransactionRecord {
    pub param_name: &'static str,
    pub previous_snapshot: ConsoleStripSnapshot,
    pub restored_value_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InlineNumericEditState {
    pub active_knob: Option<(ConsoleKnobId, KnobHitZone)>,
    pub buffer: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsoleStripViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub eq_gr_canvas_size: Vec2,
    pub strip_canvas_size: Vec2,
}

impl ConsoleStripViewportMetrics {
    #[must_use]
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let w = width.max(760.0);
        let h = height.max(540.0);
        let compact = w < 1120.0 || h < 750.0;
        let inner_w = (w - 28.0).max(720.0);
        let chrome_h = if compact { 112.0 } else { 122.0 };
        let avail_h = (h - chrome_h).max(400.0);
        let eq_h = (avail_h * 0.44).clamp(185.0, 300.0);
        let strip_h = (avail_h - eq_h - 10.0).clamp(210.0, 360.0);
        Self {
            viewport_width: w,
            viewport_height: h,
            scale_factor: scale_factor.max(1.0),
            compact,
            eq_gr_canvas_size: Vec2::new(inner_w, eq_h),
            strip_canvas_size: Vec2::new(inner_w, strip_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConsoleStripAction {
    SelectTopology(ConsoleTopologyKind),
    ToggleSignalOrder,
    SelectCompareSlot(CompareSlot),
    CopyActiveSlotToInactive,
    ToggleDeltaMonitor,
    ToggleEqualLoudnessBypass,
    CycleCalibration,
    ToggleToleranceDrift,
    TogglePhaseInvert,
    SelectCompMode(ConsoleCompMode),
    ToggleBandShape(EqBandIndex),
    SelectEqBand(EqBandIndex),
    DragLayeredKnob {
        knob: ConsoleKnobId,
        zone: KnobHitZone,
        delta_y_px: f32,
        fine: bool,
    },
    WheelLayeredKnob {
        knob: ConsoleKnobId,
        zone: KnobHitZone,
        wheel_steps: f32,
        fine: bool,
    },
    DoubleClickResetKnob {
        knob: ConsoleKnobId,
        zone: KnobHitZone,
    },
    SetSteppedRatio(FetRatioStep),
    DragEqHandle {
        band: EqBandIndex,
        freq_hz: f32,
        gain_db: f32,
    },
    WheelEqHandleQ {
        band: EqBandIndex,
        wheel_steps: f32,
        fine: bool,
    },
    BeginInlineNumericEdit {
        knob: ConsoleKnobId,
        zone: KnobHitZone,
        initial_text: String,
    },
    CommitInlineNumericEdit(f32),
    CancelInlineNumericEdit,
    Undo,
    Redo,
    PushTelemetry(ConsoleStripTelemetry),
}

#[derive(Debug, Clone)]
pub struct ConsoleStripViewState {
    pub theme_id: DawThemeId,
    pub active_slot: CompareSlot,
    pub slot_a: ConsoleStripSnapshot,
    pub slot_b: ConsoleStripSnapshot,
    pub delta_monitor: bool,
    pub equal_loudness_bypass: bool,
    pub telemetry: ConsoleStripTelemetry,
    pub hovered_knob: Option<(ConsoleKnobId, KnobHitZone)>,
    pub active_knob: Option<(ConsoleKnobId, KnobHitZone)>,
    pub selected_eq_band: EqBandIndex,
    pub inline_edit: InlineNumericEditState,
    pub undo_stack: Vec<UndoTransactionRecord>,
    pub redo_stack: Vec<ConsoleStripSnapshot>,
    pub status_notice: String,
}

impl ConsoleStripViewState {
    #[must_use]
    pub fn new_full_load_sample(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            active_slot: CompareSlot::SlotA,
            slot_a: ConsoleStripSnapshot::sample_mix_bus(),
            slot_b: ConsoleStripSnapshot::sample_vocal_classic(),
            delta_monitor: false,
            equal_loudness_bypass: false,
            telemetry: ConsoleStripTelemetry::default(),
            hovered_knob: Some((ConsoleKnobId::EqHighMid, KnobHitZone::InnerCore)),
            active_knob: None,
            selected_eq_band: EqBandIndex::HighMid,
            inline_edit: InlineNumericEditState::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            status_notice: COPY_STATUS_READY.to_string(),
        }
    }

    #[must_use]
    pub fn active(&self) -> &ConsoleStripSnapshot {
        match self.active_slot {
            CompareSlot::SlotA => &self.slot_a,
            CompareSlot::SlotB => &self.slot_b,
        }
    }

    pub fn active_mut(&mut self) -> &mut ConsoleStripSnapshot {
        match self.active_slot {
            CompareSlot::SlotA => &mut self.slot_a,
            CompareSlot::SlotB => &mut self.slot_b,
        }
    }

    fn push_undo(&mut self, param_name: &'static str, restored_value_label: String) {
        let prev = self.active().clone();
        if self.undo_stack.len() >= MAX_UNDO_HISTORY {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(UndoTransactionRecord {
            param_name,
            previous_snapshot: prev,
            restored_value_label,
        });
        self.redo_stack.clear();
    }

    #[must_use]
    pub fn knob_norm(&self, knob: ConsoleKnobId, zone: KnobHitZone) -> f32 {
        let snap = self.active();
        match (knob, zone) {
            (ConsoleKnobId::PreampDrive, KnobHitZone::OuterRing) => snap.preamp.transformer_drive,
            (ConsoleKnobId::PreampDrive, KnobHitZone::InnerCore) => {
                ((snap.preamp.input_gain_db + 18.0) / 36.0).clamp(0.0, 1.0)
            }
            (ConsoleKnobId::FiltersHpfLpf, KnobHitZone::OuterRing) => {
                ((snap.preamp.lpf_freq_hz / 3_000.0).ln() / (22_000.0_f32 / 3_000.0).ln())
                    .clamp(0.0, 1.0)
            }
            (ConsoleKnobId::FiltersHpfLpf, KnobHitZone::InnerCore) => {
                ((snap.preamp.hpf_freq_hz / 16.0).ln() / (350.0_f32 / 16.0).ln()).clamp(0.0, 1.0)
            }
            (ConsoleKnobId::EqLow, KnobHitZone::OuterRing) => snap.eq_bands[0].freq_norm(),
            (ConsoleKnobId::EqLow, KnobHitZone::InnerCore) => snap.eq_bands[0].gain_norm(),
            (ConsoleKnobId::EqLowMid, KnobHitZone::OuterRing) => snap.eq_bands[1].freq_norm(),
            (ConsoleKnobId::EqLowMid, KnobHitZone::InnerCore) => snap.eq_bands[1].gain_norm(),
            (ConsoleKnobId::EqHighMid, KnobHitZone::OuterRing) => snap.eq_bands[2].freq_norm(),
            (ConsoleKnobId::EqHighMid, KnobHitZone::InnerCore) => snap.eq_bands[2].gain_norm(),
            (ConsoleKnobId::EqHigh, KnobHitZone::OuterRing) => snap.eq_bands[3].freq_norm(),
            (ConsoleKnobId::EqHigh, KnobHitZone::InnerCore) => snap.eq_bands[3].gain_norm(),
            (ConsoleKnobId::CompThresholdMakeup, KnobHitZone::OuterRing) => {
                ((snap.dynamics.makeup_db + 12.0) / 36.0).clamp(0.0, 1.0)
            }
            (ConsoleKnobId::CompThresholdMakeup, KnobHitZone::InnerCore) => {
                ((snap.dynamics.threshold_db + 48.0) / 48.0).clamp(0.0, 1.0)
            }
            (ConsoleKnobId::CompRatioStepped, _) => {
                if snap.dynamics.mode == ConsoleCompMode::Fet {
                    snap.dynamics.fet_ratio_step.index() as f32 / 4.0
                } else {
                    ((snap.dynamics.ratio - 1.5) / 18.5).clamp(0.0, 1.0)
                }
            }
            (ConsoleKnobId::CompAttackRelease, KnobHitZone::OuterRing) => {
                ((snap.dynamics.release_ms / 50.0).ln() / (1_200.0_f32 / 50.0).ln()).clamp(0.0, 1.0)
            }
            (ConsoleKnobId::CompAttackRelease, KnobHitZone::InnerCore) => {
                ((snap.dynamics.attack_ms / 0.1).ln() / (50.0_f32 / 0.1).ln()).clamp(0.0, 1.0)
            }
            (ConsoleKnobId::CompSidechainMix, KnobHitZone::OuterRing) => {
                ((snap.dynamics.sidechain_hpf_hz / 20.0).ln() / (400.0_f32 / 20.0).ln())
                    .clamp(0.0, 1.0)
            }
            (ConsoleKnobId::CompSidechainMix, KnobHitZone::InnerCore) => {
                (snap.dynamics.mix_pct / 100.0).clamp(0.0, 1.0)
            }
            (ConsoleKnobId::OutputCrosstalk, KnobHitZone::OuterRing) => snap.preamp.crosstalk_depth,
            (ConsoleKnobId::OutputCrosstalk, KnobHitZone::InnerCore) => {
                ((snap.output_trim_db + 24.0) / 48.0).clamp(0.0, 1.0)
            }
        }
    }

    fn set_knob_norm(&mut self, knob: ConsoleKnobId, zone: KnobHitZone, norm: f32) {
        let t = norm.clamp(0.0, 1.0);
        let snap = self.active_mut();
        match (knob, zone) {
            (ConsoleKnobId::PreampDrive, KnobHitZone::OuterRing) => {
                snap.preamp.transformer_drive = t;
            }
            (ConsoleKnobId::PreampDrive, KnobHitZone::InnerCore) => {
                snap.preamp.input_gain_db = t * 36.0 - 18.0;
            }
            (ConsoleKnobId::FiltersHpfLpf, KnobHitZone::OuterRing) => {
                snap.preamp.lpf_freq_hz = 3_000.0 * (22_000.0_f32 / 3_000.0).powf(t);
            }
            (ConsoleKnobId::FiltersHpfLpf, KnobHitZone::InnerCore) => {
                snap.preamp.hpf_freq_hz = 16.0 * (350.0_f32 / 16.0).powf(t);
            }
            (ConsoleKnobId::EqLow, KnobHitZone::OuterRing) => {
                snap.eq_bands[0].set_freq_norm(t);
                if snap.topology == ConsoleTopologyKind::Classic1073 {
                    let idx = snap_stepped_detent(t, CLASSIC_1073_LF_STEPS.len());
                    snap.eq_bands[0].freq_hz = CLASSIC_1073_LF_STEPS[idx];
                }
            }
            (ConsoleKnobId::EqLow, KnobHitZone::InnerCore) => snap.eq_bands[0].set_gain_norm(t),
            (ConsoleKnobId::EqLowMid, KnobHitZone::OuterRing) => {
                snap.eq_bands[1].set_freq_norm(t);
                if snap.topology == ConsoleTopologyKind::Classic1073 {
                    let idx = snap_stepped_detent(t, CLASSIC_1073_LMF_STEPS.len());
                    snap.eq_bands[1].freq_hz = CLASSIC_1073_LMF_STEPS[idx];
                }
            }
            (ConsoleKnobId::EqLowMid, KnobHitZone::InnerCore) => snap.eq_bands[1].set_gain_norm(t),
            (ConsoleKnobId::EqHighMid, KnobHitZone::OuterRing) => {
                snap.eq_bands[2].set_freq_norm(t);
                if snap.topology == ConsoleTopologyKind::Classic1073 {
                    let idx = snap_stepped_detent(t, CLASSIC_1073_HMF_STEPS.len());
                    snap.eq_bands[2].freq_hz = CLASSIC_1073_HMF_STEPS[idx];
                }
            }
            (ConsoleKnobId::EqHighMid, KnobHitZone::InnerCore) => {
                snap.eq_bands[2].set_gain_norm(t);
            }
            (ConsoleKnobId::EqHigh, KnobHitZone::OuterRing) => {
                snap.eq_bands[3].set_freq_norm(t);
                if snap.topology == ConsoleTopologyKind::Classic1073 {
                    let idx = snap_stepped_detent(t, CLASSIC_1073_HF_STEPS.len());
                    snap.eq_bands[3].freq_hz = CLASSIC_1073_HF_STEPS[idx];
                }
            }
            (ConsoleKnobId::EqHigh, KnobHitZone::InnerCore) => snap.eq_bands[3].set_gain_norm(t),
            (ConsoleKnobId::CompThresholdMakeup, KnobHitZone::OuterRing) => {
                snap.dynamics.makeup_db = t * 36.0 - 12.0;
            }
            (ConsoleKnobId::CompThresholdMakeup, KnobHitZone::InnerCore) => {
                snap.dynamics.threshold_db = t * 48.0 - 48.0;
            }
            (ConsoleKnobId::CompRatioStepped, _) => {
                let idx = snap_stepped_detent(t, FetRatioStep::ALL.len());
                let step = FetRatioStep::from_index(idx);
                snap.dynamics.fet_ratio_step = step;
                snap.dynamics.ratio = if snap.dynamics.mode == ConsoleCompMode::Fet {
                    step.ratio_value()
                } else {
                    1.5 + t * 18.5
                };
            }
            (ConsoleKnobId::CompAttackRelease, KnobHitZone::OuterRing) => {
                snap.dynamics.release_ms = 50.0 * (1_200.0_f32 / 50.0).powf(t);
            }
            (ConsoleKnobId::CompAttackRelease, KnobHitZone::InnerCore) => {
                snap.dynamics.attack_ms = 0.1 * (50.0_f32 / 0.1).powf(t);
            }
            (ConsoleKnobId::CompSidechainMix, KnobHitZone::OuterRing) => {
                snap.dynamics.sidechain_hpf_hz = 20.0 * (400.0_f32 / 20.0).powf(t);
            }
            (ConsoleKnobId::CompSidechainMix, KnobHitZone::InnerCore) => {
                snap.dynamics.mix_pct = t * 100.0;
            }
            (ConsoleKnobId::OutputCrosstalk, KnobHitZone::OuterRing) => {
                snap.preamp.crosstalk_depth = t;
            }
            (ConsoleKnobId::OutputCrosstalk, KnobHitZone::InnerCore) => {
                snap.output_trim_db = t * 48.0 - 24.0;
            }
        }
    }

    fn reset_knob_default(&mut self, knob: ConsoleKnobId, zone: KnobHitZone) {
        let snap = self.active_mut();
        match (knob, zone) {
            (ConsoleKnobId::PreampDrive, KnobHitZone::OuterRing) => {
                snap.preamp.transformer_drive = 0.35;
            }
            (ConsoleKnobId::PreampDrive, KnobHitZone::InnerCore) => {
                snap.preamp.input_gain_db = 0.0;
            }
            (ConsoleKnobId::FiltersHpfLpf, KnobHitZone::OuterRing) => {
                snap.preamp.lpf_freq_hz = 18_500.0;
            }
            (ConsoleKnobId::FiltersHpfLpf, KnobHitZone::InnerCore) => {
                snap.preamp.hpf_freq_hz = 45.0;
            }
            (ConsoleKnobId::EqLow, KnobHitZone::OuterRing) => {
                snap.eq_bands[0].freq_hz = snap.eq_bands[0].default_freq_hz;
            }
            (ConsoleKnobId::EqLow, KnobHitZone::InnerCore) => {
                snap.eq_bands[0].gain_db = snap.eq_bands[0].default_gain_db;
            }
            (ConsoleKnobId::EqLowMid, KnobHitZone::OuterRing) => {
                snap.eq_bands[1].freq_hz = snap.eq_bands[1].default_freq_hz;
            }
            (ConsoleKnobId::EqLowMid, KnobHitZone::InnerCore) => {
                snap.eq_bands[1].gain_db = snap.eq_bands[1].default_gain_db;
            }
            (ConsoleKnobId::EqHighMid, KnobHitZone::OuterRing) => {
                snap.eq_bands[2].freq_hz = snap.eq_bands[2].default_freq_hz;
            }
            (ConsoleKnobId::EqHighMid, KnobHitZone::InnerCore) => {
                snap.eq_bands[2].gain_db = snap.eq_bands[2].default_gain_db;
            }
            (ConsoleKnobId::EqHigh, KnobHitZone::OuterRing) => {
                snap.eq_bands[3].freq_hz = snap.eq_bands[3].default_freq_hz;
            }
            (ConsoleKnobId::EqHigh, KnobHitZone::InnerCore) => {
                snap.eq_bands[3].gain_db = snap.eq_bands[3].default_gain_db;
            }
            (ConsoleKnobId::CompThresholdMakeup, KnobHitZone::OuterRing) => {
                snap.dynamics.makeup_db = 0.0;
            }
            (ConsoleKnobId::CompThresholdMakeup, KnobHitZone::InnerCore) => {
                snap.dynamics.threshold_db = -16.0;
            }
            (ConsoleKnobId::CompRatioStepped, _) => {
                snap.dynamics.fet_ratio_step = FetRatioStep::Ratio4;
                snap.dynamics.ratio = 4.0;
            }
            (ConsoleKnobId::CompAttackRelease, KnobHitZone::OuterRing) => {
                snap.dynamics.release_ms = 180.0;
            }
            (ConsoleKnobId::CompAttackRelease, KnobHitZone::InnerCore) => {
                snap.dynamics.attack_ms = 8.0;
            }
            (ConsoleKnobId::CompSidechainMix, KnobHitZone::OuterRing) => {
                snap.dynamics.sidechain_hpf_hz = 90.0;
            }
            (ConsoleKnobId::CompSidechainMix, KnobHitZone::InnerCore) => {
                snap.dynamics.mix_pct = 100.0;
            }
            (ConsoleKnobId::OutputCrosstalk, KnobHitZone::OuterRing) => {
                snap.preamp.crosstalk_depth = 0.25;
            }
            (ConsoleKnobId::OutputCrosstalk, KnobHitZone::InnerCore) => {
                snap.output_trim_db = 0.0;
            }
        }
    }

    pub fn apply_action(&mut self, action: ConsoleStripAction) -> bool {
        match action {
            ConsoleStripAction::SelectTopology(topology) => {
                self.push_undo("切换控台拓扑", topology.label().to_string());
                let snap = self.active_mut();
                snap.topology = topology;
                snap.eq_topology = topology.default_eq_topology();
                snap.dynamics.mode = topology.default_comp_mode();
                self.status_notice = format!("已切换至{}", topology.label());
                true
            }
            ConsoleStripAction::ToggleSignalOrder => {
                let next = self.active().signal_order.toggled();
                self.push_undo("切换信号流顺序", next.label().to_string());
                self.active_mut().signal_order = next;
                self.status_notice = format!("信号流：{}", next.label());
                true
            }
            ConsoleStripAction::SelectCompareSlot(slot) => {
                if self.active_slot == slot {
                    return false;
                }
                self.active_slot = slot;
                self.status_notice = match slot {
                    CompareSlot::SlotA => "已切换至对比槽 A".to_string(),
                    CompareSlot::SlotB => "已切换至对比槽 B".to_string(),
                };
                true
            }
            ConsoleStripAction::CopyActiveSlotToInactive => {
                match self.active_slot {
                    CompareSlot::SlotA => {
                        self.slot_b = self.slot_a.clone();
                        self.status_notice = COPY_NOTICE_COPIED_TO_B.to_string();
                    }
                    CompareSlot::SlotB => {
                        self.slot_a = self.slot_b.clone();
                        self.status_notice = COPY_NOTICE_COPIED_TO_A.to_string();
                    }
                }
                true
            }
            ConsoleStripAction::ToggleDeltaMonitor => {
                self.delta_monitor = !self.delta_monitor;
                self.status_notice = if self.delta_monitor {
                    "差异监听已开启".to_string()
                } else {
                    "已恢复正常监听".to_string()
                };
                true
            }
            ConsoleStripAction::ToggleEqualLoudnessBypass => {
                self.equal_loudness_bypass = !self.equal_loudness_bypass;
                self.status_notice = if self.equal_loudness_bypass {
                    "已开启等响度旁通".to_string()
                } else {
                    "通道条处理已启用".to_string()
                };
                true
            }
            ConsoleStripAction::CycleCalibration => {
                let next = self.active().calibration.next();
                self.active_mut().calibration = next;
                self.status_notice = format!("基准校准：0 VU = {}", next.label());
                true
            }
            ConsoleStripAction::ToggleToleranceDrift => {
                let snap = self.active_mut();
                snap.tolerance_drift_enabled = !snap.tolerance_drift_enabled;
                self.status_notice = if snap.tolerance_drift_enabled {
                    "已启用左右声道模拟容差微偏".to_string()
                } else {
                    "已切换为左右严格对称模式".to_string()
                };
                true
            }
            ConsoleStripAction::TogglePhaseInvert => {
                let snap = self.active_mut();
                snap.preamp.phase_invert = !snap.preamp.phase_invert;
                self.status_notice = if snap.preamp.phase_invert {
                    "输入相位已反相".to_string()
                } else {
                    "输入相位已恢复正相".to_string()
                };
                true
            }
            ConsoleStripAction::SelectCompMode(mode) => {
                self.push_undo("切换压限模式", mode.label().to_string());
                let snap = self.active_mut();
                snap.dynamics.mode = mode;
                if mode == ConsoleCompMode::Fet {
                    snap.dynamics.ratio = snap.dynamics.fet_ratio_step.ratio_value();
                }
                self.status_notice = format!("压限模式：{}", mode.label());
                true
            }
            ConsoleStripAction::ToggleBandShape(band) => {
                let idx = band.index();
                let next = self.active().eq_bands[idx].shape.toggled();
                self.active_mut().eq_bands[idx].shape = next;
                self.status_notice = format!("{}切换为{}", band.label(), next.label());
                true
            }
            ConsoleStripAction::SelectEqBand(band) => {
                self.selected_eq_band = band;
                true
            }
            ConsoleStripAction::DragLayeredKnob {
                knob,
                zone,
                delta_y_px,
                fine,
            } => {
                if !delta_y_px.is_finite() {
                    return false;
                }
                let current = self.knob_norm(knob, zone);
                let next = apply_vertical_drag(current, delta_y_px, 140.0, fine);
                self.set_knob_norm(knob, zone, next);
                self.active_knob = Some((knob, zone));
                true
            }
            ConsoleStripAction::WheelLayeredKnob {
                knob,
                zone,
                wheel_steps,
                fine,
            } => {
                if !wheel_steps.is_finite() {
                    return false;
                }
                let current = self.knob_norm(knob, zone);
                let next = apply_wheel_step(current, wheel_steps, fine);
                self.set_knob_norm(knob, zone, next);
                self.hovered_knob = Some((knob, zone));
                true
            }
            ConsoleStripAction::DoubleClickResetKnob { knob, zone } => {
                self.push_undo(knob.undo_label(), COPY_NOTICE_RESET_DEFAULT.to_string());
                self.reset_knob_default(knob, zone);
                self.status_notice =
                    format!("{}：{}", knob.undo_label(), COPY_NOTICE_RESET_DEFAULT);
                true
            }
            ConsoleStripAction::SetSteppedRatio(step) => {
                self.push_undo("切换压缩比例", step.label().to_string());
                let snap = self.active_mut();
                snap.dynamics.fet_ratio_step = step;
                snap.dynamics.ratio = step.ratio_value();
                self.status_notice = format!("压缩比例：{}", step.label());
                true
            }
            ConsoleStripAction::DragEqHandle {
                band,
                freq_hz,
                gain_db,
            } => {
                if !freq_hz.is_finite() || !gain_db.is_finite() {
                    return false;
                }
                let (min_f, max_f) = band.freq_bounds();
                let idx = band.index();
                let b = &mut self.active_mut().eq_bands[idx];
                b.freq_hz = freq_hz.clamp(min_f, max_f);
                b.gain_db = gain_db.clamp(-18.0, 18.0);
                self.selected_eq_band = band;
                true
            }
            ConsoleStripAction::WheelEqHandleQ {
                band,
                wheel_steps,
                fine,
            } => {
                if !wheel_steps.is_finite() {
                    return false;
                }
                let idx = band.index();
                let step = if fine { 0.05 } else { 0.2 };
                let b = &mut self.active_mut().eq_bands[idx];
                b.q = (b.q + wheel_steps * step).clamp(0.4, 8.0);
                self.selected_eq_band = band;
                true
            }
            ConsoleStripAction::BeginInlineNumericEdit {
                knob,
                zone,
                initial_text,
            } => {
                self.inline_edit.active_knob = Some((knob, zone));
                self.inline_edit.buffer = initial_text;
                true
            }
            ConsoleStripAction::CommitInlineNumericEdit(norm_value) => {
                if !norm_value.is_finite() {
                    return false;
                }
                if let Some((knob, zone)) = self.inline_edit.active_knob.take() {
                    self.push_undo(knob.undo_label(), "数值输入".to_string());
                    self.set_knob_norm(knob, zone, norm_value);
                    self.inline_edit.buffer.clear();
                    return true;
                }
                false
            }
            ConsoleStripAction::CancelInlineNumericEdit => {
                self.inline_edit.active_knob = None;
                self.inline_edit.buffer.clear();
                true
            }
            ConsoleStripAction::Undo => {
                if let Some(record) = self.undo_stack.pop() {
                    let current = self.active().clone();
                    self.redo_stack.push(current);
                    *self.active_mut() = record.previous_snapshot;
                    self.status_notice = format!("已撤销：{}", record.param_name);
                    return true;
                }
                false
            }
            ConsoleStripAction::Redo => {
                if let Some(next_snap) = self.redo_stack.pop() {
                    let current = self.active().clone();
                    self.undo_stack.push(UndoTransactionRecord {
                        param_name: "重做操作",
                        previous_snapshot: current,
                        restored_value_label: String::new(),
                    });
                    *self.active_mut() = next_snap;
                    self.status_notice = "已重做上一步操作".to_string();
                    return true;
                }
                false
            }
            ConsoleStripAction::PushTelemetry(tel) => {
                self.telemetry = tel;
                true
            }
        }
    }
}
