use core::fmt;
use std::error::Error;

pub const MAX_BRIDGE_CHANNELS: usize = 8;
pub const MAX_ISP_LOCATORS: usize = 16;
pub const PLATFORM_TARGET_COUNT: usize = 8;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-24;
pub const MIN_BRIDGE_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_BRIDGE_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const DC_WARNING_THRESHOLD: f32 = 0.01;
pub const SILENCE_FLOOR_LINEAR: f32 = 1.0e-4;
const FLOOR_DBTP: f32 = -120.0;

pub const ALL_TARGETS: [BridgePlatformTarget; PLATFORM_TARGET_COUNT] = [
    BridgePlatformTarget::SpotifyStandard,
    BridgePlatformTarget::SpotifyLoud,
    BridgePlatformTarget::AppleMusicSoundCheck,
    BridgePlatformTarget::YouTubeMusic,
    BridgePlatformTarget::TidalHifi,
    BridgePlatformTarget::AmazonMusic,
    BridgePlatformTarget::EbuR128Broadcast,
    BridgePlatformTarget::AtscA85Broadcast,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum BridgePlatformTarget {
    SpotifyStandard,
    SpotifyLoud,
    AppleMusicSoundCheck,
    YouTubeMusic,
    TidalHifi,
    AmazonMusic,
    EbuR128Broadcast,
    AtscA85Broadcast,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum LegacyCompliancePlatform {
    Spotify,
    AppleMusic,
    YouTube,
    EbuR128Broadcast,
    ClubCd,
}

impl LegacyCompliancePlatform {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify 流媒体",
            Self::AppleMusic => "Apple Music 声学均衡",
            Self::YouTube => "YouTube 响度归一化",
            Self::EbuR128Broadcast => "EBU R128 广播电视",
            Self::ClubCd => "舞池与实体 CD 母带",
        }
    }

    pub const fn default_target(self) -> BridgePlatformTarget {
        match self {
            Self::Spotify => BridgePlatformTarget::SpotifyStandard,
            Self::AppleMusic => BridgePlatformTarget::AppleMusicSoundCheck,
            Self::YouTube => BridgePlatformTarget::YouTubeMusic,
            Self::EbuR128Broadcast => BridgePlatformTarget::EbuR128Broadcast,
            Self::ClubCd => BridgePlatformTarget::SpotifyLoud,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BridgePlatformSpec {
    pub target: BridgePlatformTarget,
    pub legacy_platform: LegacyCompliancePlatform,
    pub target_lufs: f32,
    pub max_true_peak_dbtp: f32,
    pub max_lra_lu: f32,
    pub penalize_over_loudness: bool,
    pub boost_under_loudness: bool,
    pub turn_down_only: bool,
}

impl BridgePlatformTarget {
    pub const fn index(self) -> usize {
        match self {
            Self::SpotifyStandard => 0,
            Self::SpotifyLoud => 1,
            Self::AppleMusicSoundCheck => 2,
            Self::YouTubeMusic => 3,
            Self::TidalHifi => 4,
            Self::AmazonMusic => 5,
            Self::EbuR128Broadcast => 6,
            Self::AtscA85Broadcast => 7,
        }
    }

    pub const fn legacy_platform(self) -> LegacyCompliancePlatform {
        match self {
            Self::SpotifyStandard => LegacyCompliancePlatform::Spotify,
            Self::SpotifyLoud => LegacyCompliancePlatform::Spotify,
            Self::AppleMusicSoundCheck => LegacyCompliancePlatform::AppleMusic,
            Self::YouTubeMusic => LegacyCompliancePlatform::YouTube,
            Self::TidalHifi => LegacyCompliancePlatform::Spotify,
            Self::AmazonMusic => LegacyCompliancePlatform::Spotify,
            Self::EbuR128Broadcast => LegacyCompliancePlatform::EbuR128Broadcast,
            Self::AtscA85Broadcast => LegacyCompliancePlatform::EbuR128Broadcast,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SpotifyStandard => "Spotify 标准模式",
            Self::SpotifyLoud => "Spotify 高响度模式",
            Self::AppleMusicSoundCheck => "Apple Music 音量平衡",
            Self::YouTubeMusic => "YouTube Music",
            Self::TidalHifi => "Tidal HiFi",
            Self::AmazonMusic => "Amazon Music",
            Self::EbuR128Broadcast => "EBU R128 广播标准",
            Self::AtscA85Broadcast => "ATSC A/85 广播标准",
        }
    }

    pub const fn spec(self) -> BridgePlatformSpec {
        match self {
            Self::SpotifyStandard => BridgePlatformSpec {
                target: self,
                legacy_platform: self.legacy_platform(),
                target_lufs: -14.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 14.0,
                penalize_over_loudness: true,
                boost_under_loudness: true,
                turn_down_only: false,
            },
            Self::SpotifyLoud => BridgePlatformSpec {
                target: self,
                legacy_platform: self.legacy_platform(),
                target_lufs: -11.0,
                max_true_peak_dbtp: -2.0,
                max_lra_lu: 12.0,
                penalize_over_loudness: true,
                boost_under_loudness: true,
                turn_down_only: false,
            },
            Self::AppleMusicSoundCheck => BridgePlatformSpec {
                target: self,
                legacy_platform: self.legacy_platform(),
                target_lufs: -16.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 16.0,
                penalize_over_loudness: true,
                boost_under_loudness: false,
                turn_down_only: true,
            },
            Self::YouTubeMusic => BridgePlatformSpec {
                target: self,
                legacy_platform: self.legacy_platform(),
                target_lufs: -14.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 15.0,
                penalize_over_loudness: true,
                boost_under_loudness: false,
                turn_down_only: true,
            },
            Self::TidalHifi => BridgePlatformSpec {
                target: self,
                legacy_platform: self.legacy_platform(),
                target_lufs: -14.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 16.0,
                penalize_over_loudness: true,
                boost_under_loudness: false,
                turn_down_only: true,
            },
            Self::AmazonMusic => BridgePlatformSpec {
                target: self,
                legacy_platform: self.legacy_platform(),
                target_lufs: -14.0,
                max_true_peak_dbtp: -2.0,
                max_lra_lu: 15.0,
                penalize_over_loudness: true,
                boost_under_loudness: false,
                turn_down_only: true,
            },
            Self::EbuR128Broadcast => BridgePlatformSpec {
                target: self,
                legacy_platform: self.legacy_platform(),
                target_lufs: -23.0,
                max_true_peak_dbtp: -1.0,
                max_lra_lu: 20.0,
                penalize_over_loudness: true,
                boost_under_loudness: true,
                turn_down_only: false,
            },
            Self::AtscA85Broadcast => BridgePlatformSpec {
                target: self,
                legacy_platform: self.legacy_platform(),
                target_lufs: -24.0,
                max_true_peak_dbtp: -2.0,
                max_lra_lu: 18.0,
                penalize_over_loudness: true,
                boost_under_loudness: true,
                turn_down_only: false,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum BridgeVerdict {
    Pass,
    Warning,
    Reject,
}

impl BridgeVerdict {
    pub const fn is_blocking(self) -> bool {
        matches!(self, Self::Reject)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "合规通过",
            Self::Warning => "告警待确认",
            Self::Reject => "阻断驳回",
        }
    }

    pub const fn legacy_severity_zh(self) -> &'static str {
        match self {
            Self::Pass => "信息",
            Self::Warning => "警告",
            Self::Reject => "阻断",
        }
    }

    pub const fn to_gate_code(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::Warning => 1,
            Self::Reject => 2,
        }
    }

    pub const fn from_gate_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Pass),
            1 => Some(Self::Warning),
            2 => Some(Self::Reject),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BridgeReasonCode {
    Compliant,
    AllSilent,
    NonFiniteSamplesDetected,
    ClippingDetected,
    TruePeakExceeded,
    LoudnessRangeExceeded,
    IntersamplePeakDetected,
    DcOffsetHigh,
}

impl BridgeReasonCode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Compliant => "满足平台响度与真峰值门限",
            Self::AllSilent => "检测到全静音或空帧音频轨道",
            Self::NonFiniteSamplesDetected => "检测到非有限采样值（NaN/Inf）",
            Self::ClippingDetected => "检测到满刻度数字削波",
            Self::TruePeakExceeded => "投影真峰值超出平台上限",
            Self::LoudnessRangeExceeded => "响度动态范围超出平台建议值",
            Self::IntersamplePeakDetected => "检测到采样间峰值超限事件",
            Self::DcOffsetHigh => "直流偏移超出安全阈值",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BridgeError {
    InvalidSampleRate,
    ChannelCountOutOfRange,
    BufferLengthMismatch,
    InvalidMeasurementSnapshot,
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率超出允许范围（需在 8000 Hz 至 384000 Hz 之间）")
            }
            Self::ChannelCountOutOfRange => f.write_str("声道数量超出允许范围（需在 1 至 8 之间）"),
            Self::BufferLengthMismatch => f.write_str("交错音频缓冲长度与声道数不整除"),
            Self::InvalidMeasurementSnapshot => f.write_str("预检测量快照包含非法采样率或声道参数"),
        }
    }
}

impl Error for BridgeError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IspPeakLocator {
    pub frame_index: u64,
    pub channel: u8,
    pub phase_quarter: u8,
    pub peak_linear: f32,
    pub peak_dbtp: f32,
}

impl IspPeakLocator {
    const fn empty() -> Self {
        Self {
            frame_index: 0,
            channel: 0,
            phase_quarter: 0,
            peak_linear: 0.0,
            peak_dbtp: FLOOR_DBTP,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BridgeMetricsSnapshot {
    pub sample_rate_hz: f32,
    pub channels: usize,
    pub frames_processed: u64,
    pub integrated_lufs: f32,
    pub short_term_max_lufs: f32,
    pub momentary_max_lufs: f32,
    pub true_peak_dbtp: f32,
    pub lra_lu: f32,
    pub dc_offset_max_abs: f32,
    pub clipped_samples: u64,
    pub first_clip_frame: Option<u64>,
    pub longest_clip_run: u64,
    pub intersample_peak_events: u64,
    pub head_silence_ms: u32,
    pub tail_silence_ms: u32,
    pub sanitized_non_finite_count: u64,
    pub is_all_silent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatformComplianceEntry {
    pub target: BridgePlatformTarget,
    pub legacy_platform: LegacyCompliancePlatform,
    pub verdict: BridgeVerdict,
    pub reason: BridgeReasonCode,
    pub gain_adjustment_db: f32,
    pub projected_lufs: f32,
    pub projected_true_peak_dbtp: f32,
    pub passes_true_peak: bool,
    pub passes_lra: bool,
    pub dynamic_penalty_applied: bool,
    pub blocks_release: bool,
}

impl PlatformComplianceEntry {
    const fn placeholder(target: BridgePlatformTarget) -> Self {
        Self {
            target,
            legacy_platform: target.legacy_platform(),
            verdict: BridgeVerdict::Warning,
            reason: BridgeReasonCode::AllSilent,
            gain_adjustment_db: 0.0,
            projected_lufs: FLOOR_DBTP,
            projected_true_peak_dbtp: FLOOR_DBTP,
            passes_true_peak: true,
            passes_lra: true,
            dynamic_penalty_applied: false,
            blocks_release: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeliveryComplianceReport {
    pub snapshot: BridgeMetricsSnapshot,
    pub overall_verdict: BridgeVerdict,
    pub blocks_release: bool,
    pub entries: [PlatformComplianceEntry; PLATFORM_TARGET_COUNT],
    pub isp_locators: [IspPeakLocator; MAX_ISP_LOCATORS],
    pub isp_locator_count: usize,
}

impl DeliveryComplianceReport {
    pub fn entry_for(&self, target: BridgePlatformTarget) -> &PlatformComplianceEntry {
        &self.entries[target.index()]
    }

    pub fn active_isp_locators(&self) -> &[IspPeakLocator] {
        &self.isp_locators[..self.isp_locator_count]
    }

    pub fn failing_platform_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.verdict == BridgeVerdict::Reject)
            .count()
    }

    pub fn warning_platform_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.verdict == BridgeVerdict::Warning)
            .count()
    }
}

pub struct DeliveryComplianceBridge {
    sample_rate_hz: f32,
    channels: usize,
    frames_processed: u64,
    channel_dc_sum: [f64; MAX_BRIDGE_CHANNELS],
    prev_samples: [[f32; 3]; MAX_BRIDGE_CHANNELS],
    current_clip_run: [u64; MAX_BRIDGE_CHANNELS],
    longest_clip_run: u64,
    clipped_samples: u64,
    first_clip_frame: Option<u64>,
    sanitized_non_finite_count: u64,
    true_peak_linear: f32,
    intersample_peak_events: u64,
    isp_locators: [IspPeakLocator; MAX_ISP_LOCATORS],
    isp_locator_count: usize,
    first_active_frame: Option<u64>,
    last_active_frame: Option<u64>,
}

impl DeliveryComplianceBridge {
    pub fn new(sample_rate_hz: f32, channels: usize) -> Result<Self, BridgeError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_BRIDGE_SAMPLE_RATE_HZ..=MAX_BRIDGE_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(BridgeError::InvalidSampleRate);
        }
        if channels == 0 || channels > MAX_BRIDGE_CHANNELS {
            return Err(BridgeError::ChannelCountOutOfRange);
        }
        Ok(Self {
            sample_rate_hz,
            channels,
            frames_processed: 0,
            channel_dc_sum: [0.0; MAX_BRIDGE_CHANNELS],
            prev_samples: [[0.0; 3]; MAX_BRIDGE_CHANNELS],
            current_clip_run: [0; MAX_BRIDGE_CHANNELS],
            longest_clip_run: 0,
            clipped_samples: 0,
            first_clip_frame: None,
            sanitized_non_finite_count: 0,
            true_peak_linear: 0.0,
            intersample_peak_events: 0,
            isp_locators: [IspPeakLocator::empty(); MAX_ISP_LOCATORS],
            isp_locator_count: 0,
            first_active_frame: None,
            last_active_frame: None,
        })
    }

    pub fn reset(&mut self) {
        self.frames_processed = 0;
        self.channel_dc_sum = [0.0; MAX_BRIDGE_CHANNELS];
        self.prev_samples = [[0.0; 3]; MAX_BRIDGE_CHANNELS];
        self.current_clip_run = [0; MAX_BRIDGE_CHANNELS];
        self.longest_clip_run = 0;
        self.clipped_samples = 0;
        self.first_clip_frame = None;
        self.sanitized_non_finite_count = 0;
        self.true_peak_linear = 0.0;
        self.intersample_peak_events = 0;
        self.isp_locators = [IspPeakLocator::empty(); MAX_ISP_LOCATORS];
        self.isp_locator_count = 0;
        self.first_active_frame = None;
        self.last_active_frame = None;
    }

    pub fn process_block(&mut self, interleaved: &[f32]) -> Result<(), BridgeError> {
        if !interleaved.len().is_multiple_of(self.channels) {
            return Err(BridgeError::BufferLengthMismatch);
        }
        for raw_frame in interleaved.chunks_exact(self.channels) {
            let frame_idx = self.frames_processed;
            let mut frame_active = false;
            for (ch, &raw_sample) in raw_frame.iter().enumerate() {
                let sample = sanitize_sample(raw_sample, &mut self.sanitized_non_finite_count);
                let abs_sample = sample.abs();
                if abs_sample > SILENCE_FLOOR_LINEAR {
                    frame_active = true;
                }
                self.channel_dc_sum[ch] += sample as f64;
                if abs_sample >= 1.0 {
                    self.clipped_samples = self.clipped_samples.saturating_add(1);
                    if self.first_clip_frame.is_none() {
                        self.first_clip_frame = Some(frame_idx);
                    }
                    let run = self.current_clip_run[ch].saturating_add(1);
                    self.current_clip_run[ch] = run;
                    if run > self.longest_clip_run {
                        self.longest_clip_run = run;
                    }
                } else {
                    self.current_clip_run[ch] = 0;
                }
                if abs_sample > self.true_peak_linear {
                    self.true_peak_linear = abs_sample;
                }
                let hist = self.prev_samples[ch];
                self.detect_isp_between_samples(frame_idx, ch, hist[0], hist[1], hist[2], sample);
                self.prev_samples[ch] = [hist[1], hist[2], sample];
            }
            if frame_active {
                if self.first_active_frame.is_none() {
                    self.first_active_frame = Some(frame_idx);
                }
                self.last_active_frame = Some(frame_idx);
            }
            self.frames_processed = self.frames_processed.saturating_add(1);
        }
        Ok(())
    }

    pub fn frames_processed(&self) -> u64 {
        self.frames_processed
    }

    pub fn true_peak_linear(&self) -> f32 {
        self.true_peak_linear
    }

    pub fn true_peak_dbtp(&self) -> f32 {
        linear_to_dbtp(self.true_peak_linear)
    }

    pub fn clipped_samples(&self) -> u64 {
        self.clipped_samples
    }

    pub fn sanitized_non_finite_count(&self) -> u64 {
        self.sanitized_non_finite_count
    }

    pub fn dc_offset_max_abs(&self) -> f32 {
        if self.frames_processed == 0 {
            return 0.0;
        }
        let inv_frames = 1.0 / (self.frames_processed as f64);
        let mut max_dc = 0.0_f64;
        for ch in 0..self.channels {
            let dc = (self.channel_dc_sum[ch] * inv_frames).abs();
            if dc > max_dc {
                max_dc = dc;
            }
        }
        normalize_zero(max_dc as f32)
    }

    pub fn is_all_silent(&self) -> bool {
        self.first_active_frame.is_none()
    }

    pub fn build_report(
        &self,
        integrated_lufs: f32,
        short_term_max_lufs: f32,
        momentary_max_lufs: f32,
        lra_lu: f32,
    ) -> Result<DeliveryComplianceReport, BridgeError> {
        let (head_silence_ms, tail_silence_ms) = self.silence_margins_ms();
        let snapshot = BridgeMetricsSnapshot {
            sample_rate_hz: self.sample_rate_hz,
            channels: self.channels,
            frames_processed: self.frames_processed,
            integrated_lufs: normalize_zero(integrated_lufs),
            short_term_max_lufs: normalize_zero(short_term_max_lufs),
            momentary_max_lufs: normalize_zero(momentary_max_lufs),
            true_peak_dbtp: self.true_peak_dbtp(),
            lra_lu: normalize_zero(lra_lu),
            dc_offset_max_abs: self.dc_offset_max_abs(),
            clipped_samples: self.clipped_samples,
            first_clip_frame: self.first_clip_frame,
            longest_clip_run: self.longest_clip_run,
            intersample_peak_events: self.intersample_peak_events,
            head_silence_ms,
            tail_silence_ms,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            is_all_silent: self.is_all_silent(),
        };
        let mut report = Self::evaluate_snapshot(&snapshot)?;
        report.isp_locators = self.isp_locators;
        report.isp_locator_count = self.isp_locator_count;
        Ok(report)
    }

    pub fn evaluate_snapshot(
        snapshot: &BridgeMetricsSnapshot,
    ) -> Result<DeliveryComplianceReport, BridgeError> {
        if !snapshot.sample_rate_hz.is_finite()
            || !(MIN_BRIDGE_SAMPLE_RATE_HZ..=MAX_BRIDGE_SAMPLE_RATE_HZ)
                .contains(&snapshot.sample_rate_hz)
            || snapshot.channels == 0
            || snapshot.channels > MAX_BRIDGE_CHANNELS
        {
            return Err(BridgeError::InvalidMeasurementSnapshot);
        }

        let mut entries = [
            PlatformComplianceEntry::placeholder(ALL_TARGETS[0]),
            PlatformComplianceEntry::placeholder(ALL_TARGETS[1]),
            PlatformComplianceEntry::placeholder(ALL_TARGETS[2]),
            PlatformComplianceEntry::placeholder(ALL_TARGETS[3]),
            PlatformComplianceEntry::placeholder(ALL_TARGETS[4]),
            PlatformComplianceEntry::placeholder(ALL_TARGETS[5]),
            PlatformComplianceEntry::placeholder(ALL_TARGETS[6]),
            PlatformComplianceEntry::placeholder(ALL_TARGETS[7]),
        ];

        let mut overall_verdict = BridgeVerdict::Pass;
        for (idx, target) in ALL_TARGETS.iter().enumerate() {
            let entry = evaluate_single_platform(*target, snapshot);
            if entry.verdict > overall_verdict {
                overall_verdict = entry.verdict;
            }
            entries[idx] = entry;
        }

        Ok(DeliveryComplianceReport {
            snapshot: *snapshot,
            overall_verdict,
            blocks_release: overall_verdict.is_blocking(),
            entries,
            isp_locators: [IspPeakLocator::empty(); MAX_ISP_LOCATORS],
            isp_locator_count: 0,
        })
    }

    fn detect_isp_between_samples(
        &mut self,
        frame_idx: u64,
        channel: usize,
        p0: f32,
        p1: f32,
        p2: f32,
        p3: f32,
    ) {
        if self.frames_processed < 3 {
            return;
        }
        let phases = [0.25_f32, 0.5_f32, 0.75_f32];
        for (i, t) in phases.iter().enumerate() {
            let val = catmull_rom(p0, p1, p2, p3, *t);
            let abs_val = val.abs();
            if abs_val > self.true_peak_linear {
                self.true_peak_linear = abs_val;
            }
            if abs_val > 1.0 && p1.abs() < 1.0 && p2.abs() < 1.0 {
                self.intersample_peak_events = self.intersample_peak_events.saturating_add(1);
                if self.isp_locator_count < MAX_ISP_LOCATORS {
                    self.isp_locators[self.isp_locator_count] = IspPeakLocator {
                        frame_index: frame_idx.saturating_sub(2),
                        channel: channel as u8,
                        phase_quarter: (i + 1) as u8,
                        peak_linear: abs_val,
                        peak_dbtp: linear_to_dbtp(abs_val),
                    };
                    self.isp_locator_count += 1;
                }
            }
        }
    }

    fn silence_margins_ms(&self) -> (u32, u32) {
        let Some(first_active) = self.first_active_frame else {
            let total_ms = frames_to_ms(self.frames_processed, self.sample_rate_hz);
            return (total_ms, total_ms);
        };
        let last_active = match self.last_active_frame {
            Some(frame) => frame,
            None => first_active,
        };
        let head_ms = frames_to_ms(first_active, self.sample_rate_hz);
        let tail_frames = self
            .frames_processed
            .saturating_sub(last_active.saturating_add(1));
        let tail_ms = frames_to_ms(tail_frames, self.sample_rate_hz);
        (head_ms, tail_ms)
    }
}

fn evaluate_single_platform(
    target: BridgePlatformTarget,
    snapshot: &BridgeMetricsSnapshot,
) -> PlatformComplianceEntry {
    let spec = target.spec();
    let has_non_finite_metric = snapshot.integrated_lufs.is_nan()
        || snapshot.integrated_lufs == f32::INFINITY
        || snapshot.true_peak_dbtp.is_nan()
        || snapshot.true_peak_dbtp == f32::INFINITY
        || !snapshot.lra_lu.is_finite()
        || !snapshot.dc_offset_max_abs.is_finite();

    if snapshot.sanitized_non_finite_count > 0 || has_non_finite_metric {
        return PlatformComplianceEntry {
            target,
            legacy_platform: spec.legacy_platform,
            verdict: BridgeVerdict::Reject,
            reason: BridgeReasonCode::NonFiniteSamplesDetected,
            gain_adjustment_db: 0.0,
            projected_lufs: snapshot.integrated_lufs,
            projected_true_peak_dbtp: snapshot.true_peak_dbtp,
            passes_true_peak: false,
            passes_lra: false,
            dynamic_penalty_applied: false,
            blocks_release: true,
        };
    }

    let silent_track = snapshot.is_all_silent || snapshot.frames_processed == 0;
    let raw_gain_db = if !silent_track && snapshot.integrated_lufs.is_finite() {
        spec.target_lufs - snapshot.integrated_lufs
    } else {
        0.0
    };
    let gain_adjustment_db = normalize_zero(if raw_gain_db < 0.0 {
        if spec.penalize_over_loudness {
            raw_gain_db
        } else {
            0.0
        }
    } else if raw_gain_db > 0.0 && spec.boost_under_loudness && !spec.turn_down_only {
        let max_headroom = spec.max_true_peak_dbtp - snapshot.true_peak_dbtp;
        if max_headroom.is_finite() && max_headroom < raw_gain_db {
            max_headroom.max(0.0)
        } else {
            raw_gain_db
        }
    } else {
        0.0
    });

    let projected_lufs = if snapshot.integrated_lufs.is_finite() {
        normalize_zero(snapshot.integrated_lufs + gain_adjustment_db)
    } else {
        snapshot.integrated_lufs
    };
    let projected_true_peak_dbtp = if snapshot.true_peak_dbtp.is_finite() {
        normalize_zero(snapshot.true_peak_dbtp + gain_adjustment_db)
    } else {
        snapshot.true_peak_dbtp
    };

    let dynamic_penalty_applied = gain_adjustment_db < -0.05;
    let passes_true_peak = projected_true_peak_dbtp <= spec.max_true_peak_dbtp + 0.05;
    let passes_lra = snapshot.lra_lu <= spec.max_lra_lu + 0.05;

    let (verdict, reason) = if snapshot.clipped_samples > 0 {
        (BridgeVerdict::Reject, BridgeReasonCode::ClippingDetected)
    } else if !passes_true_peak {
        (BridgeVerdict::Reject, BridgeReasonCode::TruePeakExceeded)
    } else if silent_track {
        (BridgeVerdict::Warning, BridgeReasonCode::AllSilent)
    } else if !passes_lra {
        (
            BridgeVerdict::Warning,
            BridgeReasonCode::LoudnessRangeExceeded,
        )
    } else if snapshot.intersample_peak_events > 0 {
        (
            BridgeVerdict::Warning,
            BridgeReasonCode::IntersamplePeakDetected,
        )
    } else if snapshot.dc_offset_max_abs > DC_WARNING_THRESHOLD {
        (BridgeVerdict::Warning, BridgeReasonCode::DcOffsetHigh)
    } else {
        (BridgeVerdict::Pass, BridgeReasonCode::Compliant)
    };

    PlatformComplianceEntry {
        target,
        legacy_platform: spec.legacy_platform,
        verdict,
        reason,
        gain_adjustment_db,
        projected_lufs,
        projected_true_peak_dbtp,
        passes_true_peak,
        passes_lra,
        dynamic_penalty_applied,
        blocks_release: verdict.is_blocking(),
    }
}

fn sanitize_sample(sample: f32, non_finite_count: &mut u64) -> f32 {
    if !sample.is_finite() {
        *non_finite_count = non_finite_count.saturating_add(1);
        0.0
    } else if sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        normalize_zero(sample)
    }
}

fn normalize_zero(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

fn catmull_rom(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

fn linear_to_dbtp(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= 1.0e-6 {
        FLOOR_DBTP
    } else {
        normalize_zero(20.0 * linear.log10())
    }
}

fn frames_to_ms(frames: u64, sample_rate_hz: f32) -> u32 {
    let ms = (frames as f64) * 1000.0 / (sample_rate_hz as f64);
    if !ms.is_finite() || ms <= 0.0 {
        0
    } else if ms >= u32::MAX as f64 {
        u32::MAX
    } else {
        ms.round() as u32
    }
}
