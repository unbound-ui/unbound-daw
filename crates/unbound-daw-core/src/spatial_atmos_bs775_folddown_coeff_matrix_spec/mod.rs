use std::collections::{BTreeMap, BTreeSet};

const INV_SQRT_2: f64 = 0.7071067811865476;
const MINUS_4_5_DB: f64 = 0.5956621435290105;
const MINUS_6_DB: f64 = 0.5;
const MINUS_10_DB: f64 = 0.31622776601683794;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const EPSILON: f64 = 1.0e-12;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const MAX_CUSTOM_WEIGHT: f64 = 4.0;
const DEFAULT_ATMOS_MAX_LKFS: f64 = -18.0;
const DEFAULT_ATMOS_MAX_TRUE_PEAK_DBTP: f64 = -1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FolddownLayoutKind {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FolddownChannelId {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lrs,
    Rrs,
    Lw,
    Rw,
    Ltf,
    Rtf,
    Ltm,
    Rtm,
    Ltr,
    Rtr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FolddownMode {
    LoRo,
    LtRt,
    DirectBs775,
    CustomNormalized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CenterMixLevel {
    Minus3Db,
    Minus4Point5Db,
    Minus6Db,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurroundMixLevel {
    Minus3Db,
    Minus4Point5Db,
    Minus6Db,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfeInclusionMode {
    Exclude,
    IncludeMinus10Db,
    IncludeMinus3Db,
    IncludeUnity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeightFolddownPreset {
    Standard,
    WideBlend,
    Conservative,
    Muted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LtRtPhaseShift {
    Zero,
    Plus90Deg,
    Minus90Deg,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FolddownConfig {
    pub center_level: CenterMixLevel,
    pub surround_level: SurroundMixLevel,
    pub lfe_mode: LfeInclusionMode,
    pub height_preset: HeightFolddownPreset,
    pub auto_power_normalize: bool,
    pub max_coherent_peak_gain: f64,
    pub loudness_limit_lkfs: f64,
    pub true_peak_limit_dbtp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoeffEntry {
    pub weight: f64,
    pub phase: LtRtPhaseShift,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FolddownMatrix {
    pub source_layout: FolddownLayoutKind,
    pub target_layout: FolddownLayoutKind,
    pub mode: FolddownMode,
    pub entries: BTreeMap<(FolddownChannelId, FolddownChannelId), CoeffEntry>,
    pub normalization_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnergyConservationReport {
    pub per_target_power_sum: BTreeMap<FolddownChannelId, f64>,
    pub per_source_power_sum: BTreeMap<FolddownChannelId, f64>,
    pub total_input_power: f64,
    pub total_output_power: f64,
    pub power_ratio: f64,
    pub loudness_delta_db: f64,
    pub max_coherent_peak_gain: BTreeMap<FolddownChannelId, f64>,
    pub is_power_conserved: bool,
    pub exceeds_peak_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeliveryHeadroomVerdict {
    pub estimated_lkfs: f64,
    pub estimated_true_peak_dbtp: f64,
    pub lkfs_margin_db: f64,
    pub true_peak_margin_db: f64,
    pub loudness_compliant: bool,
    pub true_peak_compliant: bool,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolddownError {
    UpmixNotSupported {
        source: FolddownLayoutKind,
        target: FolddownLayoutKind,
    },
    NonFiniteValue {
        field: &'static str,
    },
    NegativeWeight {
        target: FolddownChannelId,
        source: FolddownChannelId,
    },
    WeightOutOfRange {
        target: FolddownChannelId,
        source: FolddownChannelId,
    },
    InvalidNormalizationGain,
    InvalidTolerance,
    InvalidPeakBudget,
    ChannelNotInLayout {
        channel: FolddownChannelId,
        layout: FolddownLayoutKind,
    },
    MissingInputChannel {
        channel: FolddownChannelId,
    },
    EmptyActivePower,
    LayoutMismatchForComposition {
        first_target: FolddownLayoutKind,
        second_source: FolddownLayoutKind,
    },
    IncompatiblePhaseComposition {
        target: FolddownChannelId,
        source: FolddownChannelId,
    },
    UnsupportedCustomPreset,
}

impl FolddownError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::UpmixNotSupported { .. } => "折合下混不支持从较低声道布局上混至较高声道布局",
            Self::NonFiniteValue { .. } => "参数或信号包含非法数值（NaN 或无穷大）",
            Self::NegativeWeight { .. } => "折合下混系数权重不能为负数",
            Self::WeightOutOfRange { .. } => "折合下混系数权重超出安全上限",
            Self::InvalidNormalizationGain => "归一化增益必须为有限正数",
            Self::InvalidTolerance => "响度守恒容差必须为有限非负数",
            Self::InvalidPeakBudget => "峰值增益预算必须为有限正数",
            Self::ChannelNotInLayout { .. } => "矩阵条目中的声道不属于指定声道布局",
            Self::MissingInputChannel { .. } => "输入帧缺少源声道布局所需的声道样本",
            Self::EmptyActivePower => "有效声道功率总和为零，无法执行响度守恒归一化",
            Self::LayoutMismatchForComposition { .. } => "级联下混矩阵的中间声道布局不匹配",
            Self::IncompatiblePhaseComposition { .. } => "级联矩阵出现冲突的相位旋转组合",
            Self::UnsupportedCustomPreset => "自定义归一化模式不能直接从标准预设构造",
        }
    }
}

impl FolddownLayoutKind {
    pub fn channels(self) -> &'static [FolddownChannelId] {
        match self {
            Self::Stereo20 => &[FolddownChannelId::L, FolddownChannelId::R],
            Self::Surround51 => &[
                FolddownChannelId::L,
                FolddownChannelId::R,
                FolddownChannelId::C,
                FolddownChannelId::Lfe,
                FolddownChannelId::Ls,
                FolddownChannelId::Rs,
            ],
            Self::Atmos712 => &[
                FolddownChannelId::L,
                FolddownChannelId::R,
                FolddownChannelId::C,
                FolddownChannelId::Lfe,
                FolddownChannelId::Ls,
                FolddownChannelId::Rs,
                FolddownChannelId::Lrs,
                FolddownChannelId::Rrs,
                FolddownChannelId::Ltm,
                FolddownChannelId::Rtm,
            ],
            Self::Atmos714 => &[
                FolddownChannelId::L,
                FolddownChannelId::R,
                FolddownChannelId::C,
                FolddownChannelId::Lfe,
                FolddownChannelId::Ls,
                FolddownChannelId::Rs,
                FolddownChannelId::Lrs,
                FolddownChannelId::Rrs,
                FolddownChannelId::Ltf,
                FolddownChannelId::Rtf,
                FolddownChannelId::Ltr,
                FolddownChannelId::Rtr,
            ],
            Self::Atmos914 => &[
                FolddownChannelId::L,
                FolddownChannelId::R,
                FolddownChannelId::C,
                FolddownChannelId::Lfe,
                FolddownChannelId::Ls,
                FolddownChannelId::Rs,
                FolddownChannelId::Lrs,
                FolddownChannelId::Rrs,
                FolddownChannelId::Lw,
                FolddownChannelId::Rw,
                FolddownChannelId::Ltf,
                FolddownChannelId::Rtf,
                FolddownChannelId::Ltr,
                FolddownChannelId::Rtr,
            ],
            Self::Atmos916 => &[
                FolddownChannelId::L,
                FolddownChannelId::R,
                FolddownChannelId::C,
                FolddownChannelId::Lfe,
                FolddownChannelId::Ls,
                FolddownChannelId::Rs,
                FolddownChannelId::Lrs,
                FolddownChannelId::Rrs,
                FolddownChannelId::Lw,
                FolddownChannelId::Rw,
                FolddownChannelId::Ltf,
                FolddownChannelId::Rtf,
                FolddownChannelId::Ltm,
                FolddownChannelId::Rtm,
                FolddownChannelId::Ltr,
                FolddownChannelId::Rtr,
            ],
        }
    }

    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn contains_channel(self, channel: FolddownChannelId) -> bool {
        self.channels().iter().any(|c| *c == channel)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Atmos712 => "全景声 7.1.2",
            Self::Atmos714 => "全景声 7.1.4",
            Self::Atmos914 => "全景声 9.1.4",
            Self::Atmos916 => "全景声 9.1.6",
        }
    }

    pub fn channel_set(self) -> BTreeSet<FolddownChannelId> {
        self.channels().iter().copied().collect()
    }
}

impl FolddownChannelId {
    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr
        )
    }

    pub fn is_surround(self) -> bool {
        matches!(self, Self::Ls | Self::Rs | Self::Lrs | Self::Rrs)
    }

    pub fn is_wide(self) -> bool {
        matches!(self, Self::Lw | Self::Rw)
    }

    pub fn code_u8(self) -> u8 {
        match self {
            Self::L => 0,
            Self::R => 1,
            Self::C => 2,
            Self::Lfe => 3,
            Self::Ls => 4,
            Self::Rs => 5,
            Self::Lrs => 6,
            Self::Rrs => 7,
            Self::Lw => 8,
            Self::Rw => 9,
            Self::Ltf => 10,
            Self::Rtf => 11,
            Self::Ltm => 12,
            Self::Rtm => 13,
            Self::Ltr => 14,
            Self::Rtr => 15,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::L => "左前置",
            Self::R => "右前置",
            Self::C => "中置",
            Self::Lfe => "低频效果",
            Self::Ls => "左环绕",
            Self::Rs => "右环绕",
            Self::Lrs => "左后环绕",
            Self::Rrs => "右后环绕",
            Self::Lw => "左宽声道",
            Self::Rw => "右宽声道",
            Self::Ltf => "左前顶置",
            Self::Rtf => "右前顶置",
            Self::Ltm => "左中顶置",
            Self::Rtm => "右中顶置",
            Self::Ltr => "左后顶置",
            Self::Rtr => "右后顶置",
        }
    }
}

impl CenterMixLevel {
    pub fn linear_gain(self) -> f64 {
        match self {
            Self::Minus3Db => INV_SQRT_2,
            Self::Minus4Point5Db => MINUS_4_5_DB,
            Self::Minus6Db => MINUS_6_DB,
        }
    }
}

impl SurroundMixLevel {
    pub fn linear_gain(self) -> f64 {
        match self {
            Self::Minus3Db => INV_SQRT_2,
            Self::Minus4Point5Db => MINUS_4_5_DB,
            Self::Minus6Db => MINUS_6_DB,
            Self::Off => 0.0,
        }
    }
}

impl LfeInclusionMode {
    pub fn linear_gain(self) -> f64 {
        match self {
            Self::Exclude => 0.0,
            Self::IncludeMinus10Db => MINUS_10_DB,
            Self::IncludeMinus3Db => INV_SQRT_2,
            Self::IncludeUnity => 1.0,
        }
    }
}

impl HeightFolddownPreset {
    pub fn primary_gain(self) -> f64 {
        match self {
            Self::Standard => INV_SQRT_2,
            Self::WideBlend => INV_SQRT_2,
            Self::Conservative => MINUS_4_5_DB,
            Self::Muted => 0.0,
        }
    }

    pub fn bleed_gain(self) -> f64 {
        match self {
            Self::WideBlend => MINUS_6_DB,
            Self::Standard | Self::Conservative | Self::Muted => 0.0,
        }
    }
}

impl Default for FolddownConfig {
    fn default() -> Self {
        Self {
            center_level: CenterMixLevel::Minus3Db,
            surround_level: SurroundMixLevel::Minus3Db,
            lfe_mode: LfeInclusionMode::Exclude,
            height_preset: HeightFolddownPreset::Standard,
            auto_power_normalize: false,
            max_coherent_peak_gain: 3.0,
            loudness_limit_lkfs: DEFAULT_ATMOS_MAX_LKFS,
            true_peak_limit_dbtp: DEFAULT_ATMOS_MAX_TRUE_PEAK_DBTP,
        }
    }
}

fn canonicalize_f64(value: f64) -> f64 {
    if value == 0.0 || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn insert_entry(
    entries: &mut BTreeMap<(FolddownChannelId, FolddownChannelId), CoeffEntry>,
    target: FolddownChannelId,
    source: FolddownChannelId,
    weight: f64,
    phase: LtRtPhaseShift,
) {
    let clean = canonicalize_f64(weight);
    if clean > 0.0 {
        entries.insert(
            (target, source),
            CoeffEntry {
                weight: clean,
                phase,
            },
        );
    }
}

fn combine_phase(first: LtRtPhaseShift, second: LtRtPhaseShift) -> Option<LtRtPhaseShift> {
    match (first, second) {
        (LtRtPhaseShift::Zero, p) | (p, LtRtPhaseShift::Zero) => Some(p),
        (LtRtPhaseShift::Plus90Deg, LtRtPhaseShift::Minus90Deg)
        | (LtRtPhaseShift::Minus90Deg, LtRtPhaseShift::Plus90Deg) => Some(LtRtPhaseShift::Zero),
        _ => None,
    }
}

fn validate_config(config: &FolddownConfig) -> Result<(), FolddownError> {
    if !config.max_coherent_peak_gain.is_finite() || config.max_coherent_peak_gain <= 0.0 {
        return Err(FolddownError::InvalidPeakBudget);
    }
    if !config.loudness_limit_lkfs.is_finite() {
        return Err(FolddownError::NonFiniteValue {
            field: "loudness_limit_lkfs",
        });
    }
    if !config.true_peak_limit_dbtp.is_finite() {
        return Err(FolddownError::NonFiniteValue {
            field: "true_peak_limit_dbtp",
        });
    }
    Ok(())
}

fn build_identity(layout: FolddownLayoutKind, mode: FolddownMode) -> FolddownMatrix {
    let mut entries = BTreeMap::new();
    for ch in layout.channels() {
        insert_entry(&mut entries, *ch, *ch, 1.0, LtRtPhaseShift::Zero);
    }
    FolddownMatrix {
        source_layout: layout,
        target_layout: layout,
        mode,
        entries,
        normalization_gain: 1.0,
    }
}

fn build_51_to_20_entries(
    mode: FolddownMode,
    config: &FolddownConfig,
) -> BTreeMap<(FolddownChannelId, FolddownChannelId), CoeffEntry> {
    let mut entries = BTreeMap::new();
    let c_gain = config.center_level.linear_gain();
    let s_gain = config.surround_level.linear_gain();
    let lfe_gain = config.lfe_mode.linear_gain() * INV_SQRT_2;

    insert_entry(
        &mut entries,
        FolddownChannelId::L,
        FolddownChannelId::L,
        1.0,
        LtRtPhaseShift::Zero,
    );
    insert_entry(
        &mut entries,
        FolddownChannelId::R,
        FolddownChannelId::R,
        1.0,
        LtRtPhaseShift::Zero,
    );
    insert_entry(
        &mut entries,
        FolddownChannelId::L,
        FolddownChannelId::C,
        c_gain,
        LtRtPhaseShift::Zero,
    );
    insert_entry(
        &mut entries,
        FolddownChannelId::R,
        FolddownChannelId::C,
        c_gain,
        LtRtPhaseShift::Zero,
    );

    if mode == FolddownMode::LtRt {
        insert_entry(
            &mut entries,
            FolddownChannelId::L,
            FolddownChannelId::Ls,
            s_gain,
            LtRtPhaseShift::Minus90Deg,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::L,
            FolddownChannelId::Rs,
            s_gain,
            LtRtPhaseShift::Minus90Deg,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::R,
            FolddownChannelId::Ls,
            s_gain,
            LtRtPhaseShift::Plus90Deg,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::R,
            FolddownChannelId::Rs,
            s_gain,
            LtRtPhaseShift::Plus90Deg,
        );
    } else {
        insert_entry(
            &mut entries,
            FolddownChannelId::L,
            FolddownChannelId::Ls,
            s_gain,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::R,
            FolddownChannelId::Rs,
            s_gain,
            LtRtPhaseShift::Zero,
        );
    }

    if lfe_gain > 0.0 {
        insert_entry(
            &mut entries,
            FolddownChannelId::L,
            FolddownChannelId::Lfe,
            lfe_gain,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::R,
            FolddownChannelId::Lfe,
            lfe_gain,
            LtRtPhaseShift::Zero,
        );
    }
    entries
}

fn build_atmos_to_51_entries(
    source: FolddownLayoutKind,
    config: &FolddownConfig,
) -> BTreeMap<(FolddownChannelId, FolddownChannelId), CoeffEntry> {
    let mut entries = BTreeMap::new();
    let h_gain = config.height_preset.primary_gain();
    let h_bleed = config.height_preset.bleed_gain();

    for ch in [
        FolddownChannelId::L,
        FolddownChannelId::R,
        FolddownChannelId::C,
        FolddownChannelId::Lfe,
        FolddownChannelId::Ls,
        FolddownChannelId::Rs,
    ] {
        insert_entry(&mut entries, ch, ch, 1.0, LtRtPhaseShift::Zero);
    }

    if source.contains_channel(FolddownChannelId::Lrs) {
        insert_entry(
            &mut entries,
            FolddownChannelId::Ls,
            FolddownChannelId::Lrs,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::Rs,
            FolddownChannelId::Rrs,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
    }

    if source.contains_channel(FolddownChannelId::Lw) {
        insert_entry(
            &mut entries,
            FolddownChannelId::L,
            FolddownChannelId::Lw,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::Ls,
            FolddownChannelId::Lw,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::R,
            FolddownChannelId::Rw,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::Rs,
            FolddownChannelId::Rw,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
    }

    if source.contains_channel(FolddownChannelId::Ltf) {
        insert_entry(
            &mut entries,
            FolddownChannelId::L,
            FolddownChannelId::Ltf,
            h_gain,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::R,
            FolddownChannelId::Rtf,
            h_gain,
            LtRtPhaseShift::Zero,
        );
        if h_bleed > 0.0 {
            insert_entry(
                &mut entries,
                FolddownChannelId::Ls,
                FolddownChannelId::Ltf,
                h_bleed,
                LtRtPhaseShift::Zero,
            );
            insert_entry(
                &mut entries,
                FolddownChannelId::Rs,
                FolddownChannelId::Rtf,
                h_bleed,
                LtRtPhaseShift::Zero,
            );
        }
    }

    if source.contains_channel(FolddownChannelId::Ltm) {
        insert_entry(
            &mut entries,
            FolddownChannelId::Ls,
            FolddownChannelId::Ltm,
            h_gain,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::Rs,
            FolddownChannelId::Rtm,
            h_gain,
            LtRtPhaseShift::Zero,
        );
        if h_bleed > 0.0 {
            insert_entry(
                &mut entries,
                FolddownChannelId::L,
                FolddownChannelId::Ltm,
                h_bleed,
                LtRtPhaseShift::Zero,
            );
            insert_entry(
                &mut entries,
                FolddownChannelId::R,
                FolddownChannelId::Rtm,
                h_bleed,
                LtRtPhaseShift::Zero,
            );
        }
    }

    if source.contains_channel(FolddownChannelId::Ltr) {
        insert_entry(
            &mut entries,
            FolddownChannelId::Ls,
            FolddownChannelId::Ltr,
            h_gain,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::Rs,
            FolddownChannelId::Rtr,
            h_gain,
            LtRtPhaseShift::Zero,
        );
    }

    entries
}

fn build_atmos_step_entries(
    source: FolddownLayoutKind,
    target: FolddownLayoutKind,
    config: &FolddownConfig,
) -> BTreeMap<(FolddownChannelId, FolddownChannelId), CoeffEntry> {
    let mut entries = BTreeMap::new();
    let h_gain = config.height_preset.primary_gain();

    for ch in source.channels() {
        if target.contains_channel(*ch) {
            insert_entry(&mut entries, *ch, *ch, 1.0, LtRtPhaseShift::Zero);
        }
    }

    if source.contains_channel(FolddownChannelId::Ltm)
        && !target.contains_channel(FolddownChannelId::Ltm)
    {
        if target.contains_channel(FolddownChannelId::Ltf)
            && target.contains_channel(FolddownChannelId::Ltr)
        {
            insert_entry(
                &mut entries,
                FolddownChannelId::Ltf,
                FolddownChannelId::Ltm,
                INV_SQRT_2,
                LtRtPhaseShift::Zero,
            );
            insert_entry(
                &mut entries,
                FolddownChannelId::Ltr,
                FolddownChannelId::Ltm,
                INV_SQRT_2,
                LtRtPhaseShift::Zero,
            );
            insert_entry(
                &mut entries,
                FolddownChannelId::Rtf,
                FolddownChannelId::Rtm,
                INV_SQRT_2,
                LtRtPhaseShift::Zero,
            );
            insert_entry(
                &mut entries,
                FolddownChannelId::Rtr,
                FolddownChannelId::Rtm,
                INV_SQRT_2,
                LtRtPhaseShift::Zero,
            );
        } else {
            insert_entry(
                &mut entries,
                FolddownChannelId::Ls,
                FolddownChannelId::Ltm,
                h_gain,
                LtRtPhaseShift::Zero,
            );
            insert_entry(
                &mut entries,
                FolddownChannelId::Rs,
                FolddownChannelId::Rtm,
                h_gain,
                LtRtPhaseShift::Zero,
            );
        }
    }

    if source.contains_channel(FolddownChannelId::Lw)
        && !target.contains_channel(FolddownChannelId::Lw)
    {
        insert_entry(
            &mut entries,
            FolddownChannelId::L,
            FolddownChannelId::Lw,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::Ls,
            FolddownChannelId::Lw,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::R,
            FolddownChannelId::Rw,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::Rs,
            FolddownChannelId::Rw,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
    }

    if source.contains_channel(FolddownChannelId::Ltf)
        && !target.contains_channel(FolddownChannelId::Ltf)
        && target.contains_channel(FolddownChannelId::Ltm)
    {
        insert_entry(
            &mut entries,
            FolddownChannelId::Ltm,
            FolddownChannelId::Ltf,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::Rtm,
            FolddownChannelId::Rtf,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
    }

    if source.contains_channel(FolddownChannelId::Ltr)
        && !target.contains_channel(FolddownChannelId::Ltr)
        && target.contains_channel(FolddownChannelId::Ltm)
    {
        insert_entry(
            &mut entries,
            FolddownChannelId::Ltm,
            FolddownChannelId::Ltr,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
        insert_entry(
            &mut entries,
            FolddownChannelId::Rtm,
            FolddownChannelId::Rtr,
            INV_SQRT_2,
            LtRtPhaseShift::Zero,
        );
    }

    entries
}

pub fn build_standard_matrix(
    source: FolddownLayoutKind,
    target: FolddownLayoutKind,
    mode: FolddownMode,
    config: &FolddownConfig,
) -> Result<FolddownMatrix, FolddownError> {
    if mode == FolddownMode::CustomNormalized {
        return Err(FolddownError::UnsupportedCustomPreset);
    }
    validate_config(config)?;
    if target.channel_count() > source.channel_count() {
        return Err(FolddownError::UpmixNotSupported { source, target });
    }

    let mut matrix = if source == target {
        build_identity(source, mode)
    } else if source == FolddownLayoutKind::Surround51 && target == FolddownLayoutKind::Stereo20 {
        FolddownMatrix {
            source_layout: source,
            target_layout: target,
            mode,
            entries: build_51_to_20_entries(mode, config),
            normalization_gain: 1.0,
        }
    } else if target == FolddownLayoutKind::Surround51 {
        FolddownMatrix {
            source_layout: source,
            target_layout: target,
            mode,
            entries: build_atmos_to_51_entries(source, config),
            normalization_gain: 1.0,
        }
    } else if target == FolddownLayoutKind::Stereo20 {
        let to_51 = FolddownMatrix {
            source_layout: source,
            target_layout: FolddownLayoutKind::Surround51,
            mode: FolddownMode::DirectBs775,
            entries: build_atmos_to_51_entries(source, config),
            normalization_gain: 1.0,
        };
        let to_20 = FolddownMatrix {
            source_layout: FolddownLayoutKind::Surround51,
            target_layout: FolddownLayoutKind::Stereo20,
            mode,
            entries: build_51_to_20_entries(mode, config),
            normalization_gain: 1.0,
        };
        let mut composed = compose_matrices(&to_51, &to_20)?;
        composed.mode = mode;
        composed
    } else {
        FolddownMatrix {
            source_layout: source,
            target_layout: target,
            mode,
            entries: build_atmos_step_entries(source, target, config),
            normalization_gain: 1.0,
        }
    };

    if config.auto_power_normalize {
        let include_lfe = config.lfe_mode != LfeInclusionMode::Exclude;
        normalize_for_power_conservation(&mut matrix, include_lfe)?;
    }

    validate_matrix(&matrix)?;
    Ok(matrix)
}

pub fn validate_matrix(matrix: &FolddownMatrix) -> Result<(), FolddownError> {
    if !matrix.normalization_gain.is_finite() || matrix.normalization_gain <= 0.0 {
        return Err(FolddownError::InvalidNormalizationGain);
    }
    if matrix.target_layout.channel_count() > matrix.source_layout.channel_count() {
        return Err(FolddownError::UpmixNotSupported {
            source: matrix.source_layout,
            target: matrix.target_layout,
        });
    }
    for ((target, source), entry) in &matrix.entries {
        if !matrix.target_layout.contains_channel(*target) {
            return Err(FolddownError::ChannelNotInLayout {
                channel: *target,
                layout: matrix.target_layout,
            });
        }
        if !matrix.source_layout.contains_channel(*source) {
            return Err(FolddownError::ChannelNotInLayout {
                channel: *source,
                layout: matrix.source_layout,
            });
        }
        if !entry.weight.is_finite() {
            return Err(FolddownError::NonFiniteValue {
                field: "entry.weight",
            });
        }
        if entry.weight < 0.0 {
            return Err(FolddownError::NegativeWeight {
                target: *target,
                source: *source,
            });
        }
        if entry.weight > MAX_CUSTOM_WEIGHT {
            return Err(FolddownError::WeightOutOfRange {
                target: *target,
                source: *source,
            });
        }
    }
    Ok(())
}

pub fn compose_matrices(
    first: &FolddownMatrix,
    second: &FolddownMatrix,
) -> Result<FolddownMatrix, FolddownError> {
    validate_matrix(first)?;
    validate_matrix(second)?;
    if first.target_layout != second.source_layout {
        return Err(FolddownError::LayoutMismatchForComposition {
            first_target: first.target_layout,
            second_source: second.source_layout,
        });
    }

    let mut entries: BTreeMap<(FolddownChannelId, FolddownChannelId), CoeffEntry> = BTreeMap::new();
    let combined_gain = canonicalize_f64(first.normalization_gain * second.normalization_gain);

    for ((mid, src), e1) in &first.entries {
        for ((dst, mid2), e2) in &second.entries {
            if mid != mid2 {
                continue;
            }
            let product = canonicalize_f64(e1.weight * e2.weight);
            if product == 0.0 {
                continue;
            }
            let phase = combine_phase(e1.phase, e2.phase).ok_or(
                FolddownError::IncompatiblePhaseComposition {
                    target: *dst,
                    source: *src,
                },
            )?;
            let key = (*dst, *src);
            if let Some(existing) = entries.get_mut(&key) {
                if existing.phase != phase {
                    return Err(FolddownError::IncompatiblePhaseComposition {
                        target: *dst,
                        source: *src,
                    });
                }
                existing.weight = canonicalize_f64(existing.weight + product);
            } else {
                entries.insert(
                    key,
                    CoeffEntry {
                        weight: product,
                        phase,
                    },
                );
            }
        }
    }

    let result = FolddownMatrix {
        source_layout: first.source_layout,
        target_layout: second.target_layout,
        mode: second.mode,
        entries,
        normalization_gain: if combined_gain > 0.0 {
            combined_gain
        } else {
            1.0
        },
    };
    validate_matrix(&result)?;
    Ok(result)
}

pub fn analyze_energy_conservation(
    matrix: &FolddownMatrix,
    tolerance_db: f64,
    peak_budget: f64,
) -> Result<EnergyConservationReport, FolddownError> {
    validate_matrix(matrix)?;
    if !tolerance_db.is_finite() || tolerance_db < 0.0 {
        return Err(FolddownError::InvalidTolerance);
    }
    if !peak_budget.is_finite() || peak_budget <= 0.0 {
        return Err(FolddownError::InvalidPeakBudget);
    }

    let mut per_target_power_sum: BTreeMap<FolddownChannelId, f64> = BTreeMap::new();
    let mut per_source_power_sum: BTreeMap<FolddownChannelId, f64> = BTreeMap::new();
    let mut max_coherent_peak_gain: BTreeMap<FolddownChannelId, f64> = BTreeMap::new();

    for ch in matrix.target_layout.channels() {
        per_target_power_sum.insert(*ch, 0.0);
        max_coherent_peak_gain.insert(*ch, 0.0);
    }
    for ch in matrix.source_layout.channels() {
        per_source_power_sum.insert(*ch, 0.0);
    }

    let g = matrix.normalization_gain;
    let mut total_output_power = 0.0;
    let mut exceeds_peak_budget = false;

    for ((dst, src), entry) in &matrix.entries {
        let eff = entry.weight * g;
        let power = eff * eff;
        if let Some(t_pow) = per_target_power_sum.get_mut(dst) {
            *t_pow = canonicalize_f64(*t_pow + power);
        }
        if let Some(s_pow) = per_source_power_sum.get_mut(src) {
            *s_pow = canonicalize_f64(*s_pow + power);
        }
        if let Some(pk) = max_coherent_peak_gain.get_mut(dst) {
            *pk = canonicalize_f64(*pk + eff.abs());
            if *pk > peak_budget + EPSILON {
                exceeds_peak_budget = true;
            }
        }
        total_output_power += power;
    }

    let active_sources = per_source_power_sum
        .iter()
        .filter(|(ch, p)| !ch.is_lfe() && **p > 0.0)
        .count();
    let lfe_active = per_source_power_sum
        .get(&FolddownChannelId::Lfe)
        .is_some_and(|p| *p > 0.0);
    let total_input_power = (active_sources + usize::from(lfe_active)) as f64;
    let power_ratio = if total_input_power > 0.0 {
        total_output_power / total_input_power
    } else {
        0.0
    };
    let loudness_delta_db = if power_ratio > 0.0 {
        10.0 * power_ratio.log10()
    } else {
        f64::NEG_INFINITY
    };
    let is_power_conserved =
        loudness_delta_db.is_finite() && loudness_delta_db.abs() <= tolerance_db;

    Ok(EnergyConservationReport {
        per_target_power_sum,
        per_source_power_sum,
        total_input_power: canonicalize_f64(total_input_power),
        total_output_power: canonicalize_f64(total_output_power),
        power_ratio: canonicalize_f64(power_ratio),
        loudness_delta_db: canonicalize_f64(loudness_delta_db),
        max_coherent_peak_gain,
        is_power_conserved,
        exceeds_peak_budget,
    })
}

pub fn normalize_for_power_conservation(
    matrix: &mut FolddownMatrix,
    include_lfe: bool,
) -> Result<f64, FolddownError> {
    validate_matrix(matrix)?;
    let mut raw_output_power = 0.0;
    let mut contributing_sources = BTreeSet::new();

    for ((_dst, src), entry) in &matrix.entries {
        if src.is_lfe() && !include_lfe {
            continue;
        }
        let w = entry.weight;
        if w > 0.0 {
            raw_output_power += w * w;
            contributing_sources.insert(*src);
        }
    }

    let input_power = contributing_sources.len() as f64;
    if raw_output_power <= EPSILON || input_power <= EPSILON {
        return Err(FolddownError::EmptyActivePower);
    }

    let gain = (input_power / raw_output_power).sqrt();
    if !gain.is_finite() || gain <= 0.0 {
        return Err(FolddownError::InvalidNormalizationGain);
    }
    matrix.normalization_gain = canonicalize_f64(gain);
    Ok(matrix.normalization_gain)
}

pub fn normalize_for_peak_safety(
    matrix: &mut FolddownMatrix,
    max_coherent_gain: f64,
) -> Result<f64, FolddownError> {
    validate_matrix(matrix)?;
    if !max_coherent_gain.is_finite() || max_coherent_gain <= 0.0 {
        return Err(FolddownError::InvalidPeakBudget);
    }

    let mut row_sums: BTreeMap<FolddownChannelId, f64> = BTreeMap::new();
    for ((dst, _src), entry) in &matrix.entries {
        let sum = row_sums.entry(*dst).or_insert(0.0);
        *sum += entry.weight.abs();
    }

    let max_row = row_sums.values().copied().fold(0.0_f64, f64::max);
    if max_row <= EPSILON {
        return Err(FolddownError::EmptyActivePower);
    }
    let current_peak = max_row * matrix.normalization_gain;
    if current_peak > max_coherent_gain {
        matrix.normalization_gain = canonicalize_f64(max_coherent_gain / max_row);
    }
    Ok(matrix.normalization_gain)
}

pub fn apply_frame(
    matrix: &FolddownMatrix,
    input: &BTreeMap<FolddownChannelId, f64>,
) -> Result<BTreeMap<FolddownChannelId, f64>, FolddownError> {
    validate_matrix(matrix)?;
    for ch in matrix.source_layout.channels() {
        let sample = input
            .get(ch)
            .ok_or(FolddownError::MissingInputChannel { channel: *ch })?;
        if !sample.is_finite() {
            return Err(FolddownError::NonFiniteValue {
                field: "input.sample",
            });
        }
    }

    let mut output: BTreeMap<FolddownChannelId, f64> = BTreeMap::new();
    for ch in matrix.target_layout.channels() {
        output.insert(*ch, 0.0);
    }

    let g = matrix.normalization_gain;
    for ((dst, src), entry) in &matrix.entries {
        if let (Some(sample), Some(acc)) = (input.get(src), output.get_mut(dst)) {
            let clean_sample = canonicalize_f64(*sample);
            *acc = canonicalize_f64(*acc + clean_sample * entry.weight * g);
        }
    }
    Ok(output)
}

pub fn compute_uncorrelated_rms_delta_db(
    matrix: &FolddownMatrix,
    input_rms: &BTreeMap<FolddownChannelId, f64>,
) -> Result<f64, FolddownError> {
    validate_matrix(matrix)?;
    let mut input_power = 0.0;
    for ch in matrix.source_layout.channels() {
        let rms = input_rms
            .get(ch)
            .ok_or(FolddownError::MissingInputChannel { channel: *ch })?;
        if !rms.is_finite() {
            return Err(FolddownError::NonFiniteValue { field: "input_rms" });
        }
        let clean = canonicalize_f64(*rms);
        input_power += clean * clean;
    }

    if input_power <= EPSILON {
        return Err(FolddownError::EmptyActivePower);
    }

    let mut output_power = 0.0;
    let g = matrix.normalization_gain;
    for ((_dst, src), entry) in &matrix.entries {
        if let Some(rms) = input_rms.get(src) {
            let clean = canonicalize_f64(*rms);
            let eff = clean * entry.weight * g;
            output_power += eff * eff;
        }
    }
    if output_power <= EPSILON {
        return Ok(f64::NEG_INFINITY);
    }
    Ok(canonicalize_f64(
        10.0 * (output_power / input_power).log10(),
    ))
}

pub fn verify_atmos_delivery_headroom(
    matrix: &FolddownMatrix,
    source_lkfs: f64,
    source_true_peak_dbtp: f64,
    target_lkfs_limit: f64,
    target_tp_limit_dbtp: f64,
) -> Result<DeliveryHeadroomVerdict, FolddownError> {
    if !source_lkfs.is_finite() {
        return Err(FolddownError::NonFiniteValue {
            field: "source_lkfs",
        });
    }
    if !source_true_peak_dbtp.is_finite() {
        return Err(FolddownError::NonFiniteValue {
            field: "source_true_peak_dbtp",
        });
    }
    if !target_lkfs_limit.is_finite() {
        return Err(FolddownError::NonFiniteValue {
            field: "target_lkfs_limit",
        });
    }
    if !target_tp_limit_dbtp.is_finite() {
        return Err(FolddownError::NonFiniteValue {
            field: "target_tp_limit_dbtp",
        });
    }

    let report = analyze_energy_conservation(matrix, 0.5, 4.0)?;
    let max_peak_gain = report
        .max_coherent_peak_gain
        .values()
        .copied()
        .fold(0.0_f64, f64::max);
    let peak_gain_db = if max_peak_gain > 0.0 {
        20.0 * max_peak_gain.log10()
    } else {
        f64::NEG_INFINITY
    };

    let estimated_lkfs = canonicalize_f64(source_lkfs + report.loudness_delta_db);
    let estimated_true_peak_dbtp = canonicalize_f64(source_true_peak_dbtp + peak_gain_db);
    let lkfs_margin_db = canonicalize_f64(target_lkfs_limit - estimated_lkfs);
    let true_peak_margin_db = canonicalize_f64(target_tp_limit_dbtp - estimated_true_peak_dbtp);
    let loudness_compliant = estimated_lkfs <= target_lkfs_limit + EPSILON;
    let true_peak_compliant = estimated_true_peak_dbtp <= target_tp_limit_dbtp + EPSILON;

    Ok(DeliveryHeadroomVerdict {
        estimated_lkfs,
        estimated_true_peak_dbtp,
        lkfs_margin_db,
        true_peak_margin_db,
        loudness_compliant,
        true_peak_compliant,
        passed: loudness_compliant && true_peak_compliant,
    })
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

pub fn matrix_fingerprint_fnv1a64(matrix: &FolddownMatrix) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    let src_tag = matrix.source_layout.channel_count() as u8;
    let dst_tag = matrix.target_layout.channel_count() as u8;
    let mode_tag = match matrix.mode {
        FolddownMode::LoRo => 0_u8,
        FolddownMode::LtRt => 1_u8,
        FolddownMode::DirectBs775 => 2_u8,
        FolddownMode::CustomNormalized => 3_u8,
    };
    fnv1a_update_bytes(&mut hash, &[src_tag, dst_tag, mode_tag]);
    fnv1a_update_bytes(
        &mut hash,
        &canonicalize_f64(matrix.normalization_gain)
            .to_bits()
            .to_le_bytes(),
    );
    for ((dst, src), entry) in &matrix.entries {
        let phase_tag = match entry.phase {
            LtRtPhaseShift::Zero => 0_u8,
            LtRtPhaseShift::Plus90Deg => 1_u8,
            LtRtPhaseShift::Minus90Deg => 2_u8,
        };
        fnv1a_update_bytes(&mut hash, &[dst.code_u8(), src.code_u8(), phase_tag]);
        fnv1a_update_bytes(
            &mut hash,
            &canonicalize_f64(entry.weight).to_bits().to_le_bytes(),
        );
    }
    hash
}

#[cfg(test)]
mod tests;
