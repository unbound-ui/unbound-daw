use core::f32::consts::PI;
use core::fmt;

pub const MAX_ROUTING_RULES: usize = 32;
pub const MAX_OSC_ADDRESS_LEN: usize = 64;
pub const MAX_SONGS: u16 = 128;
pub const MAX_AUDIO_CHANNELS: usize = 8;
pub const DENORMAL_THRESHOLD: f32 = 1.0e-20;
pub const SAMPLE_ABS_CEILING: f32 = 16.0;
pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterlockError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidDebounceWindow,
    InvalidRampDuration,
    InvalidSafetyWindow,
    RuleTableFull,
    InvalidMidiChannel,
    InvalidMidiData,
    InvalidOscAddress,
    InvalidOscValue,
    InvalidSongIndex,
    BufferLengthMismatch,
}

impl InterlockError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为正数且为有限值",
            Self::InvalidChannelCount => "声道数超出有效范围",
            Self::InvalidDebounceWindow => "去抖窗口时长无效",
            Self::InvalidRampDuration => "切换斜坡时长无效",
            Self::InvalidSafetyWindow => "安全窗口时长无效",
            Self::RuleTableFull => "路由规则表已满",
            Self::InvalidMidiChannel => "MIDI 通道号必须在 0 到 15 之间",
            Self::InvalidMidiData => "MIDI 数据字节必须在 0 到 127 之间",
            Self::InvalidOscAddress => "OSC 地址为空、过长或未以斜杠开头",
            Self::InvalidOscValue => "OSC 参数值必须为有限浮点数",
            Self::InvalidSongIndex => "目标曲目索引超出有效范围",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for InterlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for InterlockError {}

#[derive(Debug, Clone, Copy)]
pub struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    pub const fn new() -> Self {
        Self {
            state: FNV1A_OFFSET_BASIS,
        }
    }

    pub const fn write_byte(&mut self, byte: u8) {
        self.state ^= byte as u64;
        self.state = self.state.wrapping_mul(FNV1A_PRIME);
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_byte(b);
        }
    }

    pub fn write_u16(&mut self, value: u16) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    pub fn write_f32(&mut self, value: f32) {
        let cleaned = sanitize_sample_raw(value);
        let bits = if cleaned == 0.0 {
            0.0_f32.to_bits()
        } else {
            cleaned.to_bits()
        };
        self.write_u32(bits);
    }

    pub const fn finish(self) -> u64 {
        self.state
    }
}

impl Default for Fnv1a64 {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn sanitize_sample_raw(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    if sample.abs() < DENORMAL_THRESHOLD || (sample != 0.0 && !sample.is_normal()) {
        return 0.0;
    }
    sample
}

#[inline]
pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    let raw = sanitize_sample_raw(sample);
    if raw != sample {
        return (0.0, true);
    }
    if raw > SAMPLE_ABS_CEILING {
        return (SAMPLE_ABS_CEILING, true);
    }
    if raw < -SAMPLE_ABS_CEILING {
        return (-SAMPLE_ABS_CEILING, true);
    }
    (raw, false)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OscAddress {
    bytes: [u8; MAX_OSC_ADDRESS_LEN],
    len: u8,
}

impl OscAddress {
    pub fn parse(text: &str) -> Result<Self, InterlockError> {
        let raw = text.as_bytes();
        if raw.is_empty() || raw.len() > MAX_OSC_ADDRESS_LEN || raw[0] != b'/' {
            return Err(InterlockError::InvalidOscAddress);
        }
        let mut bytes = [0u8; MAX_OSC_ADDRESS_LEN];
        let mut idx = 0usize;
        while idx < raw.len() {
            let b = raw[idx];
            if !b.is_ascii_graphic() {
                return Err(InterlockError::InvalidOscAddress);
            }
            bytes[idx] = b;
            idx += 1;
        }
        Ok(Self {
            bytes,
            len: raw.len() as u8,
        })
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }

