use core::fmt;

pub const MIDI_CHANNEL_COUNT: usize = 16;
pub const MIDI_NOTE_COUNT: usize = 128;
pub const MAX_PENDING_RESET_EVENTS: usize = 256;
pub const DEFAULT_MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const DEFAULT_MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const DEFAULT_STUCK_TIMEOUT_MS: u32 = 30_000;
pub const DEFAULT_PANIC_RAMP_MS: f32 = 5.0;
pub const MAX_PANIC_RAMP_MS: f32 = 500.0;
pub const DENORMAL_THRESHOLD: f32 = 1.0e-30;

pub const CC_MODULATION: u8 = 1;
pub const CC_VOLUME: u8 = 7;
pub const CC_EXPRESSION: u8 = 11;
pub const CC_SUSTAIN_PEDAL: u8 = 64;
pub const CC_PORTAMENTO: u8 = 65;
pub const CC_SOSTENUTO_PEDAL: u8 = 66;
pub const CC_SOFT_PEDAL: u8 = 67;
pub const CC_HOLD_2: u8 = 69;
pub const CC_ALL_SOUND_OFF: u8 = 120;
pub const CC_RESET_ALL_CONTROLLERS: u8 = 121;
pub const CC_ALL_NOTES_OFF: u8 = 123;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MidiGuardError {
    InvalidChannel { channel: u8 },
    InvalidNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidController { controller: u8 },
    InvalidValue { value: u8 },
    InvalidPitchBend { bend: i16 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidTimeoutMs { timeout_ms: u32 },
    InvalidRampMs,
    OutputBufferFull,
}

impl MidiGuardError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidChannel { .. } => "MIDI 通道超出有效范围（0..=15）",
            Self::InvalidNote { .. } => "MIDI 音符编号超出有效范围（0..=127）",
            Self::InvalidVelocity { .. } => "MIDI 力度超出有效范围（0..=127）",
            Self::InvalidController { .. } => "MIDI 控制器编号超出有效范围（0..=127）",
            Self::InvalidValue { .. } => "MIDI 参数值超出有效范围（0..=127）",
            Self::InvalidPitchBend { .. } => "MIDI 弯音值超出有效范围（-8192..=8191）",
            Self::InvalidSampleRate { .. } => "采样率超出支持范围（8000..=384000 Hz）",
            Self::InvalidTimeoutMs { .. } => "挂音检测超时必须大于 0 毫秒",
            Self::InvalidRampMs => "紧急复位淡出时间必须是 0.0..=500.0 毫秒内的有限数值",
            Self::OutputBufferFull => "MIDI 复位事件队列已满",
        }
    }
}

