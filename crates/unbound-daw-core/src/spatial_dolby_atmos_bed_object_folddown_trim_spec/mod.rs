use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AtmosSourceLayout {
    Bed714,
    Bed712,
}

impl AtmosSourceLayout {
    pub fn channels(self) -> &'static [AtmosChannelId] {
        match self {
            Self::Bed714 => &[
                AtmosChannelId::L,
                AtmosChannelId::R,
                AtmosChannelId::C,
                AtmosChannelId::Lfe,
                AtmosChannelId::Ls,
                AtmosChannelId::Rs,
                AtmosChannelId::Lrs,
                AtmosChannelId::Rrs,
                AtmosChannelId::Ltf,
                AtmosChannelId::Rtf,
                AtmosChannelId::Ltr,
                AtmosChannelId::Rtr,
            ],
            Self::Bed712 => &[
                AtmosChannelId::L,
                AtmosChannelId::R,
                AtmosChannelId::C,
                AtmosChannelId::Lfe,
                AtmosChannelId::Ls,
                AtmosChannelId::Rs,
                AtmosChannelId::Lrs,
                AtmosChannelId::Rrs,
                AtmosChannelId::Ltm,
                AtmosChannelId::Rtm,
            ],
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bed714 => "7.1.4 全景声布局",
            Self::Bed712 => "7.1.2 全景声布局",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FolddownTargetLayout {
    Surround512,
    Surround51,
    StereoLoRo,
    StereoLtRt,
}

impl FolddownTargetLayout {
    pub fn channels(self) -> &'static [TargetChannelId] {
        match self {
            Self::Surround512 => &[
                TargetChannelId::L,
                TargetChannelId::R,
                TargetChannelId::C,
                TargetChannelId::Lfe,
                TargetChannelId::Ls,
                TargetChannelId::Rs,
                TargetChannelId::Ltf,
                TargetChannelId::Rtf,
            ],
            Self::Surround51 => &[
                TargetChannelId::L,
                TargetChannelId::R,
                TargetChannelId::C,
                TargetChannelId::Lfe,
                TargetChannelId::Ls,
                TargetChannelId::Rs,
            ],
            Self::StereoLoRo => &[TargetChannelId::L, TargetChannelId::R],
            Self::StereoLtRt => &[TargetChannelId::Lt, TargetChannelId::Rt],
        }
    }

    pub fn has_lfe(self) -> bool {
        matches!(self, Self::Surround512 | Self::Surround51)
    }

    pub fn is_stereo(self) -> bool {
        matches!(self, Self::StereoLoRo | Self::StereoLtRt)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Surround512 => "5.1.2 环绕声",
            Self::Surround51 => "5.1 环绕声",
            Self::StereoLoRo => "立体声 LoRo",
            Self::StereoLtRt => "立体声 LtRt",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AtmosChannelId {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lrs,
    Rrs,
    Ltf,
    Rtf,
    Ltr,
    Rtr,
    Ltm,
    Rtm,
}

impl AtmosChannelId {
    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltr | Self::Rtr | Self::Ltm | Self::Rtm
        )
    }

    pub fn is_surround(self) -> bool {
        matches!(self, Self::Ls | Self::Rs | Self::Lrs | Self::Rrs)
    }

    pub fn is_center(self) -> bool {
        matches!(self, Self::C)
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::L => "左前(L)",
            Self::R => "右前(R)",
            Self::C => "中置(C)",
            Self::Lfe => "低频效果(LFE)",
            Self::Ls => "左环绕(Ls)",
            Self::Rs => "右环绕(Rs)",
            Self::Lrs => "左后环绕(Lrs)",
            Self::Rrs => "右后环绕(Rrs)",
            Self::Ltf => "左前上方(Ltf)",
            Self::Rtf => "右前上方(Rtf)",
            Self::Ltr => "左后上方(Ltr)",
            Self::Rtr => "右后上方(Rtr)",
            Self::Ltm => "左顶中(Ltm)",
            Self::Rtm => "右顶中(Rtm)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetChannelId {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Ltf,
    Rtf,
    Lt,
    Rt,
}

impl TargetChannelId {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::L => "左(L)",
            Self::R => "右(R)",
            Self::C => "中置(C)",
            Self::Lfe => "低频效果(LFE)",
            Self::Ls => "左环绕(Ls)",
            Self::Rs => "右环绕(Rs)",
            Self::Ltf => "左前上方(Ltf)",
            Self::Rtf => "右前上方(Rtf)",
            Self::Lt => "左总和(Lt)",
            Self::Rt => "右总和(Rt)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RenderFolddownMode {
    Direct,
    Standard,
    ProLogicIIx,
}

impl RenderFolddownMode {
    pub fn uses_phase_shift(self) -> bool {
        matches!(self, Self::ProLogicIIx)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Direct => "直通(Direct)",
            Self::Standard => "标准(Standard)",
            Self::ProLogicIIx => "杜比定向逻辑(Pro Logic IIx)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AtmosNodeCategory {
    Bed,
    Object,
}

impl AtmosNodeCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bed => "声床(Bed)",
            Self::Object => "对象(Object)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhaseWarningSeverity {
    Info,
    Caution,
    Critical,
}

impl PhaseWarningSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Caution => "注意",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FolddownTrimError {
    InvalidGainDb(f64),
    InvalidLinearGain(f64),
    InvalidPhaseDeg(f64),
    InvalidCorrelation(f64),
    InvalidToleranceDb(f64),
    InvalidObjectDiffuseWeight(f64),
    InvalidTrimRange {
        field: &'static str,
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    UnsupportedModeForTarget {
        mode: RenderFolddownMode,
        target: FolddownTargetLayout,
    },
    InvalidPhaseThresholdOrder {
        critical: f64,
        warning: f64,
    },
    EmptyMatrix,
    MissingInputChannel(AtmosChannelId),
    ZeroEnergySource(AtmosChannelId),
}

impl fmt::Display for FolddownTrimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGainDb(v) => write!(f, "增益分贝值无效：{}", v),
            Self::InvalidLinearGain(v) => write!(f, "线性增益值无效，必须为正有限数：{}", v),
            Self::InvalidPhaseDeg(v) => write!(f, "相位角度无效：{}°", v),
            Self::InvalidCorrelation(v) => {
                write!(f, "相位相关系数无效：{}，有效范围为 [-1.0, 1.0]", v)
            }
            Self::InvalidToleranceDb(v) => {
                write!(f, "能量守恒容差无效：{} dB，有效范围为 [0.05, 3.0]", v)
            }
            Self::InvalidObjectDiffuseWeight(v) => {
                write!(f, "对象扩散权重无效：{}，有效范围为 [0.0, 1.0]", v)
            }
            Self::InvalidTrimRange {
                field,
                value_db,
                min_db,
                max_db,
            } => write!(
                f,
                "{}修整值 {} dB 超出范围 [{}, {}] dB",
                field, value_db, min_db, max_db
            ),
            Self::UnsupportedModeForTarget { mode, target } => write!(
                f,
                "下混模式 {} 不支持目标布局 {}",
                mode.label_zh(),
                target.label_zh()
            ),
            Self::InvalidPhaseThresholdOrder { critical, warning } => write!(
                f,
                "相位严重告警阈值 {} 必须小于或等于注意阈值 {}",
                critical, warning
            ),
            Self::EmptyMatrix => write!(f, "下混矩阵为空，无法执行校验或运算"),
            Self::MissingInputChannel(ch) => {
                write!(f, "输入音频帧缺少必要声道：{}", ch.label_zh())
            }
            Self::ZeroEnergySource(ch) => {
                write!(f, "声道 {} 输出能量为零，无法执行自动平衡", ch.label_zh())
            }
        }
    }
}

