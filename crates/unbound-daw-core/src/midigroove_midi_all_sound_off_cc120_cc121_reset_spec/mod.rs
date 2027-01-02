use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CC_BANK_SELECT_MSB: u8 = 0;
const CC_MOD_WHEEL_MSB: u8 = 1;
const CC_BREATH_MSB: u8 = 2;
const CC_FOOT_CONTROLLER_MSB: u8 = 4;
const CC_PORTAMENTO_TIME_MSB: u8 = 5;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_VOLUME_MSB: u8 = 7;
const CC_BALANCE_MSB: u8 = 8;
const CC_PAN_MSB: u8 = 10;
const CC_EXPRESSION_MSB: u8 = 11;
const CC_BANK_SELECT_LSB: u8 = 32;
const CC_MOD_WHEEL_LSB: u8 = 33;
const CC_BREATH_LSB: u8 = 34;
const CC_FOOT_CONTROLLER_LSB: u8 = 36;
const CC_PORTAMENTO_TIME_LSB: u8 = 37;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_VOLUME_LSB: u8 = 39;
const CC_BALANCE_LSB: u8 = 40;
const CC_PAN_LSB: u8 = 42;
const CC_EXPRESSION_LSB: u8 = 43;
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_PORTAMENTO_SWITCH: u8 = 65;
const CC_SOSTENUTO_PEDAL: u8 = 66;
const CC_SOFT_PEDAL: u8 = 67;
const CC_LEGATO_FOOTSWITCH: u8 = 68;
const CC_HOLD2_PEDAL: u8 = 69;
const CC_REVERB_SEND: u8 = 91;
const CC_CHORUS_SEND: u8 = 93;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_RESET_ALL_CONTROLLERS: u8 = 121;
const CC_ALL_NOTES_OFF: u8 = 123;
const MIDI_CC_STATUS_BASE: u8 = 0xB0;
const CHANNEL_COUNT: usize = 16;
const MAX_CHANNEL_INDEX: u8 = 15;
const MAX_DATA_VALUE: u8 = 127;
const MIN_PITCH_BEND: i16 = -8192;
const MAX_PITCH_BEND: i16 = 8191;
const PEDAL_ON_THRESHOLD: u8 = 64;
const DEFAULT_MAX_AUDIT_ENTRIES: usize = 256;
const DEFAULT_MAX_POLYPHONY_PER_CHANNEL: usize = 128;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanicResetError {
    InvalidChannel(u8),
    InvalidCcNumber(u8),
    InvalidCcValue(u8),
    InvalidNoteNumber(u8),
    InvalidPitchBend(i16),
    InvalidChannelModeValue {
        cc: u8,
        value: u8,
    },
    UnsupportedModeCc(u8),
    EmptyChannelScope,
    InvalidTimestampOrder {
        previous_tick: u64,
        current_tick: u64,
    },
    MaxAuditEntriesZero,
    InvalidPolyphonyLimit(usize),
    InvalidWireStatus(u8),
    PolyphonyLimitReached {
        channel: u8,
        limit: usize,
    },
}

impl fmt::Display for PanicResetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "MIDI 通道编号无效：{}，有效范围为 0..=15", ch)
            }
            Self::InvalidCcNumber(cc) => {
                write!(f, "MIDI 控制器编号无效：{}，有效范围为 0..=127", cc)
            }
            Self::InvalidCcValue(val) => {
                write!(f, "MIDI 控制器数值无效：{}，有效范围为 0..=127", val)
            }
            Self::InvalidNoteNumber(note) => {
                write!(f, "MIDI 音符编号无效：{}，有效范围为 0..=127", note)
            }
            Self::InvalidPitchBend(bend) => {
                write!(f, "弯音偏移值超出范围：{}，有效范围为 -8192..=8191", bend)
            }
            Self::InvalidChannelModeValue { cc, value } => {
                write!(
                    f,
                    "通道模式消息 CC{} 的数据字节必须为 0，实际收到 {}",
                    cc, value
                )
            }
            Self::UnsupportedModeCc(cc) => {
                write!(
                    f,
                    "不支持的急停复位模式消息：CC{}，仅支持 CC120、CC121 与 CC123",
                    cc
                )
            }
            Self::EmptyChannelScope => {
                write!(f, "急停或复位操作的目标通道集合不能为空")
            }
            Self::InvalidTimestampOrder {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "时间戳不可回退：上一事件 tick={}，当前 tick={}",
                    previous_tick, current_tick
                )
            }
            Self::MaxAuditEntriesZero => {
                write!(f, "审计日志容量上限必须大于 0")
            }
            Self::InvalidPolyphonyLimit(limit) => {
                write!(f, "单通道最大复音数无效：{}，有效范围为 1..=128", limit)
            }
            Self::InvalidWireStatus(status) => {
                write!(
                    f,
                    "MIDI 控制变更状态字节无效：0x{:02X}，预期范围为 0xB0..=0xBF",
                    status
                )
            }
            Self::PolyphonyLimitReached { channel, limit } => {
                write!(
                    f,
                    "通道 {} 已达到最大复音数上限 {}，拒绝新增发声",
                    channel, limit
                )
            }
        }
    }
}

