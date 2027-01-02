use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DitherSpecError {
    EmptyStemId,
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidChannelCount { channels: u16 },
    FloatExportDitherForbidden { target: TargetBitDepth },
    FloatExportShapingForbidden { target: TargetBitDepth },
    InvalidAutoBlackThreshold { threshold_dbfs: String },
    InvalidAutoBlackReleaseRamp { release_ramp_frames: u32 },
    EmptyPluginId { slot_index: u32 },
    DuplicatePluginSlot { slot_index: u32 },
    DuplicateStemId { stem_id: String },
    NonFiniteSample { frame_index: usize, channel: usize },
    ChannelMismatch { expected: usize, actual: usize },
    InvalidNoiseShapingOrder { order: u8 },
    EmptyBatch,
}

impl fmt::Display for DitherSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyStemId => write!(f, "分轨标识不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，允许范围为 8000 Hz 至 384000 Hz"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "声道数无效：{channels}，允许范围为 1 至 64")
            }
            Self::FloatExportDitherForbidden { target } => {
                write!(
                    f,
                    "目标格式 {} 为浮点导出，严格禁止启用抖动量化",
                    target.label_zh()
                )
            }
            Self::FloatExportShapingForbidden { target } => {
                write!(
                    f,
                    "目标格式 {} 为浮点导出，严格禁止启用噪声整形曲线",
                    target.label_zh()
                )
            }
            Self::InvalidAutoBlackThreshold { threshold_dbfs } => {
                write!(
                    f,
                    "自动静音门控阈值无效：{threshold_dbfs} dBFS，要求为有限值且位于 -180.0 至 -24.0 dBFS 之间"
                )
            }
            Self::InvalidAutoBlackReleaseRamp {
                release_ramp_frames,
            } => {
                write!(
                    f,
                    "自动静音门控恢复淡入帧数无效：{release_ramp_frames}，上限为 48000 帧"
                )
            }
            Self::EmptyPluginId { slot_index } => {
                write!(f, "插件链插槽 {slot_index} 的插件标识不能为空")
            }
            Self::DuplicatePluginSlot { slot_index } => {
                write!(f, "插件链存在重复的插槽序号：{slot_index}")
            }
            Self::DuplicateStemId { stem_id } => {
                write!(f, "批量导出配置中存在重复的分轨标识：{stem_id}")
            }
            Self::NonFiniteSample {
                frame_index,
                channel,
            } => {
                write!(
                    f,
                    "输入音频存在非有限采样值（第 {frame_index} 帧，第 {channel} 声道）"
                )
            }
            Self::ChannelMismatch { expected, actual } => {
                write!(
                    f,
                    "声道数量不匹配：预期 {expected} 声道，实际 {actual} 声道"
                )
            }
            Self::InvalidNoiseShapingOrder { order } => {
                write!(f, "不支持的噪声整形阶数：{order}，仅支持 0 至 3 阶")
            }
            Self::EmptyBatch => write!(f, "批量分轨导出请求列表不能为空"),
        }
    }
}

impl Error for DitherSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetBitDepth {
    Int16,
    Int24,
    Float32,
    Float64,
}

impl TargetBitDepth {
    pub fn is_fixed_point(self) -> bool {
        matches!(self, Self::Int16 | Self::Int24)
    }

    pub fn is_floating_point(self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }

    pub fn bit_width(self) -> u16 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn max_positive_int(self) -> Option<i32> {
        match self {
            Self::Int16 => Some(32_767),
            Self::Int24 => Some(8_388_607),
            Self::Float32 | Self::Float64 => None,
        }
    }

    pub fn min_negative_int(self) -> Option<i32> {
        match self {
            Self::Int16 => Some(-32_768),
            Self::Int24 => Some(-8_388_608),
            Self::Float32 | Self::Float64 => None,
        }
    }

    pub fn full_scale_levels(self) -> Option<f64> {
        match self {
            Self::Int16 => Some(32_768.0),
            Self::Int24 => Some(8_388_608.0),
            Self::Float32 | Self::Float64 => None,
        }
    }

