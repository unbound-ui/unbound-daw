use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const LR_CROSSOVER_MIN_HZ: f64 = 40.0;
pub const LR_CROSSOVER_MAX_HZ: f64 = 160.0;
pub const LR_RECOMMENDED_MIN_HZ: f64 = 80.0;
pub const LR_RECOMMENDED_MAX_HZ: f64 = 120.0;
pub const LFE_MONITOR_CAL_GAIN_DB: f64 = 10.0;
pub const LFE_MONITOR_CAL_TOLERANCE_DB: f64 = 0.5;
pub const LFE_MIN_SAFE_GAIN_DB: f64 = -24.0;
pub const LFE_MAX_SAFE_GAIN_DB: f64 = 12.0;
pub const LFE_LOW_PASS_MIN_HZ: f64 = 60.0;
pub const LFE_LOW_PASS_MAX_HZ: f64 = 120.0;
pub const DEFAULT_HEADROOM_CEILING_DBFS: f64 = -0.1;
pub const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
pub const MIN_LINEAR_FLOOR: f64 = 1e-6;
pub const MIN_DB_FLOOR: f64 = -120.0;
pub const MAX_SEND_TRIM_DB: f64 = 6.0;
pub const MIN_SEND_TRIM_DB: f64 = -60.0;

const LAYOUT_21_CHANNELS: [BassChannelId; 3] =
    [BassChannelId::L, BassChannelId::R, BassChannelId::Lfe];

const LAYOUT_51_CHANNELS: [BassChannelId; 6] = [
    BassChannelId::L,
    BassChannelId::R,
    BassChannelId::C,
    BassChannelId::Lfe,
    BassChannelId::Ls,
    BassChannelId::Rs,
];

