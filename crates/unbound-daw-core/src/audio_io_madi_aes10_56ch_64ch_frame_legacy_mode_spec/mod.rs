use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MADI_CHANNELS: u8 = 64;
const LEGACY_MADI_CHANNELS: u8 = 56;
const SUBFRAME_BITS: u32 = 32;
const FOUR_B_FIVE_B_NUM: u32 = 5;
const FOUR_B_FIVE_B_DEN: u32 = 4;
const SYNC_SYMBOL_ENCODED_BITS: u32 = 10;
const LINK_RATE_HZ: u64 = 125_000_000;
const LEGACY_VARISPEED_PPM: u32 = 125_000;
const EXTENDED_VARISPEED_PPM: u32 = 1_000;
const DEFAULT_REQUIRED_FRAMES: u32 = 8;
const MAX_REQUIRED_FRAMES: u32 = 64;
const DEFAULT_GUARD_FRAMES_48K: u32 = 64;
const DEFAULT_GUARD_FRAMES_96K: u32 = 128;
const DEFAULT_GUARD_FRAMES_192K: u32 = 256;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MadiSpecError {
    InvalidSubframeCount(u16),
    InvalidSampleRate(u32),
    InvalidChannelNumber(u8),
    InvalidRequiredFrames(u32),
    InvalidVarispeedPpm {
        mode: MadiChannelMode,
        ppm: u32,
        max_ppm: u32,
    },
    UnsupportedCombination {
        channel_mode: MadiChannelMode,
        frame_mode: MadiFrameMode,
        sample_rate_hz: u32,
    },
    LinkBandwidthExceeded {
        required_bps: u64,
        capacity_bps: u64,
    },
    CrcErrorBudgetExceeded {
        errors: u32,
        max_allowed: u32,
    },
    MissingSyncPreamble,
    MissingJkSyncSymbol,
    ChannelLossRejected {
        orphaned_count: usize,
        first_channel: u8,
    },
    DetectorFaulted,
    NoLockedMode,
    EmptyRoutingSet,
}

impl fmt::Display for MadiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSubframeCount(n) => {
                write!(f, "无效的 MADI 子帧槽位数：{n}（仅支持 56 或 64）")
            }
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "不支持的 MADI 采样率：{rate} Hz（仅支持 44100/48000/88200/96000/176400/192000）"
                )
            }
            Self::InvalidChannelNumber(ch) => {
                write!(f, "无效的 MADI 通道编号：{ch}（有效范围为 1..=64）")
            }
            Self::InvalidRequiredFrames(n) => {
                write!(f, "无效的连续确认帧数阈值：{n}（有效范围为 1..=64）")
            }
            Self::InvalidVarispeedPpm { mode, ppm, max_ppm } => {
                write!(
                    f,
                    "变速偏移超限：{} 模式当前 {} ppm，允许上限 {} ppm",
                    mode.label_zh(),
                    ppm,
                    max_ppm
                )
            }
            Self::UnsupportedCombination {
                channel_mode,
                frame_mode,
                sample_rate_hz,
            } => {
                write!(
                    f,
                    "不支持的 MADI 组合：{} + {} @ {} Hz",
                    channel_mode.label_zh(),
                    frame_mode.label_zh(),
                    sample_rate_hz
                )
            }
            Self::LinkBandwidthExceeded {
                required_bps,
                capacity_bps,
            } => {
                write!(
                    f,
                    "物理链路带宽不足：需要 {required_bps} bps，链路容量 {capacity_bps} bps"
                )
            }
            Self::CrcErrorBudgetExceeded {
                errors,
                max_allowed,
            } => {
                write!(
                    f,
                    "帧突发 CRC 错误超限：检测到 {errors} 次，上限 {max_allowed} 次"
                )
            }
            Self::MissingSyncPreamble => write!(f, "缺少 AES10 帧同步前导码"),
            Self::MissingJkSyncSymbol => write!(f, "缺少 4B5B JK 同步符号"),
            Self::ChannelLossRejected {
                orphaned_count,
                first_channel,
            } => {
                write!(
                    f,
                    "严格模式下拒绝会丢失活跃通道的模式切换：受影响 {orphaned_count} 路，起始通道 {first_channel}"
                )
            }
            Self::DetectorFaulted => write!(f, "MADI 自动侦测器处于故障态，请先执行复位"),
            Self::NoLockedMode => write!(f, "当前尚未锁定任何有效的 MADI 帧模式"),
            Self::EmptyRoutingSet => write!(f, "待校验的活跃通道集合为空"),
        }
    }
}

