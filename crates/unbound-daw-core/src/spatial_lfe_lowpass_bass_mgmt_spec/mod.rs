use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SurroundBedLayout {
    Stereo20,
    Surround51,
    Surround71,
    Atmos714,
    Atmos916,
}

impl SurroundBedLayout {
    pub fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::Atmos916 => 16,
        }
    }

    pub fn supports_lfe(self) -> bool {
        !matches!(self, Self::Stereo20)
    }

    pub fn canonical_channels(self) -> Vec<BedChannelRole> {
        match self {
            Self::Stereo20 => vec![BedChannelRole::FrontLeft, BedChannelRole::FrontRight],
            Self::Surround51 => vec![
                BedChannelRole::FrontLeft,
                BedChannelRole::FrontRight,
                BedChannelRole::Center,
                BedChannelRole::Lfe,
                BedChannelRole::SideLeft,
                BedChannelRole::SideRight,
            ],
            Self::Surround71 => vec![
                BedChannelRole::FrontLeft,
                BedChannelRole::FrontRight,
                BedChannelRole::Center,
                BedChannelRole::Lfe,
                BedChannelRole::SideLeft,
                BedChannelRole::SideRight,
                BedChannelRole::RearLeft,
                BedChannelRole::RearRight,
            ],
            Self::Atmos714 => vec![
                BedChannelRole::FrontLeft,
                BedChannelRole::FrontRight,
                BedChannelRole::Center,
                BedChannelRole::Lfe,
                BedChannelRole::SideLeft,
                BedChannelRole::SideRight,
                BedChannelRole::RearLeft,
                BedChannelRole::RearRight,
                BedChannelRole::TopFrontLeft,
                BedChannelRole::TopFrontRight,
                BedChannelRole::TopRearLeft,
                BedChannelRole::TopRearRight,
            ],
            Self::Atmos916 => vec![
                BedChannelRole::FrontLeft,
                BedChannelRole::FrontRight,
                BedChannelRole::Center,
                BedChannelRole::Lfe,
                BedChannelRole::SideLeft,
                BedChannelRole::SideRight,
                BedChannelRole::RearLeft,
                BedChannelRole::RearRight,
                BedChannelRole::FrontWideLeft,
                BedChannelRole::FrontWideRight,
                BedChannelRole::TopFrontLeft,
                BedChannelRole::TopFrontRight,
                BedChannelRole::TopMidLeft,
                BedChannelRole::TopMidRight,
                BedChannelRole::TopRearLeft,
                BedChannelRole::TopRearRight,
            ],
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Surround71 => "环绕声 7.1",
            Self::Atmos714 => "全景声 7.1.4",
            Self::Atmos916 => "全景声 9.1.6",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedChannelRole {
    FrontLeft,
    FrontRight,
    Center,
    Lfe,
    SideLeft,
    SideRight,
    RearLeft,
    RearRight,
    FrontWideLeft,
    FrontWideRight,
    TopFrontLeft,
    TopFrontRight,
    TopMidLeft,
    TopMidRight,
    TopRearLeft,
    TopRearRight,
}

impl BedChannelRole {
    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::TopFrontLeft
                | Self::TopFrontRight
                | Self::TopMidLeft
                | Self::TopMidRight
                | Self::TopRearLeft
                | Self::TopRearRight
        )
    }

    pub fn is_main_bed(self) -> bool {
        !self.is_lfe() && !self.is_height()
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::FrontLeft => "左前置",
            Self::FrontRight => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::SideLeft => "左侧环绕",
            Self::SideRight => "右侧环绕",
            Self::RearLeft => "左后环绕",
            Self::RearRight => "右后环绕",
            Self::FrontWideLeft => "左前宽",
            Self::FrontWideRight => "右前宽",
            Self::TopFrontLeft => "左前天空",
            Self::TopFrontRight => "右前天空",
            Self::TopMidLeft => "左中天空",
            Self::TopMidRight => "右中天空",
            Self::TopRearLeft => "左后天空",
            Self::TopRearRight => "右后天空",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FilterSlope {
    Order12DbOct,
    Order24DbOct,
    Order48DbOct,
}

impl FilterSlope {
    pub fn order(self) -> u8 {
        match self {
            Self::Order12DbOct => 2,
            Self::Order24DbOct => 4,
            Self::Order48DbOct => 8,
        }
    }

    pub fn db_per_octave(self) -> f64 {
        match self {
            Self::Order12DbOct => 12.0,
            Self::Order24DbOct => 24.0,
            Self::Order48DbOct => 48.0,
        }
    }

    pub fn is_linkwitz_riley_even_pair(self) -> bool {
        matches!(self, Self::Order24DbOct | Self::Order48DbOct)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossoverTopology {
    LinkwitzRiley,
    Butterworth,
    Bessel,
}

impl CrossoverTopology {
    pub fn requires_phase_inversion_at_lr2(self, slope: FilterSlope) -> bool {
        matches!(self, Self::LinkwitzRiley) && matches!(slope, FilterSlope::Order12DbOct)
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::LinkwitzRiley => "林克维茨-莱利",
            Self::Butterworth => "巴特沃斯",
            Self::Bessel => "贝塞尔",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfeStandardProfile {
    DolbyAtmosHome,
    DolbyCinema,
    ItuBs2051,
    DtsHdMaster,
    Custom,
}

impl LfeStandardProfile {
    pub fn recommended_cutoff_hz(self) -> f64 {
        match self {
            Self::DolbyAtmosHome => 80.0,
            Self::DolbyCinema => 120.0,
            Self::ItuBs2051 => 120.0,
            Self::DtsHdMaster => 80.0,
            Self::Custom => 80.0,
        }
    }

    pub fn min_cutoff_hz(self) -> f64 {
        match self {
            Self::DolbyAtmosHome => 40.0,
            Self::DolbyCinema => 80.0,
            Self::ItuBs2051 => 40.0,
            Self::DtsHdMaster => 40.0,
            Self::Custom => 20.0,
        }
    }

    pub fn max_cutoff_hz(self) -> f64 {
        match self {
            Self::DolbyAtmosHome => 120.0,
            Self::DolbyCinema => 120.0,
            Self::ItuBs2051 => 120.0,
            Self::DtsHdMaster => 120.0,
            Self::Custom => 200.0,
        }
    }

    pub fn nominal_lfe_gain_offset_db(self) -> f64 {
        match self {
            Self::DolbyAtmosHome | Self::DolbyCinema | Self::ItuBs2051 | Self::DtsHdMaster => 10.0,
            Self::Custom => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfeLowpassSpec {
    pub cutoff_hz: f64,
    pub slope: FilterSlope,
    pub topology: CrossoverTopology,
    pub profile: LfeStandardProfile,
    pub sample_rate_hz: u32,
    pub bypass: bool,
    pub gain_db: f64,
    pub highpass_complement_enabled: bool,
    pub highpass_cutoff_hz: f64,
}

impl LfeLowpassSpec {
    pub fn nyquist_hz(&self) -> f64 {
        f64::from(self.sample_rate_hz) * 0.5
    }

    pub fn is_cutoff_matched(&self, tolerance_hz: f64) -> bool {
        if !self.highpass_complement_enabled {
            return true;
        }
        (self.cutoff_hz - self.highpass_cutoff_hz).abs() <= tolerance_hz.max(0.0)
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> f64 {
        if self.bypass {
            return self.gain_db;
        }
        if !freq_hz.is_finite()
            || freq_hz <= 0.0
            || !self.cutoff_hz.is_finite()
            || self.cutoff_hz <= 0.0
        {
            return f64::NEG_INFINITY;
        }
        let ratio = freq_hz / self.cutoff_hz;
        let power = match self.topology {
            CrossoverTopology::Butterworth => {
                let n = f64::from(self.slope.order());
                1.0 / (1.0 + ratio.powf(2.0 * n)).sqrt()
            }
            CrossoverTopology::LinkwitzRiley => {
                let half_n = f64::from(self.slope.order()) * 0.5;
                1.0 / (1.0 + ratio.powf(2.0 * half_n))
            }
            CrossoverTopology::Bessel => {
                let n = f64::from(self.slope.order());
                let scaled = ratio * 1.15;
                1.0 / (1.0 + scaled.powf(2.0 * n)).sqrt()
            }
        };
        linear_to_db(power) + self.gain_db
    }

    pub fn highpass_magnitude_response_db(&self, freq_hz: f64) -> f64 {
        if !self.highpass_complement_enabled {
            return 0.0;
        }
        if !freq_hz.is_finite()
            || freq_hz <= 0.0
            || !self.highpass_cutoff_hz.is_finite()
            || self.highpass_cutoff_hz <= 0.0
        {
            return f64::NEG_INFINITY;
        }
        let ratio = self.highpass_cutoff_hz / freq_hz;
        let power = match self.topology {
            CrossoverTopology::Butterworth => {
                let n = f64::from(self.slope.order());
                1.0 / (1.0 + ratio.powf(2.0 * n)).sqrt()
            }
            CrossoverTopology::LinkwitzRiley => {
                let half_n = f64::from(self.slope.order()) * 0.5;
                1.0 / (1.0 + ratio.powf(2.0 * half_n))
            }
            CrossoverTopology::Bessel => {
                let n = f64::from(self.slope.order());
                let scaled = ratio * 1.15;
                1.0 / (1.0 + scaled.powf(2.0 * n)).sqrt()
            }
        };
        linear_to_db(power)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubwooferAlignmentSpec {
    pub enabled: bool,
    pub trim_db: f64,
    pub delay_ms: f64,
    pub polarity_inverted: bool,
    pub lfe_in_band_boost_db: f64,
    pub max_headroom_dbfs: f64,
    pub limiter_enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelBassRoute {
    pub source: BedChannelRole,
    pub redirect_to_sub: bool,
    pub bass_send_gain_db: f64,
    pub highpass_enabled: bool,
    pub main_path_gain_db: f64,
    pub sub_delay_compensation_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassManagementConfig {
    pub layout: SurroundBedLayout,
    pub lfe_lowpass: LfeLowpassSpec,
    pub subwoofer: SubwooferAlignmentSpec,
    pub routes: BTreeMap<BedChannelRole, ChannelBassRoute>,
    pub excluded_lfe_redirection: bool,
    pub allowed_peak_sum_db: f64,
    pub max_delay_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValidationSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValidationCode {
    LayoutDoesNotSupportLfe,
    InvalidSampleRate,
    CutoffOutOfRange,
    CutoffExceedsNyquist,
    CutoffProfileMismatch,
    HighpassCutoffMismatch,
    LfeGainOutOfBounds,
    SubTrimOutOfBounds,
    SubBoostExcessive,
    SubDelayOutOfRange,
    SubHeadroomUnsafe,
    MissingLfeRoute,
    LfeSelfRedirectionForbidden,
    InvalidChannelForLayout,
    BassSendGainOutOfBounds,
    MainPathGainOutOfBounds,
    RedirectionWithoutHighpass,
    DoubleBassSumRisk,
    DelayCompensationMismatch,
    SummedPeakHeadroomExceeded,
    SubDisabledWithActiveRoutes,
    BypassedLowpassOnLfe,
    Lr2PolarityWarning,
    MissingLimiterForHighBoost,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub code: ValidationCode,
    pub severity: ValidationSeverity,
    pub channel: Option<BedChannelRole>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassRoutingReport {
    pub layout: SurroundBedLayout,
    pub active_redirect_channels: BTreeSet<BedChannelRole>,
    pub estimated_lfe_sum_linear: f64,
    pub estimated_lfe_sum_db: f64,
    pub effective_lfe_headroom_margin_db: f64,
    pub phase_alignment_ok: bool,
    pub issues: Vec<ValidationIssue>,
}

impl BassRoutingReport {
    pub fn is_valid(&self) -> bool {
        self.error_count() == 0
    }

    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Warning)
            .count()
    }

    pub fn errors(&self) -> Vec<&ValidationIssue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Error)
            .collect()
    }

    pub fn warnings(&self) -> Vec<&ValidationIssue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == ValidationSeverity::Warning)
            .collect()
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return f64::NEG_INFINITY;
    }
    20.0 * linear.log10()
}

pub fn default_lfe_lowpass_spec(
    profile: LfeStandardProfile,
    sample_rate_hz: u32,
) -> LfeLowpassSpec {
    let cutoff = profile.recommended_cutoff_hz();
    LfeLowpassSpec {
        cutoff_hz: cutoff,
        slope: FilterSlope::Order24DbOct,
        topology: CrossoverTopology::LinkwitzRiley,
        profile,
        sample_rate_hz,
        bypass: false,
        gain_db: 0.0,
        highpass_complement_enabled: true,
        highpass_cutoff_hz: cutoff,
    }
}

pub fn default_bass_management_config(
    layout: SurroundBedLayout,
    profile: LfeStandardProfile,
    sample_rate_hz: u32,
) -> BassManagementConfig {
    let mut routes = BTreeMap::new();
    for channel in layout.canonical_channels() {
        let route = if channel.is_lfe() {
            ChannelBassRoute {
                source: channel,
                redirect_to_sub: false,
                bass_send_gain_db: 0.0,
                highpass_enabled: false,
                main_path_gain_db: 0.0,
                sub_delay_compensation_ms: 0.0,
            }
        } else {
            ChannelBassRoute {
                source: channel,
                redirect_to_sub: layout.supports_lfe(),
                bass_send_gain_db: 0.0,
                highpass_enabled: layout.supports_lfe(),
                main_path_gain_db: 0.0,
                sub_delay_compensation_ms: 0.0,
            }
        };
        routes.insert(channel, route);
    }

    BassManagementConfig {
        layout,
        lfe_lowpass: default_lfe_lowpass_spec(profile, sample_rate_hz),
        subwoofer: SubwooferAlignmentSpec {
            enabled: layout.supports_lfe(),
            trim_db: 0.0,
            delay_ms: 0.0,
            polarity_inverted: false,
            lfe_in_band_boost_db: 0.0,
            max_headroom_dbfs: -1.0,
            limiter_enabled: true,
        },
        routes,
        excluded_lfe_redirection: true,
        allowed_peak_sum_db: 24.0,
        max_delay_ms: 100.0,
    }
}

pub fn estimate_summed_sub_peak_db(config: &BassManagementConfig) -> (f64, f64) {
    if !config.subwoofer.enabled || !config.layout.supports_lfe() {
        return (0.0, f64::NEG_INFINITY);
    }

    let mut total_linear = 0.0;

    if let Some(lfe_route) = config.routes.get(&BedChannelRole::Lfe) {
        let lfe_gain = config.lfe_lowpass.gain_db
            + lfe_route.main_path_gain_db
            + config.subwoofer.trim_db
            + config.subwoofer.lfe_in_band_boost_db;
        total_linear += db_to_linear(lfe_gain);
    }

    for (role, route) in &config.routes {
        if role.is_lfe() || !route.redirect_to_sub {
            continue;
        }
        let send_gain = route.bass_send_gain_db + config.subwoofer.trim_db;
        total_linear += db_to_linear(send_gain);
    }

    (total_linear, linear_to_db(total_linear))
}

fn push_issue(
    issues: &mut Vec<ValidationIssue>,
    code: ValidationCode,
    severity: ValidationSeverity,
    channel: Option<BedChannelRole>,
    message_zh: String,
) {
    issues.push(ValidationIssue {
        code,
        severity,
        channel,
        message_zh,
    });
}

fn is_supported_sample_rate(sample_rate_hz: u32) -> bool {
    matches!(
        sample_rate_hz,
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
    )
}

pub fn validate_lfe_lowpass(
    spec: &LfeLowpassSpec,
    layout: SurroundBedLayout,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();

    if !layout.supports_lfe() {
        push_issue(
            &mut issues,
            ValidationCode::LayoutDoesNotSupportLfe,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!("布局 {} 不包含低频效果声道", layout.display_name_zh()),
        );
    }

    if !is_supported_sample_rate(spec.sample_rate_hz) {
        push_issue(
            &mut issues,
            ValidationCode::InvalidSampleRate,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!("不支持的采样率 {} Hz", spec.sample_rate_hz),
        );
    }

    let min_hz = spec.profile.min_cutoff_hz();
    let max_hz = spec.profile.max_cutoff_hz();
    if !spec.cutoff_hz.is_finite() || spec.cutoff_hz < min_hz || spec.cutoff_hz > max_hz {
        push_issue(
            &mut issues,
            ValidationCode::CutoffOutOfRange,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!(
                "低通截止频率 {:.1} Hz 超出规范范围 [{:.1}, {:.1}] Hz",
                spec.cutoff_hz, min_hz, max_hz
            ),
        );
    }

    let nyquist = spec.nyquist_hz();
    if spec.sample_rate_hz > 0 && spec.cutoff_hz.is_finite() && spec.cutoff_hz >= nyquist * 0.5 {
        push_issue(
            &mut issues,
            ValidationCode::CutoffExceedsNyquist,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!(
                "低通截止频率 {:.1} Hz 过高，已接近奈奎斯特频率 {:.1} Hz",
                spec.cutoff_hz, nyquist
            ),
        );
    }

    let rec = spec.profile.recommended_cutoff_hz();
    if spec.profile != LfeStandardProfile::Custom
        && spec.cutoff_hz.is_finite()
        && (spec.cutoff_hz - rec).abs() > 1.0
    {
        push_issue(
            &mut issues,
            ValidationCode::CutoffProfileMismatch,
            ValidationSeverity::Warning,
            Some(BedChannelRole::Lfe),
            format!(
                "当前截止频率 {:.1} Hz 与预设推荐值 {:.1} Hz 存在偏差",
                spec.cutoff_hz, rec
            ),
        );
    }

    if spec.highpass_complement_enabled && !spec.is_cutoff_matched(1.0) {
        push_issue(
            &mut issues,
            ValidationCode::HighpassCutoffMismatch,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!(
                "低通截止频率 {:.1} Hz 与高通互补截止频率 {:.1} Hz 不一致",
                spec.cutoff_hz, spec.highpass_cutoff_hz
            ),
        );
    }

    if !spec.gain_db.is_finite() || spec.gain_db < -24.0 || spec.gain_db > 12.0 {
        push_issue(
            &mut issues,
            ValidationCode::LfeGainOutOfBounds,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!(
                "低频效果通道增益 {:.1} dB 超出允许范围 [-24.0, 12.0] dB",
                spec.gain_db
            ),
        );
    }

    if spec.bypass && layout.supports_lfe() {
        push_issue(
            &mut issues,
            ValidationCode::BypassedLowpassOnLfe,
            ValidationSeverity::Warning,
            Some(BedChannelRole::Lfe),
            "低频效果声道低通滤波器处于旁路状态，可能导致高频泄漏".to_string(),
        );
    }

    issues
}

pub fn audit_bass_management(config: &BassManagementConfig) -> BassRoutingReport {
    let mut issues = validate_lfe_lowpass(&config.lfe_lowpass, config.layout);
    let mut active_redirect_channels = BTreeSet::new();
    let mut phase_alignment_ok = true;

    let canonical_set: BTreeSet<BedChannelRole> =
        config.layout.canonical_channels().into_iter().collect();

    if !config.subwoofer.trim_db.is_finite()
        || config.subwoofer.trim_db < -24.0
        || config.subwoofer.trim_db > 12.0
    {
        push_issue(
            &mut issues,
            ValidationCode::SubTrimOutOfBounds,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!(
                "超低音校准微调 {:.1} dB 超出允许范围 [-24.0, 12.0] dB",
                config.subwoofer.trim_db
            ),
        );
    }

    if !config.subwoofer.lfe_in_band_boost_db.is_finite()
        || config.subwoofer.lfe_in_band_boost_db < 0.0
        || config.subwoofer.lfe_in_band_boost_db > 12.0
    {
        push_issue(
            &mut issues,
            ValidationCode::SubBoostExcessive,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!(
                "超低音带内增益提升 {:.1} dB 超出允许范围 [0.0, 12.0] dB",
                config.subwoofer.lfe_in_band_boost_db
            ),
        );
    }

    if !config.subwoofer.delay_ms.is_finite()
        || config.subwoofer.delay_ms < 0.0
        || config.subwoofer.delay_ms > config.max_delay_ms
    {
        push_issue(
            &mut issues,
            ValidationCode::SubDelayOutOfRange,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!(
                "超低音延时 {:.2} ms 超出允许范围 [0.0, {:.2}] ms",
                config.subwoofer.delay_ms, config.max_delay_ms
            ),
        );
    }

    if !config.subwoofer.max_headroom_dbfs.is_finite() || config.subwoofer.max_headroom_dbfs > 0.0 {
        push_issue(
            &mut issues,
            ValidationCode::SubHeadroomUnsafe,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!(
                "超低音最大余量上限 {:.2} dBFS 不安全，应不高于 0.0 dBFS",
                config.subwoofer.max_headroom_dbfs
            ),
        );
    }

    if config.subwoofer.lfe_in_band_boost_db >= 6.0 && !config.subwoofer.limiter_enabled {
        push_issue(
            &mut issues,
            ValidationCode::MissingLimiterForHighBoost,
            ValidationSeverity::Warning,
            Some(BedChannelRole::Lfe),
            format!(
                "超低音带内提升达 {:.1} dB 但未启用保护限幅器",
                config.subwoofer.lfe_in_band_boost_db
            ),
        );
    }

    if config
        .lfe_lowpass
        .topology
        .requires_phase_inversion_at_lr2(config.lfe_lowpass.slope)
        && !config.subwoofer.polarity_inverted
    {
        phase_alignment_ok = false;
        push_issue(
            &mut issues,
            ValidationCode::Lr2PolarityWarning,
            ValidationSeverity::Warning,
            Some(BedChannelRole::Lfe),
            "使用二阶林克维茨-莱利分频时建议反相超低音以保持分频点相位对齐".to_string(),
        );
    }

    if config.layout.supports_lfe() && !config.routes.contains_key(&BedChannelRole::Lfe) {
        push_issue(
            &mut issues,
            ValidationCode::MissingLfeRoute,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            "支持低频效果的布局缺少低频效果声道路由条目".to_string(),
        );
    }

    for (&role, route) in &config.routes {
        if !canonical_set.contains(&role) || route.source != role {
            push_issue(
                &mut issues,
                ValidationCode::InvalidChannelForLayout,
                ValidationSeverity::Error,
                Some(role),
                format!(
                    "声道 {} 不属于当前布局 {} 或映射键不一致",
                    role.display_name_zh(),
                    config.layout.display_name_zh()
                ),
            );
            continue;
        }

        if !route.bass_send_gain_db.is_finite()
            || route.bass_send_gain_db < -60.0
            || route.bass_send_gain_db > 6.0
        {
            push_issue(
                &mut issues,
                ValidationCode::BassSendGainOutOfBounds,
                ValidationSeverity::Error,
                Some(role),
                format!(
                    "声道 {} 低音发送增益 {:.1} dB 超出允许范围 [-60.0, 6.0] dB",
                    role.display_name_zh(),
                    route.bass_send_gain_db
                ),
            );
        }

        if !route.main_path_gain_db.is_finite()
            || route.main_path_gain_db < -60.0
            || route.main_path_gain_db > 6.0
        {
            push_issue(
                &mut issues,
                ValidationCode::MainPathGainOutOfBounds,
                ValidationSeverity::Error,
                Some(role),
                format!(
                    "声道 {} 主路径增益 {:.1} dB 超出允许范围 [-60.0, 6.0] dB",
                    role.display_name_zh(),
                    route.main_path_gain_db
                ),
            );
        }

        if role.is_lfe() {
            if route.redirect_to_sub && config.excluded_lfe_redirection {
                push_issue(
                    &mut issues,
                    ValidationCode::LfeSelfRedirectionForbidden,
                    ValidationSeverity::Error,
                    Some(role),
                    "低频效果声道禁止再次重定向到超低音总线以防双重叠加".to_string(),
                );
            }
            continue;
        }

        if route.redirect_to_sub {
            active_redirect_channels.insert(role);

            if !route.highpass_enabled {
                push_issue(
                    &mut issues,
                    ValidationCode::RedirectionWithoutHighpass,
                    ValidationSeverity::Error,
                    Some(role),
                    format!(
                        "声道 {} 已重定向至超低音但未启用主路径高通滤波",
                        role.display_name_zh()
                    ),
                );
                if route.main_path_gain_db >= -3.0 && route.bass_send_gain_db >= -3.0 {
                    push_issue(
                        &mut issues,
                        ValidationCode::DoubleBassSumRisk,
                        ValidationSeverity::Warning,
                        Some(role),
                        format!(
                            "声道 {} 主路径与低音发送增益同时较高，存在双倍低频叠加风险",
                            role.display_name_zh()
                        ),
                    );
                }
            }

            if (route.sub_delay_compensation_ms - config.subwoofer.delay_ms).abs() > 2.5 {
                phase_alignment_ok = false;
                push_issue(
                    &mut issues,
                    ValidationCode::DelayCompensationMismatch,
                    ValidationSeverity::Warning,
                    Some(role),
                    format!(
                        "声道 {} 延时补偿 {:.2} ms 与超低音延时 {:.2} ms 偏差过大",
                        role.display_name_zh(),
                        route.sub_delay_compensation_ms,
                        config.subwoofer.delay_ms
                    ),
                );
            }
        }
    }

    if !config.subwoofer.enabled && !active_redirect_channels.is_empty() {
        push_issue(
            &mut issues,
            ValidationCode::SubDisabledWithActiveRoutes,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!(
                "超低音总线已禁用，但仍有 {} 个声道启用了低音重定向",
                active_redirect_channels.len()
            ),
        );
    }

    let (estimated_lfe_sum_linear, estimated_lfe_sum_db) = estimate_summed_sub_peak_db(config);
    let effective_lfe_headroom_margin_db = if estimated_lfe_sum_db.is_finite() {
        config.allowed_peak_sum_db - estimated_lfe_sum_db
    } else {
        config.allowed_peak_sum_db
    };

    if estimated_lfe_sum_db.is_finite() && estimated_lfe_sum_db > config.allowed_peak_sum_db {
        push_issue(
            &mut issues,
            ValidationCode::SummedPeakHeadroomExceeded,
            ValidationSeverity::Error,
            Some(BedChannelRole::Lfe),
            format!(
                "超低音总和峰值估算 {:.2} dB 超出允许上限 {:.2} dB",
                estimated_lfe_sum_db, config.allowed_peak_sum_db
            ),
        );
    }

    BassRoutingReport {
        layout: config.layout,
        active_redirect_channels,
        estimated_lfe_sum_linear,
        estimated_lfe_sum_db,
        effective_lfe_headroom_margin_db,
        phase_alignment_ok,
        issues,
    }
}

pub fn validate_bass_management(
    config: &BassManagementConfig,
) -> Result<BassRoutingReport, Vec<ValidationIssue>> {
    let report = audit_bass_management(config);
    if report.is_valid() {
        Ok(report)
    } else {
        Err(report.issues)
    }
}

#[cfg(test)]
mod tests;
