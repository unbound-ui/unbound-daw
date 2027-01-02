use core::f64::consts::PI;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyFilterSlope {
    Slope12DbPerOct,
    Slope24DbPerOct,
    Slope48DbPerOct,
}

impl KeyFilterSlope {
    pub fn stages(self) -> usize {
        match self {
            Self::Slope12DbPerOct => 1,
            Self::Slope24DbPerOct => 2,
            Self::Slope48DbPerOct => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Slope12DbPerOct => "12分贝/倍频程",
            Self::Slope24DbPerOct => "24分贝/倍频程",
            Self::Slope48DbPerOct => "48分贝/倍频程",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyFilterMode {
    Bypass,
    HighPass,
    LowPass,
    BandPass,
    BandReject,
    TiltShelf,
}

impl KeyFilterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass => "旁通",
            Self::HighPass => "高通",
            Self::LowPass => "低通",
            Self::BandPass => "带通",
            Self::BandReject => "带阻",
            Self::TiltShelf => "倾斜搁架",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyDetectorChannelMode {
    StereoLink,
    MonoSum,
    MidOnly,
    SideOnly,
    LeftOnly,
    RightOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidechainSourceKind {
    TrackPostFader,
    TrackPreFader,
    AuxBusSend,
    InstrumentSubOut,
    ExternalHardwareInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ListenRouteTarget {
    MainMix,
    SidechainListenBus,
    CueHeadphoneBus,
    Muted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ListenTransitionPhase {
    Idle,
    FadeOutMain,
    MonitorKey,
    FadeInMain,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyFilterBandSpec {
    pub band_id: String,
    pub mode: KeyFilterMode,
    pub frequency_hz: f64,
    pub q_factor: f64,
    pub slope: KeyFilterSlope,
    pub gain_db: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainKeyFilterConfig {
    pub sample_rate_hz: u32,
    pub detector_mode: KeyDetectorChannelMode,
    pub pre_gain_db: f64,
    pub trim_dc_block_enabled: bool,
    pub high_pass_hz: Option<f64>,
    pub low_pass_hz: Option<f64>,
    pub bands: Vec<KeyFilterBandSpec>,
    pub max_bands: usize,
    pub min_frequency_hz: f64,
    pub max_frequency_ratio_nyquist: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainListenRouteState {
    pub route_id: String,
    pub source_plugin_id: String,
    pub target_plugin_id: String,
    pub source_kind: SidechainSourceKind,
    pub active_target: ListenRouteTarget,
    pub listen_enabled: bool,
    pub exclusive_solo_group: bool,
    pub listen_trim_db: f64,
    pub crossfade_ms: f64,
    pub transition_phase: ListenTransitionPhase,
    pub delay_compensation_samples: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainListenBusSpec {
    pub bus_id: String,
    pub max_concurrent_listeners: usize,
    pub default_crossfade_ms: f64,
    pub limiter_ceiling_dbtp: f64,
    pub routes: BTreeMap<String, SidechainListenRouteState>,
    pub active_listen_ids: BTreeSet<String>,
    pub cycle_edges: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainFilterResponsePoint {
    pub frequency_hz: f64,
    pub magnitude_db: f64,
    pub phase_rad: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenRouteAuditReport {
    pub total_routes: usize,
    pub active_listen_count: usize,
    pub max_delay_compensation_samples: u32,
    pub has_feedback_cycle: bool,
    pub muted_route_ids: Vec<String>,
    pub listening_route_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SidechainSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidFrequencyRange {
        min_hz: f64,
        max_hz: f64,
    },
    FrequencyOutOfBounds {
        band_id: String,
        frequency_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    InvalidQFactor {
        band_id: String,
        q_factor: f64,
    },
    InvalidGainDb {
        label: String,
        gain_db: f64,
        min_db: f64,
        max_db: f64,
    },
    TooManyBands {
        count: usize,
        max_bands: usize,
    },
    DuplicateBandId {
        band_id: String,
    },
    InvalidCutoffOrder {
        high_pass_hz: f64,
        low_pass_hz: f64,
    },
    RouteNotFound {
        route_id: String,
    },
    DuplicateRouteId {
        route_id: String,
    },
    InvalidIdentifier {
        field: String,
    },
    FeedbackCycleDetected {
        source_plugin_id: String,
        target_plugin_id: String,
    },
    ListenLimitExceeded {
        active: usize,
        max_allowed: usize,
    },
    InvalidCrossfadeMs {
        crossfade_ms: f64,
    },
    InvalidLimiterCeiling {
        ceiling_dbtp: f64,
    },
    SelfSidechainRouting {
        plugin_id: String,
    },
    EmptyFrequencyGrid,
}

impl fmt::Display for SidechainSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，必须在 8000 至 384000 Hz 之间"
                )
            }
            Self::InvalidFrequencyRange { min_hz, max_hz } => {
                write!(f, "频率范围无效：下限 {min_hz:.2} Hz，上限 {max_hz:.2} Hz")
            }
            Self::FrequencyOutOfBounds {
                band_id,
                frequency_hz,
                min_hz,
                max_hz,
            } => {
                write!(
                    f,
                    "频段 {band_id} 频率 {frequency_hz:.2} Hz 超出范围 [{min_hz:.2}, {max_hz:.2}] Hz"
                )
            }
            Self::InvalidQFactor { band_id, q_factor } => {
                write!(
                    f,
                    "频段 {band_id} 的品质因数无效：{q_factor:.3}，必须在 0.1 至 24.0 之间"
                )
            }
            Self::InvalidGainDb {
                label,
                gain_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "{label} 增益 {gain_db:.2} dB 超出允许范围 [{min_db:.2}, {max_db:.2}] dB"
                )
            }
            Self::TooManyBands { count, max_bands } => {
                write!(f, "滤波频段数量 {count} 超过上限 {max_bands}")
            }
            Self::DuplicateBandId { band_id } => {
                write!(f, "存在重复的滤波频段标识：{band_id}")
            }
            Self::InvalidCutoffOrder {
                high_pass_hz,
                low_pass_hz,
            } => {
                write!(
                    f,
                    "高通截止频率 {high_pass_hz:.2} Hz 必须低于低通截止频率 {low_pass_hz:.2} Hz"
                )
            }
            Self::RouteNotFound { route_id } => {
                write!(f, "未找到侧链独听路由：{route_id}")
            }
            Self::DuplicateRouteId { route_id } => {
                write!(f, "侧链独听路由标识已存在：{route_id}")
            }
            Self::InvalidIdentifier { field } => {
                write!(f, "标识字段 {field} 不能为空且不能仅包含空白字符")
            }
            Self::FeedbackCycleDetected {
                source_plugin_id,
                target_plugin_id,
            } => {
                write!(
                    f,
                    "检测到侧链反馈环路：{source_plugin_id} -> {target_plugin_id}"
                )
            }
            Self::ListenLimitExceeded {
                active,
                max_allowed,
            } => {
                write!(
                    f,
                    "并发独听路由数量 {active} 超过总线允许上限 {max_allowed}"
                )
            }
            Self::InvalidCrossfadeMs { crossfade_ms } => {
                write!(
                    f,
                    "独听切换淡入淡出时长无效：{crossfade_ms:.2} ms，必须在 0.5 至 250.0 ms 之间"
                )
            }
            Self::InvalidLimiterCeiling { ceiling_dbtp } => {
                write!(
                    f,
                    "独听总线限幅天花板无效：{ceiling_dbtp:.2} dBTP，必须在 -24.0 至 0.0 dBTP 之间"
                )
            }
            Self::SelfSidechainRouting { plugin_id } => {
                write!(f, "禁止插件自环侧链路由：{plugin_id}")
            }
            Self::EmptyFrequencyGrid => {
                write!(f, "频响评估网格不能为空")
            }
        }
    }
}

impl std::error::Error for SidechainSpecError {}

fn validate_identifier(field: &str, value: &str) -> Result<(), SidechainSpecError> {
    if value.trim().is_empty() {
        return Err(SidechainSpecError::InvalidIdentifier {
            field: field.to_owned(),
        });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), SidechainSpecError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(SidechainSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_gain_db(
    label: &str,
    gain_db: f64,
    min_db: f64,
    max_db: f64,
) -> Result<(), SidechainSpecError> {
    if !gain_db.is_finite() || gain_db < min_db || gain_db > max_db {
        return Err(SidechainSpecError::InvalidGainDb {
            label: label.to_owned(),
            gain_db,
            min_db,
            max_db,
        });
    }
    Ok(())
}

fn clamp_linear_to_db(magnitude: f64) -> f64 {
    let safe = magnitude.max(1.0e-6);
    20.0 * safe.log10()
}

fn single_stage_magnitude(mode: KeyFilterMode, freq_hz: f64, cutoff_hz: f64, q: f64) -> f64 {
    let ratio = freq_hz / cutoff_hz;
    let r2 = ratio * ratio;
    let q_safe = q.max(0.1);
    match mode {
        KeyFilterMode::Bypass => 1.0,
        KeyFilterMode::HighPass => {
            let num = r2;
            let den = ((1.0 - r2) * (1.0 - r2) + (ratio / q_safe) * (ratio / q_safe)).sqrt();
            num / den.max(1.0e-9)
        }
        KeyFilterMode::LowPass => {
            let den = ((1.0 - r2) * (1.0 - r2) + (ratio / q_safe) * (ratio / q_safe)).sqrt();
            1.0 / den.max(1.0e-9)
        }
        KeyFilterMode::BandPass => {
            let bw = ratio / q_safe;
            let den = ((1.0 - r2) * (1.0 - r2) + bw * bw).sqrt();
            bw / den.max(1.0e-9)
        }
        KeyFilterMode::BandReject => {
            let bw = ratio / q_safe;
            let num = (1.0 - r2).abs();
            let den = ((1.0 - r2) * (1.0 - r2) + bw * bw).sqrt();
            num / den.max(1.0e-9)
        }
        KeyFilterMode::TiltShelf => {
            let num = (1.0 + r2).sqrt();
            let den = (1.0 + r2 / (q_safe * q_safe)).sqrt();
            (num / den.max(1.0e-9)).clamp(0.1, 10.0)
        }
    }
}

fn single_stage_phase(mode: KeyFilterMode, freq_hz: f64, cutoff_hz: f64, q: f64) -> f64 {
    let ratio = freq_hz / cutoff_hz;
    let q_safe = q.max(0.1);
    let base = (ratio / q_safe).atan2(1.0 - ratio * ratio);
    match mode {
        KeyFilterMode::Bypass => 0.0,
        KeyFilterMode::HighPass => PI - base,
        KeyFilterMode::LowPass => -base,
        KeyFilterMode::BandPass => PI * 0.5 - base,
        KeyFilterMode::BandReject => 0.0,
        KeyFilterMode::TiltShelf => (ratio - 1.0).atan() * 0.5,
    }
}

impl SidechainKeyFilterConfig {
    pub fn default_vocal_deess(sample_rate_hz: u32) -> Result<Self, SidechainSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let cfg = Self {
            sample_rate_hz,
            detector_mode: KeyDetectorChannelMode::MidOnly,
            pre_gain_db: 0.0,
            trim_dc_block_enabled: true,
            high_pass_hz: Some(4_200.0),
            low_pass_hz: Some(11_500.0),
            bands: vec![KeyFilterBandSpec {
                band_id: "deess-focus".to_owned(),
                mode: KeyFilterMode::BandPass,
                frequency_hz: 6_800.0,
                q_factor: 1.8,
                slope: KeyFilterSlope::Slope24DbPerOct,
                gain_db: 0.0,
                enabled: true,
            }],
            max_bands: 6,
            min_frequency_hz: 20.0,
            max_frequency_ratio_nyquist: 0.9,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn default_kick_bass_duck(sample_rate_hz: u32) -> Result<Self, SidechainSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let cfg = Self {
            sample_rate_hz,
            detector_mode: KeyDetectorChannelMode::MonoSum,
            pre_gain_db: 3.0,
            trim_dc_block_enabled: true,
            high_pass_hz: Some(35.0),
            low_pass_hz: Some(220.0),
            bands: vec![KeyFilterBandSpec {
                band_id: "kick-punch".to_owned(),
                mode: KeyFilterMode::LowPass,
                frequency_hz: 160.0,
                q_factor: 0.707,
                slope: KeyFilterSlope::Slope24DbPerOct,
                gain_db: 2.0,
                enabled: true,
            }],
            max_bands: 6,
            min_frequency_hz: 20.0,
            max_frequency_ratio_nyquist: 0.9,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn nyquist_limit_hz(&self) -> f64 {
        (f64::from(self.sample_rate_hz) * 0.5) * self.max_frequency_ratio_nyquist
    }

    pub fn effective_order(&self) -> usize {
        let mut order = 0usize;
        if self.trim_dc_block_enabled {
            order += 1;
        }
        if self.high_pass_hz.is_some() {
            order += 2;
        }
        if self.low_pass_hz.is_some() {
            order += 2;
        }
        for band in &self.bands {
            if band.enabled && band.mode != KeyFilterMode::Bypass {
                order += band.slope.stages() * 2;
            }
        }
        order
    }

    pub fn validate(&self) -> Result<(), SidechainSpecError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_gain_db("前级触发增益", self.pre_gain_db, -24.0, 24.0)?;
        if !self.max_frequency_ratio_nyquist.is_finite()
            || self.max_frequency_ratio_nyquist <= 0.1
            || self.max_frequency_ratio_nyquist >= 0.99
        {
            return Err(SidechainSpecError::InvalidFrequencyRange {
                min_hz: self.min_frequency_hz,
                max_hz: self.nyquist_limit_hz(),
            });
        }
        let max_hz = self.nyquist_limit_hz();
        if !self.min_frequency_hz.is_finite()
            || self.min_frequency_hz <= 0.0
            || self.min_frequency_hz >= max_hz
        {
            return Err(SidechainSpecError::InvalidFrequencyRange {
                min_hz: self.min_frequency_hz,
                max_hz,
            });
        }
        if let Some(hp) = self.high_pass_hz
            && (!hp.is_finite() || hp < self.min_frequency_hz || hp > max_hz)
        {
            return Err(SidechainSpecError::FrequencyOutOfBounds {
                band_id: "global-high-pass".to_owned(),
                frequency_hz: hp,
                min_hz: self.min_frequency_hz,
                max_hz,
            });
        }
        if let Some(lp) = self.low_pass_hz
            && (!lp.is_finite() || lp < self.min_frequency_hz || lp > max_hz)
        {
            return Err(SidechainSpecError::FrequencyOutOfBounds {
                band_id: "global-low-pass".to_owned(),
                frequency_hz: lp,
                min_hz: self.min_frequency_hz,
                max_hz,
            });
        }
        if let (Some(hp), Some(lp)) = (self.high_pass_hz, self.low_pass_hz)
            && hp >= lp
        {
            return Err(SidechainSpecError::InvalidCutoffOrder {
                high_pass_hz: hp,
                low_pass_hz: lp,
            });
        }
        if self.bands.len() > self.max_bands {
            return Err(SidechainSpecError::TooManyBands {
                count: self.bands.len(),
                max_bands: self.max_bands,
            });
        }
        let mut seen = BTreeSet::new();
        for band in &self.bands {
            validate_identifier("band_id", &band.band_id)?;
            if !seen.insert(band.band_id.clone()) {
                return Err(SidechainSpecError::DuplicateBandId {
                    band_id: band.band_id.clone(),
                });
            }
            if !band.frequency_hz.is_finite()
                || band.frequency_hz < self.min_frequency_hz
                || band.frequency_hz > max_hz
            {
                return Err(SidechainSpecError::FrequencyOutOfBounds {
                    band_id: band.band_id.clone(),
                    frequency_hz: band.frequency_hz,
                    min_hz: self.min_frequency_hz,
                    max_hz,
                });
            }
            if !band.q_factor.is_finite() || band.q_factor < 0.1 || band.q_factor > 24.0 {
                return Err(SidechainSpecError::InvalidQFactor {
                    band_id: band.band_id.clone(),
                    q_factor: band.q_factor,
                });
            }
            validate_gain_db(&band.band_id, band.gain_db, -18.0, 18.0)?;
        }
        Ok(())
    }

    pub fn evaluate_magnitude_db(&self, freq_hz: f64) -> Result<f64, SidechainSpecError> {
        self.validate()?;
        let max_hz = self.nyquist_limit_hz();
        if !freq_hz.is_finite() || freq_hz < self.min_frequency_hz || freq_hz > max_hz {
            return Err(SidechainSpecError::FrequencyOutOfBounds {
                band_id: "probe".to_owned(),
                frequency_hz: freq_hz,
                min_hz: self.min_frequency_hz,
                max_hz,
            });
        }
        let mut db = self.pre_gain_db;
        if self.trim_dc_block_enabled {
            let dc_mag = single_stage_magnitude(KeyFilterMode::HighPass, freq_hz, 12.0, 0.707);
            db += clamp_linear_to_db(dc_mag);
        }
        if let Some(hp) = self.high_pass_hz {
            let mag = single_stage_magnitude(KeyFilterMode::HighPass, freq_hz, hp, 0.707);
            db += clamp_linear_to_db(mag);
        }
        if let Some(lp) = self.low_pass_hz {
            let mag = single_stage_magnitude(KeyFilterMode::LowPass, freq_hz, lp, 0.707);
            db += clamp_linear_to_db(mag);
        }
        for band in &self.bands {
            if !band.enabled || band.mode == KeyFilterMode::Bypass {
                continue;
            }
            let stage_mag =
                single_stage_magnitude(band.mode, freq_hz, band.frequency_hz, band.q_factor);
            let total_mag = stage_mag.powi(band.slope.stages() as i32);
            db += clamp_linear_to_db(total_mag) + band.gain_db;
        }
        Ok(db)
    }

    pub fn evaluate_response_grid(
        &self,
        freqs_hz: &[f64],
    ) -> Result<Vec<SidechainFilterResponsePoint>, SidechainSpecError> {
        if freqs_hz.is_empty() {
            return Err(SidechainSpecError::EmptyFrequencyGrid);
        }
        let mut out = Vec::with_capacity(freqs_hz.len());
        for &freq_hz in freqs_hz {
            let magnitude_db = self.evaluate_magnitude_db(freq_hz)?;
            let mut phase_rad = 0.0;
            if self.trim_dc_block_enabled {
                phase_rad += single_stage_phase(KeyFilterMode::HighPass, freq_hz, 12.0, 0.707);
            }
            if let Some(hp) = self.high_pass_hz {
                phase_rad += single_stage_phase(KeyFilterMode::HighPass, freq_hz, hp, 0.707);
            }
            if let Some(lp) = self.low_pass_hz {
                phase_rad += single_stage_phase(KeyFilterMode::LowPass, freq_hz, lp, 0.707);
            }
            for band in &self.bands {
                if !band.enabled || band.mode == KeyFilterMode::Bypass {
                    continue;
                }
                phase_rad +=
                    single_stage_phase(band.mode, freq_hz, band.frequency_hz, band.q_factor)
                        * (band.slope.stages() as f64);
            }
            out.push(SidechainFilterResponsePoint {
                frequency_hz: freq_hz,
                magnitude_db,
                phase_rad,
            });
        }
        Ok(out)
    }

    pub fn apply_detector_matrix(&self, left: f64, right: f64) -> (f64, f64) {
        let pre = 10.0_f64.powf(self.pre_gain_db / 20.0);
        let l = left * pre;
        let r = right * pre;
        match self.detector_mode {
            KeyDetectorChannelMode::StereoLink => (l, r),
            KeyDetectorChannelMode::MonoSum => {
                let m = 0.5 * (l + r);
                (m, m)
            }
            KeyDetectorChannelMode::MidOnly => {
                let mid = 0.5 * (l + r);
                (mid, mid)
            }
            KeyDetectorChannelMode::SideOnly => {
                let side = 0.5 * (l - r);
                (side, side)
            }
            KeyDetectorChannelMode::LeftOnly => (l, l),
            KeyDetectorChannelMode::RightOnly => (r, r),
        }
    }
}

impl SidechainListenBusSpec {
    pub fn new(
        bus_id: impl Into<String>,
        max_concurrent_listeners: usize,
        default_crossfade_ms: f64,
        limiter_ceiling_dbtp: f64,
    ) -> Result<Self, SidechainSpecError> {
        let bus_id = bus_id.into();
        validate_identifier("bus_id", &bus_id)?;
        if max_concurrent_listeners == 0 {
            return Err(SidechainSpecError::ListenLimitExceeded {
                active: 0,
                max_allowed: 0,
            });
        }
        if !default_crossfade_ms.is_finite()
            || default_crossfade_ms < 0.5
            || default_crossfade_ms > 250.0
        {
            return Err(SidechainSpecError::InvalidCrossfadeMs {
                crossfade_ms: default_crossfade_ms,
            });
        }
        if !limiter_ceiling_dbtp.is_finite()
            || limiter_ceiling_dbtp < -24.0
            || limiter_ceiling_dbtp > 0.0
        {
            return Err(SidechainSpecError::InvalidLimiterCeiling {
                ceiling_dbtp: limiter_ceiling_dbtp,
            });
        }
        Ok(Self {
            bus_id,
            max_concurrent_listeners,
            default_crossfade_ms,
            limiter_ceiling_dbtp,
            routes: BTreeMap::new(),
            active_listen_ids: BTreeSet::new(),
            cycle_edges: BTreeMap::new(),
        })
    }

    pub fn would_create_cycle(&self, source_plugin_id: &str, target_plugin_id: &str) -> bool {
        if source_plugin_id == target_plugin_id {
            return true;
        }
        let mut stack = vec![target_plugin_id];
        let mut visited = BTreeSet::new();
        while let Some(node) = stack.pop() {
            if node == source_plugin_id {
                return true;
            }
            if !visited.insert(node) {
                continue;
            }
            if let Some(neighbors) = self.cycle_edges.get(node) {
                for next in neighbors {
                    stack.push(next.as_str());
                }
            }
        }
        false
    }

    pub fn detect_cycle(&self) -> bool {
        let mut visiting = BTreeSet::new();
        let mut visited = BTreeSet::new();
        let nodes: Vec<String> = self.cycle_edges.keys().cloned().collect();
        for node in nodes {
            if self.dfs_has_cycle(&node, &mut visiting, &mut visited) {
                return true;
            }
        }
        false
    }

    fn dfs_has_cycle(
        &self,
        node: &str,
        visiting: &mut BTreeSet<String>,
        visited: &mut BTreeSet<String>,
    ) -> bool {
        if visited.contains(node) {
            return false;
        }
        if !visiting.insert(node.to_owned()) {
            return true;
        }
        if let Some(neighbors) = self.cycle_edges.get(node) {
            for next in neighbors {
                if self.dfs_has_cycle(next, visiting, visited) {
                    return true;
                }
            }
        }
        visiting.remove(node);
        visited.insert(node.to_owned());
        false
    }

    pub fn register_route(
        &mut self,
        route: SidechainListenRouteState,
    ) -> Result<(), SidechainSpecError> {
        validate_identifier("route_id", &route.route_id)?;
        validate_identifier("source_plugin_id", &route.source_plugin_id)?;
        validate_identifier("target_plugin_id", &route.target_plugin_id)?;
        if route.source_plugin_id == route.target_plugin_id {
            return Err(SidechainSpecError::SelfSidechainRouting {
                plugin_id: route.source_plugin_id,
            });
        }
        if self.routes.contains_key(&route.route_id) {
            return Err(SidechainSpecError::DuplicateRouteId {
                route_id: route.route_id,
            });
        }
        validate_gain_db("独听微调增益", route.listen_trim_db, -24.0, 12.0)?;
        if !route.crossfade_ms.is_finite() || route.crossfade_ms < 0.5 || route.crossfade_ms > 250.0
        {
            return Err(SidechainSpecError::InvalidCrossfadeMs {
                crossfade_ms: route.crossfade_ms,
            });
        }
        if self.would_create_cycle(&route.source_plugin_id, &route.target_plugin_id) {
            return Err(SidechainSpecError::FeedbackCycleDetected {
                source_plugin_id: route.source_plugin_id,
                target_plugin_id: route.target_plugin_id,
            });
        }
        if route.listen_enabled
            && !route.exclusive_solo_group
            && self.active_listen_ids.len() >= self.max_concurrent_listeners
        {
            return Err(SidechainSpecError::ListenLimitExceeded {
                active: self.active_listen_ids.len() + 1,
                max_allowed: self.max_concurrent_listeners,
            });
        }
        if route.listen_enabled && route.exclusive_solo_group {
            self.clear_all_listeners();
        }
        let id = route.route_id.clone();
        let src = route.source_plugin_id.clone();
        let dst = route.target_plugin_id.clone();
        let listen_enabled = route.listen_enabled;
        self.cycle_edges.entry(src).or_default().insert(dst);
        self.routes.insert(id.clone(), route);
        if listen_enabled {
            self.active_listen_ids.insert(id);
        }
        Ok(())
    }

    pub fn unregister_route(
        &mut self,
        route_id: &str,
    ) -> Result<SidechainListenRouteState, SidechainSpecError> {
        let removed =
            self.routes
                .remove(route_id)
                .ok_or_else(|| SidechainSpecError::RouteNotFound {
                    route_id: route_id.to_owned(),
                })?;
        self.active_listen_ids.remove(route_id);
        self.rebuild_cycle_edges();
        Ok(removed)
    }

    fn rebuild_cycle_edges(&mut self) {
        self.cycle_edges.clear();
        for route in self.routes.values() {
            self.cycle_edges
                .entry(route.source_plugin_id.clone())
                .or_default()
                .insert(route.target_plugin_id.clone());
        }
    }

    pub fn set_listen_enabled(
        &mut self,
        route_id: &str,
        enabled: bool,
    ) -> Result<ListenTransitionPhase, SidechainSpecError> {
        let is_exclusive = self
            .routes
            .get(route_id)
            .ok_or_else(|| SidechainSpecError::RouteNotFound {
                route_id: route_id.to_owned(),
            })?
            .exclusive_solo_group;
        let already_active = self.active_listen_ids.contains(route_id);

        if enabled {
            if is_exclusive {
                self.clear_all_listeners();
            } else if !already_active
                && self.active_listen_ids.len() >= self.max_concurrent_listeners
            {
                return Err(SidechainSpecError::ListenLimitExceeded {
                    active: self.active_listen_ids.len() + 1,
                    max_allowed: self.max_concurrent_listeners,
                });
            }
            if let Some(route) = self.routes.get_mut(route_id) {
                route.listen_enabled = true;
                route.active_target = ListenRouteTarget::SidechainListenBus;
                route.transition_phase = ListenTransitionPhase::FadeOutMain;
            }
            self.active_listen_ids.insert(route_id.to_owned());
            Ok(ListenTransitionPhase::FadeOutMain)
        } else {
            if let Some(route) = self.routes.get_mut(route_id) {
                route.listen_enabled = false;
                route.active_target = ListenRouteTarget::MainMix;
                route.transition_phase = ListenTransitionPhase::FadeInMain;
            }
            self.active_listen_ids.remove(route_id);
            Ok(ListenTransitionPhase::FadeInMain)
        }
    }

    pub fn advance_transition(
        &mut self,
        route_id: &str,
    ) -> Result<ListenTransitionPhase, SidechainSpecError> {
        let route =
            self.routes
                .get_mut(route_id)
                .ok_or_else(|| SidechainSpecError::RouteNotFound {
                    route_id: route_id.to_owned(),
                })?;
        let next = match route.transition_phase {
            ListenTransitionPhase::Idle => ListenTransitionPhase::Idle,
            ListenTransitionPhase::FadeOutMain => ListenTransitionPhase::MonitorKey,
            ListenTransitionPhase::MonitorKey => ListenTransitionPhase::MonitorKey,
            ListenTransitionPhase::FadeInMain => ListenTransitionPhase::Idle,
        };
        route.transition_phase = next;
        Ok(next)
    }

    pub fn clear_all_listeners(&mut self) -> usize {
        let cleared = self.active_listen_ids.len();
        for route_id in self.active_listen_ids.clone() {
            if let Some(route) = self.routes.get_mut(&route_id) {
                route.listen_enabled = false;
                route.active_target = ListenRouteTarget::MainMix;
                route.transition_phase = ListenTransitionPhase::FadeInMain;
            }
        }
        self.active_listen_ids.clear();
        cleared
    }

    pub fn audit(&self) -> ListenRouteAuditReport {
        let mut max_delay = 0u32;
        let mut muted_route_ids = Vec::new();
        let mut listening_route_ids = Vec::new();
        for route in self.routes.values() {
            if route.delay_compensation_samples > max_delay {
                max_delay = route.delay_compensation_samples;
            }
            if route.active_target == ListenRouteTarget::Muted {
                muted_route_ids.push(route.route_id.clone());
            }
            if route.listen_enabled {
                listening_route_ids.push(route.route_id.clone());
            }
        }
        ListenRouteAuditReport {
            total_routes: self.routes.len(),
            active_listen_count: self.active_listen_ids.len(),
            max_delay_compensation_samples: max_delay,
            has_feedback_cycle: self.detect_cycle(),
            muted_route_ids,
            listening_route_ids,
        }
    }
}

pub fn compute_crossfade_gains(progress: f64) -> (f64, f64) {
    let clamped = progress.clamp(0.0, 1.0);
    let angle = clamped * PI * 0.5;
    (angle.cos(), angle.sin())
}

pub fn crossfade_samples(
    crossfade_ms: f64,
    sample_rate_hz: u32,
) -> Result<u32, SidechainSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    if !crossfade_ms.is_finite() || crossfade_ms < 0.5 || crossfade_ms > 250.0 {
        return Err(SidechainSpecError::InvalidCrossfadeMs { crossfade_ms });
    }
    let samples = (f64::from(sample_rate_hz) * (crossfade_ms / 1_000.0)).round();
    Ok(samples.max(1.0) as u32)
}

#[cfg(test)]
mod tests;