const LAYOUT_714_CHANNELS: [BassChannelId; 12] = [
    BassChannelId::L,
    BassChannelId::R,
    BassChannelId::C,
    BassChannelId::Lfe,
    BassChannelId::Ls,
    BassChannelId::Rs,
    BassChannelId::Lrs,
    BassChannelId::Rrs,
    BassChannelId::Ltf,
    BassChannelId::Rtf,
    BassChannelId::Ltr,
    BassChannelId::Rtr,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BassChannelId {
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
}

impl BassChannelId {
    pub const fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub const fn is_height(self) -> bool {
        matches!(self, Self::Ltf | Self::Rtf | Self::Ltr | Self::Rtr)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::L => "左前",
            Self::R => "右前",
            Self::C => "中置",
            Self::Lfe => "低频效果",
            Self::Ls => "左环绕",
            Self::Rs => "右环绕",
            Self::Lrs => "左后环绕",
            Self::Rrs => "右后环绕",
            Self::Ltf => "左前顶",
            Self::Rtf => "右前顶",
            Self::Ltr => "左后顶",
            Self::Rtr => "右后顶",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayout {
    Surround21,
    Surround51,
    Atmos714,
}

impl SpeakerLayout {
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Surround21 => 3,
            Self::Surround51 => 6,
            Self::Atmos714 => 12,
        }
    }

    pub const fn main_channel_count(self) -> usize {
        self.channel_count() - 1
    }

    pub const fn expected_channels(self) -> &'static [BassChannelId] {
        match self {
            Self::Surround21 => &LAYOUT_21_CHANNELS,
            Self::Surround51 => &LAYOUT_51_CHANNELS,
            Self::Atmos714 => &LAYOUT_714_CHANNELS,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Surround21 => "2.1 立体声低音系统",
            Self::Surround51 => "5.1 环绕声系统",
            Self::Atmos714 => "7.1.4 全景声系统",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkwitzRileyOrder {
    Lr2,
    Lr4,
    Lr8,
}

impl LinkwitzRileyOrder {
    pub const fn slope_db_per_oct(self) -> u8 {
        match self {
            Self::Lr2 => 12,
            Self::Lr4 => 24,
            Self::Lr8 => 48,
        }
    }

    pub const fn butterworth_order(self) -> i32 {
        match self {
            Self::Lr2 => 1,
            Self::Lr4 => 2,
            Self::Lr8 => 4,
        }
    }

    pub const fn phase_shift_deg_at_pivot(self) -> u16 {
        match self {
            Self::Lr2 => 180,
            Self::Lr4 => 360,
            Self::Lr8 => 720,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Lr2 => "二阶 12 dB/倍频程",
            Self::Lr4 => "四阶 24 dB/倍频程",
            Self::Lr8 => "八阶 48 dB/倍频程",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BassRouteTarget {
    MainSpeaker,
    RedirectToSubwoofer,
    LfeDirectToSubwoofer,
    BothMainAndSubwoofer,
    Bypassed,
}

impl BassRouteTarget {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::MainSpeaker => "直通主扬声器",
            Self::RedirectToSubwoofer => "分频重导向至低音炮",
            Self::LfeDirectToSubwoofer => "LFE 直通低音炮",
            Self::BothMainAndSubwoofer => "主扬声器与低音炮双路由",
            Self::Bypassed => "已旁路",
        }
    }

    pub const fn contributes_to_subwoofer(self) -> bool {
        matches!(
            self,
            Self::RedirectToSubwoofer | Self::LfeDirectToSubwoofer | Self::BothMainAndSubwoofer
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SummingMode {
    PowerUncorrelated,
    CoherentInPhase,
    HybridCorrelation,
}

impl SummingMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PowerUncorrelated => "非相关功率求和",
            Self::CoherentInPhase => "同相相干峰值求和",
            Self::HybridCorrelation => "混合相关系数求和",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BassMgmtError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    NonFiniteParameter {
        field_zh: &'static str,
    },
    CrossoverOutOfRange {
        pivot_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    CrossoverExceedsNyquist {
        pivot_hz: f64,
        safe_limit_hz: f64,
    },
    LfeLowPassOutOfRange {
        cutoff_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    LfeGainOutOfRange {
        gain_db: f64,
        min_db: f64,
        max_db: f64,
    },
    LfeCalibrationMismatch {
        expected_db: f64,
        actual_db: f64,
        tolerance_db: f64,
    },
    MissingChannelRoute {
        channel: BassChannelId,
        layout: SpeakerLayout,
    },
    UnexpectedChannelForLayout {
        channel: BassChannelId,
        layout: SpeakerLayout,
    },
    InvalidLfeRouteTarget {
        target: BassRouteTarget,
    },
    InvalidMainRouteTarget {
        channel: BassChannelId,
        target: BassRouteTarget,
    },
    SendTrimOutOfRange {
        channel: BassChannelId,
        trim_db: f64,
    },
    InvalidCorrelationFactor {
        rho: f64,
    },
    SubwooferSummingClip {
        peak_dbfs: f64,
        ceiling_dbfs: f64,
        required_trim_db: f64,
    },
}

impl BassMgmtError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => format!(
                "采样率 {sample_rate_hz} Hz 超出有效范围（{MIN_SAMPLE_RATE_HZ}–{MAX_SAMPLE_RATE_HZ} Hz）"
            ),
            Self::NonFiniteParameter { field_zh } => {
                format!("参数「{field_zh}」包含非法数值（NaN 或无穷大）")
            }
            Self::CrossoverOutOfRange {
                pivot_hz,
                min_hz,
                max_hz,
            } => format!(
                "Linkwitz-Riley 分频支点频率 {pivot_hz:.1} Hz 超出允许范围（{min_hz:.1}–{max_hz:.1} Hz）"
            ),
            Self::CrossoverExceedsNyquist {
                pivot_hz,
                safe_limit_hz,
            } => format!(
                "Linkwitz-Riley 分频支点频率 {pivot_hz:.1} Hz 超出安全奈奎斯特上限 {safe_limit_hz:.1} Hz"
            ),
            Self::LfeLowPassOutOfRange {
                cutoff_hz,
                min_hz,
                max_hz,
            } => format!(
                "LFE 低通截止频率 {cutoff_hz:.1} Hz 超出允许范围（{min_hz:.1}–{max_hz:.1} Hz）"
            ),
            Self::LfeGainOutOfRange {
                gain_db,
                min_db,
                max_db,
            } => format!(
                "LFE 监听总增益 {gain_db:.2} dB 超出安全范围（{min_db:.1} 至 {max_db:.1} dB）"
            ),
            Self::LfeCalibrationMismatch {
                expected_db,
                actual_db,
                tolerance_db,
            } => format!(
                "LFE 监听校准增益偏离标准：期望 {expected_db:.1} dB（容差 ±{tolerance_db:.1} dB），当前为 {actual_db:.2} dB"
            ),
            Self::MissingChannelRoute { channel, layout } => format!(
                "在「{}」布局下缺少声道「{}」的低音路由配置",
                layout.label_zh(),
                channel.label_zh()
            ),
            Self::UnexpectedChannelForLayout { channel, layout } => format!(
                "声道「{}」不属于当前「{}」布局",
                channel.label_zh(),
                layout.label_zh()
            ),
            Self::InvalidLfeRouteTarget { target } => format!(
                "LFE 声道路由目标非法：不支持「{}」，仅允许直通低音炮或旁路",
                target.label_zh()
            ),
            Self::InvalidMainRouteTarget { channel, target } => format!(
                "主声道「{}」不可使用「{}」路由目标",
                channel.label_zh(),
                target.label_zh()
            ),
            Self::SendTrimOutOfRange { channel, trim_db } => format!(
                "声道「{}」发送微调增益 {trim_db:.2} dB 超出允许范围（{MIN_SEND_TRIM_DB:.1} 至 {MAX_SEND_TRIM_DB:.1} dB）",
                channel.label_zh()
            ),
            Self::InvalidCorrelationFactor { rho } => {
                format!("低频相关系数 {rho:.3} 非法，必须位于 0.0 到 1.0 之间")
            }
            Self::SubwooferSummingClip {
                peak_dbfs,
                ceiling_dbfs,
                required_trim_db,
            } => format!(
                "低音炮低频求和峰值 {peak_dbfs:.2} dBFS 超出安全上限 {ceiling_dbfs:.2} dBFS，建议至少衰减 {required_trim_db:.2} dB"
            ),
        }
    }
}

impl fmt::Display for BassMgmtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for BassMgmtError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkwitzRileyCrossoverSpec {
    pub pivot_hz: f64,
    pub order: LinkwitzRileyOrder,
    pub lfe_low_pass_enabled: bool,
    pub lfe_low_pass_hz: f64,
    pub sample_rate_hz: u32,
}

impl LinkwitzRileyCrossoverSpec {
    pub const fn recommended(sample_rate_hz: u32) -> Self {
        Self {
            pivot_hz: LR_RECOMMENDED_MIN_HZ,
            order: LinkwitzRileyOrder::Lr4,
            lfe_low_pass_enabled: true,
            lfe_low_pass_hz: LFE_LOW_PASS_MAX_HZ,
            sample_rate_hz,
        }
    }

    pub fn validate(&self) -> Result<(), BassMgmtError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(BassMgmtError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.pivot_hz.is_finite() {
            return Err(BassMgmtError::NonFiniteParameter {
                field_zh: "分频支点频率",
            });
        }
        if !(LR_CROSSOVER_MIN_HZ..=LR_CROSSOVER_MAX_HZ).contains(&self.pivot_hz) {
            return Err(BassMgmtError::CrossoverOutOfRange {
                pivot_hz: self.pivot_hz,
                min_hz: LR_CROSSOVER_MIN_HZ,
                max_hz: LR_CROSSOVER_MAX_HZ,
            });
        }
        let safe_limit_hz = (f64::from(self.sample_rate_hz) * 0.5) * 0.45;
        if self.pivot_hz >= safe_limit_hz {
            return Err(BassMgmtError::CrossoverExceedsNyquist {
                pivot_hz: self.pivot_hz,
                safe_limit_hz,
            });
        }
        if self.lfe_low_pass_enabled {
            if !self.lfe_low_pass_hz.is_finite() {
                return Err(BassMgmtError::NonFiniteParameter {
                    field_zh: "LFE 低通截止频率",
                });
            }
            if !(LFE_LOW_PASS_MIN_HZ..=LFE_LOW_PASS_MAX_HZ).contains(&self.lfe_low_pass_hz) {
                return Err(BassMgmtError::LfeLowPassOutOfRange {
                    cutoff_hz: self.lfe_low_pass_hz,
                    min_hz: LFE_LOW_PASS_MIN_HZ,
                    max_hz: LFE_LOW_PASS_MAX_HZ,
                });
            }
        }
        Ok(())
    }

    pub fn is_recommended_reference(&self) -> bool {
        self.order == LinkwitzRileyOrder::Lr4
            && (LR_RECOMMENDED_MIN_HZ..=LR_RECOMMENDED_MAX_HZ).contains(&self.pivot_hz)
    }

    pub fn magnitude_response_db(
        &self,
        freq_hz: f64,
        high_pass: bool,
    ) -> Result<f64, BassMgmtError> {
        self.validate()?;
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(BassMgmtError::NonFiniteParameter {
                field_zh: "测试频率",
            });
        }
        let ratio = freq_hz / self.pivot_hz;
        let power = ratio.powi(self.order.butterworth_order() * 2);
        let mag = if high_pass {
            power / (1.0 + power)
        } else {
            1.0 / (1.0 + power)
        };
        Ok(linear_to_db(mag))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfeCalibrationSpec {
    pub nominal_monitor_gain_db: f64,
    pub fine_trim_db: f64,
    pub apply_monitor_boost: bool,
    pub strict_calibration_check: bool,
}

impl LfeCalibrationSpec {
    pub const fn standard_plus_10db() -> Self {
        Self {
            nominal_monitor_gain_db: LFE_MONITOR_CAL_GAIN_DB,
            fine_trim_db: 0.0,
            apply_monitor_boost: true,
            strict_calibration_check: true,
        }
    }

    pub fn effective_gain_db(&self) -> f64 {
        let boost = if self.apply_monitor_boost {
            self.nominal_monitor_gain_db
        } else {
            0.0
        };
        sanitize_zero(boost + self.fine_trim_db)
    }

    pub fn effective_gain_linear(&self) -> f64 {
        db_to_linear(self.effective_gain_db())
    }

    pub fn validate(&self) -> Result<(), BassMgmtError> {
        if !self.nominal_monitor_gain_db.is_finite() {
            return Err(BassMgmtError::NonFiniteParameter {
                field_zh: "LFE 标称监听增益",
            });
        }
        if !self.fine_trim_db.is_finite() {
            return Err(BassMgmtError::NonFiniteParameter {
                field_zh: "LFE 监听微调增益",
            });
        }
        let total = self.effective_gain_db();
        if !(LFE_MIN_SAFE_GAIN_DB..=LFE_MAX_SAFE_GAIN_DB).contains(&total) {
            return Err(BassMgmtError::LfeGainOutOfRange {
                gain_db: total,
                min_db: LFE_MIN_SAFE_GAIN_DB,
                max_db: LFE_MAX_SAFE_GAIN_DB,
            });
        }
        if self.strict_calibration_check
            && self.apply_monitor_boost
            && (total - LFE_MONITOR_CAL_GAIN_DB).abs() > LFE_MONITOR_CAL_TOLERANCE_DB
        {
            return Err(BassMgmtError::LfeCalibrationMismatch {
                expected_db: LFE_MONITOR_CAL_GAIN_DB,
                actual_db: total,
                tolerance_db: LFE_MONITOR_CAL_TOLERANCE_DB,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelRouteRule {
    pub channel: BassChannelId,
    pub target: BassRouteTarget,
    pub send_trim_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassRoutingTable {
    pub layout: SpeakerLayout,
    pub routes: BTreeMap<BassChannelId, ChannelRouteRule>,
}

impl BassRoutingTable {
    pub fn default_for_layout(layout: SpeakerLayout) -> Self {
        let mut routes = BTreeMap::new();
        for &channel in layout.expected_channels() {
            let target = if channel.is_lfe() {
                BassRouteTarget::LfeDirectToSubwoofer
            } else {
                BassRouteTarget::RedirectToSubwoofer
            };
            routes.insert(
                channel,
                ChannelRouteRule {
                    channel,
                    target,
                    send_trim_db: 0.0,
                },
            );
        }
        Self { layout, routes }
    }

    pub fn validate(&self) -> Result<(), BassMgmtError> {
        let expected: BTreeSet<BassChannelId> =
            self.layout.expected_channels().iter().copied().collect();

        for (&ch, rule) in &self.routes {
            if !expected.contains(&ch) {
                return Err(BassMgmtError::UnexpectedChannelForLayout {
                    channel: ch,
                    layout: self.layout,
                });
            }
            if !rule.send_trim_db.is_finite() {
                return Err(BassMgmtError::NonFiniteParameter {
                    field_zh: "声道发送微调增益",
                });
            }
            if !(MIN_SEND_TRIM_DB..=MAX_SEND_TRIM_DB).contains(&rule.send_trim_db) {
                return Err(BassMgmtError::SendTrimOutOfRange {
                    channel: ch,
                    trim_db: rule.send_trim_db,
                });
            }
            if ch.is_lfe() {
                if !matches!(
                    rule.target,
                    BassRouteTarget::LfeDirectToSubwoofer | BassRouteTarget::Bypassed
                ) {
                    return Err(BassMgmtError::InvalidLfeRouteTarget {
                        target: rule.target,
                    });
                }
            } else if rule.target == BassRouteTarget::LfeDirectToSubwoofer {
                return Err(BassMgmtError::InvalidMainRouteTarget {
                    channel: ch,
                    target: rule.target,
                });
            }
        }

        for &ch in self.layout.expected_channels() {
            if !self.routes.contains_key(&ch) {
                return Err(BassMgmtError::MissingChannelRoute {
                    channel: ch,
                    layout: self.layout,
                });
            }
        }

        Ok(())
    }

    pub fn redirected_channel_count(&self) -> usize {
        self.routes
            .values()
            .filter(|rule| !rule.channel.is_lfe() && rule.target.contributes_to_subwoofer())
            .count()
    }

    pub fn has_active_lfe(&self) -> bool {
        self.routes
            .get(&BassChannelId::Lfe)
            .is_some_and(|rule| rule.target == BassRouteTarget::LfeDirectToSubwoofer)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LowFreqSummingBudget {
    pub summing_mode: SummingMode,
    pub correlation_rho: f64,
    pub main_nominal_peak_dbfs: f64,
    pub lfe_nominal_peak_dbfs: f64,
    pub ceiling_dbfs: f64,
    pub auto_trim_enabled: bool,
}

impl LowFreqSummingBudget {
    pub const fn conservative_default() -> Self {
        Self {
            summing_mode: SummingMode::PowerUncorrelated,
            correlation_rho: 0.5,
            main_nominal_peak_dbfs: -12.0,
            lfe_nominal_peak_dbfs: -12.0,
            ceiling_dbfs: DEFAULT_HEADROOM_CEILING_DBFS,
            auto_trim_enabled: false,
        }
    }

    pub fn validate_params(&self) -> Result<(), BassMgmtError> {
        if !self.main_nominal_peak_dbfs.is_finite() {
            return Err(BassMgmtError::NonFiniteParameter {
                field_zh: "主声道低频标称峰值",
            });
        }
        if !self.lfe_nominal_peak_dbfs.is_finite() {
            return Err(BassMgmtError::NonFiniteParameter {
                field_zh: "LFE 标称峰值",
            });
        }
        if !self.ceiling_dbfs.is_finite() {
            return Err(BassMgmtError::NonFiniteParameter {
                field_zh: "低音炮防削波上限",
            });
        }
        if !self.correlation_rho.is_finite() {
            return Err(BassMgmtError::NonFiniteParameter {
                field_zh: "低频相关系数",
            });
        }
        if self.summing_mode == SummingMode::HybridCorrelation
            && !(0.0..=1.0).contains(&self.correlation_rho)
        {
            return Err(BassMgmtError::InvalidCorrelationFactor {
                rho: self.correlation_rho,
            });
        }
        Ok(())
    }

    pub fn evaluate(
        &self,
        routing: &BassRoutingTable,
        lfe_calibration: &LfeCalibrationSpec,
    ) -> Result<SummingBudgetReport, BassMgmtError> {
        self.validate_params()?;
        routing.validate()?;
        lfe_calibration.validate()?;

        let mut redirected_channel_count = 0usize;
        let mut linear_sum = 0.0_f64;
        let mut power_sum = 0.0_f64;
        let mut has_active_lfe = false;
        let mut lfe_linear_with_cal = 0.0_f64;

        for rule in routing.routes.values() {
            if !rule.target.contributes_to_subwoofer() {
                continue;
            }
            if rule.channel.is_lfe() {
                has_active_lfe = true;
                let total_lfe_db = self.lfe_nominal_peak_dbfs
                    + rule.send_trim_db
                    + lfe_calibration.effective_gain_db();
                let amp = db_to_linear(total_lfe_db);
                lfe_linear_with_cal = amp;
                linear_sum += amp;
                power_sum += amp * amp;
            } else {
                redirected_channel_count += 1;
                let ch_db = self.main_nominal_peak_dbfs + rule.send_trim_db;
                let amp = db_to_linear(ch_db);
                linear_sum += amp;
                power_sum += amp * amp;
            }
        }

        let coherent_amp = linear_sum;
        let power_amp = power_sum.sqrt();
        let combined_amp = match self.summing_mode {
            SummingMode::PowerUncorrelated => power_amp,
            SummingMode::CoherentInPhase => coherent_amp,
            SummingMode::HybridCorrelation => {
                let rho = self.correlation_rho;
                let var = power_sum + rho * (coherent_amp * coherent_amp - power_sum).max(0.0);
                var.sqrt()
            }
        };

        let estimated_sub_peak_dbfs = linear_to_db(combined_amp);
        let headroom_margin_db = sanitize_zero(self.ceiling_dbfs - estimated_sub_peak_dbfs);
        let required_trim_db = if headroom_margin_db < 0.0 {
            sanitize_zero(-headroom_margin_db)
        } else {
            0.0
        };
        let is_clip_safe = headroom_margin_db >= 0.0 || self.auto_trim_enabled;

        let report = SummingBudgetReport {
            redirected_channel_count,
            has_active_lfe,
            redirected_sum_linear: sanitize_zero((linear_sum - lfe_linear_with_cal).max(0.0)),
            lfe_linear_with_cal: sanitize_zero(lfe_linear_with_cal),
            estimated_sub_peak_dbfs,
            headroom_margin_db,
            recommended_trim_db: required_trim_db,
            is_clip_safe,
        };

        if !is_clip_safe {
            return Err(BassMgmtError::SubwooferSummingClip {
                peak_dbfs: estimated_sub_peak_dbfs,
                ceiling_dbfs: self.ceiling_dbfs,
                required_trim_db,
            });
        }

        Ok(report)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SummingBudgetReport {
    pub redirected_channel_count: usize,
    pub has_active_lfe: bool,
    pub redirected_sum_linear: f64,
    pub lfe_linear_with_cal: f64,
    pub estimated_sub_peak_dbfs: f64,
    pub headroom_margin_db: f64,
    pub recommended_trim_db: f64,
    pub is_clip_safe: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassMgmtSpec {
    pub crossover: LinkwitzRileyCrossoverSpec,
    pub lfe_calibration: LfeCalibrationSpec,
    pub routing: BassRoutingTable,
    pub summing_budget: LowFreqSummingBudget,
}

impl BassMgmtSpec {
    pub fn recommended_preset(layout: SpeakerLayout, sample_rate_hz: u32) -> Self {
        let lfe_peak = match layout {
            SpeakerLayout::Surround21 => -12.0,
            SpeakerLayout::Surround51 => -14.0,
            SpeakerLayout::Atmos714 => -16.0,
        };
        let main_peak = match layout {
            SpeakerLayout::Surround21 => -10.0,
            SpeakerLayout::Surround51 => -14.0,
            SpeakerLayout::Atmos714 => -16.0,
        };
        Self {
            crossover: LinkwitzRileyCrossoverSpec::recommended(sample_rate_hz),
            lfe_calibration: LfeCalibrationSpec::standard_plus_10db(),
            routing: BassRoutingTable::default_for_layout(layout),
            summing_budget: LowFreqSummingBudget {
                summing_mode: SummingMode::PowerUncorrelated,
                correlation_rho: 0.5,
                main_nominal_peak_dbfs: main_peak,
                lfe_nominal_peak_dbfs: lfe_peak,
                ceiling_dbfs: DEFAULT_HEADROOM_CEILING_DBFS,
                auto_trim_enabled: false,
            },
        }
    }

    pub fn validate(&self) -> Result<SummingBudgetReport, BassMgmtError> {
        self.crossover.validate()?;
        self.lfe_calibration.validate()?;
        self.routing.validate()?;
        self.summing_budget
            .evaluate(&self.routing, &self.lfe_calibration)
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= MIN_DB_FLOOR {
        return 0.0;
    }
    sanitize_zero(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_FLOOR {
        return MIN_DB_FLOOR;
    }
    sanitize_zero(20.0 * linear.log10())
}

const fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

#[cfg(test)]
mod tests;