impl std::error::Error for PanicResetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelModeCommand {
    AllSoundOff,
    ResetAllControllers,
    AllNotesOff,
}

impl ChannelModeCommand {
    pub fn cc_number(self) -> u8 {
        match self {
            Self::AllSoundOff => CC_ALL_SOUND_OFF,
            Self::ResetAllControllers => CC_RESET_ALL_CONTROLLERS,
            Self::AllNotesOff => CC_ALL_NOTES_OFF,
        }
    }

    pub fn from_cc_number(cc: u8) -> Result<Self, PanicResetError> {
        match cc {
            CC_ALL_SOUND_OFF => Ok(Self::AllSoundOff),
            CC_RESET_ALL_CONTROLLERS => Ok(Self::ResetAllControllers),
            CC_ALL_NOTES_OFF => Ok(Self::AllNotesOff),
            other => Err(PanicResetError::UnsupportedModeCc(other)),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AllSoundOff => "CC120 全部静音",
            Self::ResetAllControllers => "CC121 复位全部控制器",
            Self::AllNotesOff => "CC123 全部音符关闭",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PedalReleaseOrder {
    BeforeNotesOff,
    AfterNotesOff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetAllControllersPolicy {
    pub strict_zero_value: bool,
    pub reset_expression_to_max: bool,
    pub reset_pitch_bend: bool,
    pub reset_channel_pressure: bool,
    pub reset_poly_pressure: bool,
    pub clear_rpn_nrpn_selection: bool,
    pub release_pedals: bool,
    pub preserve_mix_controllers: bool,
    pub max_audit_entries: usize,
    pub max_polyphony_per_channel: usize,
}

impl Default for ResetAllControllersPolicy {
    fn default() -> Self {
        Self {
            strict_zero_value: true,
            reset_expression_to_max: true,
            reset_pitch_bend: true,
            reset_channel_pressure: true,
            reset_poly_pressure: true,
            clear_rpn_nrpn_selection: true,
            release_pedals: true,
            preserve_mix_controllers: true,
            max_audit_entries: DEFAULT_MAX_AUDIT_ENTRIES,
            max_polyphony_per_channel: DEFAULT_MAX_POLYPHONY_PER_CHANNEL,
        }
    }
}

impl ResetAllControllersPolicy {
    pub fn rp015_strict() -> Self {
        Self::default()
    }

    pub fn validate(&self) -> Result<(), PanicResetError> {
        if self.max_audit_entries == 0 {
            return Err(PanicResetError::MaxAuditEntriesZero);
        }
        if self.max_polyphony_per_channel == 0
            || self.max_polyphony_per_channel > DEFAULT_MAX_POLYPHONY_PER_CHANNEL
        {
            return Err(PanicResetError::InvalidPolyphonyLimit(
                self.max_polyphony_per_channel,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiModeMessage {
    pub channel: u8,
    pub cc: u8,
    pub value: u8,
    pub tick: u64,
}

impl MidiModeMessage {
    pub fn new(channel: u8, cc: u8, value: u8, tick: u64) -> Result<Self, PanicResetError> {
        validate_channel(channel)?;
        validate_data_value(cc).map_err(|_| PanicResetError::InvalidCcNumber(cc))?;
        validate_data_value(value).map_err(|_| PanicResetError::InvalidCcValue(value))?;
        Ok(Self {
            channel,
            cc,
            value,
            tick,
        })
    }

    pub fn to_wire_bytes(self) -> [u8; 3] {
        [
            MIDI_CC_STATUS_BASE | (self.channel & 0x0F),
            self.cc & 0x7F,
            self.value & 0x7F,
        ]
    }

    pub fn from_wire_bytes(bytes: [u8; 3], tick: u64) -> Result<Self, PanicResetError> {
        let status = bytes[0];
        if (status & 0xF0) != MIDI_CC_STATUS_BASE {
            return Err(PanicResetError::InvalidWireStatus(status));
        }
        let channel = status & 0x0F;
        Self::new(channel, bytes[1], bytes[2], tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceState {
    Playing,
    SustainedByDamper,
    HeldBySostenuto,
    HeldByHold2,
    Releasing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveVoice {
    pub note: u8,
    pub velocity: u8,
    pub state: VoiceState,
    pub started_tick: u64,
    pub released_tick: Option<u64>,
    pub hard_cut: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PedalBankState {
    pub sustain: u8,
    pub sostenuto: u8,
    pub soft: u8,
    pub portamento: u8,
    pub legato: u8,
    pub hold2: u8,
}

impl PedalBankState {
    pub fn is_sustain_engaged(&self) -> bool {
        self.sustain >= PEDAL_ON_THRESHOLD
    }

    pub fn is_sostenuto_engaged(&self) -> bool {
        self.sostenuto >= PEDAL_ON_THRESHOLD
    }

    pub fn is_soft_engaged(&self) -> bool {
        self.soft >= PEDAL_ON_THRESHOLD
    }

    pub fn is_portamento_engaged(&self) -> bool {
        self.portamento >= PEDAL_ON_THRESHOLD
    }

    pub fn is_legato_engaged(&self) -> bool {
        self.legato >= PEDAL_ON_THRESHOLD
    }

    pub fn is_hold2_engaged(&self) -> bool {
        self.hold2 >= PEDAL_ON_THRESHOLD
    }

    pub fn active_pedal_ccs(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        if self.sustain > 0 {
            set.insert(CC_SUSTAIN_PEDAL);
        }
        if self.portamento > 0 {
            set.insert(CC_PORTAMENTO_SWITCH);
        }
        if self.sostenuto > 0 {
            set.insert(CC_SOSTENUTO_PEDAL);
        }
        if self.soft > 0 {
            set.insert(CC_SOFT_PEDAL);
        }
        if self.legato > 0 {
            set.insert(CC_LEGATO_FOOTSWITCH);
        }
        if self.hold2 > 0 {
            set.insert(CC_HOLD2_PEDAL);
        }
        set
    }

    pub fn clear_all(&mut self) -> BTreeSet<u8> {
        let released = self.active_pedal_ccs();
        self.sustain = 0;
        self.portamento = 0;
        self.sostenuto = 0;
        self.soft = 0;
        self.legato = 0;
        self.hold2 = 0;
        released
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelState {
    pub channel: u8,
    pub controllers: BTreeMap<u8, u8>,
    pub poly_pressure: BTreeMap<u8, u8>,
    pub channel_pressure: u8,
    pub pitch_bend: i16,
    pub selected_rpn: Option<u16>,
    pub selected_nrpn: Option<u16>,
    pub voices: BTreeMap<u8, ActiveVoice>,
    pub pedals: PedalBankState,
    pub hard_muted_voices_count: u64,
    pub graceful_released_voices_count: u64,
    pub pedal_releases_count: u64,
    pub reset_count: u64,
}

impl ChannelState {
    pub fn new(channel: u8) -> Result<Self, PanicResetError> {
        validate_channel(channel)?;
        let mut controllers = BTreeMap::new();
        controllers.insert(CC_VOLUME_MSB, 100);
        controllers.insert(CC_PAN_MSB, 64);
        controllers.insert(CC_EXPRESSION_MSB, 127);
        Ok(Self {
            channel,
            controllers,
            poly_pressure: BTreeMap::new(),
            channel_pressure: 0,
            pitch_bend: 0,
            selected_rpn: None,
            selected_nrpn: None,
            voices: BTreeMap::new(),
            pedals: PedalBankState::default(),
            hard_muted_voices_count: 0,
            graceful_released_voices_count: 0,
            pedal_releases_count: 0,
            reset_count: 0,
        })
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices
            .values()
            .filter(|v| !matches!(v.state, VoiceState::Releasing))
            .count()
    }

    pub fn controller_value(&self, cc: u8) -> u8 {
        self.controllers.get(&cc).copied().unwrap_or(0)
    }

    fn sync_pedal_from_cc(&mut self, cc: u8, value: u8) {
        match cc {
            CC_SUSTAIN_PEDAL => self.pedals.sustain = value,
            CC_PORTAMENTO_SWITCH => self.pedals.portamento = value,
            CC_SOSTENUTO_PEDAL => self.pedals.sostenuto = value,
            CC_SOFT_PEDAL => self.pedals.soft = value,
            CC_LEGATO_FOOTSWITCH => self.pedals.legato = value,
            CC_HOLD2_PEDAL => self.pedals.hold2 = value,
            _ => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub sequence: u64,
    pub tick: u64,
    pub channel: u8,
    pub command: ChannelModeCommand,
    pub silenced_voices: usize,
    pub sustained_kept_voices: usize,
    pub released_pedals: usize,
    pub reset_controllers: usize,
    pub preserved_controllers: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutcome {
    pub command: ChannelModeCommand,
    pub channel: u8,
    pub silenced_voices: BTreeSet<u8>,
    pub sustained_kept_voices: BTreeSet<u8>,
    pub released_pedals: BTreeSet<u8>,
    pub reset_controllers: BTreeSet<u8>,
    pub preserved_controllers: BTreeSet<u8>,
    pub outbound_messages: Vec<MidiModeMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanicSequenceReport {
    pub tick: u64,
    pub order: PedalReleaseOrder,
    pub channels_touched: BTreeSet<u8>,
    pub total_hard_cut: usize,
    pub total_graceful_release: usize,
    pub total_pedals_released: usize,
    pub total_controllers_reset: usize,
    pub outbound_messages: Vec<MidiModeMessage>,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiPanicResetEngine {
    policy: ResetAllControllersPolicy,
    channels: BTreeMap<u8, ChannelState>,
    audit_log: Vec<AuditEntry>,
    last_tick: u64,
    next_sequence: u64,
}

impl MidiPanicResetEngine {
    pub fn new(policy: ResetAllControllersPolicy) -> Result<Self, PanicResetError> {
        policy.validate()?;
        let mut channels = BTreeMap::new();
        for ch in 0..CHANNEL_COUNT as u8 {
            let state = ChannelState::new(ch)?;
            channels.insert(ch, state);
        }
        Ok(Self {
            policy,
            channels,
            audit_log: Vec::new(),
            last_tick: 0,
            next_sequence: 1,
        })
    }

    pub fn policy(&self) -> &ResetAllControllersPolicy {
        &self.policy
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn channel_state(&self, channel: u8) -> Result<&ChannelState, PanicResetError> {
        validate_channel(channel)?;
        self.channels
            .get(&channel)
            .ok_or(PanicResetError::InvalidChannel(channel))
    }

    pub fn note_on(
        &mut self,
        channel: u8,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<(), PanicResetError> {
        validate_channel(channel)?;
        validate_note(note)?;
        validate_data_value(velocity)?;
        self.advance_tick(tick)?;
        if velocity == 0 {
            return self.note_off(channel, note, tick);
        }
        let max_poly = self.policy.max_polyphony_per_channel;
        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(PanicResetError::InvalidChannel(channel))?;
        if !state.voices.contains_key(&note) && state.active_voice_count() >= max_poly {
            return Err(PanicResetError::PolyphonyLimitReached {
                channel,
                limit: max_poly,
            });
        }
        state.voices.insert(
            note,
            ActiveVoice {
                note,
                velocity,
                state: VoiceState::Playing,
                started_tick: tick,
                released_tick: None,
                hard_cut: false,
            },
        );
        Ok(())
    }

    pub fn note_off(&mut self, channel: u8, note: u8, tick: u64) -> Result<(), PanicResetError> {
        validate_channel(channel)?;
        validate_note(note)?;
        self.advance_tick(tick)?;
        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(PanicResetError::InvalidChannel(channel))?;
        if let Some(voice) = state.voices.get_mut(&note) {
            if state.pedals.is_sustain_engaged() {
                voice.state = VoiceState::SustainedByDamper;
            } else if state.pedals.is_hold2_engaged() {
                voice.state = VoiceState::HeldByHold2;
            } else if matches!(voice.state, VoiceState::HeldBySostenuto) {
                voice.state = VoiceState::HeldBySostenuto;
            } else {
                voice.state = VoiceState::Releasing;
                voice.released_tick = Some(tick);
                state.graceful_released_voices_count += 1;
            }
        }
        Ok(())
    }

    pub fn set_controller(
        &mut self,
        channel: u8,
        cc: u8,
        value: u8,
        tick: u64,
    ) -> Result<BTreeSet<u8>, PanicResetError> {
        validate_channel(channel)?;
        validate_data_value(cc).map_err(|_| PanicResetError::InvalidCcNumber(cc))?;
        validate_data_value(value).map_err(|_| PanicResetError::InvalidCcValue(value))?;
        self.advance_tick(tick)?;

        let mut released_notes = BTreeSet::new();
        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(PanicResetError::InvalidChannel(channel))?;

        let prev_sustain = state.pedals.is_sustain_engaged();
        let prev_sostenuto = state.pedals.is_sostenuto_engaged();
        let prev_hold2 = state.pedals.is_hold2_engaged();

        state.controllers.insert(cc, value);
        state.sync_pedal_from_cc(cc, value);

        if cc == CC_SOSTENUTO_PEDAL && !prev_sostenuto && state.pedals.is_sostenuto_engaged() {
            for voice in state.voices.values_mut() {
                if matches!(voice.state, VoiceState::Playing) {
                    voice.state = VoiceState::HeldBySostenuto;
                }
            }
        }

        if cc == CC_SUSTAIN_PEDAL && prev_sustain && !state.pedals.is_sustain_engaged() {
            state.pedal_releases_count += 1;
            for (note, voice) in state.voices.iter_mut() {
                if matches!(voice.state, VoiceState::SustainedByDamper) {
                    voice.state = VoiceState::Releasing;
                    voice.released_tick = Some(tick);
                    state.graceful_released_voices_count += 1;
                    released_notes.insert(*note);
                }
            }
        }

        if cc == CC_SOSTENUTO_PEDAL && prev_sostenuto && !state.pedals.is_sostenuto_engaged() {
            state.pedal_releases_count += 1;
            for (note, voice) in state.voices.iter_mut() {
                if matches!(voice.state, VoiceState::HeldBySostenuto) {
                    voice.state = VoiceState::Releasing;
                    voice.released_tick = Some(tick);
                    state.graceful_released_voices_count += 1;
                    released_notes.insert(*note);
                }
            }
        }

        if cc == CC_HOLD2_PEDAL && prev_hold2 && !state.pedals.is_hold2_engaged() {
            state.pedal_releases_count += 1;
            for (note, voice) in state.voices.iter_mut() {
                if matches!(voice.state, VoiceState::HeldByHold2) {
                    voice.state = VoiceState::Releasing;
                    voice.released_tick = Some(tick);
                    state.graceful_released_voices_count += 1;
                    released_notes.insert(*note);
                }
            }
        }

        Ok(released_notes)
    }

    pub fn set_pitch_bend(
        &mut self,
        channel: u8,
        bend: i16,
        tick: u64,
    ) -> Result<(), PanicResetError> {
        validate_channel(channel)?;
        if !(MIN_PITCH_BEND..=MAX_PITCH_BEND).contains(&bend) {
            return Err(PanicResetError::InvalidPitchBend(bend));
        }
        self.advance_tick(tick)?;
        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(PanicResetError::InvalidChannel(channel))?;
        state.pitch_bend = bend;
        Ok(())
    }

    pub fn set_channel_pressure(
        &mut self,
        channel: u8,
        pressure: u8,
        tick: u64,
    ) -> Result<(), PanicResetError> {
        validate_channel(channel)?;
        validate_data_value(pressure)?;
        self.advance_tick(tick)?;
        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(PanicResetError::InvalidChannel(channel))?;
        state.channel_pressure = pressure;
        Ok(())
    }

    pub fn set_poly_pressure(
        &mut self,
        channel: u8,
        note: u8,
        pressure: u8,
        tick: u64,
    ) -> Result<(), PanicResetError> {
        validate_channel(channel)?;
        validate_note(note)?;
        validate_data_value(pressure)?;
        self.advance_tick(tick)?;
        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(PanicResetError::InvalidChannel(channel))?;
        if pressure == 0 {
            state.poly_pressure.remove(&note);
        } else {
            state.poly_pressure.insert(note, pressure);
        }
        Ok(())
    }

    pub fn select_rpn(
        &mut self,
        channel: u8,
        msb: u8,
        lsb: u8,
        tick: u64,
    ) -> Result<(), PanicResetError> {
        validate_channel(channel)?;
        validate_data_value(msb)?;
        validate_data_value(lsb)?;
        self.advance_tick(tick)?;
        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(PanicResetError::InvalidChannel(channel))?;
        state.controllers.insert(CC_RPN_MSB, msb);
        state.controllers.insert(CC_RPN_LSB, lsb);
        let value = ((msb as u16) << 7) | (lsb as u16);
        if value == 0x3FFF {
            state.selected_rpn = None;
        } else {
            state.selected_rpn = Some(value);
        }
        Ok(())
    }

    pub fn select_nrpn(
        &mut self,
        channel: u8,
        msb: u8,
        lsb: u8,
        tick: u64,
    ) -> Result<(), PanicResetError> {
        validate_channel(channel)?;
        validate_data_value(msb)?;
        validate_data_value(lsb)?;
        self.advance_tick(tick)?;
        let state = self
            .channels
            .get_mut(&channel)
            .ok_or(PanicResetError::InvalidChannel(channel))?;
        state.controllers.insert(CC_NRPN_MSB, msb);
        state.controllers.insert(CC_NRPN_LSB, lsb);
        let value = ((msb as u16) << 7) | (lsb as u16);
        if value == 0x3FFF {
            state.selected_nrpn = None;
        } else {
            state.selected_nrpn = Some(value);
        }
        Ok(())
    }

    pub fn apply_raw_mode_message(
        &mut self,
        msg: MidiModeMessage,
    ) -> Result<CommandOutcome, PanicResetError> {
        validate_channel(msg.channel)?;
        let command = ChannelModeCommand::from_cc_number(msg.cc)?;
        if self.policy.strict_zero_value && msg.value != 0 {
            return Err(PanicResetError::InvalidChannelModeValue {
                cc: msg.cc,
                value: msg.value,
            });
        }
        match command {
            ChannelModeCommand::AllSoundOff => {
                self.apply_cc120_all_sound_off(msg.channel, msg.tick)
            }
            ChannelModeCommand::ResetAllControllers => {
                self.apply_cc121_reset_all_controllers(msg.channel, msg.tick)
            }
            ChannelModeCommand::AllNotesOff => {
                self.apply_cc123_all_notes_off(msg.channel, msg.tick)
            }
        }
    }

    pub fn apply_cc120_all_sound_off(
        &mut self,
        channel: u8,
        tick: u64,
    ) -> Result<CommandOutcome, PanicResetError> {
        validate_channel(channel)?;
        self.advance_tick(tick)?;

        let mut silenced = BTreeSet::new();
        let preserved = {
            let state = self
                .channels
                .get_mut(&channel)
                .ok_or(PanicResetError::InvalidChannel(channel))?;
            for (note, voice) in state.voices.iter_mut() {
                voice.state = VoiceState::Releasing;
                voice.released_tick = Some(tick);
                voice.hard_cut = true;
                state.hard_muted_voices_count += 1;
                silenced.insert(*note);
            }
            state.voices.clear();
            state.controllers.keys().copied().collect::<BTreeSet<u8>>()
        };

        let outbound = vec![MidiModeMessage::new(channel, CC_ALL_SOUND_OFF, 0, tick)?];
        let outcome = CommandOutcome {
            command: ChannelModeCommand::AllSoundOff,
            channel,
            silenced_voices: silenced,
            sustained_kept_voices: BTreeSet::new(),
            released_pedals: BTreeSet::new(),
            reset_controllers: BTreeSet::new(),
            preserved_controllers: preserved,
            outbound_messages: outbound,
        };
        self.push_audit(tick, &outcome);
        Ok(outcome)
    }

    pub fn apply_cc121_reset_all_controllers(
        &mut self,
        channel: u8,
        tick: u64,
    ) -> Result<CommandOutcome, PanicResetError> {
        validate_channel(channel)?;
        self.advance_tick(tick)?;

        let policy = self.policy.clone();
        let mut reset_ccs = BTreeSet::new();
        let mut preserved_ccs = BTreeSet::new();
        let mut released_pedals = BTreeSet::new();
        let mut released_voices = BTreeSet::new();
        let mut outbound = Vec::new();

        {
            let state = self
                .channels
                .get_mut(&channel)
                .ok_or(PanicResetError::InvalidChannel(channel))?;

            if policy.reset_pitch_bend {
                state.pitch_bend = 0;
            }
            if policy.reset_channel_pressure {
                state.channel_pressure = 0;
            }
            if policy.reset_poly_pressure {
                state.poly_pressure.clear();
            }

            if policy.release_pedals {
                released_pedals = state.pedals.clear_all();
                for pedal_cc in &released_pedals {
                    state.controllers.insert(*pedal_cc, 0);
                    reset_ccs.insert(*pedal_cc);
                    outbound.push(MidiModeMessage::new(channel, *pedal_cc, 0, tick)?);
                }
                if !released_pedals.is_empty() {
                    state.pedal_releases_count += 1;
                }
                for (note, voice) in state.voices.iter_mut() {
                    if matches!(
                        voice.state,
                        VoiceState::SustainedByDamper
                            | VoiceState::HeldBySostenuto
                            | VoiceState::HeldByHold2
                    ) {
                        voice.state = VoiceState::Releasing;
                        voice.released_tick = Some(tick);
                        state.graceful_released_voices_count += 1;
                        released_voices.insert(*note);
                    }
                }
                state
                    .voices
                    .retain(|_, v| !matches!(v.state, VoiceState::Releasing));
            }

            if policy.reset_expression_to_max {
                state.controllers.insert(CC_EXPRESSION_MSB, 127);
                state.controllers.insert(CC_EXPRESSION_LSB, 127);
                reset_ccs.insert(CC_EXPRESSION_MSB);
                reset_ccs.insert(CC_EXPRESSION_LSB);
            }

            let zero_reset_list = [
                CC_MOD_WHEEL_MSB,
                CC_MOD_WHEEL_LSB,
                CC_BREATH_MSB,
                CC_BREATH_LSB,
                CC_FOOT_CONTROLLER_MSB,
                CC_FOOT_CONTROLLER_LSB,
                CC_PORTAMENTO_TIME_MSB,
                CC_PORTAMENTO_TIME_LSB,
                CC_DATA_ENTRY_MSB,
                CC_DATA_ENTRY_LSB,
            ];
            for cc in zero_reset_list {
                if state.controllers.contains_key(&cc) {
                    state.controllers.insert(cc, 0);
                    reset_ccs.insert(cc);
                }
            }

            if policy.clear_rpn_nrpn_selection {
                state.selected_rpn = None;
                state.selected_nrpn = None;
                state.controllers.insert(CC_RPN_MSB, 127);
                state.controllers.insert(CC_RPN_LSB, 127);
                state.controllers.insert(CC_NRPN_MSB, 127);
                state.controllers.insert(CC_NRPN_LSB, 127);
                reset_ccs.insert(CC_RPN_MSB);
                reset_ccs.insert(CC_RPN_LSB);
                reset_ccs.insert(CC_NRPN_MSB);
                reset_ccs.insert(CC_NRPN_LSB);
            }

            for cc in state.controllers.keys().copied() {
                if is_mix_preserved_controller(cc) {
                    preserved_ccs.insert(cc);
                }
            }

            if !policy.preserve_mix_controllers {
                state.controllers.insert(CC_VOLUME_MSB, 100);
                state.controllers.insert(CC_PAN_MSB, 64);
                reset_ccs.insert(CC_VOLUME_MSB);
                reset_ccs.insert(CC_PAN_MSB);
                preserved_ccs.remove(&CC_VOLUME_MSB);
                preserved_ccs.remove(&CC_PAN_MSB);
            }

            state.reset_count += 1;
        }

        outbound.push(MidiModeMessage::new(
            channel,
            CC_RESET_ALL_CONTROLLERS,
            0,
            tick,
        )?);

        let outcome = CommandOutcome {
            command: ChannelModeCommand::ResetAllControllers,
            channel,
            silenced_voices: released_voices,
            sustained_kept_voices: BTreeSet::new(),
            released_pedals,
            reset_controllers: reset_ccs,
            preserved_controllers: preserved_ccs,
            outbound_messages: outbound,
        };
        self.push_audit(tick, &outcome);
        Ok(outcome)
    }

    pub fn apply_cc123_all_notes_off(
        &mut self,
        channel: u8,
        tick: u64,
    ) -> Result<CommandOutcome, PanicResetError> {
        validate_channel(channel)?;
        self.advance_tick(tick)?;

        let mut silenced = BTreeSet::new();
        let mut kept_sustained = BTreeSet::new();
        let preserved = {
            let state = self
                .channels
                .get_mut(&channel)
                .ok_or(PanicResetError::InvalidChannel(channel))?;

            let sustain_on = state.pedals.is_sustain_engaged();
            let hold2_on = state.pedals.is_hold2_engaged();

            for (note, voice) in state.voices.iter_mut() {
                match voice.state {
                    VoiceState::Playing => {
                        if sustain_on {
                            voice.state = VoiceState::SustainedByDamper;
                            kept_sustained.insert(*note);
                        } else if hold2_on {
                            voice.state = VoiceState::HeldByHold2;
                            kept_sustained.insert(*note);
                        } else {
                            voice.state = VoiceState::Releasing;
                            voice.released_tick = Some(tick);
                            state.graceful_released_voices_count += 1;
                            silenced.insert(*note);
                        }
                    }
                    VoiceState::SustainedByDamper
                    | VoiceState::HeldBySostenuto
                    | VoiceState::HeldByHold2 => {
                        kept_sustained.insert(*note);
                    }
                    VoiceState::Releasing => {}
                }
            }
            state
                .voices
                .retain(|_, v| !matches!(v.state, VoiceState::Releasing));
            state.controllers.keys().copied().collect::<BTreeSet<u8>>()
        };

        let outbound = vec![MidiModeMessage::new(channel, CC_ALL_NOTES_OFF, 0, tick)?];
        let outcome = CommandOutcome {
            command: ChannelModeCommand::AllNotesOff,
            channel,
            silenced_voices: silenced,
            sustained_kept_voices: kept_sustained,
            released_pedals: BTreeSet::new(),
            reset_controllers: BTreeSet::new(),
            preserved_controllers: preserved,
            outbound_messages: outbound,
        };
        self.push_audit(tick, &outcome);
        Ok(outcome)
    }

    pub fn plan_emergency_panic(
        &mut self,
        channels: &[u8],
        tick: u64,
        order: PedalReleaseOrder,
    ) -> Result<PanicSequenceReport, PanicResetError> {
        let scope = normalize_channel_scope(channels)?;
        self.advance_tick(tick)?;

        let mut total_hard_cut = 0usize;
        let mut total_graceful_release = 0usize;
        let mut total_pedals_released = 0usize;
        let mut total_controllers_reset = 0usize;
        let mut outbound = Vec::new();

        for ch in &scope {
            let sound_off = self.apply_cc120_all_sound_off(*ch, tick)?;
            total_hard_cut += sound_off.silenced_voices.len();
            outbound.extend(sound_off.outbound_messages);

            match order {
                PedalReleaseOrder::BeforeNotesOff => {
                    let reset = self.apply_cc121_reset_all_controllers(*ch, tick)?;
                    total_pedals_released += reset.released_pedals.len();
                    total_controllers_reset += reset.reset_controllers.len();
                    total_graceful_release += reset.silenced_voices.len();
                    outbound.extend(reset.outbound_messages);

                    let notes_off = self.apply_cc123_all_notes_off(*ch, tick)?;
                    total_graceful_release += notes_off.silenced_voices.len();
                    outbound.extend(notes_off.outbound_messages);
                }
                PedalReleaseOrder::AfterNotesOff => {
                    let notes_off = self.apply_cc123_all_notes_off(*ch, tick)?;
                    total_graceful_release += notes_off.silenced_voices.len();
                    outbound.extend(notes_off.outbound_messages);

                    let reset = self.apply_cc121_reset_all_controllers(*ch, tick)?;
                    total_pedals_released += reset.released_pedals.len();
                    total_controllers_reset += reset.reset_controllers.len();
                    total_graceful_release += reset.silenced_voices.len();
                    outbound.extend(reset.outbound_messages);
                }
            }
        }

        let digest_hex = compute_report_digest(tick, &scope, &outbound);
        Ok(PanicSequenceReport {
            tick,
            order,
            channels_touched: scope,
            total_hard_cut,
            total_graceful_release,
            total_pedals_released,
            total_controllers_reset,
            outbound_messages: outbound,
            digest_hex,
        })
    }

    pub fn plan_transport_stop(
        &mut self,
        channels: &[u8],
        tick: u64,
    ) -> Result<PanicSequenceReport, PanicResetError> {
        let scope = normalize_channel_scope(channels)?;
        self.advance_tick(tick)?;

        let mut total_graceful_release = 0usize;
        let mut total_pedals_released = 0usize;
        let mut outbound = Vec::new();

        for ch in &scope {
            let notes_off = self.apply_cc123_all_notes_off(*ch, tick)?;
            total_graceful_release += notes_off.silenced_voices.len();
            outbound.extend(notes_off.outbound_messages);

            let active_pedals = self.channel_state(*ch)?.pedals.active_pedal_ccs();
            for pedal_cc in active_pedals {
                let released = self.set_controller(*ch, pedal_cc, 0, tick)?;
                total_graceful_release += released.len();
                total_pedals_released += 1;
                outbound.push(MidiModeMessage::new(*ch, pedal_cc, 0, tick)?);
            }

            let state = self
                .channels
                .get_mut(ch)
                .ok_or(PanicResetError::InvalidChannel(*ch))?;
            state
                .voices
                .retain(|_, v| !matches!(v.state, VoiceState::Releasing));
        }

        let digest_hex = compute_report_digest(tick, &scope, &outbound);
        Ok(PanicSequenceReport {
            tick,
            order: PedalReleaseOrder::AfterNotesOff,
            channels_touched: scope,
            total_hard_cut: 0,
            total_graceful_release,
            total_pedals_released,
            total_controllers_reset: 0,
            outbound_messages: outbound,
            digest_hex,
        })
    }

    pub fn state_fingerprint(&self) -> String {
        let mut hash = FNV_OFFSET_BASIS;
        for (ch, state) in &self.channels {
            hash = fnv1a_byte(hash, *ch);
            for (cc, val) in &state.controllers {
                hash = fnv1a_byte(hash, *cc);
                hash = fnv1a_byte(hash, *val);
            }
            for (note, voice) in &state.voices {
                hash = fnv1a_byte(hash, *note);
                hash = fnv1a_byte(hash, voice.velocity);
            }
            hash = fnv1a_u16(hash, state.pitch_bend as u16);
            hash = fnv1a_byte(hash, state.channel_pressure);
        }
        format!("{:016x}", hash)
    }

    fn advance_tick(&mut self, tick: u64) -> Result<(), PanicResetError> {
        if tick < self.last_tick {
            return Err(PanicResetError::InvalidTimestampOrder {
                previous_tick: self.last_tick,
                current_tick: tick,
            });
        }
        self.last_tick = tick;
        Ok(())
    }

    fn push_audit(&mut self, tick: u64, outcome: &CommandOutcome) {
        let entry = AuditEntry {
            sequence: self.next_sequence,
            tick,
            channel: outcome.channel,
            command: outcome.command,
            silenced_voices: outcome.silenced_voices.len(),
            sustained_kept_voices: outcome.sustained_kept_voices.len(),
            released_pedals: outcome.released_pedals.len(),
            reset_controllers: outcome.reset_controllers.len(),
            preserved_controllers: outcome.preserved_controllers.len(),
        };
        self.next_sequence += 1;
        self.audit_log.push(entry);
        if self.audit_log.len() > self.policy.max_audit_entries {
            let drain = self.audit_log.len() - self.policy.max_audit_entries;
            self.audit_log.drain(0..drain);
        }
    }
}

pub fn is_mix_preserved_controller(cc: u8) -> bool {
    matches!(
        cc,
        CC_BANK_SELECT_MSB
            | CC_BANK_SELECT_LSB
            | CC_VOLUME_MSB
            | CC_VOLUME_LSB
            | CC_BALANCE_MSB
            | CC_BALANCE_LSB
            | CC_PAN_MSB
            | CC_PAN_LSB
            | CC_REVERB_SEND
            | CC_CHORUS_SEND
    )
}

fn validate_channel(channel: u8) -> Result<(), PanicResetError> {
    if channel > MAX_CHANNEL_INDEX {
        return Err(PanicResetError::InvalidChannel(channel));
    }
    Ok(())
}

fn validate_data_value(value: u8) -> Result<(), PanicResetError> {
    if value > MAX_DATA_VALUE {
        return Err(PanicResetError::InvalidCcValue(value));
    }
    Ok(())
}

fn validate_note(note: u8) -> Result<(), PanicResetError> {
    if note > MAX_DATA_VALUE {
        return Err(PanicResetError::InvalidNoteNumber(note));
    }
    Ok(())
}

fn normalize_channel_scope(channels: &[u8]) -> Result<BTreeSet<u8>, PanicResetError> {
    if channels.is_empty() {
        return Err(PanicResetError::EmptyChannelScope);
    }
    let mut scope = BTreeSet::new();
    for ch in channels {
        validate_channel(*ch)?;
        scope.insert(*ch);
    }
    Ok(scope)
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ (byte as u64)).wrapping_mul(FNV_PRIME)
}

fn fnv1a_u16(hash: u64, value: u16) -> u64 {
    let bytes = value.to_be_bytes();
    fnv1a_byte(fnv1a_byte(hash, bytes[0]), bytes[1])
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    let mut acc = hash;
    for byte in value.to_be_bytes() {
        acc = fnv1a_byte(acc, byte);
    }
    acc
}

fn compute_report_digest(tick: u64, scope: &BTreeSet<u8>, outbound: &[MidiModeMessage]) -> String {
    let mut hash = fnv1a_u64(FNV_OFFSET_BASIS, tick);
    for ch in scope {
        hash = fnv1a_byte(hash, *ch);
    }
    for msg in outbound {
        let bytes = msg.to_wire_bytes();
        hash = fnv1a_byte(hash, bytes[0]);
        hash = fnv1a_byte(hash, bytes[1]);
        hash = fnv1a_byte(hash, bytes[2]);
    }
    format!("{:016x}", hash)
}

#[cfg(test)]
mod tests;