impl Error for FolddownTrimError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelTrimSetting {
    pub surround_trim_db: f64,
    pub height_trim_db: f64,
    pub center_trim_db: f64,
    pub lfe_trim_db: f64,
    pub auto_balance_enabled: bool,
    pub object_diffuse_weight: f64,
}

impl Default for ChannelTrimSetting {
    fn default() -> Self {
        Self {
            surround_trim_db: 0.0,
            height_trim_db: -1.5,
            center_trim_db: 0.0,
            lfe_trim_db: 0.0,
            auto_balance_enabled: true,
            object_diffuse_weight: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FolddownTrimMetadata {
    pub source_layout: AtmosSourceLayout,
    pub target_layout: FolddownTargetLayout,
    pub mode: RenderFolddownMode,
    pub category: AtmosNodeCategory,
    pub trim: ChannelTrimSetting,
    pub energy_tolerance_db: f64,
    pub phase_warning_threshold: f64,
    pub phase_critical_threshold: f64,
    pub lt_rt_phase_shift_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FolddownTap {
    pub source: AtmosChannelId,
    pub target: TargetChannelId,
    pub gain_db: f64,
    pub linear_gain: f64,
    pub phase_deg: f64,
    pub auto_balanced: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FolddownMatrix {
    pub metadata: FolddownTrimMetadata,
    pub taps: BTreeMap<(AtmosChannelId, TargetChannelId), FolddownTap>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelEnergyReport {
    pub source: AtmosChannelId,
    pub input_energy: f64,
    pub output_energy: f64,
    pub delta_db: f64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnergyConservationReport {
    pub per_channel: BTreeMap<AtmosChannelId, ChannelEnergyReport>,
    pub total_input_energy: f64,
    pub total_output_energy: f64,
    pub total_delta_db: f64,
    pub max_channel_delta_db: f64,
    pub all_channels_conserved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseCorrelationInput {
    pub source_a: AtmosChannelId,
    pub source_b: AtmosChannelId,
    pub correlation: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseCollapseWarning {
    pub target: TargetChannelId,
    pub source_a: AtmosChannelId,
    pub source_b: AtmosChannelId,
    pub effective_correlation: f64,
    pub phase_difference_deg: f64,
    pub estimated_attenuation_db: f64,
    pub severity: PhaseWarningSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FolddownValidationSummary {
    pub matrix: FolddownMatrix,
    pub energy_report: EnergyConservationReport,
    pub phase_warnings: Vec<PhaseCollapseWarning>,
    pub affected_targets: BTreeSet<TargetChannelId>,
}

pub fn default_energy_tolerance_db() -> f64 {
    0.5
}

pub fn default_phase_warning_threshold() -> f64 {
    0.2
}

pub fn default_phase_critical_threshold() -> f64 {
    -0.2
}

pub fn db_to_linear(db: f64) -> Result<f64, FolddownTrimError> {
    if !db.is_finite() || !(-120.0..=24.0).contains(&db) {
        return Err(FolddownTrimError::InvalidGainDb(db));
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> Result<f64, FolddownTrimError> {
    if !linear.is_finite() || linear <= 0.0 {
        return Err(FolddownTrimError::InvalidLinearGain(linear));
    }
    Ok(20.0 * linear.log10())
}

pub fn default_metadata(
    source_layout: AtmosSourceLayout,
    target_layout: FolddownTargetLayout,
    mode: RenderFolddownMode,
    category: AtmosNodeCategory,
) -> FolddownTrimMetadata {
    let phase_shift = match (target_layout, mode) {
        (FolddownTargetLayout::StereoLtRt, RenderFolddownMode::ProLogicIIx)
        | (FolddownTargetLayout::StereoLtRt, RenderFolddownMode::Standard) => 90.0,
        _ => 0.0,
    };
    let object_diffuse_weight = match category {
        AtmosNodeCategory::Bed => 0.0,
        AtmosNodeCategory::Object => 0.15,
    };
    FolddownTrimMetadata {
        source_layout,
        target_layout,
        mode,
        category,
        trim: ChannelTrimSetting {
            surround_trim_db: 0.0,
            height_trim_db: if mode == RenderFolddownMode::Direct {
                0.0
            } else {
                -1.5
            },
            center_trim_db: 0.0,
            lfe_trim_db: 0.0,
            auto_balance_enabled: mode != RenderFolddownMode::Direct,
            object_diffuse_weight,
        },
        energy_tolerance_db: default_energy_tolerance_db(),
        phase_warning_threshold: default_phase_warning_threshold(),
        phase_critical_threshold: default_phase_critical_threshold(),
        lt_rt_phase_shift_deg: phase_shift,
    }
}

fn check_trim_range(
    field: &'static str,
    value_db: f64,
    min_db: f64,
    max_db: f64,
) -> Result<(), FolddownTrimError> {
    if !value_db.is_finite() || value_db < min_db || value_db > max_db {
        return Err(FolddownTrimError::InvalidTrimRange {
            field,
            value_db,
            min_db,
            max_db,
        });
    }
    Ok(())
}

pub fn validate_metadata(meta: &FolddownTrimMetadata) -> Result<(), FolddownTrimError> {
    check_trim_range("环绕声道", meta.trim.surround_trim_db, -12.0, 6.0)?;
    check_trim_range("天空声道", meta.trim.height_trim_db, -18.0, 6.0)?;
    check_trim_range("中置声道", meta.trim.center_trim_db, -12.0, 6.0)?;
    check_trim_range("低频效果声道", meta.trim.lfe_trim_db, -24.0, 6.0)?;

    if !meta.trim.object_diffuse_weight.is_finite()
        || !(0.0..=1.0).contains(&meta.trim.object_diffuse_weight)
    {
        return Err(FolddownTrimError::InvalidObjectDiffuseWeight(
            meta.trim.object_diffuse_weight,
        ));
    }

    if !meta.energy_tolerance_db.is_finite() || !(0.05..=3.0).contains(&meta.energy_tolerance_db) {
        return Err(FolddownTrimError::InvalidToleranceDb(
            meta.energy_tolerance_db,
        ));
    }

    if !meta.phase_warning_threshold.is_finite()
        || !(-1.0..=1.0).contains(&meta.phase_warning_threshold)
    {
        return Err(FolddownTrimError::InvalidCorrelation(
            meta.phase_warning_threshold,
        ));
    }

    if !meta.phase_critical_threshold.is_finite()
        || !(-1.0..=1.0).contains(&meta.phase_critical_threshold)
    {
        return Err(FolddownTrimError::InvalidCorrelation(
            meta.phase_critical_threshold,
        ));
    }

    if meta.phase_critical_threshold > meta.phase_warning_threshold {
        return Err(FolddownTrimError::InvalidPhaseThresholdOrder {
            critical: meta.phase_critical_threshold,
            warning: meta.phase_warning_threshold,
        });
    }

    if !meta.lt_rt_phase_shift_deg.is_finite()
        || !(-180.0..=180.0).contains(&meta.lt_rt_phase_shift_deg)
    {
        return Err(FolddownTrimError::InvalidPhaseDeg(
            meta.lt_rt_phase_shift_deg,
        ));
    }

    if meta.mode == RenderFolddownMode::ProLogicIIx
        && meta.target_layout == FolddownTargetLayout::Surround512
    {
        return Err(FolddownTrimError::UnsupportedModeForTarget {
            mode: meta.mode,
            target: meta.target_layout,
        });
    }

    Ok(())
}

fn channel_specific_trim_db(ch: AtmosChannelId, trim: &ChannelTrimSetting) -> f64 {
    if ch.is_height() {
        trim.height_trim_db
    } else if ch.is_surround() {
        trim.surround_trim_db
    } else if ch.is_center() {
        trim.center_trim_db
    } else if ch.is_lfe() {
        trim.lfe_trim_db
    } else {
        0.0
    }
}

fn insert_tap(
    taps: &mut BTreeMap<(AtmosChannelId, TargetChannelId), FolddownTap>,
    source: AtmosChannelId,
    target: TargetChannelId,
    base_gain_db: f64,
    phase_deg: f64,
    trim: &ChannelTrimSetting,
    category: AtmosNodeCategory,
) -> Result<(), FolddownTrimError> {
    let extra_trim = channel_specific_trim_db(source, trim);
    let diffuse_db = if category == AtmosNodeCategory::Object && !source.is_lfe() {
        -1.5 * trim.object_diffuse_weight
    } else {
        0.0
    };
    let gain_db = base_gain_db + extra_trim + diffuse_db;
    let linear_gain = db_to_linear(gain_db)?;
    taps.insert(
        (source, target),
        FolddownTap {
            source,
            target,
            gain_db,
            linear_gain,
            phase_deg,
            auto_balanced: false,
        },
    );
    Ok(())
}

fn populate_512_taps(
    taps: &mut BTreeMap<(AtmosChannelId, TargetChannelId), FolddownTap>,
    meta: &FolddownTrimMetadata,
) -> Result<(), FolddownTrimError> {
    let trim = &meta.trim;
    let cat = meta.category;
    let minus_3 = -3.010299956639812;
    let minus_45 = -4.5;

    for &ch in meta.source_layout.channels() {
        match ch {
            AtmosChannelId::L => insert_tap(taps, ch, TargetChannelId::L, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::R => insert_tap(taps, ch, TargetChannelId::R, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::C => insert_tap(taps, ch, TargetChannelId::C, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::Lfe => {
                insert_tap(taps, ch, TargetChannelId::Lfe, 0.0, 0.0, trim, cat)?;
            }
            AtmosChannelId::Ls => insert_tap(taps, ch, TargetChannelId::Ls, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::Rs => insert_tap(taps, ch, TargetChannelId::Rs, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::Lrs => {
                insert_tap(taps, ch, TargetChannelId::Ls, minus_3, 0.0, trim, cat)?;
            }
            AtmosChannelId::Rrs => {
                insert_tap(taps, ch, TargetChannelId::Rs, minus_3, 0.0, trim, cat)?;
            }
            AtmosChannelId::Ltf | AtmosChannelId::Ltm => {
                insert_tap(taps, ch, TargetChannelId::Ltf, 0.0, 0.0, trim, cat)?;
            }
            AtmosChannelId::Rtf | AtmosChannelId::Rtm => {
                insert_tap(taps, ch, TargetChannelId::Rtf, 0.0, 0.0, trim, cat)?;
            }
            AtmosChannelId::Ltr => {
                let rear_h = if meta.mode == RenderFolddownMode::Direct {
                    minus_3
                } else {
                    minus_45
                };
                insert_tap(taps, ch, TargetChannelId::Ltf, rear_h, 0.0, trim, cat)?;
                insert_tap(taps, ch, TargetChannelId::Ls, rear_h, 0.0, trim, cat)?;
            }
            AtmosChannelId::Rtr => {
                let rear_h = if meta.mode == RenderFolddownMode::Direct {
                    minus_3
                } else {
                    minus_45
                };
                insert_tap(taps, ch, TargetChannelId::Rtf, rear_h, 0.0, trim, cat)?;
                insert_tap(taps, ch, TargetChannelId::Rs, rear_h, 0.0, trim, cat)?;
            }
        }
    }
    Ok(())
}

fn populate_51_taps(
    taps: &mut BTreeMap<(AtmosChannelId, TargetChannelId), FolddownTap>,
    meta: &FolddownTrimMetadata,
) -> Result<(), FolddownTrimError> {
    let trim = &meta.trim;
    let cat = meta.category;
    let minus_3 = -3.010299956639812;
    let minus_6 = -6.020599913279624;
    let phase_s = if meta.mode == RenderFolddownMode::ProLogicIIx {
        meta.lt_rt_phase_shift_deg
    } else {
        0.0
    };

    for &ch in meta.source_layout.channels() {
        match ch {
            AtmosChannelId::L => insert_tap(taps, ch, TargetChannelId::L, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::R => insert_tap(taps, ch, TargetChannelId::R, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::C => insert_tap(taps, ch, TargetChannelId::C, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::Lfe => {
                insert_tap(taps, ch, TargetChannelId::Lfe, 0.0, 0.0, trim, cat)?;
            }
            AtmosChannelId::Ls => insert_tap(taps, ch, TargetChannelId::Ls, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::Rs => insert_tap(taps, ch, TargetChannelId::Rs, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::Lrs => {
                insert_tap(taps, ch, TargetChannelId::Ls, minus_3, phase_s, trim, cat)?;
            }
            AtmosChannelId::Rrs => {
                insert_tap(taps, ch, TargetChannelId::Rs, minus_3, -phase_s, trim, cat)?;
            }
            AtmosChannelId::Ltf => {
                insert_tap(taps, ch, TargetChannelId::L, minus_3, 0.0, trim, cat)?;
                insert_tap(taps, ch, TargetChannelId::Ls, minus_6, 0.0, trim, cat)?;
            }
            AtmosChannelId::Rtf => {
                insert_tap(taps, ch, TargetChannelId::R, minus_3, 0.0, trim, cat)?;
                insert_tap(taps, ch, TargetChannelId::Rs, minus_6, 0.0, trim, cat)?;
            }
            AtmosChannelId::Ltr => {
                insert_tap(taps, ch, TargetChannelId::Ls, minus_3, phase_s, trim, cat)?;
            }
            AtmosChannelId::Rtr => {
                insert_tap(taps, ch, TargetChannelId::Rs, minus_3, -phase_s, trim, cat)?;
            }
            AtmosChannelId::Ltm => {
                insert_tap(taps, ch, TargetChannelId::L, minus_3, 0.0, trim, cat)?;
                insert_tap(taps, ch, TargetChannelId::Ls, minus_3, 0.0, trim, cat)?;
            }
            AtmosChannelId::Rtm => {
                insert_tap(taps, ch, TargetChannelId::R, minus_3, 0.0, trim, cat)?;
                insert_tap(taps, ch, TargetChannelId::Rs, minus_3, 0.0, trim, cat)?;
            }
        }
    }
    Ok(())
}

fn populate_stereo_taps(
    taps: &mut BTreeMap<(AtmosChannelId, TargetChannelId), FolddownTap>,
    meta: &FolddownTrimMetadata,
    lt_rt: bool,
) -> Result<(), FolddownTrimError> {
    let trim = &meta.trim;
    let cat = meta.category;
    let left_t = if lt_rt {
        TargetChannelId::Lt
    } else {
        TargetChannelId::L
    };
    let right_t = if lt_rt {
        TargetChannelId::Rt
    } else {
        TargetChannelId::R
    };
    let minus_3 = -3.010299956639812;
    let minus_45 = -4.5;
    let minus_6 = -6.020599913279624;
    let shift = if lt_rt {
        meta.lt_rt_phase_shift_deg
    } else {
        0.0
    };
    let rear_db = if lt_rt && meta.mode == RenderFolddownMode::ProLogicIIx {
        minus_45
    } else {
        minus_3
    };

    for &ch in meta.source_layout.channels() {
        match ch {
            AtmosChannelId::L => insert_tap(taps, ch, left_t, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::R => insert_tap(taps, ch, right_t, 0.0, 0.0, trim, cat)?,
            AtmosChannelId::C => {
                insert_tap(taps, ch, left_t, minus_3, 0.0, trim, cat)?;
                insert_tap(taps, ch, right_t, minus_3, 0.0, trim, cat)?;
            }
            AtmosChannelId::Lfe => {}
            AtmosChannelId::Ls => {
                insert_tap(taps, ch, left_t, minus_3, shift, trim, cat)?;
                if lt_rt {
                    insert_tap(taps, ch, right_t, minus_6, shift, trim, cat)?;
                }
            }
            AtmosChannelId::Rs => {
                insert_tap(taps, ch, right_t, minus_3, -shift, trim, cat)?;
                if lt_rt {
                    insert_tap(taps, ch, left_t, minus_6, -shift, trim, cat)?;
                }
            }
            AtmosChannelId::Lrs => {
                insert_tap(taps, ch, left_t, rear_db, shift, trim, cat)?;
                if lt_rt {
                    insert_tap(taps, ch, right_t, minus_6, shift, trim, cat)?;
                }
            }
            AtmosChannelId::Rrs => {
                insert_tap(taps, ch, right_t, rear_db, -shift, trim, cat)?;
                if lt_rt {
                    insert_tap(taps, ch, left_t, minus_6, -shift, trim, cat)?;
                }
            }
            AtmosChannelId::Ltf => insert_tap(taps, ch, left_t, minus_3, 0.0, trim, cat)?,
            AtmosChannelId::Rtf => insert_tap(taps, ch, right_t, minus_3, 0.0, trim, cat)?,
            AtmosChannelId::Ltr => insert_tap(taps, ch, left_t, minus_45, shift, trim, cat)?,
            AtmosChannelId::Rtr => insert_tap(taps, ch, right_t, minus_45, -shift, trim, cat)?,
            AtmosChannelId::Ltm => insert_tap(taps, ch, left_t, minus_3, 0.0, trim, cat)?,
            AtmosChannelId::Rtm => insert_tap(taps, ch, right_t, minus_3, 0.0, trim, cat)?,
        }
    }
    Ok(())
}

pub fn build_folddown_matrix(
    meta: &FolddownTrimMetadata,
) -> Result<FolddownMatrix, FolddownTrimError> {
    validate_metadata(meta)?;
    let mut taps = BTreeMap::new();
    match meta.target_layout {
        FolddownTargetLayout::Surround512 => populate_512_taps(&mut taps, meta)?,
        FolddownTargetLayout::Surround51 => populate_51_taps(&mut taps, meta)?,
        FolddownTargetLayout::StereoLoRo => populate_stereo_taps(&mut taps, meta, false)?,
        FolddownTargetLayout::StereoLtRt => populate_stereo_taps(&mut taps, meta, true)?,
    }
    let mut matrix = FolddownMatrix {
        metadata: meta.clone(),
        taps,
    };
    if meta.trim.auto_balance_enabled {
        let _ = apply_auto_balance(&mut matrix)?;
    }
    Ok(matrix)
}

pub fn apply_auto_balance(matrix: &mut FolddownMatrix) -> Result<usize, FolddownTrimError> {
    if matrix.taps.is_empty() {
        return Err(FolddownTrimError::EmptyMatrix);
    }
    let mut energy_by_source: BTreeMap<AtmosChannelId, f64> = BTreeMap::new();
    for tap in matrix.taps.values() {
        if tap.source.is_lfe() {
            continue;
        }
        let entry = energy_by_source.entry(tap.source).or_insert(0.0);
        *entry += tap.linear_gain * tap.linear_gain;
    }

    let mut adjusted_count = 0usize;
    for tap in matrix.taps.values_mut() {
        if tap.source.is_lfe() {
            continue;
        }
        let energy = match energy_by_source.get(&tap.source) {
            Some(v) => *v,
            None => continue,
        };
        if energy <= 0.0 {
            return Err(FolddownTrimError::ZeroEnergySource(tap.source));
        }
        let scale = 1.0 / energy.sqrt();
        let new_linear = tap.linear_gain * scale;
        tap.linear_gain = new_linear;
        tap.gain_db = linear_to_db(new_linear)?;
        tap.auto_balanced = true;
        adjusted_count += 1;
    }
    Ok(adjusted_count)
}

pub fn evaluate_energy_conservation(
    matrix: &FolddownMatrix,
) -> Result<EnergyConservationReport, FolddownTrimError> {
    if matrix.taps.is_empty() {
        return Err(FolddownTrimError::EmptyMatrix);
    }
    let mut grouped: BTreeMap<AtmosChannelId, f64> = BTreeMap::new();
    for tap in matrix.taps.values() {
        if tap.source.is_lfe() {
            continue;
        }
        let entry = grouped.entry(tap.source).or_insert(0.0);
        *entry += tap.linear_gain * tap.linear_gain;
    }

    let tolerance = matrix.metadata.energy_tolerance_db;
    let mut per_channel = BTreeMap::new();
    let mut total_input = 0.0;
    let mut total_output = 0.0;
    let mut max_delta = 0.0_f64;
    let mut all_ok = true;

    for (source, out_energy) in grouped {
        let in_energy = 1.0;
        let delta_db = if out_energy > 0.0 {
            10.0 * (out_energy / in_energy).log10()
        } else {
            -120.0
        };
        let within = delta_db.abs() <= tolerance;
        if !within {
            all_ok = false;
        }
        if delta_db.abs() > max_delta {
            max_delta = delta_db.abs();
        }
        total_input += in_energy;
        total_output += out_energy;
        per_channel.insert(
            source,
            ChannelEnergyReport {
                source,
                input_energy: in_energy,
                output_energy: out_energy,
                delta_db,
                within_tolerance: within,
            },
        );
    }

    let total_delta_db = if total_input > 0.0 && total_output > 0.0 {
        10.0 * (total_output / total_input).log10()
    } else {
        -120.0
    };

    Ok(EnergyConservationReport {
        per_channel,
        total_input_energy: total_input,
        total_output_energy: total_output,
        total_delta_db,
        max_channel_delta_db: max_delta,
        all_channels_conserved: all_ok,
    })
}

pub fn evaluate_phase_warnings(
    matrix: &FolddownMatrix,
    inputs: &[PhaseCorrelationInput],
) -> Result<Vec<PhaseCollapseWarning>, FolddownTrimError> {
    if matrix.taps.is_empty() {
        return Err(FolddownTrimError::EmptyMatrix);
    }
    let mut warnings = Vec::new();
    for item in inputs {
        if !item.correlation.is_finite() || !(-1.0..=1.0).contains(&item.correlation) {
            return Err(FolddownTrimError::InvalidCorrelation(item.correlation));
        }
        for &target in matrix.metadata.target_layout.channels() {
            let tap_a = matrix.taps.get(&(item.source_a, target));
            let tap_b = matrix.taps.get(&(item.source_b, target));
            let (a, b) = match (tap_a, tap_b) {
                (Some(x), Some(y)) => (x, y),
                _ => continue,
            };
            let raw_diff = (a.phase_deg - b.phase_deg).abs();
            let norm_diff = if raw_diff > 180.0 {
                360.0 - raw_diff
            } else {
                raw_diff
            };
            let diff_rad = norm_diff.to_radians();
            let effective_corr = (item.correlation * diff_rad.cos()).clamp(-1.0, 1.0);
            let denom = a.linear_gain * a.linear_gain + b.linear_gain * b.linear_gain;
            let num = denom + 2.0 * a.linear_gain * b.linear_gain * effective_corr;
            let ratio = if denom > 0.0 {
                (num / denom).max(1.0e-6)
            } else {
                1.0
            };
            let est_att_db = 10.0 * ratio.log10();

            let severity = if effective_corr <= matrix.metadata.phase_critical_threshold {
                Some(PhaseWarningSeverity::Critical)
            } else if effective_corr <= matrix.metadata.phase_warning_threshold {
                Some(PhaseWarningSeverity::Caution)
            } else if norm_diff >= 45.0 {
                Some(PhaseWarningSeverity::Info)
            } else {
                None
            };

            if let Some(sev) = severity {
                let message_zh = format!(
                    "目标声道{}发生{}级相位折叠风险：{}与{}有效相关系数为{:.3}，相位差{:.1}°，预估电平变化{:.2} dB",
                    target.label_zh(),
                    sev.label_zh(),
                    item.source_a.label_zh(),
                    item.source_b.label_zh(),
                    effective_corr,
                    norm_diff,
                    est_att_db
                );
                warnings.push(PhaseCollapseWarning {
                    target,
                    source_a: item.source_a,
                    source_b: item.source_b,
                    effective_correlation: effective_corr,
                    phase_difference_deg: norm_diff,
                    estimated_attenuation_db: est_att_db,
                    severity: sev,
                    message_zh,
                });
            }
        }
    }
    Ok(warnings)
}

pub fn folddown_samples(
    matrix: &FolddownMatrix,
    input: &BTreeMap<AtmosChannelId, f64>,
) -> Result<BTreeMap<TargetChannelId, f64>, FolddownTrimError> {
    if matrix.taps.is_empty() {
        return Err(FolddownTrimError::EmptyMatrix);
    }
    let mut output: BTreeMap<TargetChannelId, f64> = BTreeMap::new();
    for &t in matrix.metadata.target_layout.channels() {
        output.insert(t, 0.0);
    }
    for tap in matrix.taps.values() {
        let sample = match input.get(&tap.source) {
            Some(v) => *v,
            None => return Err(FolddownTrimError::MissingInputChannel(tap.source)),
        };
        let phase_factor = tap.phase_deg.to_radians().cos();
        let entry = output.entry(tap.target).or_insert(0.0);
        *entry += sample * tap.linear_gain * phase_factor;
    }
    Ok(output)
}

pub fn validate_and_summarize(
    meta: &FolddownTrimMetadata,
    inputs: &[PhaseCorrelationInput],
) -> Result<FolddownValidationSummary, FolddownTrimError> {
    let matrix = build_folddown_matrix(meta)?;
    let energy_report = evaluate_energy_conservation(&matrix)?;
    let phase_warnings = evaluate_phase_warnings(&matrix, inputs)?;
    let mut affected_targets = BTreeSet::new();
    for w in &phase_warnings {
        affected_targets.insert(w.target);
    }
    Ok(FolddownValidationSummary {
        matrix,
        energy_report,
        phase_warnings,
        affected_targets,
    })
}

#[cfg(test)]
mod tests;