    pub fn matches(&self, incoming: &Self) -> bool {
        let pat = self.as_bytes();
        let val = incoming.as_bytes();
        let mut pi = 0usize;
        let mut vi = 0usize;
        let mut star_idx: Option<usize> = None;
        let mut match_idx = 0usize;
        while vi < val.len() {
            if pi < pat.len() && (pat[pi] == val[vi] || (pat[pi] == b'?' && val[vi] != b'/')) {
                pi += 1;
                vi += 1;
            } else if pi < pat.len() && pat[pi] == b'*' {
                star_idx = Some(pi);
                match_idx = vi;
                pi += 1;
            } else if let Some(si) = star_idx {
                if match_idx < val.len() && val[match_idx] != b'/' {
                    match_idx += 1;
                    vi = match_idx;
                    pi = si + 1;
                } else {
                    return false;
                }
            } else {
                return false;
            }
        }
        while pi < pat.len() && pat[pi] == b'*' {
            pi += 1;
        }
        pi == pat.len()
    }

    pub fn write_to_hasher(&self, hasher: &mut Fnv1a64) {
        hasher.write_byte(self.len);
        hasher.write_bytes(self.as_bytes());
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RemoteMessage {
    MidiProgramChange {
        channel: u8,
        program: u8,
    },
    MidiControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    OscTrigger {
        address: OscAddress,
        arg_index: u16,
        arg_value: f32,
    },
}

impl RemoteMessage {
    pub fn validate(&self) -> Result<(), InterlockError> {
        match *self {
            Self::MidiProgramChange { channel, program } => {
                if channel >= 16 {
                    return Err(InterlockError::InvalidMidiChannel);
                }
                if program >= 128 {
                    return Err(InterlockError::InvalidMidiData);
                }
                Ok(())
            }
            Self::MidiControlChange {
                channel,
                controller,
                value,
            } => {
                if channel >= 16 {
                    return Err(InterlockError::InvalidMidiChannel);
                }
                if controller >= 128 || value >= 128 {
                    return Err(InterlockError::InvalidMidiData);
                }
                Ok(())
            }
            Self::OscTrigger { arg_value, .. } => {
                if !arg_value.is_finite() {
                    return Err(InterlockError::InvalidOscValue);
                }
                Ok(())
            }
        }
    }

    pub fn digest(&self) -> u64 {
        let mut h = Fnv1a64::new();
        match *self {
            Self::MidiProgramChange { channel, program } => {
                h.write_byte(1);
                h.write_byte(channel);
                h.write_byte(program);
            }
            Self::MidiControlChange {
                channel,
                controller,
                value,
            } => {
                h.write_byte(2);
                h.write_byte(channel);
                h.write_byte(controller);
                h.write_byte(value);
            }
            Self::OscTrigger {
                address,
                arg_index,
                arg_value,
            } => {
                h.write_byte(3);
                address.write_to_hasher(&mut h);
                h.write_u16(arg_index);
                h.write_f32(arg_value);
            }
        }
        h.finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskLevel {
    Normal,
    HighRisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchAction {
    SelectSong { song_index: u16 },
    NextSong,
    PrevSong,
    ToggleMute,
    PanicAllNotesOff,
    ResetTransport,
    LoadSetlist { setlist_id: u16 },
    ClearSafetyLock,
    EmergencyBypass,
}

impl SwitchAction {
    pub const fn risk_level(self) -> RiskLevel {
        match self {
            Self::ResetTransport
            | Self::LoadSetlist { .. }
            | Self::ClearSafetyLock
            | Self::EmergencyBypass => RiskLevel::HighRisk,
            Self::SelectSong { .. }
            | Self::NextSong
            | Self::PrevSong
            | Self::ToggleMute
            | Self::PanicAllNotesOff => RiskLevel::Normal,
        }
    }

    pub const fn is_song_switch(self) -> bool {
        matches!(
            self,
            Self::SelectSong { .. } | Self::NextSong | Self::PrevSong
        )
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::SelectSong { .. } => 1,
            Self::NextSong => 2,
            Self::PrevSong => 3,
            Self::ToggleMute => 4,
            Self::PanicAllNotesOff => 5,
            Self::ResetTransport => 6,
            Self::LoadSetlist { .. } => 7,
            Self::ClearSafetyLock => 8,
            Self::EmergencyBypass => 9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutePattern {
    MidiPc {
        channel_mask: u16,
        program_min: u8,
        program_max: u8,
    },
    MidiCc {
        channel_mask: u16,
        controller: u8,
        min_value: u8,
        max_value: u8,
    },
    Osc {
        pattern: OscAddress,
        require_nonzero: bool,
    },
}

impl RoutePattern {
    pub fn matches(&self, msg: &RemoteMessage) -> bool {
        match (*self, *msg) {
            (
                Self::MidiPc {
                    channel_mask,
                    program_min,
                    program_max,
                },
                RemoteMessage::MidiProgramChange { channel, program },
            ) => {
                let ch_bit = 1u16.checked_shl(channel as u32).unwrap_or(0);
                (channel_mask & ch_bit) != 0 && program >= program_min && program <= program_max
            }
            (
                Self::MidiCc {
                    channel_mask,
                    controller,
                    min_value,
                    max_value,
                },
                RemoteMessage::MidiControlChange {
                    channel,
                    controller: msg_cc,
                    value,
                },
            ) => {
                let ch_bit = 1u16.checked_shl(channel as u32).unwrap_or(0);
                (channel_mask & ch_bit) != 0
                    && msg_cc == controller
                    && value >= min_value
                    && value <= max_value
            }
            (
                Self::Osc {
                    pattern,
                    require_nonzero,
                },
                RemoteMessage::OscTrigger {
                    address, arg_value, ..
                },
            ) => {
                if !pattern.matches(&address) {
                    return false;
                }
                if require_nonzero {
                    arg_value.abs() > 1.0e-6
                } else {
                    true
                }
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutingRule {
    pub id: u16,
    pub enabled: bool,
    pub priority: u8,
    pub pattern: RoutePattern,
    pub action: SwitchAction,
}

#[derive(Debug, Clone, Copy)]
pub struct RuleTable {
    slots: [Option<RoutingRule>; MAX_ROUTING_RULES],
    count: usize,
}

impl RuleTable {
    pub const fn new() -> Self {
        Self {
            slots: [None; MAX_ROUTING_RULES],
            count: 0,
        }
    }

    pub const fn len(&self) -> usize {
        self.count
    }

    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn insert(&mut self, rule: RoutingRule) -> Result<(), InterlockError> {
        let mut idx = 0usize;
        while idx < MAX_ROUTING_RULES {
            if let Some(existing) = self.slots[idx] {
                if existing.id == rule.id {
                    self.slots[idx] = Some(rule);
                    return Ok(());
                }
            }
            idx += 1;
        }
        let mut free_idx = 0usize;
        while free_idx < MAX_ROUTING_RULES {
            if self.slots[free_idx].is_none() {
                self.slots[free_idx] = Some(rule);
                self.count += 1;
                return Ok(());
            }
            free_idx += 1;
        }
        Err(InterlockError::RuleTableFull)
    }

    pub fn remove(&mut self, rule_id: u16) -> bool {
        let mut idx = 0usize;
        while idx < MAX_ROUTING_RULES {
            if let Some(existing) = self.slots[idx] {
                if existing.id == rule_id {
                    self.slots[idx] = None;
                    self.count = self.count.saturating_sub(1);
                    return true;
                }
            }
            idx += 1;
        }
        false
    }

    pub fn match_message(&self, msg: &RemoteMessage) -> Option<RoutingRule> {
        let mut best: Option<RoutingRule> = None;
        let mut idx = 0usize;
        while idx < MAX_ROUTING_RULES {
            if let Some(rule) = self.slots[idx] {
                if rule.enabled && rule.pattern.matches(msg) {
                    let replace = match best {
                        None => true,
                        Some(prev) => {
                            rule.priority > prev.priority
                                || (rule.priority == prev.priority && rule.id < prev.id)
                        }
                    };
                    if replace {
                        best = Some(rule);
                    }
                }
            }
            idx += 1;
        }
        best
    }

    pub fn write_to_hasher(&self, hasher: &mut Fnv1a64) {
        hasher.write_u32(self.count as u32);
        let mut idx = 0usize;
        while idx < MAX_ROUTING_RULES {
            if let Some(rule) = self.slots[idx] {
                hasher.write_byte(1);
                hasher.write_u16(rule.id);
                hasher.write_byte(u8::from(rule.enabled));
                hasher.write_byte(rule.priority);
                hasher.write_byte(rule.action.code());
            } else {
                hasher.write_byte(0);
            }
            idx += 1;
        }
    }
}

impl Default for RuleTable {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterlockPhase {
    Idle,
    FadingOut { target_song: u16 },
    Switching { target_song: u16, hold_left: u64 },
    FadingIn { target_song: u16 },
    Cooldown { remaining_samples: u64 },
}

impl InterlockPhase {
    pub const fn is_busy(self) -> bool {
        !matches!(self, Self::Idle)
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::FadingOut { .. } => 1,
            Self::Switching { .. } => 2,
            Self::FadingIn { .. } => 3,
            Self::Cooldown { .. } => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessDecision {
    Accepted(SwitchAction),
    Debounced,
    BlockedInterlock,
    BlockedSafetyLock,
    NoMatchingRule,
    InvalidMessage(InterlockError),
}

#[derive(Debug, Clone, Copy)]
struct CosineRamp {
    current: f32,
    start: f32,
    target: f32,
    elapsed: u64,
    duration: u64,
    active: bool,
}

impl CosineRamp {
    const fn new(initial: f32) -> Self {
        Self {
            current: initial,
            start: initial,
            target: initial,
            elapsed: 0,
            duration: 0,
            active: false,
        }
    }

    fn start_ramp(&mut self, target: f32, duration_samples: u64) {
        let safe_target = sanitize_sample_raw(target).clamp(0.0, 1.0);
        self.start = sanitize_sample_raw(self.current).clamp(0.0, 1.0);
        self.target = safe_target;
        self.elapsed = 0;
        self.duration = duration_samples;
        if duration_samples == 0 || (self.start - self.target).abs() < 1.0e-7 {
            self.current = safe_target;
            self.active = false;
        } else {
            self.active = true;
        }
    }

    fn next_sample(&mut self) -> f32 {
        if !self.active {
            return self.current;
        }
        self.elapsed = self.elapsed.saturating_add(1);
        if self.elapsed >= self.duration {
            self.current = self.target;
            self.active = false;
            return self.current;
        }
        let t = (self.elapsed as f32) / (self.duration as f32);
        let curve = 0.5 * (1.0 - (PI * t).cos());
        let value = self.start + (self.target - self.start) * curve;
        self.current = sanitize_sample_raw(value).clamp(0.0, 1.0);
        self.current
    }

    const fn is_finished(&self) -> bool {
        !self.active
    }

    const fn value(&self) -> f32 {
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LiveInterlockConfig {
    pub sample_rate_hz: f32,
    pub channels: usize,
    pub song_count: u16,
    pub debounce_ms: f32,
    pub fade_out_ms: f32,
    pub fade_in_ms: f32,
    pub switch_hold_samples: u64,
    pub cooldown_ms: f32,
    pub safety_window_ms: f32,
}

impl LiveInterlockConfig {
    pub const fn default_live(sample_rate_hz: f32, channels: usize) -> Self {
        Self {
            sample_rate_hz,
            channels,
            song_count: 16,
            debounce_ms: 80.0,
            fade_out_ms: 15.0,
            fade_in_ms: 15.0,
            switch_hold_samples: 64,
            cooldown_ms: 120.0,
            safety_window_ms: 5000.0,
        }
    }

    fn validate(&self) -> Result<(), InterlockError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(InterlockError::InvalidSampleRate);
        }
        if self.channels == 0 || self.channels > MAX_AUDIO_CHANNELS {
            return Err(InterlockError::InvalidChannelCount);
        }
        if self.song_count == 0 || self.song_count > MAX_SONGS {
            return Err(InterlockError::InvalidSongIndex);
        }
        if !self.debounce_ms.is_finite() || self.debounce_ms < 0.0 {
            return Err(InterlockError::InvalidDebounceWindow);
        }
        if !self.fade_out_ms.is_finite()
            || self.fade_out_ms < 0.0
            || !self.fade_in_ms.is_finite()
            || self.fade_in_ms < 0.0
            || !self.cooldown_ms.is_finite()
            || self.cooldown_ms < 0.0
        {
            return Err(InterlockError::InvalidRampDuration);
        }
        if !self.safety_window_ms.is_finite() || self.safety_window_ms < 0.0 {
            return Err(InterlockError::InvalidSafetyWindow);
        }
        Ok(())
    }

    fn ms_to_samples(&self, ms: f32) -> u64 {
        if ms <= 0.0 {
            return 0;
        }
        let samples = (self.sample_rate_hz * (ms * 0.001)).round();
        if !samples.is_finite() || samples <= 0.0 {
            0
        } else {
            samples as u64
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterlockTelemetry {
    pub current_song: u16,
    pub phase: InterlockPhase,
    pub current_gain: f32,
    pub muted: bool,
    pub live_armed: bool,
    pub safety_locked: bool,
    pub sample_cursor: u64,
    pub accepted_count: u64,
    pub debounced_count: u64,
    pub blocked_interlock_count: u64,
    pub blocked_safety_count: u64,
    pub no_match_count: u64,
    pub sanitized_sample_count: u64,
    pub audio_digest: u64,
    pub state_digest: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct LiveMidiOscInterlockDsp {
    config: LiveInterlockConfig,
    rules: RuleTable,
    debounce_samples: u64,
    fade_out_samples: u64,
    fade_in_samples: u64,
    cooldown_samples: u64,
    phase: InterlockPhase,
    ramp: CosineRamp,
    mute_ramp: CosineRamp,
    muted: bool,
    current_song: u16,
    live_armed: bool,
    safety_lock_until_sample: Option<u64>,
    sample_cursor: u64,
    last_event_sample: Option<u64>,
    last_event_digest: u64,
    accepted_count: u64,
    debounced_count: u64,
    blocked_interlock_count: u64,
    blocked_safety_count: u64,
    no_match_count: u64,
    sanitized_sample_count: u64,
    audio_hasher: Fnv1a64,
}

impl LiveMidiOscInterlockDsp {
    pub fn new(config: LiveInterlockConfig) -> Result<Self, InterlockError> {
        config.validate()?;
        Ok(Self {
            debounce_samples: config.ms_to_samples(config.debounce_ms),
            fade_out_samples: config.ms_to_samples(config.fade_out_ms),
            fade_in_samples: config.ms_to_samples(config.fade_in_ms),
            cooldown_samples: config.ms_to_samples(config.cooldown_ms),
            config,
            rules: RuleTable::new(),
            phase: InterlockPhase::Idle,
            ramp: CosineRamp::new(1.0),
            mute_ramp: CosineRamp::new(1.0),
            muted: false,
            current_song: 0,
            live_armed: false,
            safety_lock_until_sample: None,
            sample_cursor: 0,
            last_event_sample: None,
            last_event_digest: 0,
            accepted_count: 0,
            debounced_count: 0,
            blocked_interlock_count: 0,
            blocked_safety_count: 0,
            no_match_count: 0,
            sanitized_sample_count: 0,
            audio_hasher: Fnv1a64::new(),
        })
    }

    pub fn add_rule(&mut self, rule: RoutingRule) -> Result<(), InterlockError> {
        self.rules.insert(rule)
    }

    pub fn remove_rule(&mut self, rule_id: u16) -> bool {
        self.rules.remove(rule_id)
    }

    pub const fn rule_count(&self) -> usize {
        self.rules.len()
    }

    pub fn set_live_armed(&mut self, armed: bool) {
        self.live_armed = armed;
    }

    pub fn lock_safety_window(&mut self, duration_ms: f32) -> Result<(), InterlockError> {
        if !duration_ms.is_finite() || duration_ms <= 0.0 {
            return Err(InterlockError::InvalidSafetyWindow);
        }
        let span = self.config.ms_to_samples(duration_ms);
        self.safety_lock_until_sample = Some(self.sample_cursor.saturating_add(span));
        Ok(())
    }

    pub fn lock_default_safety_window(&mut self) -> Result<(), InterlockError> {
        self.lock_safety_window(self.config.safety_window_ms)
    }

    pub fn unlock_safety_window(&mut self) {
        self.safety_lock_until_sample = None;
    }

    pub const fn is_safety_locked(&self) -> bool {
        if self.live_armed {
            return true;
        }
        match self.safety_lock_until_sample {
            Some(end_sample) => self.sample_cursor < end_sample,
            None => false,
        }
    }

    pub const fn current_song(&self) -> u16 {
        self.current_song
    }

    pub const fn phase(&self) -> InterlockPhase {
        self.phase
    }

    pub const fn is_muted(&self) -> bool {
        self.muted
    }

    pub fn reset_counters(&mut self) {
        self.accepted_count = 0;
        self.debounced_count = 0;
        self.blocked_interlock_count = 0;
        self.blocked_safety_count = 0;
        self.no_match_count = 0;
        self.sanitized_sample_count = 0;
        self.audio_hasher = Fnv1a64::new();
    }

    fn resolve_target_song(&self, action: SwitchAction) -> Option<u16> {
        match action {
            SwitchAction::SelectSong { song_index } => {
                if song_index < self.config.song_count {
                    Some(song_index)
                } else {
                    None
                }
            }
            SwitchAction::NextSong => {
                let next = (self.current_song + 1) % self.config.song_count;
                Some(next)
            }
            SwitchAction::PrevSong => {
                let prev = if self.current_song == 0 {
                    self.config.song_count - 1
                } else {
                    self.current_song - 1
                };
                Some(prev)
            }
            _ => None,
        }
    }

    fn begin_song_switch(&mut self, target_song: u16) {
        if self.fade_out_samples == 0 {
            self.ramp.start_ramp(0.0, 0);
            self.phase = InterlockPhase::Switching {
                target_song,
                hold_left: self.config.switch_hold_samples,
            };
        } else {
            self.ramp.start_ramp(0.0, self.fade_out_samples);
            self.phase = InterlockPhase::FadingOut { target_song };
        }
    }

    pub fn submit_message(&mut self, msg: RemoteMessage) -> ProcessDecision {
        if let Err(err) = msg.validate() {
            return ProcessDecision::InvalidMessage(err);
        }
        let Some(rule) = self.rules.match_message(&msg) else {
            self.no_match_count = self.no_match_count.saturating_add(1);
            return ProcessDecision::NoMatchingRule;
        };
        let action = rule.action;
        if action.risk_level() == RiskLevel::HighRisk && self.is_safety_locked() {
            self.blocked_safety_count = self.blocked_safety_count.saturating_add(1);
            return ProcessDecision::BlockedSafetyLock;
        }
        let msg_digest = msg.digest();
        if action != SwitchAction::PanicAllNotesOff {
            if let Some(last_sample) = self.last_event_sample {
                let delta = self.sample_cursor.saturating_sub(last_sample);
                if delta < self.debounce_samples && msg_digest == self.last_event_digest {
                    self.debounced_count = self.debounced_count.saturating_add(1);
                    return ProcessDecision::Debounced;
                }
            }
        }
        if action.is_song_switch() {
            if self.phase.is_busy() {
                self.blocked_interlock_count = self.blocked_interlock_count.saturating_add(1);
                return ProcessDecision::BlockedInterlock;
            }
            let Some(target_song) = self.resolve_target_song(action) else {
                return ProcessDecision::InvalidMessage(InterlockError::InvalidSongIndex);
            };
            self.begin_song_switch(target_song);
        } else {
            match action {
                SwitchAction::ToggleMute => {
                    self.muted = !self.muted;
                    let target = if self.muted { 0.0 } else { 1.0 };
                    let ramp_len = if self.muted {
                        self.fade_out_samples
                    } else {
                        self.fade_in_samples
                    };
                    self.mute_ramp.start_ramp(target, ramp_len);
                }
                SwitchAction::PanicAllNotesOff => {
                    self.muted = true;
                    self.mute_ramp.start_ramp(0.0, self.fade_out_samples);
                    self.phase = InterlockPhase::Idle;
                    self.ramp.start_ramp(1.0, 0);
                }
                SwitchAction::ClearSafetyLock => {
                    self.live_armed = false;
                    self.safety_lock_until_sample = None;
                }
                SwitchAction::ResetTransport
                | SwitchAction::LoadSetlist { .. }
                | SwitchAction::EmergencyBypass => {}
                SwitchAction::SelectSong { .. }
                | SwitchAction::NextSong
                | SwitchAction::PrevSong => {}
            }
        }
        self.last_event_sample = Some(self.sample_cursor);
        self.last_event_digest = msg_digest;
        self.accepted_count = self.accepted_count.saturating_add(1);
        ProcessDecision::Accepted(action)
    }

    fn advance_state_one_frame(&mut self) -> f32 {
        let switch_gain = match self.phase {
            InterlockPhase::Idle => 1.0,
            InterlockPhase::FadingOut { target_song } => {
                let g = self.ramp.next_sample();
                if self.ramp.is_finished() {
                    self.phase = InterlockPhase::Switching {
                        target_song,
                        hold_left: self.config.switch_hold_samples,
                    };
                }
                g
            }
            InterlockPhase::Switching {
                target_song,
                hold_left,
            } => {
                if hold_left <= 1 {
                    self.current_song = target_song;
                    if self.fade_in_samples == 0 {
                        self.ramp.start_ramp(1.0, 0);
                        if self.cooldown_samples == 0 {
                            self.phase = InterlockPhase::Idle;
                        } else {
                            self.phase = InterlockPhase::Cooldown {
                                remaining_samples: self.cooldown_samples,
                            };
                        }
                    } else {
                        self.ramp.start_ramp(1.0, self.fade_in_samples);
                        self.phase = InterlockPhase::FadingIn { target_song };
                    }
                } else {
                    self.phase = InterlockPhase::Switching {
                        target_song,
                        hold_left: hold_left - 1,
                    };
                }
                0.0
            }
            InterlockPhase::FadingIn { .. } => {
                let g = self.ramp.next_sample();
                if self.ramp.is_finished() {
                    if self.cooldown_samples == 0 {
                        self.phase = InterlockPhase::Idle;
                    } else {
                        self.phase = InterlockPhase::Cooldown {
                            remaining_samples: self.cooldown_samples,
                        };
                    }
                }
                g
            }
            InterlockPhase::Cooldown { remaining_samples } => {
                if remaining_samples <= 1 {
                    self.phase = InterlockPhase::Idle;
                } else {
                    self.phase = InterlockPhase::Cooldown {
                        remaining_samples: remaining_samples - 1,
                    };
                }
                1.0
            }
        };
        let mute_gain = self.mute_ramp.next_sample();
        let combined = sanitize_sample_raw(switch_gain * mute_gain).clamp(0.0, 1.0);
        if let Some(end_sample) = self.safety_lock_until_sample {
            if self.sample_cursor >= end_sample {
                self.safety_lock_until_sample = None;
            }
        }
        self.sample_cursor = self.sample_cursor.saturating_add(1);
        combined
    }

    pub fn process_block(
        &mut self,
        inputs: &[f32],
        outputs: &mut [f32],
    ) -> Result<usize, InterlockError> {
        if inputs.len() != outputs.len() {
            return Err(InterlockError::BufferLengthMismatch);
        }
        let channels = self.config.channels;
        if !inputs.len().is_multiple_of(channels) {
            return Err(InterlockError::BufferLengthMismatch);
        }
        let frames = inputs.len() / channels;
        let mut frame = 0usize;
        while frame < frames {
            let gain = self.advance_state_one_frame();
            let base = frame * channels;
            let mut ch = 0usize;
            while ch < channels {
                let (clean_in, was_sanitized) = sanitize_sample(inputs[base + ch]);
                if was_sanitized {
                    self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
                }
                let (clean_out, out_sanitized) = sanitize_sample(clean_in * gain);
                if out_sanitized {
                    self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
                }
                outputs[base + ch] = clean_out;
                self.audio_hasher.write_f32(clean_out);
                ch += 1;
            }
            frame += 1;
        }
        Ok(frames)
    }

    pub fn state_digest(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.write_f32(self.config.sample_rate_hz);
        h.write_u32(self.config.channels as u32);
        h.write_u16(self.config.song_count);
        h.write_u64(self.debounce_samples);
        h.write_u64(self.fade_out_samples);
        h.write_u64(self.fade_in_samples);
        h.write_u64(self.cooldown_samples);
        h.write_byte(self.phase.code());
        h.write_u16(self.current_song);
        h.write_byte(u8::from(self.muted));
        h.write_byte(u8::from(self.live_armed));
        h.write_byte(u8::from(self.is_safety_locked()));
        h.write_f32(self.ramp.value());
        h.write_f32(self.mute_ramp.value());
        h.write_u64(self.sample_cursor);
        h.write_u64(self.accepted_count);
        h.write_u64(self.debounced_count);
        h.write_u64(self.blocked_interlock_count);
        h.write_u64(self.blocked_safety_count);
        h.write_u64(self.no_match_count);
        h.write_u64(self.sanitized_sample_count);
        h.write_u64(self.audio_hasher.finish());
        self.rules.write_to_hasher(&mut h);
        h.finish()
    }

    pub fn telemetry(&self) -> InterlockTelemetry {
        let combined_gain =
            sanitize_sample_raw(self.ramp.value() * self.mute_ramp.value()).clamp(0.0, 1.0);
        InterlockTelemetry {
            current_song: self.current_song,
            phase: self.phase,
            current_gain: combined_gain,
            muted: self.muted,
            live_armed: self.live_armed,
            safety_locked: self.is_safety_locked(),
            sample_cursor: self.sample_cursor,
            accepted_count: self.accepted_count,
            debounced_count: self.debounced_count,
            blocked_interlock_count: self.blocked_interlock_count,
            blocked_safety_count: self.blocked_safety_count,
            no_match_count: self.no_match_count,
            sanitized_sample_count: self.sanitized_sample_count,
            audio_digest: self.audio_hasher.finish(),
            state_digest: self.state_digest(),
        }
    }
}

#[cfg(test)]
mod tests;
