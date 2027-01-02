use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const DEFAULT_PROTOCOL_MAGIC: u32 = 0x5544_5738;
const DEFAULT_PROTOCOL_VERSION: u16 = 1;
const FRAME_HEADER_WIRE_BYTES: usize = 64;
const EVENT_RECORD_WIRE_BYTES: usize = 24;

pub type SpecResult<T> = Result<T, SandboxSpecError>;

pub fn default_protocol_magic() -> u32 {
    DEFAULT_PROTOCOL_MAGIC
}

pub fn default_protocol_version() -> u16 {
    DEFAULT_PROTOCOL_VERSION
}

fn fnv1a(mut st: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        st = (st ^ u64::from(*b)).wrapping_mul(FNV1A_PRIME);
    }
    st
}

fn align_up(v: usize, a: usize) -> Option<usize> {
    (a > 0 && a.is_power_of_two())
        .then(|| v.checked_add(a - 1).map(|x| x & !(a - 1)))
        .flatten()
}

fn ensure(ok: bool, err: SandboxSpecError) -> SpecResult<()> {
    if ok { Ok(()) } else { Err(err) }
}

fn cfg_ok(ok: bool, m: &'static str) -> SpecResult<()> {
    ensure(ok, SandboxSpecError::InvalidConfig(m))
}

fn frm_ok(ok: bool, m: &'static str) -> SpecResult<()> {
    ensure(ok, SandboxSpecError::InvalidFrame(m))
}

