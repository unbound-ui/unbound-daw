pub const MAX_TIMECODE_CUES: usize = 32;
pub const DENORMAL_FLOOR: f32 = 1.0e-30;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum FailoverQuorumError {
    InvalidSampleRate,
    InvalidTimeoutTicks,
    InvalidSuspectThreshold,
    InvalidRecoveryWindows,
    InvalidCrossfadeFrames,
    InvalidCueCapacity,
    InvalidTimecodeRate,
    InvalidTimecodeField,
    InvalidBufferLength,
    InvalidNodeLock,
}

impl FailoverQuorumError {
    pub const fn as_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为大于 0 且有限的数值",
            Self::InvalidTimeoutTicks => "心跳超时阈值必须大于 0",
            Self::InvalidSuspectThreshold => "疑似失联阈值必须小于心跳超时阈值",
            Self::InvalidRecoveryWindows => "连续健康恢复窗口数必须大于 0",
            Self::InvalidCrossfadeFrames => "主备切换淡化帧数必须大于 0",
            Self::InvalidCueCapacity => "时间码触发点容量已满",
            Self::InvalidTimecodeRate => "时间码帧率必须大于 0",
            Self::InvalidTimecodeField => "时间码时分秒帧字段超出有效范围",
            Self::InvalidBufferLength => "输入与输出缓冲区长度不一致",
            Self::InvalidNodeLock => "锁定目标节点当前不可用",
        }
    }
}

