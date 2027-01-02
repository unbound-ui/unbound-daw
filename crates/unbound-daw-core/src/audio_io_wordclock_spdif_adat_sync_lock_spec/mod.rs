use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const ADAT_BASE_CHANNELS: u16 = 8;
const GAIN_UNITY_BP: u16 = 10000;

pub fn adat_base_channels_per_port() -> u16 {
    ADAT_BASE_CHANNELS
}

pub fn spdif_channels_per_port() -> u16 {
    2
}

pub fn nominal_termination_ohms_x10() -> u16 {
    750
}

pub fn gain_unity_basis_points() -> u16 {
    GAIN_UNITY_BP
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSourceKind {
    InternalCrystal,
    WordClockBnc,
    SpdifCoax,
    SpdifOptical,
    AdatOptical,
}

impl ClockSourceKind {
    pub fn is_external(self) -> bool {
        !matches!(self, Self::InternalCrystal)
    }

    pub fn requires_75_ohm_termination(self) -> bool {
        matches!(self, Self::WordClockBnc | Self::SpdifCoax)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockRole {
    Master,
    Slave,
    FallbackMaster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NominalSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
}

impl NominalSampleRate {
    pub fn hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
        }
    }

    pub fn required_smux(self) -> SmuxMode {
        match self {
            Self::Hz44100 | Self::Hz48000 => SmuxMode::Native1x,
            Self::Hz88200 | Self::Hz96000 => SmuxMode::Smux2,
            Self::Hz176400 | Self::Hz192000 => SmuxMode::Smux4,
        }
    }

    pub fn samples_for_ms(self, duration_ms: u64) -> u64 {
        (u64::from(self.hz()) * duration_ms) / 1000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmuxMode {
    Native1x,
    Smux2,
    Smux4,
}

impl SmuxMode {
    pub fn channels_per_port(self) -> u16 {
        match self {
            Self::Native1x => 8,
            Self::Smux2 => 4,
            Self::Smux4 => 2,
        }
    }

    pub fn slots_per_channel(self) -> u8 {
        match self {
            Self::Native1x => 1,
            Self::Smux2 => 2,
            Self::Smux4 => 4,
        }
    }

    pub fn supports(self, requested: Self) -> bool {
        self >= requested
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TerminationMode {
    HighImpedancePassThrough,
    Terminated75Ohm,
    AutoDetect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LockStatus {
    Locked,
    Holdover,
    Unlocked,
    CarrierAbsent,
}

impl LockStatus {
    pub fn is_locked(self) -> bool {
        matches!(self, Self::Locked)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockHealthSeverity {
    Normal,
    Warning,
    Critical,
    UnlockFault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockAlarmCode {
    SignalCarrierLost,
    PllUnlocked,
    PpmDriftWarning,
    PpmDriftOutOfRange,
    JitterWarning,
    JitterOutOfRange,
    TerminationDoubleLoaded,
    TerminationUnterminated,
    BncVoltageOutOfRange,
    SpdifParityBurst,
    AdatFrameSlip,
    SampleRateMismatch,
    SmuxModeIncompatible,
}

impl ClockAlarmCode {
    pub fn severity(self) -> ClockHealthSeverity {
        match self {
            Self::SignalCarrierLost | Self::PllUnlocked => ClockHealthSeverity::UnlockFault,
            Self::PpmDriftOutOfRange
            | Self::JitterOutOfRange
            | Self::TerminationDoubleLoaded
            | Self::TerminationUnterminated
            | Self::BncVoltageOutOfRange
            | Self::SampleRateMismatch
            | Self::SmuxModeIncompatible => ClockHealthSeverity::Critical,
            _ => ClockHealthSeverity::Warning,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncSpecError {
    InvalidConfig(String),
    DuplicateId(String),
    NotFound(String),
    SourceDisabled(String),
    SmuxCapabilityExceeded {
        port_id: String,
        requested: SmuxMode,
        max_supported: SmuxMode,
    },
    RateLimitExceeded {
        source_id: String,
        rate_hz: u32,
        max_rate_hz: u32,
    },
    InsufficientFoldedChannels {
        requested: u16,
        available: u16,
        rate_hz: u32,
    },
    ChannelMapInvalid {
        logical_channel: u16,
        reason_zh: String,
    },
    TransactionConflict(String),
    InvalidRoleForSource {
        source_id: String,
        role: ClockRole,
    },
    NoFallbackSourceAvailable,
}

impl fmt::Display for SyncSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(m) => write!(f, "参数配置无效：{m}"),
            Self::DuplicateId(id) => write!(f, "标识重复：{id}"),
            Self::NotFound(id) => write!(f, "未找到对象：{id}"),
            Self::SourceDisabled(id) => write!(f, "目标时钟源已禁用：{id}"),
            Self::SmuxCapabilityExceeded {
                port_id,
                requested,
                max_supported,
            } => {
                write!(
                    f,
                    "端口 {port_id} 不支持 {requested:?}，最高支持 {max_supported:?}"
                )
            }
            Self::RateLimitExceeded {
                source_id,
                rate_hz,
                max_rate_hz,
            } => {
                write!(
                    f,
                    "时钟源 {source_id} 请求 {rate_hz} Hz 超过接口上限 {max_rate_hz} Hz"
                )
            }
            Self::InsufficientFoldedChannels {
                requested,
                available,
                rate_hz,
            } => {
                write!(
                    f,
                    "{rate_hz} Hz 折减后可用仅 {available} 路，不足 {requested} 路"
                )
            }
            Self::ChannelMapInvalid {
                logical_channel,
                reason_zh,
            } => {
                write!(f, "逻辑通道 {logical_channel} 映射非法：{reason_zh}")
            }
            Self::TransactionConflict(m) => write!(f, "热切换事务冲突：{m}"),
            Self::InvalidRoleForSource { source_id, role } => {
                write!(f, "时钟源 {source_id} 与角色 {role:?} 不兼容")
            }
            Self::NoFallbackSourceAvailable => write!(f, "回退链无可用备用时钟源"),
        }
    }
}

impl std::error::Error for SyncSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminationTelemetry {
    pub measured_ohms_x10: u16,
    pub bnc_vpp_mv: u16,
    pub mode: TerminationMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockSignalTelemetry {
    pub carrier_present: bool,
    pub pll_locked: bool,
    pub detected_rate: Option<NominalSampleRate>,
    pub detected_smux: Option<SmuxMode>,
    pub ppm_offset_x100: i32,
    pub rms_jitter_ps: u32,
    pub pk_pk_jitter_ps: u32,
    pub spdif_parity_errors: u32,
    pub adat_frame_slips: u32,
    pub termination: Option<TerminationTelemetry>,
    pub timestamp_us: u64,
}

impl ClockSignalTelemetry {
    pub fn healthy_locked(
        rate: NominalSampleRate,
        smux: Option<SmuxMode>,
        termination: Option<TerminationTelemetry>,
        timestamp_us: u64,
    ) -> Self {
        Self {
            carrier_present: true,
            pll_locked: true,
            detected_rate: Some(rate),
            detected_smux: smux,
            ppm_offset_x100: 0,
            rms_jitter_ps: 120,
            pk_pk_jitter_ps: 360,
            spdif_parity_errors: 0,
            adat_frame_slips: 0,
            termination,
            timestamp_us,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockAlarmThresholds {
    pub ppm_warn_x100: i32,
    pub ppm_critical_x100: i32,
    pub rms_jitter_warn_ps: u32,
    pub rms_jitter_critical_ps: u32,
    pub min_termination_ohms_x10: u16,
    pub max_termination_ohms_x10: u16,
    pub double_termination_ohms_x10: u16,
    pub min_bnc_vpp_mv: u16,
    pub max_bnc_vpp_mv: u16,
    pub spdif_parity_burst_limit: u32,
    pub adat_frame_slip_limit: u32,
}

impl ClockAlarmThresholds {
    pub fn default_studio() -> Self {
        Self {
            ppm_warn_x100: 2500,
            ppm_critical_x100: 10000,
            rms_jitter_warn_ps: 500,
            rms_jitter_critical_ps: 2000,
            min_termination_ohms_x10: 675,
            max_termination_ohms_x10: 825,
            double_termination_ohms_x10: 450,
            min_bnc_vpp_mv: 1800,
            max_bnc_vpp_mv: 5500,
            spdif_parity_burst_limit: 4,
            adat_frame_slip_limit: 2,
        }
    }

    pub fn validate(&self) -> Result<(), SyncSpecError> {
        let ok = self.ppm_warn_x100 > 0
            && self.ppm_critical_x100 > self.ppm_warn_x100
            && self.rms_jitter_warn_ps > 0
            && self.rms_jitter_critical_ps > self.rms_jitter_warn_ps
            && self.double_termination_ohms_x10 < self.min_termination_ohms_x10
            && self.min_termination_ohms_x10 < self.max_termination_ohms_x10
            && self.min_bnc_vpp_mv > 0
            && self.max_bnc_vpp_mv > self.min_bnc_vpp_mv;
        if ok {
            Ok(())
        } else {
            Err(SyncSpecError::InvalidConfig(
                "时钟告警阈值配置不合法".to_string(),
            ))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockAlarmEvent {
    pub source_id: String,
    pub code: ClockAlarmCode,
    pub timestamp_us: u64,
    pub measured_value: i64,
    pub message_zh: String,
}

pub fn evaluate_signal_alarms(
    cfg: &ClockSourceConfig,
    t: &ClockSignalTelemetry,
    expected_rate: NominalSampleRate,
    th: &ClockAlarmThresholds,
) -> Vec<ClockAlarmEvent> {
    use ClockAlarmCode as C;
    let mut out = Vec::new();
    let id = &cfg.source_id;
    let ts = t.timestamp_us;
    let mut add = |code: C, m: i64, msg: &str| {
        out.push(ClockAlarmEvent {
            source_id: id.clone(),
            code,
            timestamp_us: ts,
            measured_value: m,
            message_zh: format!("{id}: {msg}"),
        });
    };

    if cfg.kind.is_external() && !t.carrier_present {
        add(C::SignalCarrierLost, 0, "外部载波信号中断");
    }
    if !t.pll_locked {
        add(C::PllUnlocked, 0, "锁相环失锁");
    }
    let abs_ppm = t.ppm_offset_x100.unsigned_abs() as i32;
    let ppm = i64::from(t.ppm_offset_x100);
    if abs_ppm >= th.ppm_critical_x100 {
        add(C::PpmDriftOutOfRange, ppm, "频偏超限");
    } else if abs_ppm >= th.ppm_warn_x100 {
        add(C::PpmDriftWarning, ppm, "频偏告警");
    }
    let jit = i64::from(t.rms_jitter_ps);
    let pk_lim = th.rms_jitter_critical_ps.saturating_mul(4);
    if t.rms_jitter_ps >= th.rms_jitter_critical_ps || t.pk_pk_jitter_ps >= pk_lim {
        add(C::JitterOutOfRange, jit, "抖动超限");
    } else if t.rms_jitter_ps >= th.rms_jitter_warn_ps {
        add(C::JitterWarning, jit, "抖动告警");
    }
    if cfg.kind.requires_75_ohm_termination()
        && let Some(term) = t.termination
    {
        let (o, oi) = (term.measured_ohms_x10, i64::from(term.measured_ohms_x10));
        if term.mode != TerminationMode::HighImpedancePassThrough {
            if o <= th.double_termination_ohms_x10 || o < th.min_termination_ohms_x10 {
                add(C::TerminationDoubleLoaded, oi, "75Ω重接");
            } else if o > th.max_termination_ohms_x10 {
                add(C::TerminationUnterminated, oi, "75Ω开路");
            }
        }
        let v = term.bnc_vpp_mv;
        if cfg.kind == ClockSourceKind::WordClockBnc
            && (v < th.min_bnc_vpp_mv || v > th.max_bnc_vpp_mv)
        {
            add(C::BncVoltageOutOfRange, i64::from(v), "BNC越界");
        }
    }
    let spdif = matches!(
        cfg.kind,
        ClockSourceKind::SpdifCoax | ClockSourceKind::SpdifOptical
    );
    if spdif && t.spdif_parity_errors > th.spdif_parity_burst_limit {
        add(
            C::SpdifParityBurst,
            i64::from(t.spdif_parity_errors),
            "校验突增",
        );
    }
    if cfg.kind == ClockSourceKind::AdatOptical && t.adat_frame_slips > th.adat_frame_slip_limit {
        add(C::AdatFrameSlip, i64::from(t.adat_frame_slips), "帧滑移");
    }
    if let Some(det) = t.detected_rate
        && det != expected_rate
    {
        add(C::SampleRateMismatch, i64::from(det.hz()), "采样率不匹配");
    }
    if cfg.kind == ClockSourceKind::AdatOptical
        && let Some(sm) = t.detected_smux
        && sm != expected_rate.required_smux()
    {
        add(
            C::SmuxModeIncompatible,
            i64::from(sm.slots_per_channel()),
            "S/MUX不兼容",
        );
    }
    out
}

pub fn compute_worst_severity(codes: &BTreeSet<ClockAlarmCode>) -> ClockHealthSeverity {
    let mut worst = ClockHealthSeverity::Normal;
    for code in codes {
        if code.severity() > worst {
            worst = code.severity();
        }
    }
    worst
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdatPortDescriptor {
    pub port_id: String,
    pub label: String,
    pub max_smux: SmuxMode,
    pub enabled: bool,
    pub optical_link_ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdatChannelMapEntry {
    pub logical_channel: u16,
    pub port_id: String,
    pub port_channel_index: u8,
    pub optical_slots: Vec<u8>,
    pub smux_mode: SmuxMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelFoldingNegotiationRequest {
    pub target_rate: NominalSampleRate,
    pub requested_channels: u16,
    pub allow_partial_folding: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelFoldingNegotiationResult {
    pub target_rate: NominalSampleRate,
    pub negotiated_smux: SmuxMode,
    pub total_available_channels: u16,
    pub active_channel_count: u16,
    pub channel_map: BTreeMap<u16, AdatChannelMapEntry>,
    pub folded_out_channels: Vec<u16>,
    pub warnings_zh: Vec<String>,
}

pub fn negotiate_adat_channel_folding(
    ports: &BTreeMap<String, AdatPortDescriptor>,
    req: ChannelFoldingNegotiationRequest,
) -> Result<ChannelFoldingNegotiationResult, SyncSpecError> {
    let smux = req.target_rate.required_smux();
    let cap = smux.channels_per_port();
    let slots = smux.slots_per_channel();
    let mut channel_map = BTreeMap::new();
    let (mut folded_out_channels, mut warnings_zh) = (Vec::new(), Vec::new());
    let mut avail: u16 = 0;

    for p in ports.values() {
        if !p.enabled || !p.optical_link_ok {
            if p.enabled {
                warnings_zh.push(format!("ADAT端口{}光纤链路未就绪", p.port_id));
            }
            continue;
        }
        if !p.max_smux.supports(smux) {
            return Err(SyncSpecError::SmuxCapabilityExceeded {
                port_id: p.port_id.clone(),
                requested: smux,
                max_supported: p.max_smux,
            });
        }
        avail = avail.saturating_add(cap);
    }

    if req.requested_channels > avail && !req.allow_partial_folding {
        return Err(SyncSpecError::InsufficientFoldedChannels {
            requested: req.requested_channels,
            available: avail,
            rate_hz: req.target_rate.hz(),
        });
    }

    let target = req.requested_channels.min(avail);
    if req.requested_channels > avail {
        warnings_zh.push(format!(
            "{}Hz折减为{avail}路，已按部分折减截断",
            req.target_rate.hz()
        ));
    }

    let (mut next_ch, mut base) = (0u16, 0u16);
    for p in ports.values().filter(|p| p.enabled && p.optical_link_ok) {
        for ch in 0..cap {
            if next_ch < target {
                let s = (ch as u8) * slots;
                channel_map.insert(
                    next_ch,
                    AdatChannelMapEntry {
                        logical_channel: next_ch,
                        port_id: p.port_id.clone(),
                        port_channel_index: ch as u8,
                        optical_slots: (s..s + slots).collect(),
                        smux_mode: smux,
                    },
                );
                next_ch = next_ch.saturating_add(1);
            }
        }
        folded_out_channels.extend((cap..ADAT_BASE_CHANNELS).map(|i| base.saturating_add(i)));
        base = base.saturating_add(ADAT_BASE_CHANNELS);
    }

    validate_adat_channel_map(req.target_rate, &channel_map)?;
    Ok(ChannelFoldingNegotiationResult {
        target_rate: req.target_rate,
        negotiated_smux: smux,
        total_available_channels: avail,
        active_channel_count: next_ch,
        channel_map,
        folded_out_channels,
        warnings_zh,
    })
}

pub fn validate_adat_channel_map(
    rate: NominalSampleRate,
    channel_map: &BTreeMap<u16, AdatChannelMapEntry>,
) -> Result<(), SyncSpecError> {
    let smux = rate.required_smux();
    let slots = smux.slots_per_channel();
    let mut used: BTreeMap<String, BTreeSet<u8>> = BTreeMap::new();
    let bad = |ch, msg: String| {
        Err(SyncSpecError::ChannelMapInvalid {
            logical_channel: ch,
            reason_zh: msg,
        })
    };

    for (&ch, e) in channel_map {
        if ch != e.logical_channel || e.smux_mode != smux {
            return bad(ch, "通道索引或S/MUX模式不匹配".to_string());
        }
        if e.optical_slots.len() != usize::from(slots) {
            return bad(
                ch,
                format!("时隙数{}与要求{slots}不符", e.optical_slots.len()),
            );
        }
        let set = used.entry(e.port_id.clone()).or_default();
        for &s in &e.optical_slots {
            if u16::from(s) >= ADAT_BASE_CHANNELS || !set.insert(s) {
                return bad(ch, format!("光纤时隙{s}越界或重叠"));
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MuteProtectionPolicy {
    pub fade_out_samples: u32,
    pub hold_mute_window_ms: u64,
    pub stable_relock_window_ms: u64,
    pub fade_in_samples: u32,
    pub max_unmute_ppm_x100: i32,
    pub max_unmute_jitter_ps: u32,
}

impl MuteProtectionPolicy {
    pub fn default_studio() -> Self {
        Self {
            fade_out_samples: 256,
            hold_mute_window_ms: 120,
            stable_relock_window_ms: 250,
            fade_in_samples: 512,
            max_unmute_ppm_x100: 2500,
            max_unmute_jitter_ps: 500,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteGateState {
    Open,
    FadingOut { remaining_samples: u32 },
    MutedHold { elapsed_ms: u64 },
    AwaitingStableRelock { stable_ms: u64 },
    FadingIn { remaining_samples: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuteProtectionController {
    policy: MuteProtectionPolicy,
    state: MuteGateState,
    unlock_count: u64,
}

impl MuteProtectionController {
    pub fn new(policy: MuteProtectionPolicy) -> Result<Self, SyncSpecError> {
        let valid = policy.hold_mute_window_ms > 0
            && policy.stable_relock_window_ms > 0
            && policy.max_unmute_ppm_x100 > 0
            && policy.max_unmute_jitter_ps > 0;
        if !valid {
            return Err(SyncSpecError::InvalidConfig(
                "静音保护窗口与门限必须大于0".to_string(),
            ));
        }
        Ok(Self {
            policy,
            state: MuteGateState::Open,
            unlock_count: 0,
        })
    }

    pub fn state(&self) -> MuteGateState {
        self.state
    }

    pub fn unlock_count(&self) -> u64 {
        self.unlock_count
    }

    pub fn is_audio_muted(&self) -> bool {
        matches!(
            self.state,
            MuteGateState::MutedHold { .. } | MuteGateState::AwaitingStableRelock { .. }
        )
    }

    pub fn gain_basis_points(&self) -> u16 {
        use MuteGateState as M;
        let p = &self.policy;
        match self.state {
            M::Open => GAIN_UNITY_BP,
            M::FadingOut { remaining_samples } if p.fade_out_samples > 0 => {
                ((u64::from(remaining_samples) * u64::from(GAIN_UNITY_BP))
                    / u64::from(p.fade_out_samples)) as u16
            }
            M::FadingIn { remaining_samples } if p.fade_in_samples > 0 => {
                let done = p.fade_in_samples.saturating_sub(remaining_samples);
                ((u64::from(done) * u64::from(GAIN_UNITY_BP)) / u64::from(p.fade_in_samples)) as u16
            }
            M::FadingIn { .. } => GAIN_UNITY_BP,
            _ => 0,
        }
    }

    pub fn trigger_unlock_mute(&mut self) {
        self.unlock_count = self.unlock_count.saturating_add(1);
        self.state = if self.policy.fade_out_samples == 0 || self.is_audio_muted() {
            MuteGateState::MutedHold { elapsed_ms: 0 }
        } else {
            MuteGateState::FadingOut {
                remaining_samples: self.policy.fade_out_samples,
            }
        };
    }

    pub fn step(
        &mut self,
        delta_ms: u64,
        rate: NominalSampleRate,
        clock_locked: bool,
        ppm_x100: i32,
        jitter_ps: u32,
    ) -> MuteGateState {
        use MuteGateState as M;
        let samples = rate.samples_for_ms(delta_ms);
        let p = &self.policy;
        let stable = clock_locked
            && (ppm_x100.unsigned_abs() as i32) <= p.max_unmute_ppm_x100
            && jitter_ps <= p.max_unmute_jitter_ps;
        if !clock_locked && matches!(self.state, M::Open | M::FadingIn { .. }) {
            self.trigger_unlock_mute();
            return self.state;
        }
        self.state = match self.state {
            M::Open => M::Open,
            M::FadingOut { remaining_samples } => {
                if samples >= u64::from(remaining_samples) {
                    M::MutedHold { elapsed_ms: 0 }
                } else {
                    M::FadingOut {
                        remaining_samples: remaining_samples - (samples as u32),
                    }
                }
            }
            M::MutedHold { elapsed_ms } => {
                let next = elapsed_ms.saturating_add(delta_ms);
                if next >= p.hold_mute_window_ms {
                    M::AwaitingStableRelock { stable_ms: 0 }
                } else {
                    M::MutedHold { elapsed_ms: next }
                }
            }
            M::AwaitingStableRelock { .. } if !stable => M::AwaitingStableRelock { stable_ms: 0 },
            M::AwaitingStableRelock { stable_ms } => {
                let next = stable_ms.saturating_add(delta_ms);
                if next < p.stable_relock_window_ms {
                    M::AwaitingStableRelock { stable_ms: next }
                } else if p.fade_in_samples == 0 {
                    M::Open
                } else {
                    M::FadingIn {
                        remaining_samples: p.fade_in_samples,
                    }
                }
            }
            M::FadingIn { .. } if !stable => {
                self.trigger_unlock_mute();
                self.state
            }
            M::FadingIn { remaining_samples } => {
                if samples >= u64::from(remaining_samples) {
                    M::Open
                } else {
                    M::FadingIn {
                        remaining_samples: remaining_samples - (samples as u32),
                    }
                }
            }
        };
        self.state
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSourceConfig {
    pub source_id: String,
    pub kind: ClockSourceKind,
    pub priority_rank: u16,
    pub enabled: bool,
    pub allow_auto_fallback: bool,
    pub allow_auto_reclaim: bool,
    pub termination_mode: TerminationMode,
    pub max_sample_rate: NominalSampleRate,
    pub max_smux: SmuxMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSourceRuntimeState {
    pub config: ClockSourceConfig,
    pub lock_status: LockStatus,
    pub detected_rate: Option<NominalSampleRate>,
    pub last_telemetry: Option<ClockSignalTelemetry>,
    pub active_alarms: BTreeSet<ClockAlarmCode>,
    pub worst_severity: ClockHealthSeverity,
    pub consecutive_stable_ms: u64,
    pub consecutive_fault_ms: u64,
}

impl ClockSourceRuntimeState {
    pub fn new(config: ClockSourceConfig, initial_rate: NominalSampleRate) -> Self {
        let ext = config.kind.is_external();
        let lock_status = if ext {
            LockStatus::CarrierAbsent
        } else {
            LockStatus::Locked
        };
        Self {
            config,
            lock_status,
            detected_rate: if ext { None } else { Some(initial_rate) },
            last_telemetry: None,
            active_alarms: BTreeSet::new(),
            worst_severity: ClockHealthSeverity::Normal,
            consecutive_stable_ms: 0,
            consecutive_fault_ms: 0,
        }
    }

    pub fn is_healthy_candidate(&self, target_rate: NominalSampleRate) -> bool {
        if !self.config.enabled || self.config.max_sample_rate.hz() < target_rate.hz() {
            return false;
        }
        if !self.config.kind.is_external() {
            return true;
        }
        if !self.lock_status.is_locked() || self.worst_severity >= ClockHealthSeverity::Critical {
            return false;
        }
        if let Some(det) = self.detected_rate
            && det != target_rate
        {
            return false;
        }
        self.config.kind != ClockSourceKind::AdatOptical
            || self.config.max_smux.supports(target_rate.required_smux())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FallbackPolicy {
    pub reclaim_enabled: bool,
    pub reclaim_hysteresis_ms: u64,
    pub holdover_budget_ms: u64,
    pub fallback_to_internal_on_exhaustion: bool,
}

impl FallbackPolicy {
    pub fn default_studio() -> Self {
        Self {
            reclaim_enabled: true,
            reclaim_hysteresis_ms: 3000,
            holdover_budget_ms: 500,
            fallback_to_internal_on_exhaustion: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackDecision {
    pub selected_source_id: String,
    pub selected_role: ClockRole,
    pub switch_required: bool,
    pub forced_internal_fallback: bool,
    pub reason_zh: String,
}

pub fn evaluate_priority_fallback(
    sources: &BTreeMap<String, ClockSourceRuntimeState>,
    active_id: &str,
    active_rate: NominalSampleRate,
    policy: &FallbackPolicy,
) -> Result<FallbackDecision, SyncSpecError> {
    let mut ranked: Vec<&ClockSourceRuntimeState> = sources.values().collect();
    ranked.sort_by_key(|s| (s.config.priority_rank, s.config.source_id.as_str()));

    let mut eligible_ext = Vec::new();
    let mut internal_src = None;
    for st in &ranked {
        let id = &st.config.source_id;
        if !st.config.kind.is_external() && st.config.enabled {
            internal_src = Some(*st);
        }
        let ok = st.config.enabled
            && (st.config.allow_auto_fallback || id == active_id)
            && st.is_healthy_candidate(active_rate);
        if ok && st.config.kind.is_external() {
            eligible_ext.push(*st);
        }
    }

    let dec = |id: &str, role: ClockRole, sw: bool, fb: bool, reason_zh: String| FallbackDecision {
        selected_source_id: id.to_string(),
        selected_role: role,
        switch_required: sw,
        forced_internal_fallback: fb,
        reason_zh,
    };

    let current = sources.get(active_id);
    if let Some(c) = current
        && c.is_healthy_candidate(active_rate)
    {
        if policy.reclaim_enabled {
            for hi in &eligible_ext {
                if hi.config.priority_rank < c.config.priority_rank
                    && hi.config.allow_auto_reclaim
                    && hi.consecutive_stable_ms >= policy.reclaim_hysteresis_ms
                {
                    let id = &hi.config.source_id;
                    let m = format!("高优先级时钟{id}达防抖窗口，触发回切");
                    return Ok(dec(id, ClockRole::Slave, true, false, m));
                }
            }
        }
        let role = if c.config.kind.is_external() {
            ClockRole::Slave
        } else {
            ClockRole::Master
        };
        let id = &c.config.source_id;
        return Ok(dec(id, role, false, false, format!("时钟{id}健康锁定")));
    }

    if let Some(c) = current
        && c.config.kind.is_external()
        && c.lock_status == LockStatus::Holdover
        && c.consecutive_fault_ms < policy.holdover_budget_ms
    {
        let id = &c.config.source_id;
        return Ok(dec(
            id,
            ClockRole::Slave,
            false,
            false,
            format!("时钟{id}处于保持窗口"),
        ));
    }

    if let Some(best) = eligible_ext.first() {
        let id = &best.config.source_id;
        let m = format!("原时钟{active_id}异常，回退至{id}");
        return Ok(dec(id, ClockRole::Slave, id != active_id, false, m));
    }

    if policy.fallback_to_internal_on_exhaustion
        && let Some(int_s) = internal_src
    {
        let id = &int_s.config.source_id;
        let m = format!("外部时钟全部不可用，回退至{id}");
        return Ok(dec(id, ClockRole::FallbackMaster, id != active_id, true, m));
    }
    Err(SyncSpecError::NoFallbackSourceAvailable)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HotSwitchState {
    Idle,
    ValidatingTarget,
    NegotiatingChannels,
    EngagingMute,
    SwitchingClockDomain,
    AwaitingTargetLock,
    VerifyingStability,
    FadingInAudio,
    Committed,
    RollingBack,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotSwitchRequest {
    pub transaction_id: u64,
    pub target_source_id: String,
    pub target_role: ClockRole,
    pub target_sample_rate: NominalSampleRate,
    pub requested_adat_channels: u16,
    pub allow_partial_channel_folding: bool,
    pub force_on_warning: bool,
    pub lock_timeout_ms: u64,
    pub requested_at_us: u64,
}

impl HotSwitchRequest {
    pub fn new(
        transaction_id: u64,
        target_source_id: String,
        target_role: ClockRole,
        target_sample_rate: NominalSampleRate,
        requested_adat_channels: u16,
        requested_at_us: u64,
    ) -> Self {
        Self {
            transaction_id,
            target_source_id,
            target_role,
            target_sample_rate,
            requested_adat_channels,
            allow_partial_channel_folding: false,
            force_on_warning: false,
            lock_timeout_ms: 1500,
            requested_at_us,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotSwitchTransaction {
    pub transaction_id: u64,
    pub request: HotSwitchRequest,
    pub prev_source_id: String,
    pub prev_role: ClockRole,
    pub prev_sample_rate: NominalSampleRate,
    pub prev_adat_channels: u16,
    pub negotiated_channels: Option<ChannelFoldingNegotiationResult>,
    pub state: HotSwitchState,
    pub wait_elapsed_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncDiagnosticsReport {
    pub active_source_id: String,
    pub active_smux_mode: SmuxMode,
    pub active_adat_channels: u16,
    pub overall_severity: ClockHealthSeverity,
    pub source_statuses: BTreeMap<String, LockStatus>,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct ClockSyncCoordinator {
    sources: BTreeMap<String, ClockSourceRuntimeState>,
    adat_ports: BTreeMap<String, AdatPortDescriptor>,
    active_source_id: String,
    active_role: ClockRole,
    active_sample_rate: NominalSampleRate,
    active_channel_map: BTreeMap<u16, AdatChannelMapEntry>,
    thresholds: ClockAlarmThresholds,
    fallback_policy: FallbackPolicy,
    mute_controller: MuteProtectionController,
    active_transaction: Option<HotSwitchTransaction>,
}

impl ClockSyncCoordinator {
    pub fn new(
        internal_source_id: String,
        initial_rate: NominalSampleRate,
        thresholds: ClockAlarmThresholds,
        mute_policy: MuteProtectionPolicy,
        fallback_policy: FallbackPolicy,
    ) -> Result<Self, SyncSpecError> {
        thresholds.validate()?;
        if (fallback_policy.reclaim_enabled && fallback_policy.reclaim_hysteresis_ms == 0)
            || internal_source_id.trim().is_empty()
        {
            return Err(SyncSpecError::InvalidConfig("初始化参数无效".to_string()));
        }
        let mute_controller = MuteProtectionController::new(mute_policy)?;
        let internal_cfg = ClockSourceConfig {
            source_id: internal_source_id.clone(),
            kind: ClockSourceKind::InternalCrystal,
            priority_rank: u16::MAX,
            enabled: true,
            allow_auto_fallback: true,
            allow_auto_reclaim: false,
            termination_mode: TerminationMode::HighImpedancePassThrough,
            max_sample_rate: NominalSampleRate::Hz192000,
            max_smux: SmuxMode::Smux4,
        };
        let mut sources = BTreeMap::new();
        sources.insert(
            internal_source_id.clone(),
            ClockSourceRuntimeState::new(internal_cfg, initial_rate),
        );
        Ok(Self {
            sources,
            adat_ports: BTreeMap::new(),
            active_source_id: internal_source_id,
            active_role: ClockRole::Master,
            active_sample_rate: initial_rate,
            active_channel_map: BTreeMap::new(),
            thresholds,
            fallback_policy,
            mute_controller,
            active_transaction: None,
        })
    }

    pub fn active_source_id(&self) -> &str {
        &self.active_source_id
    }

    pub fn active_sample_rate(&self) -> NominalSampleRate {
        self.active_sample_rate
    }

    pub fn active_channel_map(&self) -> &BTreeMap<u16, AdatChannelMapEntry> {
        &self.active_channel_map
    }

    pub fn register_source(&mut self, cfg: ClockSourceConfig) -> Result<(), SyncSpecError> {
        if cfg.source_id.trim().is_empty() || cfg.priority_rank == 0 {
            return Err(SyncSpecError::InvalidConfig(
                "时钟源标识非空且优先级须大于0".to_string(),
            ));
        }
        if self.sources.contains_key(&cfg.source_id) {
            return Err(SyncSpecError::DuplicateId(cfg.source_id));
        }
        let id = cfg.source_id.clone();
        self.sources.insert(
            id,
            ClockSourceRuntimeState::new(cfg, self.active_sample_rate),
        );
        Ok(())
    }

    pub fn register_adat_port(&mut self, port: AdatPortDescriptor) -> Result<(), SyncSpecError> {
        if port.port_id.trim().is_empty() {
            return Err(SyncSpecError::InvalidConfig(
                "ADAT端口标识不能为空".to_string(),
            ));
        }
        if self.adat_ports.contains_key(&port.port_id) {
            return Err(SyncSpecError::DuplicateId(port.port_id));
        }
        self.adat_ports.insert(port.port_id.clone(), port);
        Ok(())
    }

    pub fn apply_channel_negotiation(
        &mut self,
        request: ChannelFoldingNegotiationRequest,
    ) -> Result<ChannelFoldingNegotiationResult, SyncSpecError> {
        let res = negotiate_adat_channel_folding(&self.adat_ports, request)?;
        self.active_channel_map = res.channel_map.clone();
        Ok(res)
    }

    pub fn ingest_telemetry(
        &mut self,
        source_id: &str,
        t: ClockSignalTelemetry,
        delta_ms: u64,
    ) -> Result<Vec<ClockAlarmEvent>, SyncSpecError> {
        let exp_rate = match &self.active_transaction {
            Some(tx) if tx.request.target_source_id == source_id => tx.request.target_sample_rate,
            _ => self.active_sample_rate,
        };
        let Some(st) = self.sources.get_mut(source_id) else {
            return Err(SyncSpecError::NotFound(source_id.to_string()));
        };
        let alarms = evaluate_signal_alarms(&st.config, &t, exp_rate, &self.thresholds);
        let codes: BTreeSet<ClockAlarmCode> = alarms.iter().map(|a| a.code).collect();
        let worst = compute_worst_severity(&codes);
        let next_lock = if !st.config.kind.is_external() {
            LockStatus::Locked
        } else if !t.carrier_present {
            LockStatus::CarrierAbsent
        } else if t.pll_locked && worst < ClockHealthSeverity::UnlockFault {
            LockStatus::Locked
        } else if st.lock_status.is_locked() && delta_ms < self.fallback_policy.holdover_budget_ms {
            LockStatus::Holdover
        } else {
            LockStatus::Unlocked
        };
        let healthy = next_lock.is_locked() && worst < ClockHealthSeverity::Critical;
        st.consecutive_stable_ms = if healthy {
            st.consecutive_stable_ms.saturating_add(delta_ms)
        } else {
            0
        };
        st.consecutive_fault_ms = if healthy {
            0
        } else {
            st.consecutive_fault_ms.saturating_add(delta_ms)
        };
        st.lock_status = next_lock;
        st.detected_rate = t.detected_rate;
        st.last_telemetry = Some(t);
        st.active_alarms = codes;
        st.worst_severity = worst;
        if source_id == self.active_source_id {
            self.mute_controller.step(
                delta_ms,
                self.active_sample_rate,
                healthy,
                t.ppm_offset_x100,
                t.rms_jitter_ps,
            );
        }
        Ok(alarms)
    }

    pub fn evaluate_fallback(&self) -> Result<FallbackDecision, SyncSpecError> {
        evaluate_priority_fallback(
            &self.sources,
            &self.active_source_id,
            self.active_sample_rate,
            &self.fallback_policy,
        )
    }

    pub fn begin_hot_switch(
        &mut self,
        request: HotSwitchRequest,
    ) -> Result<&HotSwitchTransaction, SyncSpecError> {
        if let Some(ex) = &self.active_transaction {
            return Err(SyncSpecError::TransactionConflict(format!(
                "已有活跃事务 #{}",
                ex.transaction_id
            )));
        }
        let Some(t) = self.sources.get(&request.target_source_id) else {
            return Err(SyncSpecError::NotFound(request.target_source_id));
        };
        let c = &t.config;
        if !c.enabled {
            return Err(SyncSpecError::SourceDisabled(request.target_source_id));
        }
        if matches!(
            (c.kind.is_external(), request.target_role),
            (true, ClockRole::Master | ClockRole::FallbackMaster) | (false, ClockRole::Slave)
        ) {
            return Err(SyncSpecError::InvalidRoleForSource {
                source_id: request.target_source_id,
                role: request.target_role,
            });
        }
        if request.target_sample_rate.hz() > c.max_sample_rate.hz() {
            return Err(SyncSpecError::RateLimitExceeded {
                source_id: c.source_id.clone(),
                rate_hz: request.target_sample_rate.hz(),
                max_rate_hz: c.max_sample_rate.hz(),
            });
        }
        let req_smux = request.target_sample_rate.required_smux();
        if c.kind == ClockSourceKind::AdatOptical && !c.max_smux.supports(req_smux) {
            return Err(SyncSpecError::SmuxCapabilityExceeded {
                port_id: c.source_id.clone(),
                requested: req_smux,
                max_supported: c.max_smux,
            });
        }
        let tx = HotSwitchTransaction {
            transaction_id: request.transaction_id,
            request: request.clone(),
            prev_source_id: self.active_source_id.clone(),
            prev_role: self.active_role,
            prev_sample_rate: self.active_sample_rate,
            prev_adat_channels: self.active_channel_map.len() as u16,
            negotiated_channels: None,
            state: HotSwitchState::ValidatingTarget,
            wait_elapsed_ms: 0,
        };
        self.active_transaction = Some(tx);
        self.active_transaction
            .as_ref()
            .ok_or_else(|| SyncSpecError::TransactionConflict("事务初始化异常".to_string()))
    }

    pub fn advance_hot_switch(
        &mut self,
        _now_us: u64,
        delta_ms: u64,
    ) -> Result<HotSwitchState, SyncSpecError> {
        use HotSwitchState as H;
        let Some(mut tx) = self.active_transaction.take() else {
            return Err(SyncSpecError::TransactionConflict(
                "当前无活跃热切换事务".to_string(),
            ));
        };
        match tx.state {
            H::ValidatingTarget => {
                let bad = match self.sources.get(&tx.request.target_source_id) {
                    Some(st) if !st.config.enabled => true,
                    Some(st)
                        if st.config.kind.is_external()
                            && st.worst_severity >= ClockHealthSeverity::Critical
                            && !tx.request.force_on_warning =>
                    {
                        true
                    }
                    Some(_) => false,
                    None => true,
                };
                if bad {
                    self.rollback_tx(&mut tx);
                } else {
                    tx.state = H::NegotiatingChannels;
                }
            }
            H::NegotiatingChannels => {
                if tx.request.requested_adat_channels == 0 {
                    tx.state = H::EngagingMute;
                } else {
                    let req = ChannelFoldingNegotiationRequest {
                        target_rate: tx.request.target_sample_rate,
                        requested_channels: tx.request.requested_adat_channels,
                        allow_partial_folding: tx.request.allow_partial_channel_folding,
                    };
                    match negotiate_adat_channel_folding(&self.adat_ports, req) {
                        Ok(res) => {
                            tx.negotiated_channels = Some(res);
                            tx.state = H::EngagingMute;
                        }
                        Err(_) => self.rollback_tx(&mut tx),
                    }
                }
            }
            H::EngagingMute => {
                if !self.mute_controller.is_audio_muted() {
                    self.mute_controller.trigger_unlock_mute();
                }
                self.mute_controller
                    .step(delta_ms, self.active_sample_rate, false, 0, 0);
                if self.mute_controller.is_audio_muted() {
                    tx.state = H::SwitchingClockDomain;
                }
            }
            H::SwitchingClockDomain => {
                self.active_source_id = tx.request.target_source_id.clone();
                self.active_role = tx.request.target_role;
                self.active_sample_rate = tx.request.target_sample_rate;
                if let Some(neg) = &tx.negotiated_channels {
                    self.active_channel_map = neg.channel_map.clone();
                }
                tx.wait_elapsed_ms = 0;
                tx.state = H::AwaitingTargetLock;
            }
            H::AwaitingTargetLock => {
                tx.wait_elapsed_ms = tx.wait_elapsed_ms.saturating_add(delta_ms);
                let (locked, _, _) = self.active_telemetry_snapshot();
                if locked {
                    tx.state = H::VerifyingStability;
                } else if tx.wait_elapsed_ms >= tx.request.lock_timeout_ms {
                    self.rollback_tx(&mut tx);
                }
            }
            H::VerifyingStability => {
                let locked = self.step_active_mute(delta_ms);
                if !locked {
                    tx.wait_elapsed_ms = tx.wait_elapsed_ms.saturating_add(delta_ms);
                    if tx.wait_elapsed_ms >= tx.request.lock_timeout_ms {
                        self.rollback_tx(&mut tx);
                    }
                } else if matches!(
                    self.mute_controller.state(),
                    MuteGateState::FadingIn { .. } | MuteGateState::Open
                ) {
                    tx.state = H::FadingInAudio;
                }
            }
            H::FadingInAudio => {
                let locked = self.step_active_mute(delta_ms);
                if matches!(self.mute_controller.state(), MuteGateState::Open) {
                    tx.state = H::Committed;
                } else if !locked {
                    self.rollback_tx(&mut tx);
                }
            }
            _ => {}
        }

        let after = tx.state;
        if !matches!(after, H::Committed | H::RolledBack) {
            self.active_transaction = Some(tx);
        }
        Ok(after)
    }

    fn rollback_tx(&mut self, tx: &mut HotSwitchTransaction) {
        self.active_source_id = tx.prev_source_id.clone();
        self.active_role = tx.prev_role;
        self.active_sample_rate = tx.prev_sample_rate;
        let restore = ChannelFoldingNegotiationRequest {
            target_rate: self.active_sample_rate,
            requested_channels: tx.prev_adat_channels,
            allow_partial_folding: true,
        };
        if let Ok(restored) = negotiate_adat_channel_folding(&self.adat_ports, restore) {
            self.active_channel_map = restored.channel_map;
        }
        tx.state = HotSwitchState::RolledBack;
    }

    fn step_active_mute(&mut self, delta_ms: u64) -> bool {
        let (locked, ppm, jitter) = self.active_telemetry_snapshot();
        self.mute_controller
            .step(delta_ms, self.active_sample_rate, locked, ppm, jitter);
        locked
    }

    fn active_telemetry_snapshot(&self) -> (bool, i32, u32) {
        match self.sources.get(&self.active_source_id) {
            Some(st) if !st.config.kind.is_external() => (true, 0, 50),
            Some(st) => {
                let locked =
                    st.lock_status.is_locked() && st.worst_severity < ClockHealthSeverity::Critical;
                match st.last_telemetry {
                    Some(t) => (locked, t.ppm_offset_x100, t.rms_jitter_ps),
                    None => (false, 0, 0),
                }
            }
            None => (false, 0, 0),
        }
    }

    pub fn diagnostics_report(&self, _now_us: u64) -> SyncDiagnosticsReport {
        let mut source_statuses = BTreeMap::new();
        let mut overall_severity = ClockHealthSeverity::Normal;
        for (id, st) in &self.sources {
            source_statuses.insert(id.clone(), st.lock_status);
            if st.worst_severity > overall_severity {
                overall_severity = st.worst_severity;
            }
        }
        let active_smux_mode = self.active_sample_rate.required_smux();
        let active_adat_channels = self.active_channel_map.len() as u16;
        let summary_zh = format!(
            "时钟源{}（{}Hz，ADAT {}路）",
            self.active_source_id,
            self.active_sample_rate.hz(),
            active_adat_channels
        );
        SyncDiagnosticsReport {
            active_source_id: self.active_source_id.clone(),
            active_smux_mode,
            active_adat_channels,
            overall_severity,
            source_statuses,
            summary_zh,
        }
    }
}

#[cfg(test)]
mod tests;