fn clk_ok(last: u64, now: u64) -> SpecResult<()> {
    ensure(now >= last, SandboxSpecError::ClockRegression(last, now))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SandboxSpecError {
    InvalidConfig(&'static str),
    InvalidFrame(&'static str),
    RingFull(usize, usize),
    RingEmpty,
    InvalidSlotTransition(usize, SlotState, SlotState),
    SequenceMismatch(u64, u64),
    ChecksumMismatch(u64, u64),
    ClockRegression(u64, u64),
    NoValidSnapshot(u64),
    RestartThrottled(u64),
    CircuitBreakerOpen(u64),
    InstanceStateError(u64, &'static str),
}

impl fmt::Display for SandboxSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(m) => write!(f, "沙箱配置无效：{}", m),
            Self::InvalidFrame(m) => write!(f, "音频事件帧校验失败：{}", m),
            Self::RingFull(i, c) => write!(f, "环形队列已满，槽位 {} 不可写（容量 {}）", i, c),
            Self::RingEmpty => write!(f, "环形队列当前无可读槽位"),
            Self::InvalidSlotTransition(i, a, b) => {
                write!(f, "槽位 {} 迁移非法：{:?}->{:?}", i, a, b)
            }
            Self::SequenceMismatch(w, a) => write!(f, "序号不连续：目标 {}，实际 {}", w, a),
            Self::ChecksumMismatch(w, a) => write!(f, "校验和不匹配：目标 {:#x}，实际 {:#x}", w, a),
            Self::ClockRegression(l, c) => write!(f, "单调时钟回退：上次 {}，当前 {}", l, c),
            Self::NoValidSnapshot(id) => write!(f, "实例 {} 无可用健康快照", id),
            Self::RestartThrottled(ts) => write!(f, "重启限流中，最早 {} 微秒后重试", ts),
            Self::CircuitBreakerOpen(ts) => write!(f, "崩溃风暴熔断隔离至 {} 微秒", ts),
            Self::InstanceStateError(id, r) => write!(f, "实例 {} 状态异常：{}", id, r),
        }
    }
}

impl std::error::Error for SandboxSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioSampleLayout {
    PlanarF32,
    InterleavedF32,
    PlanarF64,
}

impl AudioSampleLayout {
    pub fn bytes_per_sample(self) -> usize {
        if matches!(self, Self::PlanarF64) {
            8
        } else {
            4
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolConfig {
    pub protocol_magic: u32,
    pub protocol_version: u16,
    pub max_channels: u16,
    pub max_block_frames: u32,
    pub max_events_per_frame: u16,
    pub sample_rate_hz: u32,
    pub sample_layout: AudioSampleLayout,
    pub cache_line_bytes: usize,
}

impl ProtocolConfig {
    pub fn default_spec() -> Self {
        Self {
            protocol_magic: DEFAULT_PROTOCOL_MAGIC,
            protocol_version: DEFAULT_PROTOCOL_VERSION,
            max_channels: 8,
            max_block_frames: 512,
            max_events_per_frame: 256,
            sample_rate_hz: 48_000,
            sample_layout: AudioSampleLayout::PlanarF32,
            cache_line_bytes: 64,
        }
    }

    pub fn validate(&self) -> SpecResult<()> {
        let ok = self.protocol_magic != 0
            && self.protocol_version != 0
            && (1..=64).contains(&self.max_channels)
            && (1..=16_384).contains(&self.max_block_frames)
            && self.max_events_per_frame <= 4096
            && (8000..=768_000).contains(&self.sample_rate_hz)
            && self.cache_line_bytes.is_power_of_two()
            && (64..=256).contains(&self.cache_line_bytes);
        cfg_ok(ok, "协议参数非法")
    }

    pub fn audio_payload_bytes(&self, ch: u16, frames: u32) -> SpecResult<usize> {
        self.validate()?;
        let ok = ch > 0 && ch <= self.max_channels && frames > 0 && frames <= self.max_block_frames;
        frm_ok(ok, "声道或帧数超限")?;
        usize::from(ch)
            .checked_mul(frames as usize)
            .and_then(|x| x.checked_mul(self.sample_layout.bytes_per_sample()))
            .ok_or(SandboxSpecError::InvalidConfig("音频负载溢出"))
    }

    pub fn aligned_slot_stride_bytes(&self) -> SpecResult<usize> {
        let a = self.audio_payload_bytes(self.max_channels, self.max_block_frames)?;
        let e = usize::from(self.max_events_per_frame) * EVENT_RECORD_WIRE_BYTES;
        let raw = FRAME_HEADER_WIRE_BYTES
            .checked_add(a)
            .and_then(|v| v.checked_add(e));
        let raw = raw.ok_or(SandboxSpecError::InvalidConfig("单槽位溢出"))?;
        align_up(raw, self.cache_line_bytes).ok_or(SandboxSpecError::InvalidConfig("对齐溢出"))
    }

    pub fn total_shm_region_bytes(&self, cap: usize) -> SpecResult<usize> {
        cfg_ok(
            cap.is_power_of_two() && (2..=1024).contains(&cap),
            "队列容量非法",
        )?;
        let ctrl = align_up(256, self.cache_line_bytes)
            .ok_or(SandboxSpecError::InvalidConfig("对齐溢出"))?;
        let stride = self.aligned_slot_stride_bytes()?;
        stride
            .checked_mul(cap)
            .and_then(|r| ctrl.checked_add(r))
            .ok_or(SandboxSpecError::InvalidConfig("总大小溢出"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventKind {
    MidiNoteOn,
    MidiNoteOff,
    MidiControlChange,
    ParameterAutomation,
    TransportSync,
    SysExChunk,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpcEventRecord {
    pub sample_offset: u32,
    pub kind: EventKind,
    pub channel: u8,
    pub param_id: u32,
    pub value_bits: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameHeader {
    pub magic: u32,
    pub version: u16,
    pub sequence: u64,
    pub process_epoch: u32,
    pub channels: u16,
    pub frames: u32,
    pub event_count: u16,
    pub sample_rate_hz: u32,
    pub timestamp_us: u64,
    pub payload_checksum: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioEventFrame {
    pub header: FrameHeader,
    pub audio_samples: Vec<f32>,
    pub events: Vec<IpcEventRecord>,
}

impl AudioEventFrame {
    pub fn build(
        cfg: &ProtocolConfig,
        sequence: u64,
        process_epoch: u32,
        channels: u16,
        frames: u32,
        timestamp_us: u64,
        audio_samples: Vec<f32>,
        events: Vec<IpcEventRecord>,
    ) -> SpecResult<Self> {
        let header = FrameHeader {
            magic: cfg.protocol_magic,
            version: cfg.protocol_version,
            sequence,
            process_epoch,
            channels,
            frames,
            event_count: events.len() as u16,
            sample_rate_hz: cfg.sample_rate_hz,
            timestamp_us,
            payload_checksum: 0,
        };
        let mut frame = Self {
            header,
            audio_samples,
            events,
        };
        frame.header.payload_checksum = frame.compute_checksum();
        frame.verify(cfg)?;
        Ok(frame)
    }

    pub fn compute_checksum(&self) -> u64 {
        let h = &self.header;
        let mut st = [
            &h.magic.to_le_bytes()[..],
            &h.version.to_le_bytes(),
            &h.sequence.to_le_bytes(),
            &h.process_epoch.to_le_bytes(),
            &h.channels.to_le_bytes(),
            &h.frames.to_le_bytes(),
            &h.event_count.to_le_bytes(),
            &h.sample_rate_hz.to_le_bytes(),
            &h.timestamp_us.to_le_bytes(),
        ]
        .into_iter()
        .fold(FNV1A_OFFSET_BASIS, fnv1a);
        for &s in &self.audio_samples {
            let v = if s == 0.0 { 0.0f32 } else { s };
            st = fnv1a(st, &v.to_bits().to_le_bytes());
        }
        for ev in &self.events {
            st = fnv1a(
                fnv1a(st, &ev.sample_offset.to_le_bytes()),
                &[ev.kind as u8, ev.channel],
            );
            st = fnv1a(
                fnv1a(st, &ev.param_id.to_le_bytes()),
                &ev.value_bits.to_le_bytes(),
            );
        }
        st
    }

    pub fn verify(&self, cfg: &ProtocolConfig) -> SpecResult<()> {
        cfg.validate()?;
        let h = &self.header;
        let ok_hdr = h.magic == cfg.protocol_magic
            && h.version == cfg.protocol_version
            && h.sample_rate_hz == cfg.sample_rate_hz
            && h.channels > 0
            && h.channels <= cfg.max_channels
            && h.frames > 0
            && h.frames <= cfg.max_block_frames
            && usize::from(h.event_count) == self.events.len()
            && self.events.len() <= usize::from(cfg.max_events_per_frame);
        frm_ok(ok_hdr, "帧头元数据或事件数量非法")?;
        let wanted = usize::from(h.channels) * (h.frames as usize);
        frm_ok(
            self.audio_samples.len() == wanted && self.audio_samples.iter().all(|s| s.is_finite()),
            "音频样本非法",
        )?;
        frm_ok(
            self.events.iter().all(|ev| ev.sample_offset < h.frames),
            "事件采样偏移越界",
        )?;
        let actual = self.compute_checksum();
        ensure(
            actual == h.payload_checksum,
            SandboxSpecError::ChecksumMismatch(h.payload_checksum, actual),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotState {
    Free,
    HostWriting,
    ReadyForPlugin,
    PluginProcessing,
    ReadyForHost,
    HostReading,
    Quarantined,
    Abandoned,
}

impl SlotState {
    pub fn can_transition_to(self, next: Self) -> bool {
        use SlotState as S;
        match (self, next) {
            (S::Free, S::HostWriting) => true,
            (S::HostWriting, S::ReadyForPlugin | S::Free | S::Abandoned) => true,
            (S::ReadyForPlugin, S::PluginProcessing | S::Abandoned | S::Quarantined) => true,
            (S::PluginProcessing, S::ReadyForHost | S::Abandoned | S::Quarantined) => true,
            (S::ReadyForHost, S::HostReading | S::Abandoned | S::Quarantined) => true,
            (S::HostReading, S::Free | S::Quarantined | S::Abandoned) => true,
            (S::Quarantined | S::Abandoned, S::Free) => true,
            _ => false,
        }
    }

    pub fn is_in_flight(self) -> bool {
        !matches!(self, Self::Free | Self::Quarantined | Self::Abandoned)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RingSlot {
    pub index: usize,
    pub state: SlotState,
    pub sequence: u64,
    pub owner_epoch: u32,
    pub last_transition_us: u64,
    pub frame: Option<AudioEventFrame>,
}

impl RingSlot {
    pub fn transition_to(&mut self, next: SlotState, now_us: u64) -> SpecResult<()> {
        ensure(
            self.state.can_transition_to(next),
            SandboxSpecError::InvalidSlotTransition(self.index, self.state, next),
        )?;
        self.state = next;
        self.last_transition_us = now_us;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpscRingConfig {
    pub capacity: usize,
    pub allow_overwrite_on_overrun: bool,
    pub quarantine_on_checksum_fault: bool,
}

impl SpscRingConfig {
    pub fn default_spec() -> Self {
        Self {
            capacity: 8,
            allow_overwrite_on_overrun: false,
            quarantine_on_checksum_fault: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpscSlotRing {
    pub config: SpscRingConfig,
    pub slots: Vec<RingSlot>,
    pub write_cursor: u64,
    pub process_cursor: u64,
    pub read_cursor: u64,
    pub next_sequence: u64,
    pub active_epoch: u32,
    pub high_water_mark: usize,
}

impl SpscSlotRing {
    pub fn new(config: SpscRingConfig, epoch: u32) -> SpecResult<Self> {
        cfg_ok(
            config.capacity.is_power_of_two() && (2..=1024).contains(&config.capacity),
            "队列容量非法",
        )?;
        let slots = (0..config.capacity)
            .map(|index| RingSlot {
                index,
                state: SlotState::Free,
                sequence: 0,
                owner_epoch: epoch,
                last_transition_us: 0,
                frame: None,
            })
            .collect();
        Ok(Self {
            config,
            slots,
            write_cursor: 0,
            process_cursor: 0,
            read_cursor: 0,
            next_sequence: 1,
            active_epoch: epoch,
            high_water_mark: 0,
        })
    }

    pub fn host_submit_frame(
        &mut self,
        frame: AudioEventFrame,
        protocol: &ProtocolConfig,
        now_us: u64,
    ) -> SpecResult<(usize, u64)> {
        use SlotState as S;
        frame.verify(protocol)?;
        let seq = frame.header.sequence;
        ensure(
            seq == self.next_sequence,
            SandboxSpecError::SequenceMismatch(self.next_sequence, seq),
        )?;
        frm_ok(
            frame.header.process_epoch == self.active_epoch,
            "帧代际与队列不匹配",
        )?;
        let idx = (self.write_cursor as usize) & (self.config.capacity - 1);
        let st = self.slots[idx].state;
        if st != S::Free {
            if self.config.allow_overwrite_on_overrun && st == S::ReadyForPlugin {
                self.slots[idx].transition_to(S::Abandoned, now_us)?;
                self.slots[idx].transition_to(S::Free, now_us)?;
                self.slots[idx].frame = None;
                self.process_cursor += 1;
                self.read_cursor += 1;
            } else {
                return Err(SandboxSpecError::RingFull(idx, self.config.capacity));
            }
        }
        let slot = &mut self.slots[idx];
        slot.owner_epoch = self.active_epoch;
        slot.transition_to(S::HostWriting, now_us)?;
        slot.sequence = seq;
        slot.frame = Some(frame);
        slot.transition_to(S::ReadyForPlugin, now_us)?;
        self.write_cursor += 1;
        self.next_sequence += 1;
        let in_flight = self.slots.iter().filter(|s| s.state.is_in_flight()).count();
        self.high_water_mark = self.high_water_mark.max(in_flight);
        Ok((idx, seq))
    }

    pub fn plugin_claim_next(&mut self, now_us: u64) -> SpecResult<Option<usize>> {
        let idx = (self.process_cursor as usize) & (self.config.capacity - 1);
        if self.process_cursor >= self.write_cursor
            || self.slots[idx].state != SlotState::ReadyForPlugin
        {
            return Ok(None);
        }
        self.slots[idx].transition_to(SlotState::PluginProcessing, now_us)?;
        Ok(Some(idx))
    }

    pub fn plugin_complete_slot(
        &mut self,
        idx: usize,
        processed: AudioEventFrame,
        protocol: &ProtocolConfig,
        now_us: u64,
    ) -> SpecResult<()> {
        use SlotState as S;
        cfg_ok(idx < self.config.capacity, "槽位索引越界")?;
        let cur = self.slots[idx].state;
        ensure(
            cur == S::PluginProcessing,
            SandboxSpecError::InvalidSlotTransition(idx, cur, S::ReadyForHost),
        )?;
        if let Err(err) = processed.verify(protocol) {
            if self.config.quarantine_on_checksum_fault {
                let _ = self.slots[idx].transition_to(S::Quarantined, now_us);
                self.slots[idx].frame = None;
                self.process_cursor += 1;
                self.read_cursor += 1;
            }
            return Err(err);
        }
        let want = self.slots[idx].sequence;
        ensure(
            processed.header.sequence == want,
            SandboxSpecError::SequenceMismatch(want, processed.header.sequence),
        )?;
        self.slots[idx].frame = Some(processed);
        self.slots[idx].transition_to(S::ReadyForHost, now_us)?;
        self.process_cursor += 1;
        Ok(())
    }

    pub fn host_consume_ready(
        &mut self,
        now_us: u64,
    ) -> SpecResult<Option<(usize, AudioEventFrame)>> {
        let idx = (self.read_cursor as usize) & (self.config.capacity - 1);
        if self.read_cursor >= self.process_cursor
            || self.slots[idx].state != SlotState::ReadyForHost
        {
            return Ok(None);
        }
        self.slots[idx].transition_to(SlotState::HostReading, now_us)?;
        let frame = self.slots[idx]
            .frame
            .take()
            .ok_or(SandboxSpecError::RingEmpty)?;
        self.slots[idx].transition_to(SlotState::Free, now_us)?;
        self.read_cursor += 1;
        Ok(Some((idx, frame)))
    }

    pub fn quarantine_slot(&mut self, idx: usize, now_us: u64) -> SpecResult<()> {
        cfg_ok(idx < self.config.capacity, "槽位索引越界")?;
        self.slots[idx].transition_to(SlotState::Quarantined, now_us)?;
        self.slots[idx].frame = None;
        Ok(())
    }

    pub fn abandon_in_flight_and_advance_epoch(&mut self, now_us: u64) -> (u32, usize) {
        let mut count = 0;
        for s in &mut self.slots {
            if s.state.is_in_flight() && s.transition_to(SlotState::Abandoned, now_us).is_ok() {
                s.frame = None;
                count += 1;
            }
        }
        self.active_epoch = self.active_epoch.saturating_add(1);
        self.process_cursor = self.write_cursor;
        self.read_cursor = self.write_cursor;
        (self.active_epoch, count)
    }

    pub fn reclaim_faulted(&mut self, now_us: u64) -> usize {
        let mut count = 0;
        for s in &mut self.slots {
            if matches!(s.state, SlotState::Abandoned | SlotState::Quarantined)
                && s.transition_to(SlotState::Free, now_us).is_ok()
            {
                s.owner_epoch = self.active_epoch;
                s.frame = None;
                count += 1;
            }
        }
        count
    }

    pub fn slot_state_histogram(&self) -> BTreeMap<SlotState, usize> {
        let mut h = BTreeMap::new();
        for s in &self.slots {
            *h.entry(s.state).or_insert(0) += 1;
        }
        h
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WatchdogAlertLevel {
    Healthy,
    Warning,
    Degraded,
    Critical,
    HardKillRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WatchdogAction {
    Continue,
    EmitWarning,
    EnterDegradedMonitoring,
    PrepareBypassAndSnapshot,
    TriggerHardKill,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogConfig {
    pub heartbeat_interval_us: u64,
    pub jitter_tolerance_us: u64,
    pub warning_timeout_us: u64,
    pub degraded_timeout_us: u64,
    pub critical_timeout_us: u64,
    pub hard_kill_timeout_us: u64,
    pub consecutive_miss_hard_kill: u32,
}

impl WatchdogConfig {
    pub fn default_spec() -> Self {
        Self {
            heartbeat_interval_us: 10_000,
            jitter_tolerance_us: 3_000,
            warning_timeout_us: 25_000,
            degraded_timeout_us: 60_000,
            critical_timeout_us: 120_000,
            hard_kill_timeout_us: 250_000,
            consecutive_miss_hard_kill: 25,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatPacket {
    pub worker_pid: u32,
    pub process_epoch: u32,
    pub heartbeat_seq: u64,
    pub sent_at_us: u64,
    pub audio_callback_load_permille: u16,
    pub last_completed_frame_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogEvaluation {
    pub level: WatchdogAlertLevel,
    pub action: WatchdogAction,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct HeartbeatWatchdog {
    pub config: WatchdogConfig,
    pub worker_pid: u32,
    pub process_epoch: u32,
    pub last_heartbeat_us: u64,
    pub last_check_us: u64,
    pub last_heartbeat_seq: u64,
    pub total_heartbeats: u64,
    pub alert_counts: [u64; 4],
    pub current_level: WatchdogAlertLevel,
}

impl HeartbeatWatchdog {
    pub fn new(c: WatchdogConfig, pid: u32, epoch: u32, start_us: u64) -> SpecResult<Self> {
        let valid = pid > 0
            && c.heartbeat_interval_us > 0
            && c.consecutive_miss_hard_kill >= 2
            && c.heartbeat_interval_us < c.warning_timeout_us
            && c.warning_timeout_us < c.degraded_timeout_us
            && c.degraded_timeout_us < c.critical_timeout_us
            && c.critical_timeout_us < c.hard_kill_timeout_us;
        cfg_ok(valid, "看门狗配置或进程号非法")?;
        Ok(Self {
            config: c,
            worker_pid: pid,
            process_epoch: epoch,
            last_heartbeat_us: start_us,
            last_check_us: start_us,
            last_heartbeat_seq: 0,
            total_heartbeats: 0,
            alert_counts: [0; 4],
            current_level: WatchdogAlertLevel::Healthy,
        })
    }

    pub fn record_heartbeat(
        &mut self,
        pkt: &HeartbeatPacket,
        now_us: u64,
    ) -> SpecResult<WatchdogEvaluation> {
        clk_ok(self.last_check_us, now_us)?;
        cfg_ok(
            pkt.worker_pid == self.worker_pid && pkt.process_epoch == self.process_epoch,
            "心跳归属不匹配",
        )?;
        ensure(
            pkt.heartbeat_seq > self.last_heartbeat_seq,
            SandboxSpecError::SequenceMismatch(self.last_heartbeat_seq + 1, pkt.heartbeat_seq),
        )?;
        self.last_heartbeat_us = now_us;
        self.last_check_us = now_us;
        self.last_heartbeat_seq = pkt.heartbeat_seq;
        self.total_heartbeats += 1;
        self.current_level = WatchdogAlertLevel::Healthy;
        let load = pkt.audio_callback_load_permille;
        let reason = if load >= 900 {
            format!("心跳 #{} 负载偏高（千分之 {}）", pkt.heartbeat_seq, load)
        } else {
            format!("收到正常心跳 #{}", pkt.heartbeat_seq)
        };
        Ok(WatchdogEvaluation {
            level: WatchdogAlertLevel::Healthy,
            action: WatchdogAction::Continue,
            reason,
        })
    }

    pub fn evaluate(&mut self, now_us: u64) -> SpecResult<WatchdogEvaluation> {
        use WatchdogAction as A;
        use WatchdogAlertLevel as L;
        clk_ok(self.last_check_us, now_us)?;
        self.last_check_us = now_us;
        let elapsed = now_us - self.last_heartbeat_us;
        let c = &self.config;
        let missed =
            (elapsed.saturating_sub(c.jitter_tolerance_us) / c.heartbeat_interval_us) as u32;
        let (level, action, tag, bucket) =
            if elapsed >= c.hard_kill_timeout_us || missed >= c.consecutive_miss_hard_kill {
                (L::HardKillRequired, A::TriggerHardKill, "触发硬杀", Some(3))
            } else if elapsed >= c.critical_timeout_us {
                (
                    L::Critical,
                    A::PrepareBypassAndSnapshot,
                    "严重超时",
                    Some(2),
                )
            } else if elapsed >= c.degraded_timeout_us {
                (L::Degraded, A::EnterDegradedMonitoring, "降级监控", Some(1))
            } else if elapsed >= c.warning_timeout_us {
                (L::Warning, A::EmitWarning, "延迟告警", Some(0))
            } else {
                (L::Healthy, A::Continue, "心跳正常", None)
            };
        if let Some(b) = bucket {
            self.alert_counts[b] += 1;
        }
        self.current_level = level;
        Ok(WatchdogEvaluation {
            level,
            action,
            reason: format!("进程 {}：{}（{} 微秒）", self.worker_pid, tag, elapsed),
        })
    }

    pub fn reset_for_worker(&mut self, pid: u32, epoch: u32, now_us: u64) -> SpecResult<()> {
        cfg_ok(pid > 0, "子进程编号不能为零")?;
        clk_ok(self.last_check_us, now_us)?;
        self.worker_pid = pid;
        self.process_epoch = epoch;
        self.last_heartbeat_us = now_us;
        self.last_check_us = now_us;
        self.last_heartbeat_seq = 0;
        self.current_level = WatchdogAlertLevel::Healthy;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapshotTriggerReason {
    InitialLoad,
    ParameterCommit,
    PresetChange,
    PeriodicCheckpoint,
    PreBypassEmergency,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginStateSnapshot {
    pub snapshot_id: u64,
    pub plugin_uid: String,
    pub preset_name: String,
    pub captured_at_us: u64,
    pub trigger_reason: SnapshotTriggerReason,
    pub parameters: BTreeMap<u32, i64>,
    pub routing_pins: BTreeSet<u16>,
    pub opaque_chunk: Vec<u8>,
    pub digest: u64,
    pub verified_clean: bool,
}

impl PluginStateSnapshot {
    pub fn compute_digest(&self) -> u64 {
        let mut st = fnv1a(FNV1A_OFFSET_BASIS, &self.snapshot_id.to_le_bytes());
        st = fnv1a(st, self.plugin_uid.as_bytes());
        st = fnv1a(st, self.preset_name.as_bytes());
        st = fnv1a(st, &self.captured_at_us.to_le_bytes());
        st = fnv1a(st, &[self.trigger_reason as u8]);
        for (k, v) in &self.parameters {
            st = fnv1a(fnv1a(st, &k.to_le_bytes()), &v.to_le_bytes());
        }
        for p in &self.routing_pins {
            st = fnv1a(st, &p.to_le_bytes());
        }
        fnv1a(st, &self.opaque_chunk)
    }

    pub fn verify_integrity(&self) -> SpecResult<()> {
        cfg_ok(self.verified_clean, "快照已被标记不可用")?;
        let actual = self.compute_digest();
        ensure(
            actual == self.digest,
            SandboxSpecError::ChecksumMismatch(self.digest, actual),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotStoreConfig {
    pub max_retained_snapshots: usize,
    pub max_chunk_bytes: usize,
    pub max_parameter_count: usize,
}

impl SnapshotStoreConfig {
    pub fn default_spec() -> Self {
        Self {
            max_retained_snapshots: 8,
            max_chunk_bytes: 512 * 1024,
            max_parameter_count: 4096,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SnapshotVault {
    pub config: SnapshotStoreConfig,
    pub plugin_uid: String,
    pub next_snapshot_id: u64,
    pub snapshots: Vec<PluginStateSnapshot>,
}

impl SnapshotVault {
    pub fn new(c: SnapshotStoreConfig, uid: String) -> SpecResult<Self> {
        let valid = (1..=64).contains(&c.max_retained_snapshots)
            && (1..=(4 * 1024 * 1024)).contains(&c.max_chunk_bytes)
            && (1..=16_384).contains(&c.max_parameter_count)
            && !uid.trim().is_empty();
        cfg_ok(valid, "快照库配额或插件标识非法")?;
        Ok(Self {
            config: c,
            plugin_uid: uid,
            next_snapshot_id: 1,
            snapshots: Vec::new(),
        })
    }

    pub fn capture(
        &mut self,
        preset_name: String,
        captured_at_us: u64,
        trigger_reason: SnapshotTriggerReason,
        parameters: BTreeMap<u32, i64>,
        routing_pins: BTreeSet<u16>,
        opaque_chunk: Vec<u8>,
    ) -> SpecResult<u64> {
        cfg_ok(
            parameters.len() <= self.config.max_parameter_count
                && opaque_chunk.len() <= self.config.max_chunk_bytes,
            "快照超限",
        )?;
        let id = self.next_snapshot_id;
        let mut snap = PluginStateSnapshot {
            snapshot_id: id,
            plugin_uid: self.plugin_uid.clone(),
            preset_name,
            captured_at_us,
            trigger_reason,
            parameters,
            routing_pins,
            opaque_chunk,
            digest: 0,
            verified_clean: true,
        };
        snap.digest = snap.compute_digest();
        self.next_snapshot_id += 1;
        self.snapshots.push(snap);
        while self.snapshots.len() > self.config.max_retained_snapshots {
            self.snapshots.remove(0);
        }
        Ok(id)
    }

    pub fn mark_unusable(&mut self, id: u64) -> bool {
        self.snapshots
            .iter_mut()
            .find(|s| s.snapshot_id == id)
            .map(|s| s.verified_clean = false)
            .is_some()
    }

    pub fn corrupt_for_test(&mut self, id: u64) -> bool {
        let Some(s) = self.snapshots.iter_mut().find(|s| s.snapshot_id == id) else {
            return false;
        };
        if let Some(b) = s.opaque_chunk.first_mut() {
            *b ^= 0xff;
        } else {
            s.opaque_chunk.push(0xaa);
        }
        true
    }

    pub fn reload_latest_valid(
        &mut self,
        inst_id: u64,
    ) -> SpecResult<(PluginStateSnapshot, usize)> {
        let mut rolled_back = 0;
        for idx in (0..self.snapshots.len()).rev() {
            if self.snapshots[idx].verify_integrity().is_ok() {
                return Ok((self.snapshots[idx].clone(), rolled_back));
            }
            self.snapshots[idx].verified_clean = false;
            rolled_back += 1;
        }
        Err(SandboxSpecError::NoValidSnapshot(inst_id))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CircuitBreakerState {
    Closed,
    HalfOpenProbe,
    OpenIsolated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrashCause {
    HardKillTimeout,
    ProcessSegfault,
    IpcProtocolCorruption,
    SnapshotReloadFailure,
    AbnormalExitCode(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackoffConfig {
    pub base_delay_us: u64,
    pub max_delay_us: u64,
    pub backoff_multiplier_num: u32,
    pub backoff_multiplier_den: u32,
    pub crash_window_us: u64,
    pub max_crashes_in_window: u32,
    pub circuit_open_cooldown_us: u64,
    pub healthy_reset_uptime_us: u64,
}

impl BackoffConfig {
    pub fn default_spec() -> Self {
        Self {
            base_delay_us: 200_000,
            max_delay_us: 10_000_000,
            backoff_multiplier_num: 2,
            backoff_multiplier_den: 1,
            crash_window_us: 60_000_000,
            max_crashes_in_window: 4,
            circuit_open_cooldown_us: 30_000_000,
            healthy_reset_uptime_us: 20_000_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestartDecision {
    AllowImmediate,
    DelayUntil {
        earliest_restart_us: u64,
        backoff_delay_us: u64,
        attempt_number: u32,
    },
    DenyCircuitOpen {
        cooldown_until_us: u64,
        crashes_in_window: u32,
    },
}

#[derive(Debug, Clone)]
pub struct RestartBackoffLimiter {
    pub config: BackoffConfig,
    pub crash_timestamps_us: Vec<u64>,
    pub consecutive_failures: u32,
    pub circuit_state: CircuitBreakerState,
    pub next_allowed_restart_us: u64,
    pub circuit_open_until_us: u64,
    pub healthy_since_us: Option<u64>,
    pub last_event_us: u64,
}

impl RestartBackoffLimiter {
    pub fn new(c: BackoffConfig) -> SpecResult<Self> {
        let ok = c.base_delay_us > 0
            && c.max_delay_us >= c.base_delay_us
            && c.backoff_multiplier_den > 0
            && c.backoff_multiplier_num > c.backoff_multiplier_den
            && c.crash_window_us > 0
            && c.max_crashes_in_window > 0
            && c.circuit_open_cooldown_us > 0
            && c.healthy_reset_uptime_us > 0;
        cfg_ok(ok, "退避限流或熔断参数非法")?;
        Ok(Self {
            config: c,
            crash_timestamps_us: Vec::new(),
            consecutive_failures: 0,
            circuit_state: CircuitBreakerState::Closed,
            next_allowed_restart_us: 0,
            circuit_open_until_us: 0,
            healthy_since_us: None,
            last_event_us: 0,
        })
    }

    fn advance(&mut self, now_us: u64) -> SpecResult<()> {
        clk_ok(self.last_event_us, now_us)?;
        self.last_event_us = now_us;
        let cut = now_us.saturating_sub(self.config.crash_window_us);
        self.crash_timestamps_us.retain(|ts| *ts >= cut);
        Ok(())
    }

    fn deny_open(&self) -> RestartDecision {
        RestartDecision::DenyCircuitOpen {
            cooldown_until_us: self.circuit_open_until_us,
            crashes_in_window: self.crash_timestamps_us.len() as u32,
        }
    }

    pub fn record_crash(&mut self, _cause: CrashCause, now_us: u64) -> SpecResult<RestartDecision> {
        use CircuitBreakerState as C;
        self.advance(now_us)?;
        self.healthy_since_us = None;
        self.consecutive_failures += 1;
        self.crash_timestamps_us.push(now_us);
        let c = &self.config;
        if self.circuit_state == C::HalfOpenProbe
            || (self.crash_timestamps_us.len() as u32) >= c.max_crashes_in_window
        {
            self.circuit_state = C::OpenIsolated;
            self.circuit_open_until_us = now_us.saturating_add(c.circuit_open_cooldown_us);
            self.next_allowed_restart_us = self.circuit_open_until_us;
            return Ok(self.deny_open());
        }
        let mut delay = c.base_delay_us;
        for _ in 0..self.consecutive_failures.saturating_sub(1) {
            delay = (delay.saturating_mul(u64::from(c.backoff_multiplier_num))
                / u64::from(c.backoff_multiplier_den))
            .min(c.max_delay_us);
        }
        self.next_allowed_restart_us = now_us.saturating_add(delay);
        Ok(RestartDecision::DelayUntil {
            earliest_restart_us: self.next_allowed_restart_us,
            backoff_delay_us: delay,
            attempt_number: self.consecutive_failures,
        })
    }

    pub fn check_restart_permission(&mut self, now_us: u64) -> SpecResult<RestartDecision> {
        self.advance(now_us)?;
        if self.circuit_state == CircuitBreakerState::OpenIsolated {
            if now_us < self.circuit_open_until_us {
                return Ok(self.deny_open());
            }
            self.circuit_state = CircuitBreakerState::HalfOpenProbe;
            return Ok(RestartDecision::AllowImmediate);
        }
        if now_us < self.next_allowed_restart_us {
            return Ok(RestartDecision::DelayUntil {
                earliest_restart_us: self.next_allowed_restart_us,
                backoff_delay_us: self.next_allowed_restart_us - now_us,
                attempt_number: self.consecutive_failures,
            });
        }
        Ok(RestartDecision::AllowImmediate)
    }

    pub fn mark_restart_launched(&mut self, now_us: u64) -> SpecResult<()> {
        match self.check_restart_permission(now_us)? {
            RestartDecision::AllowImmediate => {
                self.healthy_since_us = Some(now_us);
                Ok(())
            }
            RestartDecision::DelayUntil {
                earliest_restart_us,
                ..
            } => Err(SandboxSpecError::RestartThrottled(earliest_restart_us)),
            RestartDecision::DenyCircuitOpen {
                cooldown_until_us, ..
            } => Err(SandboxSpecError::CircuitBreakerOpen(cooldown_until_us)),
        }
    }

    pub fn notify_healthy_heartbeat(&mut self, now_us: u64) -> SpecResult<CircuitBreakerState> {
        self.advance(now_us)?;
        let since = *self.healthy_since_us.get_or_insert(now_us);
        if now_us.saturating_sub(since) >= self.config.healthy_reset_uptime_us {
            self.force_manual_reset(now_us)?;
        }
        Ok(self.circuit_state)
    }

    pub fn force_manual_reset(&mut self, now_us: u64) -> SpecResult<()> {
        self.advance(now_us)?;
        self.consecutive_failures = 0;
        self.circuit_state = CircuitBreakerState::Closed;
        self.next_allowed_restart_us = 0;
        self.circuit_open_until_us = 0;
        self.crash_timestamps_us.clear();
        self.healthy_since_us = Some(now_us);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassFallbackMode {
    ZeroFillSilence,
    DryPassThrough,
    FrozenTailDecay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassPhase {
    ActivePlugin,
    FadingToBypass,
    Bypassed,
    WarmingUpReloadedPlugin,
    FadingToPlugin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BypassConfig {
    pub fallback_mode: BypassFallbackMode,
    pub fade_out_frames: u32,
    pub fade_in_frames: u32,
    pub warmup_blocks_required: u32,
    pub preserve_plugin_latency_samples: u32,
    pub tail_decay_factor_permille: u16,
}

impl BypassConfig {
    pub fn default_spec() -> Self {
        Self {
            fallback_mode: BypassFallbackMode::ZeroFillSilence,
            fade_out_frames: 64,
            fade_in_frames: 64,
            warmup_blocks_required: 2,
            preserve_plugin_latency_samples: 256,
            tail_decay_factor_permille: 920,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HostBypassController {
    pub config: BypassConfig,
    pub phase: BypassPhase,
    pub fade_cursor: u32,
    pub warmup_blocks_completed: u32,
    last_wet_frame: Vec<f32>,
    last_output_frame: Vec<f32>,
}

impl HostBypassController {
    pub fn new(c: BypassConfig) -> SpecResult<Self> {
        let ok = c.fade_out_frames <= 48_000
            && c.fade_in_frames <= 48_000
            && c.warmup_blocks_required <= 128
            && c.tail_decay_factor_permille <= 999;
        cfg_ok(ok, "旁路参数超限")?;
        Ok(Self {
            config: c,
            phase: BypassPhase::ActivePlugin,
            fade_cursor: 0,
            warmup_blocks_completed: 0,
            last_wet_frame: Vec::new(),
            last_output_frame: Vec::new(),
        })
    }

    pub fn engage_bypass(&mut self) {
        use BypassPhase as P;
        if !matches!(self.phase, P::Bypassed | P::FadingToBypass) {
            (self.warmup_blocks_completed, self.fade_cursor) = (0, 0);
            self.phase = if self.config.fade_out_frames == 0 {
                P::Bypassed
            } else {
                P::FadingToBypass
            };
        }
    }

    pub fn begin_reloaded_warmup(&mut self) {
        use BypassPhase as P;
        (self.warmup_blocks_completed, self.fade_cursor) = (0, 0);
        self.phase = match (
            self.config.warmup_blocks_required,
            self.config.fade_in_frames,
        ) {
            (w, _) if w > 0 => P::WarmingUpReloadedPlugin,
            (_, f) if f > 0 => P::FadingToPlugin,
            _ => P::ActivePlugin,
        };
    }

    pub fn record_warmup_block_ready(&mut self) -> BypassPhase {
        use BypassPhase as P;
        if self.phase == P::WarmingUpReloadedPlugin {
            self.warmup_blocks_completed += 1;
            if self.warmup_blocks_completed >= self.config.warmup_blocks_required {
                self.fade_cursor = 0;
                self.phase = if self.config.fade_in_frames == 0 {
                    P::ActivePlugin
                } else {
                    P::FadingToPlugin
                };
            }
        }
        self.phase
    }

    fn step_fade(&mut self, limit: u32, target: BypassPhase) -> f32 {
        self.fade_cursor += 1;
        let p = (self.fade_cursor as f32 / limit.max(1) as f32).min(1.0);
        if self.fade_cursor >= limit {
            self.phase = target;
        }
        p
    }

    pub fn render_block(
        &mut self,
        dry: &[f32],
        wet: &[f32],
        ch: u16,
        out: &mut [f32],
    ) -> SpecResult<(BypassPhase, f32)> {
        use BypassFallbackMode as M;
        use BypassPhase as P;
        let ch_n = usize::from(ch);
        cfg_ok(
            ch_n > 0 && dry.len() == out.len() && wet.len() == out.len() && out.len() % ch_n == 0,
            "旁路缓冲区无效",
        )?;
        let frames = (out.len() / ch_n) as u32;
        if self.last_wet_frame.len() != ch_n {
            self.last_wet_frame = vec![0.0; ch_n];
            self.last_output_frame = vec![0.0; ch_n];
        }
        let mut peak = 0.0f32;
        let decay = f32::from(self.config.tail_decay_factor_permille) / 1000.0;
        for f in 0..(frames as usize) {
            let (wg, fg) = match self.phase {
                P::ActivePlugin => (1.0f32, 0.0f32),
                P::FadingToBypass => {
                    let p = self.step_fade(self.config.fade_out_frames, P::Bypassed);
                    (1.0 - p, p)
                }
                P::Bypassed | P::WarmingUpReloadedPlugin => (0.0f32, 1.0f32),
                P::FadingToPlugin => {
                    let p = self.step_fade(self.config.fade_in_frames, P::ActivePlugin);
                    (p, 1.0 - p)
                }
            };
            for c in 0..ch_n {
                let pos = f * ch_n + c;
                let sw = if wet[pos].is_finite() { wet[pos] } else { 0.0 };
                let sd = if dry[pos].is_finite() { dry[pos] } else { 0.0 };
                if wg > 0.0 && fg == 0.0 {
                    self.last_wet_frame[c] = sw;
                }
                let fb = if fg > 0.0 {
                    match self.config.fallback_mode {
                        M::ZeroFillSilence => 0.0,
                        M::DryPassThrough => sd,
                        M::FrozenTailDecay => {
                            self.last_wet_frame[c] *= decay;
                            self.last_wet_frame[c]
                        }
                    }
                } else {
                    0.0
                };
                let mixed = sw * wg + fb * fg;
                peak = peak.max((mixed - self.last_output_frame[c]).abs());
                self.last_output_frame[c] = mixed;
                out[pos] = mixed;
            }
        }
        Ok((self.phase, peak))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SandboxLifecycleState {
    Running,
    Degraded,
    BypassedAwaitingRestart,
    WarmingUp,
    IsolatedCircuitOpen,
}

#[derive(Debug, Clone)]
pub struct SandboxInstance {
    pub lifecycle_state: SandboxLifecycleState,
    pub ring: SpscSlotRing,
    pub watchdog: HeartbeatWatchdog,
    pub vault: SnapshotVault,
    pub limiter: RestartBackoffLimiter,
    pub bypass: HostBypassController,
}

#[derive(Debug, Clone)]
pub struct PluginSandboxCoordinator {
    pub protocol: ProtocolConfig,
    instances: BTreeMap<u64, SandboxInstance>,
    pub audit_log: Vec<String>,
}

impl PluginSandboxCoordinator {
    pub fn new(protocol: ProtocolConfig) -> SpecResult<Self> {
        protocol.validate()?;
        Ok(Self {
            protocol,
            instances: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn instance(&self, id: u64) -> SpecResult<&SandboxInstance> {
        self.instances
            .get(&id)
            .ok_or(SandboxSpecError::InstanceStateError(id, "未找到实例"))
    }

    pub fn instance_mut(&mut self, id: u64) -> SpecResult<&mut SandboxInstance> {
        self.instances
            .get_mut(&id)
            .ok_or(SandboxSpecError::InstanceStateError(id, "未找到实例"))
    }

    pub fn register_instance(
        &mut self,
        id: u64,
        uid: String,
        pid: u32,
        start_us: u64,
    ) -> SpecResult<()> {
        let dup = self.instances.contains_key(&id);
        ensure(
            !dup,
            SandboxSpecError::InstanceStateError(id, "实例编号重复"),
        )?;
        let inst = SandboxInstance {
            lifecycle_state: SandboxLifecycleState::Running,
            ring: SpscSlotRing::new(SpscRingConfig::default_spec(), 1)?,
            watchdog: HeartbeatWatchdog::new(WatchdogConfig::default_spec(), pid, 1, start_us)?,
            vault: SnapshotVault::new(SnapshotStoreConfig::default_spec(), uid.clone())?,
            limiter: RestartBackoffLimiter::new(BackoffConfig::default_spec())?,
            bypass: HostBypassController::new(BypassConfig::default_spec())?,
        };
        self.instances.insert(id, inst);
        self.audit_log
            .push(format!("[{}#{}] 注册 {}", start_us, id, uid));
        Ok(())
    }

    pub fn tick_watchdog(&mut self, id: u64, now_us: u64) -> SpecResult<WatchdogEvaluation> {
        use WatchdogAction as A;
        let eval = self.instance_mut(id)?.watchdog.evaluate(now_us)?;
        match eval.action {
            A::Continue => {}
            A::EmitWarning => self.audit_log.push(eval.reason.clone()),
            A::EnterDegradedMonitoring | A::PrepareBypassAndSnapshot => {
                self.instance_mut(id)?.lifecycle_state = SandboxLifecycleState::Degraded;
                self.audit_log.push(eval.reason.clone());
            }
            A::TriggerHardKill => {
                let _ = self.report_process_crash(id, CrashCause::HardKillTimeout, now_us)?;
            }
        }
        Ok(eval)
    }

    pub fn report_process_crash(
        &mut self,
        id: u64,
        cause: CrashCause,
        now_us: u64,
    ) -> SpecResult<RestartDecision> {
        use SandboxLifecycleState as St;
        let (dec, ep, ab) = {
            let inst = self.instance_mut(id)?;
            let (ep, ab) = inst.ring.abandon_in_flight_and_advance_epoch(now_us);
            inst.bypass.engage_bypass();
            let dec = inst.limiter.record_crash(cause, now_us)?;
            inst.lifecycle_state = match dec {
                RestartDecision::DenyCircuitOpen { .. } => St::IsolatedCircuitOpen,
                _ => St::BypassedAwaitingRestart,
            };
            (dec, ep, ab)
        };
        self.audit_log
            .push(format!("[{}#{}] 崩溃 作废 {} 代际 {}", now_us, id, ab, ep));
        Ok(dec)
    }

    pub fn attempt_hot_recovery(
        &mut self,
        id: u64,
        new_pid: u32,
        now_us: u64,
    ) -> SpecResult<(u64, usize)> {
        use SandboxLifecycleState as St;
        let (sid, rb, rec, ep) = {
            let inst = self.instance_mut(id)?;
            let can = matches!(
                inst.lifecycle_state,
                St::BypassedAwaitingRestart | St::IsolatedCircuitOpen
            );
            ensure(
                can,
                SandboxSpecError::InstanceStateError(id, "当前状态无需热恢复"),
            )?;
            inst.limiter.mark_restart_launched(now_us)?;
            let rec = inst.ring.reclaim_faulted(now_us);
            let ep = inst.ring.active_epoch;
            let (snap, rb) = inst.vault.reload_latest_valid(id)?;
            inst.watchdog.reset_for_worker(new_pid, ep, now_us)?;
            inst.bypass.begin_reloaded_warmup();
            inst.lifecycle_state = match inst.bypass.phase {
                BypassPhase::ActivePlugin => St::Running,
                _ => St::WarmingUp,
            };
            (snap.snapshot_id, rb, rec, ep)
        };
        self.audit_log.push(format!(
            "[{}#{}] 热恢复 pid={} ep={} rec={} snap={}",
            now_us, id, new_pid, ep, rec, sid
        ));
        Ok((sid, rb))
    }

    pub fn fleet_summary(&self) -> BTreeMap<SandboxLifecycleState, usize> {
        let mut s = BTreeMap::new();
        for i in self.instances.values() {
            *s.entry(i.lifecycle_state).or_insert(0) += 1;
        }
        s
    }
}

#[cfg(test)]
mod tests;
