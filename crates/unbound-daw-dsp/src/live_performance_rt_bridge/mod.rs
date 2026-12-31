#[cfg(test)]
mod tests;

use core::f32::consts::FRAC_PI_2;
use core::fmt;

pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
pub const DEFAULT_FAILOVER_RAMP_MS: f32 = 8.0;
pub const DEFAULT_CROSSFADE_MS: f32 = 10.0;
pub const DEFAULT_HEARTBEAT_TIMEOUT_FRAMES: u64 = 4_800;
pub const MAX_CONTROL_QUEUE_CAPACITY: usize = 16;
pub const MAX_INSERT_SLOTS: usize = 32;
pub const DENORMAL_FLUSH_THRESHOLD: f32 = 1.0e-30;
pub const MAX_SWITCH_PEAK_DELTA: f32 = 0.05;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActiveBusSource {
    PrimaryBus,
    StandbyBus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LowLatencyMode {
    NormalPdc,
    LiveBypassHighLatency { threshold_samples: u32 },
    EmergencyDirect,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct InsertLatencySummary {
    pub effective_latency_samples: u32,
    pub bypassed_insert_count: u16,
    pub active_insert_count: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqualPowerGains {
    pub outgoing: f32,
    pub incoming: f32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SanitizeReport {
    pub non_finite_count: u64,
    pub denormal_flushed_count: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveTransitionIntent {
    pub song_id: u64,
    pub crossfade_ms: f32,
    pub target_latency_us: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveBusSwitchCommand {
    pub target_bus: ActiveBusSource,
    pub ramp_ms: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BridgeCommand {
    Transition(LiveTransitionIntent),
    SwitchBus(LiveBusSwitchCommand),
    SetLowLatencyMode(LowLatencyMode),
    Heartbeat { seq: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BridgeError {
    QueueFull,
    InvalidSampleRate,
    InvalidDuration,
    InvalidChannels,
    InvalidBlockFrames,
    InsertSlotOverflow,
    ChannelCountExceeded,
    BlockFramesExceeded,
}

impl BridgeError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::QueueFull => "实时控制队列已满，指令已丢弃",
            Self::InvalidSampleRate => "采样率无效，必须为有限正数",
            Self::InvalidDuration => "过渡时长无效，必须为有限非负数",
            Self::InvalidChannels => "最大声道数无效，必须大于零",
            Self::InvalidBlockFrames => "最大音频块帧数无效，必须大于零",
            Self::InsertSlotOverflow => "效果器插槽数量超出固定容量上限",
            Self::ChannelCountExceeded => "输入或输出声道数超出桥接容量上限",
            Self::BlockFramesExceeded => "音频块帧数超出桥接预分配上限",
        }
    }
}

impl fmt::Display for BridgeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LivePerformanceTelemetrySnapshot {
    pub effective_latency_samples: u32,
    pub bypassed_insert_count: u16,
    pub active_bus: ActiveBusSource,
    pub crossfade_progress: f32,
    pub sanitized_non_finite_count: u64,
    pub sanitized_denormal_count: u64,
    pub peak_delta_on_switch: f32,
    pub heartbeat_degraded: bool,
    pub direct_bypass_active: bool,
    pub active_song_id: u64,
    pub applied_command_count: u64,
    pub dropped_command_count: u64,
}

#[derive(Clone, Copy, Debug)]
struct FixedCommandRing {
    slots: [Option<BridgeCommand>; MAX_CONTROL_QUEUE_CAPACITY],
    head: usize,
    tail: usize,
    len: usize,
}

impl FixedCommandRing {
    const fn new() -> Self {
        Self {
            slots: [None; MAX_CONTROL_QUEUE_CAPACITY],
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    fn push(&mut self, cmd: BridgeCommand) -> Result<(), BridgeError> {
        if self.len >= MAX_CONTROL_QUEUE_CAPACITY {
            return Err(BridgeError::QueueFull);
        }
        if let Some(slot) = self.slots.get_mut(self.tail) {
            *slot = Some(cmd);
        }
        self.tail = (self.tail + 1) % MAX_CONTROL_QUEUE_CAPACITY;
        self.len = self.len.saturating_add(1);
        Ok(())
    }

    fn pop(&mut self) -> Option<BridgeCommand> {
        if self.len == 0 {
            return None;
        }
        let item = self.slots.get_mut(self.head).and_then(Option::take);
        self.head = (self.head + 1) % MAX_CONTROL_QUEUE_CAPACITY;
        self.len = self.len.saturating_sub(1);
        item
    }

    fn clear(&mut self) {
        for slot in self.slots.iter_mut() {
            *slot = None;
        }
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    const fn len(&self) -> usize {
        self.len
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SongCrossfaderState {
    sample_rate_hz: f32,
    active: bool,
    current_frame: u64,
    total_frames: u64,
    progress: f32,
}

impl SongCrossfaderState {
    const fn new(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            active: false,
            current_frame: 0,
            total_frames: 0,
            progress: 0.0,
        }
    }

    fn begin(&mut self, duration_ms: f32) {
        let frames = ms_to_frames(self.sample_rate_hz, duration_ms);
        if frames == 0 {
            self.active = false;
            self.current_frame = 0;
            self.total_frames = 0;
            self.progress = 1.0;
        } else {
            self.active = true;
            self.current_frame = 0;
            self.total_frames = frames;
            self.progress = 0.0;
        }
    }

    fn next_frame_gains(&mut self) -> EqualPowerGains {
        if self.active && self.total_frames > 0 {
            self.current_frame = self.current_frame.saturating_add(1);
            if self.current_frame >= self.total_frames {
                self.current_frame = self.total_frames;
                self.active = false;
                self.progress = 1.0;
            } else {
                let raw = ((self.current_frame as f64) / (self.total_frames as f64)) as f32;
                self.progress = raw.clamp(0.0, 1.0);
            }
        }
        equal_power_gains(self.progress)
    }

    fn reset(&mut self) {
        self.active = false;
        self.current_frame = 0;
        self.total_frames = 0;
        self.progress = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct AbSwitchState {
    sample_rate_hz: f32,
    active_bus: ActiveBusSource,
    target_bus: ActiveBusSource,
    current_blend: f32,
    start_blend: f32,
    target_blend: f32,
    ramp_frame: u64,
    ramp_total_frames: u64,
    ramping: bool,
}

impl AbSwitchState {
    const fn new(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            active_bus: ActiveBusSource::PrimaryBus,
            target_bus: ActiveBusSource::PrimaryBus,
            current_blend: 0.0,
            start_blend: 0.0,
            target_blend: 0.0,
            ramp_frame: 0,
            ramp_total_frames: 0,
            ramping: false,
        }
    }

    fn command_switch(&mut self, target: ActiveBusSource, ramp_ms: f32) {
        let desired_blend = match target {
            ActiveBusSource::PrimaryBus => 0.0,
            ActiveBusSource::StandbyBus => 1.0,
        };
        self.target_bus = target;
        let frames = ms_to_frames(self.sample_rate_hz, ramp_ms);
        if frames == 0 || (self.current_blend - desired_blend).abs() <= f32::EPSILON {
            self.current_blend = desired_blend;
            self.start_blend = desired_blend;
            self.target_blend = desired_blend;
            self.ramp_frame = 0;
            self.ramp_total_frames = 0;
            self.ramping = false;
            self.active_bus = target;
        } else {
            self.start_blend = self.current_blend;
            self.target_blend = desired_blend;
            self.ramp_frame = 0;
            self.ramp_total_frames = frames;
            self.ramping = true;
        }
    }

    fn next_frame_gains(&mut self) -> EqualPowerGains {
        if self.ramping && self.ramp_total_frames > 0 {
            self.ramp_frame = self.ramp_frame.saturating_add(1);
            if self.ramp_frame >= self.ramp_total_frames {
                self.ramp_frame = self.ramp_total_frames;
                self.current_blend = self.target_blend;
                self.ramping = false;
                self.active_bus = self.target_bus;
            } else {
                let t = ((self.ramp_frame as f64) / (self.ramp_total_frames as f64)) as f32;
                let blended = self.start_blend + (self.target_blend - self.start_blend) * t;
                self.current_blend = blended.clamp(0.0, 1.0);
            }
        }
        equal_power_gains(self.current_blend)
    }

    fn current_gains(&self) -> EqualPowerGains {
        equal_power_gains(self.current_blend)
    }

    fn reset(&mut self) {
        self.active_bus = ActiveBusSource::PrimaryBus;
        self.target_bus = ActiveBusSource::PrimaryBus;
        self.current_blend = 0.0;
        self.start_blend = 0.0;
        self.target_blend = 0.0;
        self.ramp_frame = 0;
        self.ramp_total_frames = 0;
        self.ramping = false;
    }
}

#[derive(Clone, Debug)]
pub struct LivePerformanceRtBridge {
    sample_rate_hz: f32,
    max_channels: usize,
    max_block_frames: usize,
    heartbeat_timeout_frames: u64,
    frames_since_heartbeat: u64,
    last_heartbeat_seq: u64,
    has_heartbeat: bool,
    heartbeat_degraded: bool,
    direct_bypass_active: bool,
    mode: LowLatencyMode,
    insert_latencies: [u32; MAX_INSERT_SLOTS],
    insert_count: usize,
    bypass_mask: [bool; MAX_INSERT_SLOTS],
    effective_latency_samples: u32,
    bypassed_insert_count: u16,
    active_song_id: u64,
    sanitized_non_finite_count: u64,
    sanitized_denormal_count: u64,
    peak_delta_on_switch: f32,
    applied_command_count: u64,
    dropped_command_count: u64,
    prev_ab_gains: EqualPowerGains,
    song_crossfader: SongCrossfaderState,
    ab_switch: AbSwitchState,
    command_queue: FixedCommandRing,
}

impl LivePerformanceRtBridge {
    pub fn new(
        sample_rate_hz: f32,
        max_channels: usize,
        max_block_frames: usize,
        heartbeat_timeout_frames: u64,
    ) -> Result<Self, BridgeError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(BridgeError::InvalidSampleRate);
        }
        if max_channels == 0 {
            return Err(BridgeError::InvalidChannels);
        }
        if max_block_frames == 0 {
            return Err(BridgeError::InvalidBlockFrames);
        }
        let ab_switch = AbSwitchState::new(sample_rate_hz);
        let prev_ab_gains = ab_switch.current_gains();
        Ok(Self {
            sample_rate_hz,
            max_channels,
            max_block_frames,
            heartbeat_timeout_frames: heartbeat_timeout_frames.max(1),
            frames_since_heartbeat: 0,
            last_heartbeat_seq: 0,
            has_heartbeat: false,
            heartbeat_degraded: false,
            direct_bypass_active: false,
            mode: LowLatencyMode::NormalPdc,
            insert_latencies: [0; MAX_INSERT_SLOTS],
            insert_count: 0,
            bypass_mask: [false; MAX_INSERT_SLOTS],
            effective_latency_samples: 0,
            bypassed_insert_count: 0,
            active_song_id: 0,
            sanitized_non_finite_count: 0,
            sanitized_denormal_count: 0,
            peak_delta_on_switch: 0.0,
            applied_command_count: 0,
            dropped_command_count: 0,
            prev_ab_gains,
            song_crossfader: SongCrossfaderState::new(sample_rate_hz),
            ab_switch,
            command_queue: FixedCommandRing::new(),
        })
    }

    pub fn new_default() -> Result<Self, BridgeError> {
        Self::new(
            DEFAULT_SAMPLE_RATE_HZ,
            2,
            512,
            DEFAULT_HEARTBEAT_TIMEOUT_FRAMES,
        )
    }

    pub fn enqueue_command(&mut self, cmd: BridgeCommand) -> Result<(), BridgeError> {
        if let BridgeCommand::Transition(intent) = cmd
            && (!intent.crossfade_ms.is_finite() || intent.crossfade_ms < 0.0)
        {
            return Err(BridgeError::InvalidDuration);
        }
        if let BridgeCommand::SwitchBus(switch_cmd) = cmd
            && (!switch_cmd.ramp_ms.is_finite() || switch_cmd.ramp_ms < 0.0)
        {
            return Err(BridgeError::InvalidDuration);
        }
        match self.command_queue.push(cmd) {
            Ok(()) => Ok(()),
            Err(err) => {
                self.dropped_command_count = self.dropped_command_count.saturating_add(1);
                Err(err)
            }
        }
    }

    pub fn enqueue_transition(&mut self, intent: LiveTransitionIntent) -> Result<(), BridgeError> {
        self.enqueue_command(BridgeCommand::Transition(intent))
    }

    pub fn enqueue_bus_switch(&mut self, cmd: LiveBusSwitchCommand) -> Result<(), BridgeError> {
        self.enqueue_command(BridgeCommand::SwitchBus(cmd))
    }

    pub fn record_heartbeat(&mut self, seq: u64) {
        if !self.has_heartbeat || seq >= self.last_heartbeat_seq {
            self.has_heartbeat = true;
            self.last_heartbeat_seq = seq;
            self.frames_since_heartbeat = 0;
            if self.heartbeat_degraded {
                self.heartbeat_degraded = false;
                self.direct_bypass_active = false;
                self.recompute_insert_summary();
            }
        }
    }

    pub fn set_insert_latencies(
        &mut self,
        latencies: &[u32],
    ) -> Result<InsertLatencySummary, BridgeError> {
        if latencies.len() > MAX_INSERT_SLOTS {
            return Err(BridgeError::InsertSlotOverflow);
        }
        self.insert_count = latencies.len();
        for (idx, slot) in self.insert_latencies.iter_mut().enumerate() {
            *slot = latencies.get(idx).copied().unwrap_or(0);
        }
        Ok(self.recompute_insert_summary())
    }

    pub fn drain_pending_commands(&mut self) -> usize {
        let mut applied = 0usize;
        while let Some(cmd) = self.command_queue.pop() {
            self.apply_command(cmd);
            applied = applied.saturating_add(1);
        }
        applied
    }

    pub fn process_block(
        &mut self,
        primary: &[&[f32]],
        standby: &[&[f32]],
        out: &mut [&mut [f32]],
    ) -> Result<LivePerformanceTelemetrySnapshot, BridgeError> {
        if out.len() > self.max_channels
            || primary.len() > self.max_channels
            || standby.len() > self.max_channels
        {
            return Err(BridgeError::ChannelCountExceeded);
        }
        let mut frame_count = usize::MAX;
        for channel in out.iter() {
            if channel.len() > self.max_block_frames {
                return Err(BridgeError::BlockFramesExceeded);
            }
            if channel.len() < frame_count {
                frame_count = channel.len();
            }
        }
        if out.is_empty() || frame_count == 0 || frame_count == usize::MAX {
            self.drain_pending_commands();
            return Ok(self.telemetry_snapshot());
        }

        self.drain_pending_commands();
        self.advance_heartbeat_watchdog(frame_count as u64);

        let channel_count = out.len();
        for frame in 0..frame_count {
            let gains = self.ab_switch.next_frame_gains();
            for (ch, out_channel) in out.iter_mut().take(channel_count).enumerate() {
                let raw_primary = read_sample_or_zero(primary, ch, frame);
                let raw_standby = read_sample_or_zero(standby, ch, frame);

                let (clean_primary, p_nf, p_den) = sanitize_sample(raw_primary);
                let (clean_standby, s_nf, s_den) = sanitize_sample(raw_standby);
                self.record_sanitize_flags(p_nf, p_den);
                self.record_sanitize_flags(s_nf, s_den);

                let mixed = gains.outgoing * clean_primary + gains.incoming * clean_standby;
                let (clean_out, o_nf, o_den) = sanitize_sample(mixed);
                self.record_sanitize_flags(o_nf, o_den);

                let projected = self.prev_ab_gains.outgoing * clean_primary
                    + self.prev_ab_gains.incoming * clean_standby;
                let switch_delta = (clean_out - projected).abs();
                if switch_delta.is_finite() && switch_delta > self.peak_delta_on_switch {
                    self.peak_delta_on_switch = switch_delta;
                }

                if let Some(slot) = out_channel.get_mut(frame) {
                    *slot = clean_out;
                }
            }
            self.prev_ab_gains = gains;
        }

        Ok(self.telemetry_snapshot())
    }

    pub fn process_song_crossfade(
        &mut self,
        outgoing: &[&[f32]],
        incoming: &[&[f32]],
        out: &mut [&mut [f32]],
    ) -> Result<LivePerformanceTelemetrySnapshot, BridgeError> {
        if out.len() > self.max_channels
            || outgoing.len() > self.max_channels
            || incoming.len() > self.max_channels
        {
            return Err(BridgeError::ChannelCountExceeded);
        }
        let mut frame_count = usize::MAX;
        for channel in out.iter() {
            if channel.len() > self.max_block_frames {
                return Err(BridgeError::BlockFramesExceeded);
            }
            if channel.len() < frame_count {
                frame_count = channel.len();
            }
        }
        if out.is_empty() || frame_count == 0 || frame_count == usize::MAX {
            self.drain_pending_commands();
            return Ok(self.telemetry_snapshot());
        }

        self.drain_pending_commands();

        let channel_count = out.len();
        for frame in 0..frame_count {
            let gains = self.song_crossfader.next_frame_gains();
            for (ch, out_channel) in out.iter_mut().take(channel_count).enumerate() {
                let raw_out = read_sample_or_zero(outgoing, ch, frame);
                let raw_in = read_sample_or_zero(incoming, ch, frame);

                let (clean_outgoing, o_nf, o_den) = sanitize_sample(raw_out);
                let (clean_incoming, i_nf, i_den) = sanitize_sample(raw_in);
                self.record_sanitize_flags(o_nf, o_den);
                self.record_sanitize_flags(i_nf, i_den);

                let mixed = gains.outgoing * clean_outgoing + gains.incoming * clean_incoming;
                let (clean_mixed, m_nf, m_den) = sanitize_sample(mixed);
                self.record_sanitize_flags(m_nf, m_den);

                if let Some(slot) = out_channel.get_mut(frame) {
                    *slot = clean_mixed;
                }
            }
        }

        Ok(self.telemetry_snapshot())
    }

    pub const fn telemetry_snapshot(&self) -> LivePerformanceTelemetrySnapshot {
        LivePerformanceTelemetrySnapshot {
            effective_latency_samples: self.effective_latency_samples,
            bypassed_insert_count: self.bypassed_insert_count,
            active_bus: self.ab_switch.active_bus,
            crossfade_progress: self.song_crossfader.progress,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            sanitized_denormal_count: self.sanitized_denormal_count,
            peak_delta_on_switch: self.peak_delta_on_switch,
            heartbeat_degraded: self.heartbeat_degraded,
            direct_bypass_active: self.direct_bypass_active,
            active_song_id: self.active_song_id,
            applied_command_count: self.applied_command_count,
            dropped_command_count: self.dropped_command_count,
        }
    }

    pub const fn is_heartbeat_degraded(&self) -> bool {
        self.heartbeat_degraded
    }

    pub const fn active_bus(&self) -> ActiveBusSource {
        self.ab_switch.active_bus
    }

    pub const fn pending_command_count(&self) -> usize {
        self.command_queue.len()
    }

    pub const fn effective_mode(&self) -> LowLatencyMode {
        if self.direct_bypass_active {
            LowLatencyMode::EmergencyDirect
        } else {
            self.mode
        }
    }

    pub fn bypass_mask(&self) -> &[bool] {
        &self.bypass_mask[..self.insert_count]
    }

    pub fn reset(&mut self) {
        self.frames_since_heartbeat = 0;
        self.last_heartbeat_seq = 0;
        self.has_heartbeat = false;
        self.heartbeat_degraded = false;
        self.direct_bypass_active = false;
        self.mode = LowLatencyMode::NormalPdc;
        self.insert_count = 0;
        for slot in self.insert_latencies.iter_mut() {
            *slot = 0;
        }
        for flag in self.bypass_mask.iter_mut() {
            *flag = false;
        }
        self.effective_latency_samples = 0;
        self.bypassed_insert_count = 0;
        self.active_song_id = 0;
        self.sanitized_non_finite_count = 0;
        self.sanitized_denormal_count = 0;
        self.peak_delta_on_switch = 0.0;
        self.applied_command_count = 0;
        self.dropped_command_count = 0;
        self.song_crossfader.reset();
        self.ab_switch.reset();
        self.prev_ab_gains = self.ab_switch.current_gains();
        self.command_queue.clear();
    }

    fn apply_command(&mut self, cmd: BridgeCommand) {
        match cmd {
            BridgeCommand::Transition(intent) => {
                self.active_song_id = intent.song_id;
                let duration_ms = if intent.crossfade_ms > 0.0 {
                    intent.crossfade_ms
                } else {
                    DEFAULT_CROSSFADE_MS
                };
                self.song_crossfader.begin(duration_ms);
                let threshold_samples =
                    us_to_samples(self.sample_rate_hz, intent.target_latency_us);
                if threshold_samples > 0 {
                    self.mode = LowLatencyMode::LiveBypassHighLatency { threshold_samples };
                } else {
                    self.mode = LowLatencyMode::EmergencyDirect;
                }
                self.recompute_insert_summary();
            }
            BridgeCommand::SwitchBus(switch_cmd) => {
                let ramp_ms = if switch_cmd.ramp_ms > 0.0 {
                    switch_cmd.ramp_ms
                } else {
                    DEFAULT_FAILOVER_RAMP_MS
                };
                self.peak_delta_on_switch = 0.0;
                self.ab_switch
                    .command_switch(switch_cmd.target_bus, ramp_ms);
            }
            BridgeCommand::SetLowLatencyMode(mode) => {
                self.mode = mode;
                self.direct_bypass_active = matches!(mode, LowLatencyMode::EmergencyDirect);
                self.recompute_insert_summary();
            }
            BridgeCommand::Heartbeat { seq } => {
                self.record_heartbeat(seq);
            }
        }
        self.applied_command_count = self.applied_command_count.saturating_add(1);
    }

    fn advance_heartbeat_watchdog(&mut self, frames: u64) {
        self.frames_since_heartbeat = self.frames_since_heartbeat.saturating_add(frames);
        if self.frames_since_heartbeat >= self.heartbeat_timeout_frames && !self.heartbeat_degraded
        {
            self.heartbeat_degraded = true;
            self.direct_bypass_active = true;
            self.recompute_insert_summary();
            self.peak_delta_on_switch = 0.0;
            self.ab_switch
                .command_switch(ActiveBusSource::StandbyBus, DEFAULT_FAILOVER_RAMP_MS);
        }
    }

    fn recompute_insert_summary(&mut self) -> InsertLatencySummary {
        let mode = self.effective_mode();
        let mut summary = InsertLatencySummary::default();
        for idx in 0..self.insert_count {
            let latency = self.insert_latencies.get(idx).copied().unwrap_or(0);
            let bypassed = evaluate_insert_bypass(mode, latency);
            if let Some(flag) = self.bypass_mask.get_mut(idx) {
                *flag = bypassed;
            }
            if bypassed {
                summary.bypassed_insert_count = summary.bypassed_insert_count.saturating_add(1);
            } else {
                summary.active_insert_count = summary.active_insert_count.saturating_add(1);
                summary.effective_latency_samples =
                    summary.effective_latency_samples.saturating_add(latency);
            }
        }
        self.effective_latency_samples = summary.effective_latency_samples;
        self.bypassed_insert_count = summary.bypassed_insert_count;
        summary
    }

    fn record_sanitize_flags(&mut self, was_non_finite: bool, was_denormal: bool) {
        if was_non_finite {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
        }
        if was_denormal {
            self.sanitized_denormal_count = self.sanitized_denormal_count.saturating_add(1);
        }
    }
}

pub const fn evaluate_insert_bypass(mode: LowLatencyMode, insert_latency_samples: u32) -> bool {
    match mode {
        LowLatencyMode::NormalPdc => false,
        LowLatencyMode::LiveBypassHighLatency { threshold_samples } => {
            insert_latency_samples > threshold_samples
        }
        LowLatencyMode::EmergencyDirect => true,
    }
}

pub fn ms_to_frames(sample_rate_hz: f32, duration_ms: f32) -> u64 {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
        || !duration_ms.is_finite()
        || duration_ms <= 0.0
    {
        return 0;
    }
    let frames = (f64::from(sample_rate_hz) * f64::from(duration_ms) / 1000.0).round();
    if !frames.is_finite() || frames <= 0.0 {
        0
    } else if frames >= u64::MAX as f64 {
        u64::MAX
    } else {
        frames as u64
    }
}

pub fn us_to_samples(sample_rate_hz: f32, latency_us: u32) -> u32 {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 || latency_us == 0 {
        return 0;
    }
    let samples = (f64::from(sample_rate_hz) * f64::from(latency_us) / 1_000_000.0).floor();
    if !samples.is_finite() || samples <= 0.0 {
        0
    } else if samples >= u32::MAX as f64 {
        u32::MAX
    } else {
        samples as u32
    }
}

pub fn equal_power_gains(progress: f32) -> EqualPowerGains {
    let clamped = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let angle = clamped * FRAC_PI_2;
    EqualPowerGains {
        outgoing: angle.cos(),
        incoming: angle.sin(),
    }
}

pub fn sanitize_sample(sample: f32) -> (f32, bool, bool) {
    if !sample.is_finite() {
        return (0.0, true, false);
    }
    if sample != 0.0 && sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        return (0.0, false, true);
    }
    (sample, false, false)
}

pub fn sanitize_slice_in_place(samples: &mut [f32]) -> SanitizeReport {
    let mut report = SanitizeReport::default();
    for sample in samples.iter_mut() {
        let (clean, was_non_finite, was_denormal) = sanitize_sample(*sample);
        *sample = clean;
        if was_non_finite {
            report.non_finite_count = report.non_finite_count.saturating_add(1);
        }
        if was_denormal {
            report.denormal_flushed_count = report.denormal_flushed_count.saturating_add(1);
        }
    }
    report
}

pub fn sanitize_block_in_place(
    channels: &mut [&mut [f32]],
    max_channels: usize,
    max_frames: usize,
) -> SanitizeReport {
    let mut total = SanitizeReport::default();
    let ch_limit = channels.len().min(max_channels);
    for channel in channels.iter_mut().take(ch_limit) {
        let frame_limit = channel.len().min(max_frames);
        let rep = sanitize_slice_in_place(&mut channel[..frame_limit]);
        total.non_finite_count = total.non_finite_count.saturating_add(rep.non_finite_count);
        total.denormal_flushed_count = total
            .denormal_flushed_count
            .saturating_add(rep.denormal_flushed_count);
    }
    total
}

fn read_sample_or_zero(buffers: &[&[f32]], ch: usize, frame: usize) -> f32 {
    if let Some(channel) = buffers.get(ch)
        && let Some(&sample) = channel.get(frame)
    {
        sample
    } else {
        0.0
    }
}