impl fmt::Display for MidiGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PanicScope {
    SingleChannel(u8),
    AllChannels,
    StuckNotesOnly,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PanicResetMode {
    SoftNotesOff,
    FullEmergency,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GuardEvent {
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    PitchBend {
        channel: u8,
        bend: i16,
    },
    ChannelPressure {
        channel: u8,
        pressure: u8,
    },
    PolyAftertouch {
        channel: u8,
        note: u8,
        pressure: u8,
    },
}

impl Default for GuardEvent {
    fn default() -> Self {
        Self::ControlChange {
            channel: 0,
            controller: CC_ALL_NOTES_OFF,
            value: 0,
        }
    }
}

impl GuardEvent {
    pub const fn channel(self) -> u8 {
        match self {
            Self::NoteOn { channel, .. }
            | Self::NoteOff { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::PitchBend { channel, .. }
            | Self::ChannelPressure { channel, .. }
            | Self::PolyAftertouch { channel, .. } => channel,
        }
    }

    pub const fn validate(self) -> Result<(), MidiGuardError> {
        let ch = self.channel();
        if ch as usize >= MIDI_CHANNEL_COUNT {
            return Err(MidiGuardError::InvalidChannel { channel: ch });
        }
        match self {
            Self::NoteOn { note, velocity, .. } | Self::NoteOff { note, velocity, .. } => {
                if note as usize >= MIDI_NOTE_COUNT {
                    return Err(MidiGuardError::InvalidNote { note });
                }
                if velocity > 127 {
                    return Err(MidiGuardError::InvalidVelocity { velocity });
                }
                Ok(())
            }
            Self::ControlChange {
                controller, value, ..
            } => {
                if controller > 127 {
                    return Err(MidiGuardError::InvalidController { controller });
                }
                if value > 127 {
                    return Err(MidiGuardError::InvalidValue { value });
                }
                Ok(())
            }
            Self::PitchBend { bend, .. } => {
                if bend < -8192 || bend > 8191 {
                    return Err(MidiGuardError::InvalidPitchBend { bend });
                }
                Ok(())
            }
            Self::ChannelPressure { pressure, .. } => {
                if pressure > 127 {
                    return Err(MidiGuardError::InvalidValue { value: pressure });
                }
                Ok(())
            }
            Self::PolyAftertouch { note, pressure, .. } => {
                if note as usize >= MIDI_NOTE_COUNT {
                    return Err(MidiGuardError::InvalidNote { note });
                }
                if pressure > 127 {
                    return Err(MidiGuardError::InvalidValue { value: pressure });
                }
                Ok(())
            }
        }
    }

    pub const fn to_midi_bytes(self) -> [u8; 3] {
        match self {
            Self::NoteOn {
                channel,
                note,
                velocity,
            } => [0x90 | (channel & 0x0F), note & 0x7F, velocity & 0x7F],
            Self::NoteOff {
                channel,
                note,
                velocity,
            } => [0x80 | (channel & 0x0F), note & 0x7F, velocity & 0x7F],
            Self::ControlChange {
                channel,
                controller,
                value,
            } => [0xB0 | (channel & 0x0F), controller & 0x7F, value & 0x7F],
            Self::PitchBend { channel, bend } => {
                let raw = (bend as i32 + 8192) as u16;
                let lsb = (raw & 0x7F) as u8;
                let msb = ((raw >> 7) & 0x7F) as u8;
                [0xE0 | (channel & 0x0F), lsb, msb]
            }
            Self::ChannelPressure { channel, pressure } => {
                [0xD0 | (channel & 0x0F), pressure & 0x7F, 0]
            }
            Self::PolyAftertouch {
                channel,
                note,
                pressure,
            } => [0xA0 | (channel & 0x0F), note & 0x7F, pressure & 0x7F],
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MidiPanicGuardConfig {
    pub sample_rate_hz: u32,
    pub stuck_timeout_ms: u32,
    pub panic_ramp_ms: f32,
    pub reset_pitch_bend_on_panic: bool,
    pub clear_pedals_on_panic: bool,
    pub send_all_sound_off: bool,
    pub send_reset_all_controllers: bool,
    pub auto_detect_stuck_notes: bool,
}

impl Default for MidiPanicGuardConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            stuck_timeout_ms: DEFAULT_STUCK_TIMEOUT_MS,
            panic_ramp_ms: DEFAULT_PANIC_RAMP_MS,
            reset_pitch_bend_on_panic: true,
            clear_pedals_on_panic: true,
            send_all_sound_off: true,
            send_reset_all_controllers: true,
            auto_detect_stuck_notes: true,
        }
    }
}

impl MidiPanicGuardConfig {
    pub fn validate(&self) -> Result<(), MidiGuardError> {
        if self.sample_rate_hz < DEFAULT_MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > DEFAULT_MAX_SAMPLE_RATE_HZ
        {
            return Err(MidiGuardError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.stuck_timeout_ms == 0 {
            return Err(MidiGuardError::InvalidTimeoutMs {
                timeout_ms: self.stuck_timeout_ms,
            });
        }
        if !self.panic_ramp_ms.is_finite()
            || self.panic_ramp_ms < 0.0
            || self.panic_ramp_ms > MAX_PANIC_RAMP_MS
        {
            return Err(MidiGuardError::InvalidRampMs);
        }
        Ok(())
    }

    fn stuck_timeout_samples(&self) -> u64 {
        let numerator = (self.sample_rate_hz as u64).saturating_mul(self.stuck_timeout_ms as u64);
        let samples = numerator / 1000;
        if samples == 0 { 1 } else { samples }
    }

    fn ramp_samples(&self) -> u32 {
        if self.panic_ramp_ms <= 0.0 {
            return 0;
        }
        let raw = (self.sample_rate_hz as f64) * (self.panic_ramp_ms as f64) * 0.001;
        if !raw.is_finite() || raw <= 0.0 {
            0
        } else if raw >= u32::MAX as f64 {
            u32::MAX
        } else {
            let rounded = (raw + 0.5) as u32;
            if rounded == 0 { 1 } else { rounded }
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct MidiGuardTelemetry {
    pub active_note_count: u32,
    pub held_by_sustain_count: u32,
    pub held_by_sostenuto_count: u32,
    pub sustain_active_channels_mask: u16,
    pub sostenuto_active_channels_mask: u16,
    pub total_note_on_count: u64,
    pub total_note_off_count: u64,
    pub duplicate_note_on_count: u64,
    pub orphan_note_off_count: u64,
    pub stuck_note_timeout_count: u64,
    pub panic_trigger_count: u64,
    pub emitted_reset_event_count: u64,
    pub dropped_reset_event_count: u64,
    pub sanitized_non_finite_samples: u64,
    pub audio_ramp_active: bool,
    pub audio_muted: bool,
    pub current_gain: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct FixedMidiEventQueue {
    items: [GuardEvent; MAX_PENDING_RESET_EVENTS],
    head: usize,
    len: usize,
}

impl Default for FixedMidiEventQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl FixedMidiEventQueue {
    pub const fn new() -> Self {
        Self {
            items: [GuardEvent::ControlChange {
                channel: 0,
                controller: CC_ALL_NOTES_OFF,
                value: 0,
            }; MAX_PENDING_RESET_EVENTS],
            head: 0,
            len: 0,
        }
    }

    pub const fn capacity(&self) -> usize {
        MAX_PENDING_RESET_EVENTS
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn is_full(&self) -> bool {
        self.len >= MAX_PENDING_RESET_EVENTS
    }

    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    pub fn push(&mut self, event: GuardEvent) -> Result<(), MidiGuardError> {
        if self.len >= MAX_PENDING_RESET_EVENTS {
            return Err(MidiGuardError::OutputBufferFull);
        }
        let idx = (self.head + self.len) % MAX_PENDING_RESET_EVENTS;
        self.items[idx] = event;
        self.len += 1;
        Ok(())
    }

    pub fn pop(&mut self) -> Option<GuardEvent> {
        if self.len == 0 {
            return None;
        }
        let item = self.items[self.head];
        self.head = (self.head + 1) % MAX_PENDING_RESET_EVENTS;
        self.len -= 1;
        Some(item)
    }

    pub fn drain_into(&mut self, out: &mut [GuardEvent]) -> usize {
        let mut count = 0;
        while count < out.len() {
            match self.pop() {
                Some(ev) => {
                    out[count] = ev;
                    count += 1;
                }
                None => break,
            }
        }
        count
    }
}

#[derive(Copy, Clone, Debug)]
struct ChannelState {
    key_down_mask: [u64; 2],
    active_mask: [u64; 2],
    sustain_held_mask: [u64; 2],
    sostenuto_held_mask: [u64; 2],
    note_on_sample: [u64; MIDI_NOTE_COUNT],
    sustain_pedal_on: bool,
    sostenuto_pedal_on: bool,
    soft_pedal_on: bool,
    hold2_pedal_on: bool,
    portamento_on: bool,
    pitch_bend: i16,
    channel_pressure: u8,
    modulation: u8,
    expression: u8,
    volume: u8,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self::new()
    }
}

impl ChannelState {
    const fn new() -> Self {
        Self {
            key_down_mask: [0, 0],
            active_mask: [0, 0],
            sustain_held_mask: [0, 0],
            sostenuto_held_mask: [0, 0],
            note_on_sample: [0; MIDI_NOTE_COUNT],
            sustain_pedal_on: false,
            sostenuto_pedal_on: false,
            soft_pedal_on: false,
            hold2_pedal_on: false,
            portamento_on: false,
            pitch_bend: 0,
            channel_pressure: 0,
            modulation: 0,
            expression: 127,
            volume: 100,
        }
    }

    #[inline]
    const fn mask_word_and_bit(note: u8) -> (usize, u64) {
        let word = (note >> 6) as usize;
        let bit = 1u64 << (note & 63);
        (word, bit)
    }

    #[inline]
    fn has_bit(mask: &[u64; 2], note: u8) -> bool {
        let (w, b) = Self::mask_word_and_bit(note);
        (mask[w] & b) != 0
    }

    #[inline]
    fn set_bit(mask: &mut [u64; 2], note: u8) {
        let (w, b) = Self::mask_word_and_bit(note);
        mask[w] |= b;
    }

    #[inline]
    fn clear_bit(mask: &mut [u64; 2], note: u8) {
        let (w, b) = Self::mask_word_and_bit(note);
        mask[w] &= !b;
    }

    #[inline]
    const fn mask_count(mask: [u64; 2]) -> u32 {
        mask[0].count_ones() + mask[1].count_ones()
    }

    fn reset_notes(&mut self) {
        self.key_down_mask = [0, 0];
        self.active_mask = [0, 0];
        self.sustain_held_mask = [0, 0];
        self.sostenuto_held_mask = [0, 0];
    }

    fn reset_controllers(&mut self) {
        self.sustain_pedal_on = false;
        self.sostenuto_pedal_on = false;
        self.soft_pedal_on = false;
        self.hold2_pedal_on = false;
        self.portamento_on = false;
        self.pitch_bend = 0;
        self.channel_pressure = 0;
        self.modulation = 0;
        self.expression = 127;
        self.volume = 100;
    }
}

#[derive(Copy, Clone, Debug)]
pub struct LiveMidiPanicGuard {
    config: MidiPanicGuardConfig,
    channels: [ChannelState; MIDI_CHANNEL_COUNT],
    sample_clock: u64,
    stuck_timeout_samples: u64,
    ramp_samples_total: u32,
    ramp_samples_remaining: u32,
    ramp_active: bool,
    audio_muted: bool,
    current_gain: f32,
    pending_events: FixedMidiEventQueue,
    telemetry: MidiGuardTelemetry,
}

impl LiveMidiPanicGuard {
    pub fn new(config: MidiPanicGuardConfig) -> Result<Self, MidiGuardError> {
        config.validate()?;
        let stuck_timeout_samples = config.stuck_timeout_samples();
        let ramp_samples_total = config.ramp_samples();
        let mut telemetry = MidiGuardTelemetry::default();
        telemetry.current_gain = 1.0;
        Ok(Self {
            config,
            channels: [ChannelState::new(); MIDI_CHANNEL_COUNT],
            sample_clock: 0,
            stuck_timeout_samples,
            ramp_samples_total,
            ramp_samples_remaining: 0,
            ramp_active: false,
            audio_muted: false,
            current_gain: 1.0,
            pending_events: FixedMidiEventQueue::new(),
            telemetry,
        })
    }

    pub fn with_default_sample_rate(sample_rate_hz: u32) -> Result<Self, MidiGuardError> {
        let config = MidiPanicGuardConfig {
            sample_rate_hz,
            ..MidiPanicGuardConfig::default()
        };
        Self::new(config)
    }

    pub fn reconfigure(&mut self, config: MidiPanicGuardConfig) -> Result<(), MidiGuardError> {
        config.validate()?;
        self.config = config;
        self.stuck_timeout_samples = config.stuck_timeout_samples();
        self.ramp_samples_total = config.ramp_samples();
        Ok(())
    }

    pub fn config(&self) -> MidiPanicGuardConfig {
        self.config
    }

    pub fn sample_clock(&self) -> u64 {
        self.sample_clock
    }

    pub fn is_note_active(&self, channel: u8, note: u8) -> bool {
        if channel as usize >= MIDI_CHANNEL_COUNT || note as usize >= MIDI_NOTE_COUNT {
            return false;
        }
        ChannelState::has_bit(&self.channels[channel as usize].active_mask, note)
    }

    pub fn channel_active_note_count(&self, channel: u8) -> u16 {
        if channel as usize >= MIDI_CHANNEL_COUNT {
            return 0;
        }
        ChannelState::mask_count(self.channels[channel as usize].active_mask) as u16
    }

    pub fn active_channel_mask(&self) -> u16 {
        let mut mask = 0u16;
        let mut ch = 0usize;
        while ch < MIDI_CHANNEL_COUNT {
            if self.channels[ch].active_mask[0] != 0 || self.channels[ch].active_mask[1] != 0 {
                mask |= 1u16 << ch;
            }
            ch += 1;
        }
        mask
    }

    pub fn pending_event_count(&self) -> usize {
        self.pending_events.len()
    }

    pub fn pop_event(&mut self) -> Option<GuardEvent> {
        self.pending_events.pop()
    }

    pub fn drain_events(&mut self, out: &mut [GuardEvent]) -> usize {
        self.pending_events.drain_into(out)
    }

    pub fn telemetry(&self) -> MidiGuardTelemetry {
        let mut t = self.telemetry;
        let mut active_total = 0u32;
        let mut sustain_total = 0u32;
        let mut sostenuto_total = 0u32;
        let mut sustain_mask = 0u16;
        let mut sostenuto_mask = 0u16;
        let mut ch = 0usize;
        while ch < MIDI_CHANNEL_COUNT {
            let state = &self.channels[ch];
            active_total += ChannelState::mask_count(state.active_mask);
            sustain_total += ChannelState::mask_count(state.sustain_held_mask);
            sostenuto_total += ChannelState::mask_count(state.sostenuto_held_mask);
            if state.sustain_pedal_on {
                sustain_mask |= 1u16 << ch;
            }
            if state.sostenuto_pedal_on {
                sostenuto_mask |= 1u16 << ch;
            }
            ch += 1;
        }
        t.active_note_count = active_total;
        t.held_by_sustain_count = sustain_total;
        t.held_by_sostenuto_count = sostenuto_total;
        t.sustain_active_channels_mask = sustain_mask;
        t.sostenuto_active_channels_mask = sostenuto_mask;
        t.audio_ramp_active = self.ramp_active;
        t.audio_muted = self.audio_muted;
        t.current_gain = self.current_gain;
        t
    }

    pub fn process_event(&mut self, event: GuardEvent) -> Result<(), MidiGuardError> {
        event.validate()?;
        match event {
            GuardEvent::NoteOn {
                channel,
                note,
                velocity,
            } => {
                if velocity == 0 {
                    self.handle_note_off(channel, note);
                } else {
                    self.handle_note_on(channel, note);
                }
            }
            GuardEvent::NoteOff { channel, note, .. } => {
                self.handle_note_off(channel, note);
            }
            GuardEvent::ControlChange {
                channel,
                controller,
                value,
            } => {
                self.handle_cc(channel, controller, value);
            }
            GuardEvent::PitchBend { channel, bend } => {
                self.channels[channel as usize].pitch_bend = bend;
            }
            GuardEvent::ChannelPressure { channel, pressure } => {
                self.channels[channel as usize].channel_pressure = pressure;
            }
            GuardEvent::PolyAftertouch { .. } => {}
        }
        Ok(())
    }

    fn handle_note_on(&mut self, channel: u8, note: u8) {
        let ch = &mut self.channels[channel as usize];
        self.telemetry.total_note_on_count = self.telemetry.total_note_on_count.saturating_add(1);
        if ChannelState::has_bit(&ch.active_mask, note) {
            self.telemetry.duplicate_note_on_count =
                self.telemetry.duplicate_note_on_count.saturating_add(1);
        }
        ChannelState::set_bit(&mut ch.key_down_mask, note);
        ChannelState::set_bit(&mut ch.active_mask, note);
        ChannelState::clear_bit(&mut ch.sustain_held_mask, note);
        ch.note_on_sample[note as usize] = self.sample_clock;
    }

    fn handle_note_off(&mut self, channel: u8, note: u8) {
        let ch = &mut self.channels[channel as usize];
        self.telemetry.total_note_off_count = self.telemetry.total_note_off_count.saturating_add(1);
        if !ChannelState::has_bit(&ch.active_mask, note) {
            self.telemetry.orphan_note_off_count =
                self.telemetry.orphan_note_off_count.saturating_add(1);
            return;
        }
        ChannelState::clear_bit(&mut ch.key_down_mask, note);
        if ch.sustain_pedal_on || ch.hold2_pedal_on {
            ChannelState::set_bit(&mut ch.sustain_held_mask, note);
            return;
        }
        if ChannelState::has_bit(&ch.sostenuto_held_mask, note) {
            return;
        }
        ChannelState::clear_bit(&mut ch.active_mask, note);
    }

    fn handle_cc(&mut self, channel: u8, controller: u8, value: u8) {
        match controller {
            CC_MODULATION => {
                self.channels[channel as usize].modulation = value;
            }
            CC_VOLUME => {
                self.channels[channel as usize].volume = value;
            }
            CC_EXPRESSION => {
                self.channels[channel as usize].expression = value;
            }
            CC_SUSTAIN_PEDAL => {
                let is_on = value >= 64;
                let was_on = self.channels[channel as usize].sustain_pedal_on;
                self.channels[channel as usize].sustain_pedal_on = is_on;
                if was_on && !is_on && !self.channels[channel as usize].hold2_pedal_on {
                    self.release_sustain_held(channel);
                }
            }
            CC_HOLD_2 => {
                let is_on = value >= 64;
                let was_on = self.channels[channel as usize].hold2_pedal_on;
                self.channels[channel as usize].hold2_pedal_on = is_on;
                if was_on && !is_on && !self.channels[channel as usize].sustain_pedal_on {
                    self.release_sustain_held(channel);
                }
            }
            CC_SOSTENUTO_PEDAL => {
                let is_on = value >= 64;
                let was_on = self.channels[channel as usize].sostenuto_pedal_on;
                self.channels[channel as usize].sostenuto_pedal_on = is_on;
                if !was_on && is_on {
                    let ch = &mut self.channels[channel as usize];
                    ch.sostenuto_held_mask = ch.key_down_mask;
                } else if was_on && !is_on {
                    self.release_sostenuto_held(channel);
                }
            }
            CC_SOFT_PEDAL => {
                self.channels[channel as usize].soft_pedal_on = value >= 64;
            }
            CC_PORTAMENTO => {
                self.channels[channel as usize].portamento_on = value >= 64;
            }
            CC_ALL_SOUND_OFF | CC_ALL_NOTES_OFF => {
                self.channels[channel as usize].reset_notes();
            }
            CC_RESET_ALL_CONTROLLERS => {
                self.channels[channel as usize].reset_controllers();
            }
            _ => {}
        }
    }

    fn release_sustain_held(&mut self, channel: u8) {
        let mut to_release = [0u64; 2];
        {
            let ch = &mut self.channels[channel as usize];
            let mut w = 0usize;
            while w < 2 {
                let releasable =
                    ch.sustain_held_mask[w] & !ch.key_down_mask[w] & !ch.sostenuto_held_mask[w];
                to_release[w] = releasable;
                ch.sustain_held_mask[w] = 0;
                ch.active_mask[w] &= !releasable;
                w += 1;
            }
        }
        self.emit_note_offs_for_mask(channel, to_release);
    }

    fn release_sostenuto_held(&mut self, channel: u8) {
        let mut to_release = [0u64; 2];
        {
            let ch = &mut self.channels[channel as usize];
            let mut w = 0usize;
            while w < 2 {
                let releasable =
                    ch.sostenuto_held_mask[w] & !ch.key_down_mask[w] & !ch.sustain_held_mask[w];
                to_release[w] = releasable;
                ch.sostenuto_held_mask[w] = 0;
                ch.active_mask[w] &= !releasable;
                w += 1;
            }
        }
        self.emit_note_offs_for_mask(channel, to_release);
    }

    fn emit_note_offs_for_mask(&mut self, channel: u8, mask: [u64; 2]) -> usize {
        let mut emitted = 0usize;
        let mut w = 0usize;
        while w < 2 {
            let mut bits = mask[w];
            while bits != 0 {
                let tz = bits.trailing_zeros() as usize;
                let note = (w * 64 + tz) as u8;
                self.push_reset_event(GuardEvent::NoteOff {
                    channel,
                    note,
                    velocity: 0,
                });
                emitted += 1;
                bits &= bits - 1;
            }
            w += 1;
        }
        emitted
    }

    fn push_reset_event(&mut self, event: GuardEvent) {
        match self.pending_events.push(event) {
            Ok(()) => {
                self.telemetry.emitted_reset_event_count =
                    self.telemetry.emitted_reset_event_count.saturating_add(1);
            }
            Err(_) => {
                self.telemetry.dropped_reset_event_count =
                    self.telemetry.dropped_reset_event_count.saturating_add(1);
            }
        }
    }

    pub fn advance_samples(&mut self, frames: u64) -> usize {
        self.sample_clock = self.sample_clock.saturating_add(frames);
        if !self.config.auto_detect_stuck_notes {
            return 0;
        }
        self.sweep_stuck_notes()
    }

    fn sweep_stuck_notes(&mut self) -> usize {
        let timeout = self.stuck_timeout_samples;
        let now = self.sample_clock;
        let mut swept = 0usize;
        let mut ch = 0usize;
        while ch < MIDI_CHANNEL_COUNT {
            let mut expired_mask = [0u64; 2];
            {
                let state = &mut self.channels[ch];
                let mut w = 0usize;
                while w < 2 {
                    let mut bits = state.active_mask[w];
                    while bits != 0 {
                        let tz = bits.trailing_zeros() as usize;
                        let note_idx = w * 64 + tz;
                        let elapsed = now.saturating_sub(state.note_on_sample[note_idx]);
                        if elapsed >= timeout {
                            expired_mask[w] |= 1u64 << tz;
                            state.active_mask[w] &= !(1u64 << tz);
                            state.key_down_mask[w] &= !(1u64 << tz);
                            state.sustain_held_mask[w] &= !(1u64 << tz);
                            state.sostenuto_held_mask[w] &= !(1u64 << tz);
                        }
                        bits &= bits - 1;
                    }
                    w += 1;
                }
            }
            let count = self.emit_note_offs_for_mask(ch as u8, expired_mask);
            if count > 0 {
                self.telemetry.stuck_note_timeout_count = self
                    .telemetry
                    .stuck_note_timeout_count
                    .saturating_add(count as u64);
                swept += count;
            }
            ch += 1;
        }
        swept
    }

    pub fn trigger_panic(&mut self, scope: PanicScope, mode: PanicResetMode) -> usize {
        self.telemetry.panic_trigger_count = self.telemetry.panic_trigger_count.saturating_add(1);
        let before = self.telemetry.emitted_reset_event_count;
        match scope {
            PanicScope::StuckNotesOnly => {
                self.sweep_stuck_notes();
            }
            PanicScope::SingleChannel(channel) => {
                if (channel as usize) < MIDI_CHANNEL_COUNT {
                    self.reset_channel(channel, mode);
                }
            }
            PanicScope::AllChannels => {
                let mut ch = 0u8;
                while (ch as usize) < MIDI_CHANNEL_COUNT {
                    self.reset_channel(ch, mode);
                    ch += 1;
                }
            }
        }
        if matches!(mode, PanicResetMode::FullEmergency) {
            if self.ramp_samples_total == 0 {
                self.ramp_active = false;
                self.ramp_samples_remaining = 0;
                self.current_gain = 0.0;
                self.audio_muted = true;
            } else {
                self.ramp_active = true;
                self.ramp_samples_remaining = self.ramp_samples_total;
                self.audio_muted = false;
            }
        }
        self.telemetry
            .emitted_reset_event_count
            .saturating_sub(before) as usize
    }

    fn reset_channel(&mut self, channel: u8, mode: PanicResetMode) {
        let mask = self.channels[channel as usize].active_mask;
        self.emit_note_offs_for_mask(channel, mask);
        self.channels[channel as usize].reset_notes();
        if matches!(mode, PanicResetMode::FullEmergency) {
            if self.config.clear_pedals_on_panic {
                self.push_reset_event(GuardEvent::ControlChange {
                    channel,
                    controller: CC_SUSTAIN_PEDAL,
                    value: 0,
                });
                self.push_reset_event(GuardEvent::ControlChange {
                    channel,
                    controller: CC_SOSTENUTO_PEDAL,
                    value: 0,
                });
                self.push_reset_event(GuardEvent::ControlChange {
                    channel,
                    controller: CC_HOLD_2,
                    value: 0,
                });
                self.push_reset_event(GuardEvent::ControlChange {
                    channel,
                    controller: CC_SOFT_PEDAL,
                    value: 0,
                });
            }
            if self.config.reset_pitch_bend_on_panic {
                self.push_reset_event(GuardEvent::PitchBend { channel, bend: 0 });
            }
            if self.config.send_all_sound_off {
                self.push_reset_event(GuardEvent::ControlChange {
                    channel,
                    controller: CC_ALL_SOUND_OFF,
                    value: 0,
                });
            }
            if self.config.send_reset_all_controllers {
                self.push_reset_event(GuardEvent::ControlChange {
                    channel,
                    controller: CC_RESET_ALL_CONTROLLERS,
                    value: 0,
                });
            }
            self.channels[channel as usize].reset_controllers();
        }
        self.push_reset_event(GuardEvent::ControlChange {
            channel,
            controller: CC_ALL_NOTES_OFF,
            value: 0,
        });
    }

    pub fn resume_audio(&mut self) {
        self.ramp_active = false;
        self.ramp_samples_remaining = 0;
        self.audio_muted = false;
        self.current_gain = 1.0;
    }

    pub fn process_audio_block(&mut self, left: &mut [f32], right: &mut [f32]) -> usize {
        let frames = if left.len() < right.len() {
            left.len()
        } else {
            right.len()
        };
        let mut sanitized = 0usize;
        let mut i = 0usize;
        while i < frames {
            let gain = self.next_gain_sample();
            let l = sanitize_sample(left[i], &mut sanitized);
            let r = sanitize_sample(right[i], &mut sanitized);
            left[i] = sanitize_sample(l * gain, &mut sanitized);
            right[i] = sanitize_sample(r * gain, &mut sanitized);
            i += 1;
        }
        self.telemetry.sanitized_non_finite_samples = self
            .telemetry
            .sanitized_non_finite_samples
            .saturating_add(sanitized as u64);
        sanitized
    }

    #[inline]
    fn next_gain_sample(&mut self) -> f32 {
        if self.ramp_active {
            if self.ramp_samples_remaining == 0 || self.ramp_samples_total == 0 {
                self.ramp_active = false;
                self.audio_muted = true;
                self.current_gain = 0.0;
                return 0.0;
            }
            self.ramp_samples_remaining -= 1;
            let ratio = (self.ramp_samples_remaining as f32) / (self.ramp_samples_total as f32);
            self.current_gain = ratio.clamp(0.0, 1.0);
            if self.ramp_samples_remaining == 0 {
                self.ramp_active = false;
                self.audio_muted = true;
            }
            self.current_gain
        } else if self.audio_muted {
            0.0
        } else {
            self.current_gain
        }
    }

    pub fn reset_all(&mut self) {
        self.channels = [ChannelState::new(); MIDI_CHANNEL_COUNT];
        self.sample_clock = 0;
        self.ramp_active = false;
        self.ramp_samples_remaining = 0;
        self.audio_muted = false;
        self.current_gain = 1.0;
        self.pending_events.clear();
        let mut t = MidiGuardTelemetry::default();
        t.current_gain = 1.0;
        self.telemetry = t;
    }
}

#[inline]
fn sanitize_sample(value: f32, count: &mut usize) -> f32 {
    if !value.is_finite() {
        *count += 1;
        0.0
    } else if value.abs() < DENORMAL_THRESHOLD && value != 0.0 {
        *count += 1;
        0.0
    } else {
        value
    }
}

#[cfg(test)]
mod tests;