    pub fn theoretical_snr_db(self) -> f64 {
        match self {
            Self::Int16 => 98.08,
            Self::Int24 => 146.24,
            Self::Float32 => 152.0,
            Self::Float64 => 320.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Int16 => "16 位定点 PCM",
            Self::Int24 => "24 位定点 PCM",
            Self::Float32 => "32 位浮点 IEEE 754",
            Self::Float64 => "64 位浮点 IEEE 754",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherAlgorithm {
    Disabled,
    Rpdf,
    Tpdf,
    HighPassTpdf,
}

impl DitherAlgorithm {
    pub fn is_enabled(self) -> bool {
        !matches!(self, Self::Disabled)
    }

    pub fn peak_amplitude_lsb(self) -> f64 {
        match self {
            Self::Disabled => 0.0,
            Self::Rpdf => 0.5,
            Self::Tpdf | Self::HighPassTpdf => 1.0,
        }
    }

    pub fn variance_lsb_sq(self) -> f64 {
        match self {
            Self::Disabled => 0.0,
            Self::Rpdf => 1.0 / 12.0,
            Self::Tpdf | Self::HighPassTpdf => 1.0 / 6.0,
        }
    }

    pub fn eliminates_correlation(self) -> bool {
        matches!(self, Self::Tpdf | Self::HighPassTpdf)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "关闭抖动",
            Self::Rpdf => "矩形概率密度抖动（RPDF）",
            Self::Tpdf => "三角概率密度抖动（TPDF）",
            Self::HighPassTpdf => "高通三角概率密度抖动（HP-TPDF）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoiseShapingOrder {
    None,
    FirstOrder,
    SecondOrder,
    ThirdOrder,
}

impl NoiseShapingOrder {
    pub fn from_u8(order: u8) -> Result<Self, DitherSpecError> {
        match order {
            0 => Ok(Self::None),
            1 => Ok(Self::FirstOrder),
            2 => Ok(Self::SecondOrder),
            3 => Ok(Self::ThirdOrder),
            other => Err(DitherSpecError::InvalidNoiseShapingOrder { order: other }),
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::None => 0,
            Self::FirstOrder => 1,
            Self::SecondOrder => 2,
            Self::ThirdOrder => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无噪声整形",
            Self::FirstOrder => "一阶噪声整形",
            Self::SecondOrder => "二阶噪声整形",
            Self::ThirdOrder => "三阶噪声整形",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PsychoacousticCurve {
    Flat,
    FirstOrderSlope,
    SecondOrderGentle,
    ThirdOrderMastering,
    ThirdOrderEWeighted,
    ThirdOrderFWeighted,
}

impl PsychoacousticCurve {
    pub fn order(self) -> NoiseShapingOrder {
        match self {
            Self::Flat => NoiseShapingOrder::None,
            Self::FirstOrderSlope => NoiseShapingOrder::FirstOrder,
            Self::SecondOrderGentle => NoiseShapingOrder::SecondOrder,
            Self::ThirdOrderMastering | Self::ThirdOrderEWeighted | Self::ThirdOrderFWeighted => {
                NoiseShapingOrder::ThirdOrder
            }
        }
    }

    pub fn coefficients(self) -> [f64; 3] {
        match self {
            Self::Flat => [0.0, 0.0, 0.0],
            Self::FirstOrderSlope => [1.0, 0.0, 0.0],
            Self::SecondOrderGentle => [1.537, -0.836, 0.0],
            Self::ThirdOrderMastering => [1.623, -0.982, 0.109],
            Self::ThirdOrderEWeighted => [1.884, -1.275, 0.289],
            Self::ThirdOrderFWeighted => [2.033, -2.165, 1.006],
        }
    }

    pub fn estimated_perceived_gain_db(self) -> f64 {
        match self {
            Self::Flat => 0.0,
            Self::FirstOrderSlope => 3.0,
            Self::SecondOrderGentle => 6.8,
            Self::ThirdOrderMastering => 9.5,
            Self::ThirdOrderEWeighted => 11.2,
            Self::ThirdOrderFWeighted => 12.6,
        }
    }

    pub fn is_optimized_for_44k_48k(self) -> bool {
        matches!(
            self,
            Self::ThirdOrderMastering | Self::ThirdOrderEWeighted | Self::ThirdOrderFWeighted
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Flat => "平坦（不整形）",
            Self::FirstOrderSlope => "一阶高通斜率整形",
            Self::SecondOrderGentle => "二阶柔和心理声学整形",
            Self::ThirdOrderMastering => "三阶母带心理声学整形",
            Self::ThirdOrderEWeighted => "三阶 E 加权感知整形",
            Self::ThirdOrderFWeighted => "三阶 F 加权深度整形",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoBlackConfig {
    pub enabled: bool,
    pub threshold_dbfs: f64,
    pub hold_frames: u32,
    pub release_ramp_frames: u32,
}

impl AutoBlackConfig {
    pub fn default_for_bit_depth(target: TargetBitDepth) -> Self {
        match target {
            TargetBitDepth::Int16 => Self {
                enabled: true,
                threshold_dbfs: -120.0,
                hold_frames: 480,
                release_ramp_frames: 64,
            },
            TargetBitDepth::Int24 => Self {
                enabled: true,
                threshold_dbfs: -150.0,
                hold_frames: 960,
                release_ramp_frames: 64,
            },
            TargetBitDepth::Float32 | TargetBitDepth::Float64 => Self {
                enabled: false,
                threshold_dbfs: -160.0,
                hold_frames: 0,
                release_ramp_frames: 0,
            },
        }
    }

    pub fn validate(&self) -> Result<(), DitherSpecError> {
        if !self.threshold_dbfs.is_finite()
            || self.threshold_dbfs < -180.0
            || self.threshold_dbfs > -24.0
        {
            return Err(DitherSpecError::InvalidAutoBlackThreshold {
                threshold_dbfs: format!("{}", self.threshold_dbfs),
            });
        }
        if self.release_ramp_frames > 48_000 {
            return Err(DitherSpecError::InvalidAutoBlackReleaseRamp {
                release_ramp_frames: self.release_ramp_frames,
            });
        }
        Ok(())
    }

    pub fn threshold_linear(&self) -> f64 {
        10.0_f64.powf(self.threshold_dbfs / 20.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginChainNode {
    pub slot_index: u32,
    pub plugin_id: String,
    pub display_name: String,
    pub bypassed: bool,
    pub applies_dither: bool,
    pub applies_noise_shaping: bool,
    pub output_bit_depth: Option<TargetBitDepth>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DoubleDitherSeverity {
    None,
    Warning,
    Critical,
}

impl DoubleDitherSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无风险",
            Self::Warning => "告警",
            Self::Critical => "严重阻断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleDitherFinding {
    pub slot_index: u32,
    pub plugin_id: String,
    pub display_name: String,
    pub severity: DoubleDitherSeverity,
    pub reason_zh: String,
    pub remediation_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleDitherReport {
    pub detected: bool,
    pub max_severity: DoubleDitherSeverity,
    pub active_dither_slots: Vec<u32>,
    pub findings: Vec<DoubleDitherFinding>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherDecisionSource {
    AutoEnabledFixedPoint,
    AutoDisabledFloatingPoint,
    AutoDisabledNoDowncast,
    UserOverrideFixedPoint,
    SuppressedByDoubleDither,
}

impl DitherDecisionSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoEnabledFixedPoint => "定点导出自动启用",
            Self::AutoDisabledFloatingPoint => "浮点导出强制禁用",
            Self::AutoDisabledNoDowncast => "源与目标位深无降位自动关闭",
            Self::UserOverrideFixedPoint => "用户显式指定定点抖动",
            Self::SuppressedByDoubleDither => "检测到二次抖动风险已自动抑制",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemBounceDitherRequest {
    pub stem_id: String,
    pub source_bit_depth: TargetBitDepth,
    pub target_bit_depth: TargetBitDepth,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub requested_algorithm: Option<DitherAlgorithm>,
    pub requested_shaping: Option<PsychoacousticCurve>,
    pub allow_override_double_dither: bool,
    pub plugin_chain: Vec<PluginChainNode>,
    pub auto_black: Option<AutoBlackConfig>,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DitherDecision {
    pub stem_id: String,
    pub target_bit_depth: TargetBitDepth,
    pub sample_rate_hz: u32,
    pub should_dither: bool,
    pub algorithm: DitherAlgorithm,
    pub shaping_curve: PsychoacousticCurve,
    pub source: DitherDecisionSource,
    pub auto_black: AutoBlackConfig,
    pub double_dither_report: DoubleDitherReport,
    pub warnings_zh: Vec<String>,
    pub rationale_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchBouncePlan {
    pub decisions: BTreeMap<String, DitherDecision>,
    pub suppressed_stems: BTreeSet<String>,
    pub warning_stems: BTreeSet<String>,
    pub fingerprint_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DitherProcessStats {
    pub total_frames: u64,
    pub dithered_frames: u64,
    pub auto_black_muted_frames: u64,
    pub clipped_samples: u64,
    pub peak_input_abs: f64,
    pub max_error_lsb: f64,
}

impl DitherProcessStats {
    pub fn empty() -> Self {
        Self {
            total_frames: 0,
            dithered_frames: 0,
            auto_black_muted_frames: 0,
            clipped_samples: 0,
            peak_input_abs: 0.0,
            max_error_lsb: 0.0,
        }
    }
}

pub fn validate_stem_request(req: &StemBounceDitherRequest) -> Result<(), DitherSpecError> {
    if req.stem_id.trim().is_empty() {
        return Err(DitherSpecError::EmptyStemId);
    }
    if req.sample_rate_hz < 8_000 || req.sample_rate_hz > 384_000 {
        return Err(DitherSpecError::InvalidSampleRate {
            sample_rate_hz: req.sample_rate_hz,
        });
    }
    if req.channels == 0 || req.channels > 64 {
        return Err(DitherSpecError::InvalidChannelCount {
            channels: req.channels,
        });
    }
    if req.target_bit_depth.is_floating_point() {
        if let Some(alg) = req.requested_algorithm
            && alg.is_enabled()
        {
            return Err(DitherSpecError::FloatExportDitherForbidden {
                target: req.target_bit_depth,
            });
        }
        if let Some(curve) = req.requested_shaping
            && curve != PsychoacousticCurve::Flat
        {
            return Err(DitherSpecError::FloatExportShapingForbidden {
                target: req.target_bit_depth,
            });
        }
    }
    if let Some(ab) = &req.auto_black {
        ab.validate()?;
    }
    let mut seen_slots = BTreeSet::new();
    for node in &req.plugin_chain {
        if node.plugin_id.trim().is_empty() {
            return Err(DitherSpecError::EmptyPluginId {
                slot_index: node.slot_index,
            });
        }
        if !seen_slots.insert(node.slot_index) {
            return Err(DitherSpecError::DuplicatePluginSlot {
                slot_index: node.slot_index,
            });
        }
    }
    Ok(())
}

pub fn detect_double_dithering(
    target: TargetBitDepth,
    chain: &[PluginChainNode],
) -> DoubleDitherReport {
    let mut ordered: Vec<&PluginChainNode> = chain.iter().filter(|n| !n.bypassed).collect();
    ordered.sort_by_key(|n| n.slot_index);

    let last_active_slot = ordered.last().map(|n| n.slot_index);
    let mut active_dither_slots = Vec::new();
    let mut findings = Vec::new();

    for node in &ordered {
        if node.applies_dither || node.applies_noise_shaping {
            active_dither_slots.push(node.slot_index);
        }
    }

    let multiple_dither = active_dither_slots.len() > 1;
    let mut max_severity = DoubleDitherSeverity::None;

    for node in &ordered {
        if !node.applies_dither && !node.applies_noise_shaping {
            continue;
        }
        let is_tail = Some(node.slot_index) == last_active_slot;
        let has_shaping_tag = node.applies_noise_shaping;
        let kind_label = if node.applies_dither && has_shaping_tag {
            "抖动与噪声整形"
        } else if node.applies_dither {
            "抖动量化"
        } else {
            "噪声整形"
        };

        let (severity, reason_zh, remediation_zh) = if target.is_floating_point() {
            (
                DoubleDitherSeverity::Warning,
                format!(
                    "插件 {}（插槽 {}）在浮点导出链路上启用了{}，会污染浮点动态余量并引发无谓噪底抬升",
                    node.display_name, node.slot_index, kind_label
                ),
                "请在导出 32 位/64 位浮点分轨前关闭或旁路该插件内的抖动模块".to_string(),
            )
        } else if is_tail {
            (
                DoubleDitherSeverity::Critical,
                format!(
                    "插件链尾端插件 {}（插槽 {}）已启用{}，若导出器再次抖动将导致二次重复抖动（Double Dithering）",
                    node.display_name, node.slot_index, kind_label
                ),
                "请关闭插件内抖动并交由导出器统一量化，或保持导出器自动抑制抖动".to_string(),
            )
        } else if multiple_dither {
            (
                DoubleDitherSeverity::Critical,
                format!(
                    "插件链存在多处激活的{}（当前为 {}，插槽 {}），叠加后将产生不可逆的高频噪底累积",
                    kind_label, node.display_name, node.slot_index
                ),
                "请仅保留全链路最终量化阶段的一处抖动处理".to_string(),
            )
        } else {
            (
                DoubleDitherSeverity::Warning,
                format!(
                    "插件链非尾端插件 {}（插槽 {}）已启用{}，其后续处理会破坏量化噪声分布并形成二次抖动风险",
                    node.display_name, node.slot_index, kind_label
                ),
                "建议关闭中间插槽的抖动功能，避免后续增益或滤波重新引入截断误差".to_string(),
            )
        };

        if severity > max_severity {
            max_severity = severity;
        }
        findings.push(DoubleDitherFinding {
            slot_index: node.slot_index,
            plugin_id: node.plugin_id.clone(),
            display_name: node.display_name.clone(),
            severity,
            reason_zh,
            remediation_zh,
        });
    }

    let detected = !findings.is_empty();
    let summary_zh = if !detected {
        "未检测到插件链中的重复抖动或噪声整形风险".to_string()
    } else if max_severity == DoubleDitherSeverity::Critical {
        format!(
            "检测到 {} 处抖动冲突（严重阻断），涉及插槽：{:?}",
            findings.len(),
            active_dither_slots
        )
    } else {
        format!(
            "检测到 {} 处抖动告警，涉及插槽：{:?}",
            findings.len(),
            active_dither_slots
        )
    };

    DoubleDitherReport {
        detected,
        max_severity,
        active_dither_slots,
        findings,
        summary_zh,
    }
}

pub fn decide_stem_dither(
    req: &StemBounceDitherRequest,
) -> Result<DitherDecision, DitherSpecError> {
    validate_stem_request(req)?;
    let double_dither_report = detect_double_dithering(req.target_bit_depth, &req.plugin_chain);
    let mut warnings_zh = Vec::new();
    for finding in &double_dither_report.findings {
        warnings_zh.push(finding.reason_zh.clone());
    }

    let auto_black = match &req.auto_black {
        Some(cfg) => cfg.clone(),
        None => AutoBlackConfig::default_for_bit_depth(req.target_bit_depth),
    };

    if req.target_bit_depth.is_floating_point() {
        return Ok(DitherDecision {
            stem_id: req.stem_id.clone(),
            target_bit_depth: req.target_bit_depth,
            sample_rate_hz: req.sample_rate_hz,
            should_dither: false,
            algorithm: DitherAlgorithm::Disabled,
            shaping_curve: PsychoacousticCurve::Flat,
            source: DitherDecisionSource::AutoDisabledFloatingPoint,
            auto_black,
            double_dither_report,
            warnings_zh,
            rationale_zh: format!(
                "目标格式为 {}，依据无损浮点导出规范自动禁用抖动与噪声整形",
                req.target_bit_depth.label_zh()
            ),
        });
    }

    let needs_downcast = req.source_bit_depth.is_floating_point()
        || req.source_bit_depth.bit_width() > req.target_bit_depth.bit_width();

    if !needs_downcast && req.requested_algorithm.is_none() {
        return Ok(DitherDecision {
            stem_id: req.stem_id.clone(),
            target_bit_depth: req.target_bit_depth,
            sample_rate_hz: req.sample_rate_hz,
            should_dither: false,
            algorithm: DitherAlgorithm::Disabled,
            shaping_curve: PsychoacousticCurve::Flat,
            source: DitherDecisionSource::AutoDisabledNoDowncast,
            auto_black,
            double_dither_report,
            warnings_zh,
            rationale_zh: format!(
                "源格式 {} 到目标格式 {} 未发生位深降低，自动关闭抖动",
                req.source_bit_depth.label_zh(),
                req.target_bit_depth.label_zh()
            ),
        });
    }

    if double_dither_report.max_severity == DoubleDitherSeverity::Critical
        && !req.allow_override_double_dither
    {
        warnings_zh.push("因检测到严重的二次抖动冲突，导出器已自动抑制本次抖动量化".to_string());
        return Ok(DitherDecision {
            stem_id: req.stem_id.clone(),
            target_bit_depth: req.target_bit_depth,
            sample_rate_hz: req.sample_rate_hz,
            should_dither: false,
            algorithm: DitherAlgorithm::Disabled,
            shaping_curve: PsychoacousticCurve::Flat,
            source: DitherDecisionSource::SuppressedByDoubleDither,
            auto_black,
            double_dither_report,
            warnings_zh,
            rationale_zh:
                "插件链尾端已包含激活的抖动/整形处理，已自动抑制导出器抖动以防止二次重复抖动"
                    .to_string(),
        });
    }

    let default_alg = match req.target_bit_depth {
        TargetBitDepth::Int16 => DitherAlgorithm::HighPassTpdf,
        TargetBitDepth::Int24 => DitherAlgorithm::Tpdf,
        TargetBitDepth::Float32 | TargetBitDepth::Float64 => DitherAlgorithm::Disabled,
    };

    let default_curve = match req.target_bit_depth {
        TargetBitDepth::Int16 => {
            if req.sample_rate_hz <= 48_000 {
                PsychoacousticCurve::ThirdOrderMastering
            } else {
                PsychoacousticCurve::SecondOrderGentle
            }
        }
        TargetBitDepth::Int24 => PsychoacousticCurve::FirstOrderSlope,
        TargetBitDepth::Float32 | TargetBitDepth::Float64 => PsychoacousticCurve::Flat,
    };

    let algorithm = req.requested_algorithm.unwrap_or(default_alg);
    let shaping_curve = if algorithm.is_enabled() {
        req.requested_shaping.unwrap_or(default_curve)
    } else {
        PsychoacousticCurve::Flat
    };

    if req.sample_rate_hz >= 88_200 && shaping_curve.is_optimized_for_44k_48k() {
        warnings_zh.push(format!(
            "当前采样率 {} Hz 较高，{} 主要针对 44.1/48 kHz 感知频带优化，建议改用平坦或一阶整形曲线",
            req.sample_rate_hz,
            shaping_curve.label_zh()
        ));
    }

    if algorithm == DitherAlgorithm::Rpdf {
        warnings_zh.push(
            "矩形概率密度抖动（RPDF）在低电平信号下仍可能产生噪声调制，母带或分轨交付推荐优先使用 TPDF".to_string(),
        );
    }

    let source = if req.requested_algorithm.is_some() || req.requested_shaping.is_some() {
        DitherDecisionSource::UserOverrideFixedPoint
    } else {
        DitherDecisionSource::AutoEnabledFixedPoint
    };

    let should_dither = algorithm.is_enabled();
    let rationale_zh = if should_dither {
        format!(
            "目标格式为 {}，启用{}并配合{}（{}）",
            req.target_bit_depth.label_zh(),
            algorithm.label_zh(),
            shaping_curve.label_zh(),
            source.label_zh()
        )
    } else {
        format!(
            "用户显式关闭 {} 导出抖动，请确认上游已妥善处理量化误差",
            req.target_bit_depth.label_zh()
        )
    };

    Ok(DitherDecision {
        stem_id: req.stem_id.clone(),
        target_bit_depth: req.target_bit_depth,
        sample_rate_hz: req.sample_rate_hz,
        should_dither,
        algorithm,
        shaping_curve,
        source,
        auto_black,
        double_dither_report,
        warnings_zh,
        rationale_zh,
    })
}

pub fn plan_batch_stem_bounce(
    requests: &[StemBounceDitherRequest],
) -> Result<BatchBouncePlan, DitherSpecError> {
    if requests.is_empty() {
        return Err(DitherSpecError::EmptyBatch);
    }
    let mut decisions = BTreeMap::new();
    let mut suppressed_stems = BTreeSet::new();
    let mut warning_stems = BTreeSet::new();

    for req in requests {
        if decisions.contains_key(&req.stem_id) {
            return Err(DitherSpecError::DuplicateStemId {
                stem_id: req.stem_id.clone(),
            });
        }
        let decision = decide_stem_dither(req)?;
        if decision.source == DitherDecisionSource::SuppressedByDoubleDither {
            suppressed_stems.insert(decision.stem_id.clone());
        }
        if !decision.warnings_zh.is_empty() {
            warning_stems.insert(decision.stem_id.clone());
        }
        decisions.insert(decision.stem_id.clone(), decision);
    }

    let fingerprint_hex = compute_plan_fingerprint(&decisions);
    Ok(BatchBouncePlan {
        decisions,
        suppressed_stems,
        warning_stems,
        fingerprint_hex,
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn compute_plan_fingerprint(decisions: &BTreeMap<String, DitherDecision>) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (stem_id, d) in decisions {
        fnv1a_update(&mut hash, stem_id.as_bytes());
        fnv1a_update(&mut hash, &[0]);
        fnv1a_update(&mut hash, &[d.target_bit_depth.bit_width() as u8]);
        fnv1a_update(&mut hash, &d.sample_rate_hz.to_le_bytes());
        fnv1a_update(&mut hash, &[u8::from(d.should_dither)]);
        fnv1a_update(&mut hash, &[d.algorithm as u8]);
        fnv1a_update(&mut hash, &[d.shaping_curve as u8]);
        fnv1a_update(&mut hash, &[d.source as u8]);
        fnv1a_update(&mut hash, &[u8::from(d.auto_black.enabled)]);
        fnv1a_update(&mut hash, &d.auto_black.hold_frames.to_le_bytes());
    }
    format!("dither-tpdf-v1:{hash:016x}")
}

#[derive(Debug, Clone)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub fn new(seed: u64) -> Self {
        let initialized = if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        };
        Self { state: initialized }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn next_uniform_bipolar(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        let unit = (bits as f64) * (1.0 / ((1_u64 << 53) as f64));
        unit - 0.5
    }
}

#[derive(Debug, Clone)]
struct ChannelDitherState {
    prng: DeterministicPrng,
    prev_uniform: f64,
    err_history: [f64; 3],
}

#[derive(Debug, Clone)]
pub struct StemDitherProcessor {
    decision: DitherDecision,
    channels: usize,
    channel_states: Vec<ChannelDitherState>,
    auto_black_threshold_linear: f64,
    silent_frame_run: u32,
    auto_black_muted: bool,
    release_remaining: u32,
    stats: DitherProcessStats,
}

impl StemDitherProcessor {
    pub fn new(
        decision: DitherDecision,
        channels: usize,
        seed: u64,
    ) -> Result<Self, DitherSpecError> {
        if channels == 0 || channels > 64 {
            return Err(DitherSpecError::InvalidChannelCount {
                channels: channels.min(u16::MAX as usize) as u16,
            });
        }
        decision.auto_black.validate()?;
        let mut channel_states = Vec::with_capacity(channels);
        for ch in 0..channels {
            let ch_seed = seed
                ^ ((ch as u64)
                    .wrapping_add(1)
                    .wrapping_mul(0xd1b5_4a32_d192_ed03));
            channel_states.push(ChannelDitherState {
                prng: DeterministicPrng::new(ch_seed),
                prev_uniform: 0.0,
                err_history: [0.0; 3],
            });
        }
        let auto_black_threshold_linear = decision.auto_black.threshold_linear();
        Ok(Self {
            decision,
            channels,
            channel_states,
            auto_black_threshold_linear,
            silent_frame_run: 0,
            auto_black_muted: false,
            release_remaining: 0,
            stats: DitherProcessStats::empty(),
        })
    }

    pub fn decision(&self) -> &DitherDecision {
        &self.decision
    }

    pub fn stats(&self) -> &DitherProcessStats {
        &self.stats
    }

    pub fn is_auto_black_muted(&self) -> bool {
        self.auto_black_muted
    }

    pub fn process_frame_fixed(
        &mut self,
        input: &[f64],
        output: &mut [i32],
    ) -> Result<(), DitherSpecError> {
        if input.len() != self.channels {
            return Err(DitherSpecError::ChannelMismatch {
                expected: self.channels,
                actual: input.len(),
            });
        }
        if output.len() != self.channels {
            return Err(DitherSpecError::ChannelMismatch {
                expected: self.channels,
                actual: output.len(),
            });
        }
        let (scale, min_i, max_i) = match (
            self.decision.target_bit_depth.full_scale_levels(),
            self.decision.target_bit_depth.min_negative_int(),
            self.decision.target_bit_depth.max_positive_int(),
        ) {
            (Some(s), Some(lo), Some(hi)) => (s, lo, hi),
            _ => {
                return Err(DitherSpecError::FloatExportDitherForbidden {
                    target: self.decision.target_bit_depth,
                });
            }
        };

        let frame_idx = self.stats.total_frames as usize;
        let mut frame_peak = 0.0_f64;
        for (ch, &sample) in input.iter().enumerate() {
            if !sample.is_finite() {
                return Err(DitherSpecError::NonFiniteSample {
                    frame_index: frame_idx,
                    channel: ch,
                });
            }
            let abs = sample.abs();
            if abs > frame_peak {
                frame_peak = abs;
            }
        }
        if frame_peak > self.stats.peak_input_abs {
            self.stats.peak_input_abs = frame_peak;
        }
        self.stats.total_frames += 1;

        let dither_scale = self.update_auto_black_gate(frame_peak);
        if self.auto_black_muted {
            self.stats.auto_black_muted_frames += 1;
            for ch in 0..self.channels {
                output[ch] = 0;
                self.channel_states[ch].err_history = [0.0; 3];
            }
            return Ok(());
        }

        let coeffs = self.decision.shaping_curve.coefficients();
        let mut frame_dithered = false;

        for ch in 0..self.channels {
            let state = &mut self.channel_states[ch];
            let feedback = coeffs[0] * state.err_history[0]
                + coeffs[1] * state.err_history[1]
                + coeffs[2] * state.err_history[2];

            let dither_lsb = if self.decision.should_dither && dither_scale > 0.0 {
                frame_dithered = true;
                match self.decision.algorithm {
                    DitherAlgorithm::Disabled => 0.0,
                    DitherAlgorithm::Rpdf => state.prng.next_uniform_bipolar() * dither_scale,
                    DitherAlgorithm::Tpdf => {
                        let u1 = state.prng.next_uniform_bipolar();
                        let u2 = state.prng.next_uniform_bipolar();
                        (u1 + u2) * dither_scale
                    }
                    DitherAlgorithm::HighPassTpdf => {
                        let u = state.prng.next_uniform_bipolar();
                        let hp = u - state.prev_uniform;
                        state.prev_uniform = u;
                        hp * dither_scale
                    }
                }
            } else {
                0.0
            };

            let scaled_input = input[ch] * scale;
            let shaped = scaled_input + dither_lsb + feedback * dither_scale;
            let rounded = shaped.round();

            let clamped = if rounded > max_i as f64 {
                self.stats.clipped_samples += 1;
                max_i as f64
            } else if rounded < min_i as f64 {
                self.stats.clipped_samples += 1;
                min_i as f64
            } else {
                rounded
            };

            let err = shaped - clamped;
            if err.abs() > self.stats.max_error_lsb {
                self.stats.max_error_lsb = err.abs();
            }
            state.err_history[2] = state.err_history[1];
            state.err_history[1] = state.err_history[0];
            state.err_history[0] = err;

            output[ch] = clamped as i32;
        }

        if frame_dithered {
            self.stats.dithered_frames += 1;
        }
        Ok(())
    }

    pub fn process_frame_float(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), DitherSpecError> {
        if input.len() != self.channels {
            return Err(DitherSpecError::ChannelMismatch {
                expected: self.channels,
                actual: input.len(),
            });
        }
        if output.len() != self.channels {
            return Err(DitherSpecError::ChannelMismatch {
                expected: self.channels,
                actual: output.len(),
            });
        }
        let frame_idx = self.stats.total_frames as usize;
        for (ch, &sample) in input.iter().enumerate() {
            if !sample.is_finite() {
                return Err(DitherSpecError::NonFiniteSample {
                    frame_index: frame_idx,
                    channel: ch,
                });
            }
            let abs = sample.abs();
            if abs > self.stats.peak_input_abs {
                self.stats.peak_input_abs = abs;
            }
            output[ch] = match self.decision.target_bit_depth {
                TargetBitDepth::Float32 => (sample as f32) as f64,
                TargetBitDepth::Float64 => sample,
                TargetBitDepth::Int16 | TargetBitDepth::Int24 => {
                    return Err(DitherSpecError::FloatExportDitherForbidden {
                        target: self.decision.target_bit_depth,
                    });
                }
            };
        }
        self.stats.total_frames += 1;
        Ok(())
    }

    fn update_auto_black_gate(&mut self, frame_peak: f64) -> f64 {
        if !self.decision.auto_black.enabled {
            self.auto_black_muted = false;
            self.silent_frame_run = 0;
            self.release_remaining = 0;
            return 1.0;
        }

        if frame_peak <= self.auto_black_threshold_linear {
            self.silent_frame_run = self.silent_frame_run.saturating_add(1);
            if self.silent_frame_run >= self.decision.auto_black.hold_frames {
                self.auto_black_muted = true;
                self.release_remaining = self.decision.auto_black.release_ramp_frames;
                return 0.0;
            }
            return 1.0;
        }

        self.silent_frame_run = 0;
        if self.auto_black_muted {
            self.auto_black_muted = false;
        }
        if self.release_remaining > 0 && self.decision.auto_black.release_ramp_frames > 0 {
            let total = self.decision.auto_black.release_ramp_frames as f64;
            let done =
                (self.decision.auto_black.release_ramp_frames - self.release_remaining + 1) as f64;
            self.release_remaining -= 1;
            return (done / total).clamp(0.0, 1.0);
        }
        1.0
    }
}

#[cfg(test)]
mod tests;