impl Error for MadiSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiChannelMode {
    Ch56Legacy,
    Ch64Extended,
}

impl MadiChannelMode {
    pub fn slots_per_frame(self) -> u16 {
        match self {
            Self::Ch56Legacy => u16::from(LEGACY_MADI_CHANNELS),
            Self::Ch64Extended => u16::from(MAX_MADI_CHANNELS),
        }
    }

    pub fn max_varispeed_ppm(self) -> u32 {
        match self {
            Self::Ch56Legacy => LEGACY_VARISPEED_PPM,
            Self::Ch64Extended => EXTENDED_VARISPEED_PPM,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ch56Legacy => "56 通道传统帧 (AES10-1991)",
            Self::Ch64Extended => "64 通道扩展帧 (AES10-2003)",
        }
    }

    pub fn from_slot_count(slots: u16) -> Result<Self, MadiSpecError> {
        match slots {
            56 => Ok(Self::Ch56Legacy),
            64 => Ok(Self::Ch64Extended),
            other => Err(MadiSpecError::InvalidSubframeCount(other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiFrameMode {
    Frame48k,
    Frame96kNative,
    Frame96kLegacySmux,
    Frame192k,
}

impl MadiFrameMode {
    pub fn speed_multiplier(self) -> u8 {
        match self {
            Self::Frame48k => 1,
            Self::Frame96kNative | Self::Frame96kLegacySmux => 2,
            Self::Frame192k => 4,
        }
    }

    pub fn is_native_96k(self) -> bool {
        matches!(self, Self::Frame96kNative)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Frame48k => "48k 单倍速标准帧",
            Self::Frame96kNative => "96k 原生双倍速帧 (96k Frame)",
            Self::Frame96kLegacySmux => "96k 传统 S/MUX 双帧复用",
            Self::Frame192k => "192k 四倍速帧",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MadiModeKey {
    pub channel_mode: MadiChannelMode,
    pub frame_mode: MadiFrameMode,
}

impl MadiModeKey {
    pub fn new(channel_mode: MadiChannelMode, frame_mode: MadiFrameMode) -> Self {
        Self {
            channel_mode,
            frame_mode,
        }
    }

    pub fn effective_channels(self) -> u8 {
        let base =
            u8::try_from(self.channel_mode.slots_per_frame()).unwrap_or(LEGACY_MADI_CHANNELS);
        base / self.frame_mode.speed_multiplier()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiFrameGeometry {
    pub mode: MadiModeKey,
    pub sample_rate_hz: u32,
    pub slots_per_frame: u16,
    pub effective_audio_channels: u8,
    pub encoded_bits_per_frame: u32,
    pub effective_payload_bps: u64,
    pub encoded_link_bps: u64,
    pub link_utilization_ppm: u32,
    pub guard_frames_on_switch: u32,
}

impl MadiFrameGeometry {
    pub fn compute(
        mode: MadiModeKey,
        sample_rate_hz: u32,
        varispeed_ppm: u32,
    ) -> Result<Self, MadiSpecError> {
        validate_mode_and_rate(mode, sample_rate_hz)?;
        let max_ppm = mode.channel_mode.max_varispeed_ppm();
        if varispeed_ppm > max_ppm {
            return Err(MadiSpecError::InvalidVarispeedPpm {
                mode: mode.channel_mode,
                ppm: varispeed_ppm,
                max_ppm,
            });
        }
        let slots = mode.channel_mode.slots_per_frame();
        let effective_audio_channels = mode.effective_channels();
        let raw_bits_per_frame = u32::from(slots) * SUBFRAME_BITS;
        let encoded_bits_per_frame =
            (raw_bits_per_frame * FOUR_B_FIVE_B_NUM) / FOUR_B_FIVE_B_DEN + SYNC_SYMBOL_ENCODED_BITS;
        let frame_rate_hz =
            u64::from(sample_rate_hz) / u64::from(mode.frame_mode.speed_multiplier());
        let carrier_rate_hz = match mode.frame_mode {
            MadiFrameMode::Frame96kLegacySmux => u64::from(sample_rate_hz),
            _ => frame_rate_hz,
        };
        let adjusted_rate_num =
            u128::from(carrier_rate_hz) * u128::from(1_000_000u64 + u64::from(varispeed_ppm));
        let effective_payload_bps =
            u64::try_from((adjusted_rate_num * u128::from(raw_bits_per_frame)) / 1_000_000u128)
                .unwrap_or(u64::MAX);
        let encoded_link_bps =
            u64::try_from((adjusted_rate_num * u128::from(encoded_bits_per_frame)) / 1_000_000u128)
                .unwrap_or(u64::MAX);
        let link_utilization_ppm = u32::try_from(
            (u128::from(encoded_link_bps) * 1_000_000u128) / u128::from(LINK_RATE_HZ),
        )
        .unwrap_or(u32::MAX);
        if encoded_link_bps > LINK_RATE_HZ {
            return Err(MadiSpecError::LinkBandwidthExceeded {
                required_bps: encoded_link_bps,
                capacity_bps: LINK_RATE_HZ,
            });
        }
        let guard_frames_on_switch = match mode.frame_mode {
            MadiFrameMode::Frame48k => DEFAULT_GUARD_FRAMES_48K,
            MadiFrameMode::Frame96kNative | MadiFrameMode::Frame96kLegacySmux => {
                DEFAULT_GUARD_FRAMES_96K
            }
            MadiFrameMode::Frame192k => DEFAULT_GUARD_FRAMES_192K,
        };
        Ok(Self {
            mode,
            sample_rate_hz,
            slots_per_frame: slots,
            effective_audio_channels,
            encoded_bits_per_frame,
            effective_payload_bps,
            encoded_link_bps,
            link_utilization_ppm,
            guard_frames_on_switch,
        })
    }
}

pub fn validate_mode_and_rate(mode: MadiModeKey, sample_rate_hz: u32) -> Result<(), MadiSpecError> {
    let valid_rate = matches!(
        sample_rate_hz,
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
    );
    if !valid_rate {
        return Err(MadiSpecError::InvalidSampleRate(sample_rate_hz));
    }
    let ok = match mode.frame_mode {
        MadiFrameMode::Frame48k => matches!(sample_rate_hz, 44_100 | 48_000),
        MadiFrameMode::Frame96kNative | MadiFrameMode::Frame96kLegacySmux => {
            matches!(sample_rate_hz, 88_200 | 96_000)
        }
        MadiFrameMode::Frame192k => matches!(sample_rate_hz, 176_400 | 192_000),
    };
    if !ok {
        return Err(MadiSpecError::UnsupportedCombination {
            channel_mode: mode.channel_mode,
            frame_mode: mode.frame_mode,
            sample_rate_hz,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetectionPolicy {
    pub required_consecutive_frames: u32,
    pub allow_legacy_56_fallback: bool,
    pub prefer_native_96k_frame: bool,
    pub max_crc_errors_per_burst: u32,
    pub strict_varispeed_limit: bool,
}

impl Default for DetectionPolicy {
    fn default() -> Self {
        Self {
            required_consecutive_frames: DEFAULT_REQUIRED_FRAMES,
            allow_legacy_56_fallback: true,
            prefer_native_96k_frame: true,
            max_crc_errors_per_burst: 0,
            strict_varispeed_limit: true,
        }
    }
}

impl DetectionPolicy {
    pub fn validate(self) -> Result<(), MadiSpecError> {
        if self.required_consecutive_frames == 0
            || self.required_consecutive_frames > MAX_REQUIRED_FRAMES
        {
            return Err(MadiSpecError::InvalidRequiredFrames(
                self.required_consecutive_frames,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameObservation {
    pub frame_seq: u64,
    pub observed_subframes_per_frame: u16,
    pub sync_preamble_ok: bool,
    pub jk_sync_symbol_present: bool,
    pub channel_status_96k_flag: bool,
    pub sample_rate_hz: u32,
    pub aux_channels_active: bool,
    pub crc_error_count: u32,
    pub varispeed_ppm: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorState {
    Searching,
    Probing,
    Locked,
    Holdover,
    Fault,
}

impl DetectorState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Searching => "搜寻同步中",
            Self::Probing => "模式确认中",
            Self::Locked => "已锁定",
            Self::Holdover => "保持过渡中",
            Self::Fault => "故障",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectionEvent {
    pub frame_seq: u64,
    pub previous_state: DetectorState,
    pub new_state: DetectorState,
    pub mode: Option<MadiModeKey>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiAutoDetector {
    policy: DetectionPolicy,
    state: DetectorState,
    locked_mode: Option<MadiModeKey>,
    pending_mode: Option<MadiModeKey>,
    consecutive_hits: u32,
    candidate_counts: BTreeMap<MadiModeKey, u64>,
    holdover_misses: u32,
    history: Vec<DetectionEvent>,
}

impl MadiAutoDetector {
    pub fn new(policy: DetectionPolicy) -> Result<Self, MadiSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            state: DetectorState::Searching,
            locked_mode: None,
            pending_mode: None,
            consecutive_hits: 0,
            candidate_counts: BTreeMap::new(),
            holdover_misses: 0,
            history: Vec::new(),
        })
    }

    pub fn state(&self) -> DetectorState {
        self.state
    }

    pub fn locked_mode(&self) -> Option<MadiModeKey> {
        self.locked_mode
    }

    pub fn candidate_counts(&self) -> &BTreeMap<MadiModeKey, u64> {
        &self.candidate_counts
    }

    pub fn history(&self) -> &[DetectionEvent] {
        &self.history
    }

    pub fn reset(&mut self) {
        self.state = DetectorState::Searching;
        self.locked_mode = None;
        self.pending_mode = None;
        self.consecutive_hits = 0;
        self.candidate_counts.clear();
        self.holdover_misses = 0;
        self.history.clear();
    }

    pub fn infer_mode(&self, obs: &FrameObservation) -> Result<MadiModeKey, MadiSpecError> {
        if !obs.sync_preamble_ok {
            return Err(MadiSpecError::MissingSyncPreamble);
        }
        if !obs.jk_sync_symbol_present {
            return Err(MadiSpecError::MissingJkSyncSymbol);
        }
        if obs.crc_error_count > self.policy.max_crc_errors_per_burst {
            return Err(MadiSpecError::CrcErrorBudgetExceeded {
                errors: obs.crc_error_count,
                max_allowed: self.policy.max_crc_errors_per_burst,
            });
        }
        let mut channel_mode = MadiChannelMode::from_slot_count(obs.observed_subframes_per_frame)?;
        if channel_mode == MadiChannelMode::Ch64Extended
            && !obs.aux_channels_active
            && self.policy.allow_legacy_56_fallback
            && obs.varispeed_ppm > EXTENDED_VARISPEED_PPM
        {
            channel_mode = MadiChannelMode::Ch56Legacy;
        }
        let frame_mode = match obs.sample_rate_hz {
            44_100 | 48_000 => MadiFrameMode::Frame48k,
            88_200 | 96_000 => {
                if obs.channel_status_96k_flag || self.policy.prefer_native_96k_frame {
                    MadiFrameMode::Frame96kNative
                } else {
                    MadiFrameMode::Frame96kLegacySmux
                }
            }
            176_400 | 192_000 => MadiFrameMode::Frame192k,
            other => return Err(MadiSpecError::InvalidSampleRate(other)),
        };
        let mode = MadiModeKey::new(channel_mode, frame_mode);
        if self.policy.strict_varispeed_limit {
            let max_ppm = mode.channel_mode.max_varispeed_ppm();
            if obs.varispeed_ppm > max_ppm {
                return Err(MadiSpecError::InvalidVarispeedPpm {
                    mode: mode.channel_mode,
                    ppm: obs.varispeed_ppm,
                    max_ppm,
                });
            }
        }
        Ok(mode)
    }

    pub fn observe(&mut self, obs: FrameObservation) -> Result<DetectorState, MadiSpecError> {
        if self.state == DetectorState::Fault {
            return Err(MadiSpecError::DetectorFaulted);
        }
        let prev = self.state;
        match self.infer_mode(&obs) {
            Ok(mode) => {
                *self.candidate_counts.entry(mode).or_insert(0) += 1;
                self.holdover_misses = 0;
                if self.locked_mode == Some(mode) {
                    self.state = DetectorState::Locked;
                    self.pending_mode = Some(mode);
                    self.consecutive_hits = self.policy.required_consecutive_frames;
                    if prev != DetectorState::Locked {
                        self.history.push(DetectionEvent {
                            frame_seq: obs.frame_seq,
                            previous_state: prev,
                            new_state: DetectorState::Locked,
                            mode: Some(mode),
                            detail_zh: String::from("恢复锁定至原 MADI 模式"),
                        });
                    }
                    return Ok(self.state);
                }
                if self.pending_mode == Some(mode) {
                    self.consecutive_hits = self.consecutive_hits.saturating_add(1);
                } else {
                    self.pending_mode = Some(mode);
                    self.consecutive_hits = 1;
                }
                if self.consecutive_hits >= self.policy.required_consecutive_frames {
                    self.locked_mode = Some(mode);
                    self.state = DetectorState::Locked;
                    self.history.push(DetectionEvent {
                        frame_seq: obs.frame_seq,
                        previous_state: prev,
                        new_state: DetectorState::Locked,
                        mode: Some(mode),
                        detail_zh: format!(
                            "连续 {} 帧确认完成，锁定 {} / {}",
                            self.consecutive_hits,
                            mode.channel_mode.label_zh(),
                            mode.frame_mode.label_zh()
                        ),
                    });
                } else {
                    self.state = DetectorState::Probing;
                    if prev != DetectorState::Probing {
                        self.history.push(DetectionEvent {
                            frame_seq: obs.frame_seq,
                            previous_state: prev,
                            new_state: DetectorState::Probing,
                            mode: Some(mode),
                            detail_zh: String::from("检测到候选帧模式，进入连续确认阶段"),
                        });
                    }
                }
                Ok(self.state)
            }
            Err(err) => {
                self.consecutive_hits = 0;
                self.pending_mode = None;
                if self.locked_mode.is_some() {
                    self.holdover_misses = self.holdover_misses.saturating_add(1);
                    if self.holdover_misses >= self.policy.required_consecutive_frames {
                        self.state = DetectorState::Fault;
                        self.history.push(DetectionEvent {
                            frame_seq: obs.frame_seq,
                            previous_state: prev,
                            new_state: DetectorState::Fault,
                            mode: self.locked_mode,
                            detail_zh: format!("连续失锁进入故障态：{err}"),
                        });
                    } else {
                        self.state = DetectorState::Holdover;
                        self.history.push(DetectionEvent {
                            frame_seq: obs.frame_seq,
                            previous_state: prev,
                            new_state: DetectorState::Holdover,
                            mode: self.locked_mode,
                            detail_zh: format!("信号抖动进入保持过渡：{err}"),
                        });
                    }
                } else {
                    self.state = DetectorState::Searching;
                }
                Err(err)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchPolicy {
    StrictRejectChannelLoss,
    AllowMuteAndTruncate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiModeSwitchPlan {
    pub from_mode: MadiModeKey,
    pub to_mode: MadiModeKey,
    pub target_geometry: MadiFrameGeometry,
    pub requires_resync: bool,
    pub requires_mute_ramp: bool,
    pub guard_frames: u32,
    pub kept_channels: BTreeSet<u8>,
    pub orphaned_channels: BTreeSet<u8>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadiModeController {
    active_mode: MadiModeKey,
    active_sample_rate_hz: u32,
    active_channels: BTreeSet<u8>,
    switch_count: u64,
}

impl MadiModeController {
    pub fn new(
        initial_mode: MadiModeKey,
        sample_rate_hz: u32,
        active_channels: BTreeSet<u8>,
    ) -> Result<Self, MadiSpecError> {
        let _geom = MadiFrameGeometry::compute(initial_mode, sample_rate_hz, 0)?;
        let cap = initial_mode.effective_channels();
        for &ch in &active_channels {
            if ch == 0 || ch > MAX_MADI_CHANNELS {
                return Err(MadiSpecError::InvalidChannelNumber(ch));
            }
            if ch > cap {
                return Err(MadiSpecError::ChannelLossRejected {
                    orphaned_count: 1,
                    first_channel: ch,
                });
            }
        }
        Ok(Self {
            active_mode: initial_mode,
            active_sample_rate_hz: sample_rate_hz,
            active_channels,
            switch_count: 0,
        })
    }

    pub fn active_mode(&self) -> MadiModeKey {
        self.active_mode
    }

    pub fn active_sample_rate_hz(&self) -> u32 {
        self.active_sample_rate_hz
    }

    pub fn active_channels(&self) -> &BTreeSet<u8> {
        &self.active_channels
    }

    pub fn switch_count(&self) -> u64 {
        self.switch_count
    }

    pub fn plan_switch(
        &self,
        target_mode: MadiModeKey,
        target_sample_rate_hz: u32,
        varispeed_ppm: u32,
        policy: SwitchPolicy,
    ) -> Result<MadiModeSwitchPlan, MadiSpecError> {
        let target_geometry =
            MadiFrameGeometry::compute(target_mode, target_sample_rate_hz, varispeed_ppm)?;
        let target_cap = target_mode.effective_channels();
        let mut kept_channels = BTreeSet::new();
        let mut orphaned_channels = BTreeSet::new();
        for &ch in &self.active_channels {
            if ch <= target_cap {
                kept_channels.insert(ch);
            } else {
                orphaned_channels.insert(ch);
            }
        }
        if policy == SwitchPolicy::StrictRejectChannelLoss && !orphaned_channels.is_empty() {
            let first_channel = orphaned_channels.iter().copied().next().unwrap_or(0);
            return Err(MadiSpecError::ChannelLossRejected {
                orphaned_count: orphaned_channels.len(),
                first_channel,
            });
        }
        let requires_resync =
            self.active_mode != target_mode || self.active_sample_rate_hz != target_sample_rate_hz;
        let requires_mute_ramp = requires_resync || !orphaned_channels.is_empty();
        let guard_frames = if requires_resync {
            target_geometry.guard_frames_on_switch
        } else {
            0
        };
        let fingerprint = compute_plan_fingerprint(
            self.active_mode,
            target_mode,
            target_sample_rate_hz,
            &kept_channels,
            &orphaned_channels,
        );
        Ok(MadiModeSwitchPlan {
            from_mode: self.active_mode,
            to_mode: target_mode,
            target_geometry,
            requires_resync,
            requires_mute_ramp,
            guard_frames,
            kept_channels,
            orphaned_channels,
            fingerprint,
        })
    }

    pub fn apply_switch(&mut self, plan: &MadiModeSwitchPlan) -> Result<(), MadiSpecError> {
        if plan.from_mode != self.active_mode {
            return Err(MadiSpecError::NoLockedMode);
        }
        self.active_mode = plan.to_mode;
        self.active_sample_rate_hz = plan.target_geometry.sample_rate_hz;
        self.active_channels = plan.kept_channels.clone();
        if plan.requires_resync {
            self.switch_count = self.switch_count.saturating_add(1);
        }
        Ok(())
    }

    pub fn verify_invariants(&self) -> Result<(), MadiSpecError> {
        validate_mode_and_rate(self.active_mode, self.active_sample_rate_hz)?;
        let cap = self.active_mode.effective_channels();
        for &ch in &self.active_channels {
            if ch == 0 || ch > cap {
                return Err(MadiSpecError::InvalidChannelNumber(ch));
            }
        }
        Ok(())
    }
}

pub fn summarize_channel_mask(channels: &BTreeSet<u8>) -> Result<(u8, u8, usize), MadiSpecError> {
    if channels.is_empty() {
        return Err(MadiSpecError::EmptyRoutingSet);
    }
    let mut min_ch = MAX_MADI_CHANNELS;
    let mut max_ch = 1u8;
    for &ch in channels {
        if ch == 0 || ch > MAX_MADI_CHANNELS {
            return Err(MadiSpecError::InvalidChannelNumber(ch));
        }
        if ch < min_ch {
            min_ch = ch;
        }
        if ch > max_ch {
            max_ch = ch;
        }
    }
    Ok((min_ch, max_ch, channels.len()))
}

fn compute_plan_fingerprint(
    from: MadiModeKey,
    to: MadiModeKey,
    sample_rate_hz: u32,
    kept: &BTreeSet<u8>,
    orphaned: &BTreeSet<u8>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    let bytes = [
        from.channel_mode.slots_per_frame() as u8,
        from.frame_mode.speed_multiplier(),
        u8::from(from.frame_mode.is_native_96k()),
        to.channel_mode.slots_per_frame() as u8,
        to.frame_mode.speed_multiplier(),
        u8::from(to.frame_mode.is_native_96k()),
    ];
    for b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for b in sample_rate_hz.to_le_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for &ch in kept {
        hash ^= u64::from(ch);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= 0xff;
    hash = hash.wrapping_mul(FNV_PRIME);
    for &ch in orphaned {
        hash ^= u64::from(ch);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