impl core::fmt::Display for FailoverQuorumError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_zh())
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum QuorumNode {
    PrimaryA,
    StandbyB,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum NodeHealth {
    Healthy,
    Suspect,
    TimedOut,
    Recovering,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ActiveOutputState {
    PrimaryA,
    StandbyB,
    SwitchingToStandbyB,
    SwitchingToPrimaryA,
    MutedBothDown,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum SwitchPolicy {
    AutoSticky,
    AutoRevertPrimary,
    LockPrimaryA,
    LockStandbyB,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Timecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
}

impl Timecode {
    pub const fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        fps: u8,
    ) -> Result<Self, FailoverQuorumError> {
        if fps == 0 {
            return Err(FailoverQuorumError::InvalidTimecodeRate);
        }
        if hours >= 24 || minutes >= 60 || seconds >= 60 || frames >= fps {
            return Err(FailoverQuorumError::InvalidTimecodeField);
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
        })
    }

    pub const fn to_total_frames(self, fps: u8) -> Result<u64, FailoverQuorumError> {
        if fps == 0 {
            return Err(FailoverQuorumError::InvalidTimecodeRate);
        }
        if self.hours >= 24 || self.minutes >= 60 || self.seconds >= 60 || self.frames >= fps {
            return Err(FailoverQuorumError::InvalidTimecodeField);
        }
        let secs = (self.hours as u64) * 3600 + (self.minutes as u64) * 60 + (self.seconds as u64);
        Ok(secs * (fps as u64) + (self.frames as u64))
    }

    pub const fn from_sample_position(
        sample_pos: u64,
        sample_rate_hz: u32,
        fps: u8,
    ) -> Result<Self, FailoverQuorumError> {
        if sample_rate_hz == 0 {
            return Err(FailoverQuorumError::InvalidSampleRate);
        }
        if fps == 0 {
            return Err(FailoverQuorumError::InvalidTimecodeRate);
        }
        let total_frames = ((sample_pos as u128) * (fps as u128) / (sample_rate_hz as u128)) as u64;
        let fps_u64 = fps as u64;
        let max_frames = 24 * 3600 * fps_u64;
        let wrapped = total_frames % max_frames;
        let frames = (wrapped % fps_u64) as u8;
        let total_secs = wrapped / fps_u64;
        let seconds = (total_secs % 60) as u8;
        let total_mins = total_secs / 60;
        let minutes = (total_mins % 60) as u8;
        let hours = (total_mins / 60) as u8;
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
        })
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct TimecodeCue {
    pub id: u32,
    pub target_frame: u64,
    pub tolerance_frames: u64,
    pub armed: bool,
    pub fired_count: u32,
}

impl TimecodeCue {
    const fn empty() -> Self {
        Self {
            id: 0,
            target_frame: 0,
            tolerance_frames: 0,
            armed: false,
            fired_count: 0,
        }
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct CueTriggerEvent {
    pub cue_id: u32,
    pub frame: u64,
    pub active_node: QuorumNode,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct NodeHeartbeatTracker {
    pub missed_ticks: u32,
    pub healthy_streak: u32,
    pub last_seq: u32,
    pub has_seen_heartbeat: bool,
    pub health: NodeHealth,
    pub total_timeouts: u32,
    pub total_recoveries: u32,
}

impl NodeHeartbeatTracker {
    const fn new() -> Self {
        Self {
            missed_ticks: 0,
            healthy_streak: 0,
            last_seq: 0,
            has_seen_heartbeat: false,
            health: NodeHealth::Healthy,
            total_timeouts: 0,
            total_recoveries: 0,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }

    fn update(&mut self, alive: bool, seq: u32, config: &FailoverQuorumConfig) {
        let is_fresh = if !self.has_seen_heartbeat {
            alive
        } else {
            alive && seq != self.last_seq
        };

        if is_fresh {
            self.has_seen_heartbeat = true;
            self.last_seq = seq;
            self.missed_ticks = 0;
            self.healthy_streak = self.healthy_streak.saturating_add(1);
            match self.health {
                NodeHealth::Healthy => {}
                NodeHealth::Suspect => {
                    if self.healthy_streak >= config.recovery_healthy_windows {
                        self.health = NodeHealth::Healthy;
                        self.total_recoveries = self.total_recoveries.saturating_add(1);
                    } else {
                        self.health = NodeHealth::Recovering;
                    }
                }
                NodeHealth::TimedOut | NodeHealth::Recovering => {
                    if self.healthy_streak >= config.recovery_healthy_windows {
                        self.health = NodeHealth::Healthy;
                        self.total_recoveries = self.total_recoveries.saturating_add(1);
                    } else {
                        self.health = NodeHealth::Recovering;
                    }
                }
            }
        } else {
            self.healthy_streak = 0;
            self.missed_ticks = self.missed_ticks.saturating_add(1);
            if self.missed_ticks >= config.heartbeat_timeout_ticks {
                if self.health != NodeHealth::TimedOut {
                    self.total_timeouts = self.total_timeouts.saturating_add(1);
                }
                self.health = NodeHealth::TimedOut;
            } else if self.missed_ticks >= config.suspect_threshold_ticks {
                if self.health != NodeHealth::TimedOut {
                    self.health = NodeHealth::Suspect;
                }
            } else if self.health == NodeHealth::Recovering {
                self.health = NodeHealth::Suspect;
            }
        }
    }

    const fn is_available(self) -> bool {
        matches!(self.health, NodeHealth::Healthy | NodeHealth::Suspect)
    }

    const fn quorum_vote(self) -> u8 {
        match self.health {
            NodeHealth::Healthy => 2,
            NodeHealth::Suspect | NodeHealth::Recovering => 1,
            NodeHealth::TimedOut => 0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FailoverQuorumConfig {
    pub sample_rate_hz: f32,
    pub timecode_fps: u8,
    pub heartbeat_timeout_ticks: u32,
    pub suspect_threshold_ticks: u32,
    pub recovery_healthy_windows: u32,
    pub crossfade_frames: u32,
    pub policy: SwitchPolicy,
}

impl FailoverQuorumConfig {
    pub const fn default_48k() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            timecode_fps: 30,
            heartbeat_timeout_ticks: 4,
            suspect_threshold_ticks: 2,
            recovery_healthy_windows: 3,
            crossfade_frames: 256,
            policy: SwitchPolicy::AutoSticky,
        }
    }

    pub fn validate(&self) -> Result<(), FailoverQuorumError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(FailoverQuorumError::InvalidSampleRate);
        }
        if self.timecode_fps == 0 {
            return Err(FailoverQuorumError::InvalidTimecodeRate);
        }
        if self.heartbeat_timeout_ticks == 0 {
            return Err(FailoverQuorumError::InvalidTimeoutTicks);
        }
        if self.suspect_threshold_ticks >= self.heartbeat_timeout_ticks {
            return Err(FailoverQuorumError::InvalidSuspectThreshold);
        }
        if self.recovery_healthy_windows == 0 {
            return Err(FailoverQuorumError::InvalidRecoveryWindows);
        }
        if self.crossfade_frames == 0 {
            return Err(FailoverQuorumError::InvalidCrossfadeFrames);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FailoverQuorumSnapshot {
    pub active_state: ActiveOutputState,
    pub active_node: QuorumNode,
    pub primary_health: NodeHealth,
    pub standby_health: NodeHealth,
    pub primary_missed_ticks: u32,
    pub standby_missed_ticks: u32,
    pub primary_healthy_streak: u32,
    pub standby_healthy_streak: u32,
    pub gain_a: f32,
    pub gain_b: f32,
    pub switch_count: u32,
    pub mute_frames: u64,
    pub sanitized_sample_count: u64,
    pub peak_step_delta: f32,
    pub quorum_votes_a: u8,
    pub quorum_votes_b: u8,
}

#[derive(Copy, Clone, Debug)]
pub struct LiveFailoverQuorumDsp {
    config: FailoverQuorumConfig,
    node_a: NodeHeartbeatTracker,
    node_b: NodeHeartbeatTracker,
    active_state: ActiveOutputState,
    active_node: QuorumNode,
    gain_a: f32,
    gain_b: f32,
    target_gain_a: f32,
    target_gain_b: f32,
    ramp_pos: u32,
    ramp_len: u32,
    ramp_start_a: f32,
    ramp_start_b: f32,
    switch_count: u32,
    mute_frames: u64,
    sanitized_sample_count: u64,
    last_output: f32,
    peak_step_delta: f32,
    cues: [TimecodeCue; MAX_TIMECODE_CUES],
    cue_count: usize,
    last_timecode_frame: u64,
    has_timecode: bool,
}

impl LiveFailoverQuorumDsp {
    pub fn new(config: FailoverQuorumConfig) -> Result<Self, FailoverQuorumError> {
        config.validate()?;
        let (active_state, active_node, gain_a, gain_b) = match config.policy {
            SwitchPolicy::LockStandbyB => {
                (ActiveOutputState::StandbyB, QuorumNode::StandbyB, 0.0, 1.0)
            }
            SwitchPolicy::AutoSticky
            | SwitchPolicy::AutoRevertPrimary
            | SwitchPolicy::LockPrimaryA => {
                (ActiveOutputState::PrimaryA, QuorumNode::PrimaryA, 1.0, 0.0)
            }
        };
        Ok(Self {
            config,
            node_a: NodeHeartbeatTracker::new(),
            node_b: NodeHeartbeatTracker::new(),
            active_state,
            active_node,
            gain_a,
            gain_b,
            target_gain_a: gain_a,
            target_gain_b: gain_b,
            ramp_pos: config.crossfade_frames,
            ramp_len: config.crossfade_frames,
            ramp_start_a: gain_a,
            ramp_start_b: gain_b,
            switch_count: 0,
            mute_frames: 0,
            sanitized_sample_count: 0,
            last_output: 0.0,
            peak_step_delta: 0.0,
            cues: [TimecodeCue::empty(); MAX_TIMECODE_CUES],
            cue_count: 0,
            last_timecode_frame: 0,
            has_timecode: false,
        })
    }

    pub fn reset(&mut self) {
        self.node_a.reset();
        self.node_b.reset();
        let (active_state, active_node, gain_a, gain_b) = match self.config.policy {
            SwitchPolicy::LockStandbyB => {
                (ActiveOutputState::StandbyB, QuorumNode::StandbyB, 0.0, 1.0)
            }
            SwitchPolicy::AutoSticky
            | SwitchPolicy::AutoRevertPrimary
            | SwitchPolicy::LockPrimaryA => {
                (ActiveOutputState::PrimaryA, QuorumNode::PrimaryA, 1.0, 0.0)
            }
        };
        self.active_state = active_state;
        self.active_node = active_node;
        self.gain_a = gain_a;
        self.gain_b = gain_b;
        self.target_gain_a = gain_a;
        self.target_gain_b = gain_b;
        self.ramp_pos = self.config.crossfade_frames;
        self.ramp_len = self.config.crossfade_frames;
        self.ramp_start_a = gain_a;
        self.ramp_start_b = gain_b;
        self.switch_count = 0;
        self.mute_frames = 0;
        self.sanitized_sample_count = 0;
        self.last_output = 0.0;
        self.peak_step_delta = 0.0;
        let mut idx = 0;
        while idx < self.cue_count {
            self.cues[idx].armed = true;
            self.cues[idx].fired_count = 0;
            idx += 1;
        }
        self.last_timecode_frame = 0;
        self.has_timecode = false;
    }

    pub fn register_timecode_cue(
        &mut self,
        id: u32,
        target: Timecode,
        tolerance_frames: u64,
    ) -> Result<(), FailoverQuorumError> {
        let target_frame = target.to_total_frames(self.config.timecode_fps)?;
        let mut idx = 0;
        while idx < self.cue_count {
            if self.cues[idx].id == id {
                self.cues[idx] = TimecodeCue {
                    id,
                    target_frame,
                    tolerance_frames,
                    armed: true,
                    fired_count: 0,
                };
                return Ok(());
            }
            idx += 1;
        }
        if self.cue_count >= MAX_TIMECODE_CUES {
            return Err(FailoverQuorumError::InvalidCueCapacity);
        }
        self.cues[self.cue_count] = TimecodeCue {
            id,
            target_frame,
            tolerance_frames,
            armed: true,
            fired_count: 0,
        };
        self.cue_count += 1;
        Ok(())
    }

    pub fn rearm_cue(&mut self, id: u32) -> bool {
        let mut idx = 0;
        while idx < self.cue_count {
            if self.cues[idx].id == id {
                self.cues[idx].armed = true;
                return true;
            }
            idx += 1;
        }
        false
    }

    pub fn advance_timecode(
        &mut self,
        current: Timecode,
        out_events: &mut [CueTriggerEvent],
    ) -> Result<usize, FailoverQuorumError> {
        let frame = current.to_total_frames(self.config.timecode_fps)?;
        let mut emitted = 0usize;
        let mut idx = 0usize;
        while idx < self.cue_count {
            let cue = &mut self.cues[idx];
            if cue.armed {
                let within_tolerance = frame.abs_diff(cue.target_frame) <= cue.tolerance_frames;
                let crossed = self.has_timecode
                    && self.last_timecode_frame < cue.target_frame
                    && frame >= cue.target_frame;
                if within_tolerance || crossed {
                    cue.armed = false;
                    cue.fired_count = cue.fired_count.saturating_add(1);
                    if emitted < out_events.len() {
                        out_events[emitted] = CueTriggerEvent {
                            cue_id: cue.id,
                            frame,
                            active_node: self.active_node,
                        };
                        emitted += 1;
                    }
                }
            }
            idx += 1;
        }
        self.last_timecode_frame = frame;
        self.has_timecode = true;
        Ok(emitted)
    }

    pub fn set_policy(
        &mut self,
        policy: SwitchPolicy,
    ) -> Result<ActiveOutputState, FailoverQuorumError> {
        match policy {
            SwitchPolicy::LockPrimaryA if !self.node_a.is_available() => {
                return Err(FailoverQuorumError::InvalidNodeLock);
            }
            SwitchPolicy::LockStandbyB if !self.node_b.is_available() => {
                return Err(FailoverQuorumError::InvalidNodeLock);
            }
            SwitchPolicy::AutoSticky
            | SwitchPolicy::AutoRevertPrimary
            | SwitchPolicy::LockPrimaryA
            | SwitchPolicy::LockStandbyB => {}
        }
        self.config.policy = policy;
        self.evaluate_quorum();
        Ok(self.active_state)
    }

    pub fn ingest_heartbeat_tick(
        &mut self,
        a_alive: bool,
        a_seq: u32,
        b_alive: bool,
        b_seq: u32,
    ) -> ActiveOutputState {
        self.node_a.update(a_alive, a_seq, &self.config);
        self.node_b.update(b_alive, b_seq, &self.config);
        self.evaluate_quorum();
        self.active_state
    }

    fn evaluate_quorum(&mut self) {
        let a_ok = self.node_a.is_available();
        let b_ok = self.node_b.is_available();

        let desired_node = match self.config.policy {
            SwitchPolicy::LockPrimaryA => {
                if a_ok {
                    Some(QuorumNode::PrimaryA)
                } else {
                    None
                }
            }
            SwitchPolicy::LockStandbyB => {
                if b_ok {
                    Some(QuorumNode::StandbyB)
                } else {
                    None
                }
            }
            SwitchPolicy::AutoSticky => {
                if a_ok && b_ok {
                    Some(self.active_node)
                } else if a_ok {
                    Some(QuorumNode::PrimaryA)
                } else if b_ok {
                    Some(QuorumNode::StandbyB)
                } else {
                    None
                }
            }
            SwitchPolicy::AutoRevertPrimary => {
                if self.node_a.health == NodeHealth::Healthy
                    || (self.active_node == QuorumNode::PrimaryA && a_ok)
                {
                    Some(QuorumNode::PrimaryA)
                } else if b_ok {
                    Some(QuorumNode::StandbyB)
                } else if a_ok {
                    Some(QuorumNode::PrimaryA)
                } else {
                    None
                }
            }
        };

        match desired_node {
            None => {
                if self.active_state != ActiveOutputState::MutedBothDown
                    && (self.target_gain_a > 0.0 || self.target_gain_b > 0.0)
                {
                    self.start_ramp(0.0, 0.0, ActiveOutputState::MutedBothDown);
                }
            }
            Some(QuorumNode::PrimaryA) => {
                if self.target_gain_a < 1.0 || self.target_gain_b > 0.0 {
                    if self.active_node != QuorumNode::PrimaryA
                        || self.active_state == ActiveOutputState::MutedBothDown
                    {
                        self.switch_count = self.switch_count.saturating_add(1);
                    }
                    self.active_node = QuorumNode::PrimaryA;
                    self.start_ramp(1.0, 0.0, ActiveOutputState::SwitchingToPrimaryA);
                }
            }
            Some(QuorumNode::StandbyB) => {
                if self.target_gain_b < 1.0 || self.target_gain_a > 0.0 {
                    if self.active_node != QuorumNode::StandbyB
                        || self.active_state == ActiveOutputState::MutedBothDown
                    {
                        self.switch_count = self.switch_count.saturating_add(1);
                    }
                    self.active_node = QuorumNode::StandbyB;
                    self.start_ramp(0.0, 1.0, ActiveOutputState::SwitchingToStandbyB);
                }
            }
        }
    }

    fn start_ramp(&mut self, target_a: f32, target_b: f32, state: ActiveOutputState) {
        self.ramp_start_a = self.gain_a;
        self.ramp_start_b = self.gain_b;
        self.target_gain_a = target_a;
        self.target_gain_b = target_b;
        self.ramp_pos = 0;
        self.ramp_len = self.config.crossfade_frames;
        self.active_state = state;
    }

    fn sanitize(&mut self, sample: f32) -> f32 {
        if !sample.is_finite() {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            return 0.0;
        }
        if sample != 0.0 && sample.abs() < DENORMAL_FLOOR {
            self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            return 0.0;
        }
        sample
    }

    fn advance_ramp(&mut self) {
        if self.ramp_pos < self.ramp_len {
            self.ramp_pos = self.ramp_pos.saturating_add(1);
            if self.ramp_pos >= self.ramp_len {
                self.gain_a = self.target_gain_a;
                self.gain_b = self.target_gain_b;
                self.active_state = if self.target_gain_a >= 1.0 {
                    ActiveOutputState::PrimaryA
                } else if self.target_gain_b >= 1.0 {
                    ActiveOutputState::StandbyB
                } else {
                    ActiveOutputState::MutedBothDown
                };
            } else {
                let t = (self.ramp_pos as f32) / (self.ramp_len as f32);
                let w = 0.5_f32 * (1.0_f32 - (core::f32::consts::PI * t).cos());
                self.gain_a = self.ramp_start_a + (self.target_gain_a - self.ramp_start_a) * w;
                self.gain_b = self.ramp_start_b + (self.target_gain_b - self.ramp_start_b) * w;
            }
        }
    }

    pub fn process_sample(&mut self, sample_a: f32, sample_b: f32) -> f32 {
        let a = self.sanitize(sample_a);
        let b = self.sanitize(sample_b);
        self.advance_ramp();
        if self.gain_a == 0.0 && self.gain_b == 0.0 {
            self.mute_frames = self.mute_frames.saturating_add(1);
        }
        let mixed = a * self.gain_a + b * self.gain_b;
        let out = self.sanitize(mixed);
        let delta = (out - self.last_output).abs();
        if delta > self.peak_step_delta {
            self.peak_step_delta = delta;
        }
        self.last_output = out;
        out
    }

    pub fn process_block(
        &mut self,
        input_a: &[f32],
        input_b: &[f32],
        output: &mut [f32],
    ) -> Result<(), FailoverQuorumError> {
        if input_a.len() != input_b.len() || input_a.len() != output.len() {
            return Err(FailoverQuorumError::InvalidBufferLength);
        }
        let mut idx = 0usize;
        while idx < output.len() {
            output[idx] = self.process_sample(input_a[idx], input_b[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> FailoverQuorumSnapshot {
        FailoverQuorumSnapshot {
            active_state: self.active_state,
            active_node: self.active_node,
            primary_health: self.node_a.health,
            standby_health: self.node_b.health,
            primary_missed_ticks: self.node_a.missed_ticks,
            standby_missed_ticks: self.node_b.missed_ticks,
            primary_healthy_streak: self.node_a.healthy_streak,
            standby_healthy_streak: self.node_b.healthy_streak,
            gain_a: self.gain_a,
            gain_b: self.gain_b,
            switch_count: self.switch_count,
            mute_frames: self.mute_frames,
            sanitized_sample_count: self.sanitized_sample_count,
            peak_step_delta: self.peak_step_delta,
            quorum_votes_a: self.node_a.quorum_vote(),
            quorum_votes_b: self.node_b.quorum_vote(),
        }
    }
}

#[cfg(test)]
mod tests;
