use std::error::Error;
use std::fmt;

pub const MIDI_CHANNEL_COUNT: usize = 16;
pub const MIDI_NOTE_COUNT: usize = 128;
pub const MIDI_VALUE_MAX: u8 = 127;
pub const MIDI_STATUS_NOTE_OFF: u8 = 0x80;
pub const MIDI_STATUS_NOTE_ON: u8 = 0x90;
pub const MIDI_STATUS_CONTROL_CHANGE: u8 = 0xB0;
pub const MIDI_STATUS_PITCH_BEND: u8 = 0xE0;
pub const MIDI_CC_MODULATION: u8 = 1;
pub const MIDI_CC_EXPRESSION: u8 = 11;
pub const MIDI_CC_SUSTAIN_PEDAL: u8 = 64;
pub const MIDI_CC_SOSTENUTO_PEDAL: u8 = 66;
pub const MIDI_CC_SOFT_PEDAL: u8 = 67;
pub const MIDI_CC_ALL_SOUND_OFF: u8 = 120;
pub const MIDI_CC_RESET_ALL_CONTROLLERS: u8 = 121;
pub const MIDI_CC_ALL_NOTES_OFF: u8 = 123;
pub const MIDI_PITCH_BEND_MAX: u16 = 16383;
pub const MIDI_PITCH_BEND_CENTER: u16 = 8192;
pub const MIDI_PITCH_BEND_CENTER_LSB: u8 = 0x00;
pub const MIDI_PITCH_BEND_CENTER_MSB: u8 = 0x40;
pub const MIDI_EXPRESSION_DEFAULT: u8 = 127;
pub const MIDI_CLASSIC_FRAME_INTERVAL_US: u64 = 960;
pub const MIDI_ALL_CHANNELS_MASK: u16 = 0xFFFF;
pub const MAX_PANIC_REPEAT_COUNT: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PanicResetError {
    InvalidChannel {
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    InvalidControlNumber {
        controller: u8,
    },
    InvalidDataByte {
        label: String,
        value: u8,
    },
    InvalidPitchBend {
        value: u16,
    },
    EmptyChannelMask,
    EmptyPortName,
    InvalidRepeatCount {
        repeat_count: u8,
    },
    InvalidRateLimit {
        field: String,
        value: u64,
    },
    QueueCapacityExceeded {
        port_id: u16,
        capacity: usize,
        requested: usize,
    },
    DrainBudgetExceeded {
        port_id: u16,
        estimated_us: u64,
        budget_us: u64,
    },
    InvalidFrameOrder {
        previous_us: u64,
        current_us: u64,
    },
}

impl fmt::Display for PanicResetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "通道编号越界：{channel}，有效范围为 0..=15")
            }
            Self::InvalidNote { note } => {
                write!(f, "音符编号越界：{note}，有效范围为 0..=127")
            }
            Self::InvalidControlNumber { controller } => {
                write!(f, "控制器编号越界：{controller}，有效范围为 0..=127")
            }
            Self::InvalidDataByte { label, value } => {
                write!(f, "数据字节「{label}」越界：{value}，有效范围为 0..=127")
            }
            Self::InvalidPitchBend { value } => {
                write!(f, "弯音数值越界：{value}，有效范围为 0..=16383")
            }
            Self::EmptyChannelMask => {
                write!(f, "目标通道掩码不能为空，至少需要选择一个 MIDI 通道")
            }
            Self::EmptyPortName => {
                write!(f, "端口名称不能为空")
            }
            Self::InvalidRepeatCount { repeat_count } => {
                write!(
                    f,
                    "紧急复位重复发送次数非法：{repeat_count}，有效范围为 1..={MAX_PANIC_REPEAT_COUNT}"
                )
            }
            Self::InvalidRateLimit { field, value } => {
                write!(f, "端口限速参数「{field}」必须大于 0，当前值为 {value}")
            }
            Self::QueueCapacityExceeded {
                port_id,
                capacity,
                requested,
            } => {
                write!(
                    f,
                    "端口 {port_id} 排空队列容量不足：上限 {capacity} 帧，请求写入 {requested} 帧"
                )
            }
            Self::DrainBudgetExceeded {
                port_id,
                estimated_us,
                budget_us,
            } => {
                write!(
                    f,
                    "端口 {port_id} 预计排空耗时 {estimated_us} 微秒，超过预算上限 {budget_us} 微秒"
                )
            }
            Self::InvalidFrameOrder {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "排空调度时间戳倒退：上一帧 {previous_us} 微秒，当前帧 {current_us} 微秒"
                )
            }
        }
    }
}

impl Error for PanicResetError {}

fn validate_channel(channel: u8) -> Result<usize, PanicResetError> {
    if usize::from(channel) >= MIDI_CHANNEL_COUNT {
        return Err(PanicResetError::InvalidChannel { channel });
    }
    Ok(usize::from(channel))
}

fn validate_note(note: u8) -> Result<(), PanicResetError> {
    if note > MIDI_VALUE_MAX {
        return Err(PanicResetError::InvalidNote { note });
    }
    Ok(())
}

fn validate_controller(controller: u8) -> Result<(), PanicResetError> {
    if controller > MIDI_VALUE_MAX {
        return Err(PanicResetError::InvalidControlNumber { controller });
    }
    Ok(())
}

fn validate_data_byte(label: &str, value: u8) -> Result<(), PanicResetError> {
    if value > MIDI_VALUE_MAX {
        return Err(PanicResetError::InvalidDataByte {
            label: label.to_owned(),
            value,
        });
    }
    Ok(())
}

fn validate_pitch_bend(value: u16) -> Result<(), PanicResetError> {
    if value > MIDI_PITCH_BEND_MAX {
        return Err(PanicResetError::InvalidPitchBend { value });
    }
    Ok(())
}

fn channel_bit(channel: usize) -> u16 {
    1u16 << channel
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteBitmap {
    words: [u64; 2],
}

impl Default for NoteBitmap {
    fn default() -> Self {
        Self::empty()
    }
}

impl NoteBitmap {
    pub const fn empty() -> Self {
        Self { words: [0, 0] }
    }

    pub fn set(&mut self, note: u8) -> Result<bool, PanicResetError> {
        validate_note(note)?;
        let word_index = usize::from(note >> 6);
        let bit_mask = 1u64 << (note & 63);
        let was_active = (self.words[word_index] & bit_mask) != 0;
        self.words[word_index] |= bit_mask;
        Ok(!was_active)
    }

    pub fn clear(&mut self, note: u8) -> Result<bool, PanicResetError> {
        validate_note(note)?;
        let word_index = usize::from(note >> 6);
        let bit_mask = 1u64 << (note & 63);
        let was_active = (self.words[word_index] & bit_mask) != 0;
        self.words[word_index] &= !bit_mask;
        Ok(was_active)
    }

    pub fn is_set(&self, note: u8) -> Result<bool, PanicResetError> {
        validate_note(note)?;
        let word_index = usize::from(note >> 6);
        let bit_mask = 1u64 << (note & 63);
        Ok((self.words[word_index] & bit_mask) != 0)
    }

    pub fn clear_all(&mut self) -> u16 {
        let cleared = self.active_count();
        self.words = [0, 0];
        cleared
    }

    pub fn active_count(&self) -> u16 {
        let low = self.words[0].count_ones();
        let high = self.words[1].count_ones();
        (low + high) as u16
    }

    pub fn is_empty(&self) -> bool {
        self.words[0] == 0 && self.words[1] == 0
    }

    pub fn active_notes(&self) -> Vec<u8> {
        let mut notes = Vec::with_capacity(usize::from(self.active_count()));
        for (word_index, word_ref) in self.words.iter().enumerate() {
            let mut bits = *word_ref;
            while bits != 0 {
                let trailing = bits.trailing_zeros() as u8;
                let note = (word_index as u8) * 64 + trailing;
                notes.push(note);
                bits &= bits - 1;
            }
        }
        notes
    }

    pub const fn raw_words(&self) -> [u64; 2] {
        self.words
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelRuntimeState {
    pub active_notes: NoteBitmap,
    pub sustain_pedal: u8,
    pub sostenuto_pedal: u8,
    pub soft_pedal: u8,
    pub modulation: u8,
    pub expression: u8,
    pub pitch_bend: u16,
}

impl Default for ChannelRuntimeState {
    fn default() -> Self {
        Self::new()
    }
}

impl ChannelRuntimeState {
    pub const fn new() -> Self {
        Self {
            active_notes: NoteBitmap::empty(),
            sustain_pedal: 0,
            sostenuto_pedal: 0,
            soft_pedal: 0,
            modulation: 0,
            expression: MIDI_EXPRESSION_DEFAULT,
            pitch_bend: MIDI_PITCH_BEND_CENTER,
        }
    }

    pub fn is_sustain_engaged(&self) -> bool {
        self.sustain_pedal >= 64
    }

    pub fn is_sostenuto_engaged(&self) -> bool {
        self.sostenuto_pedal >= 64
    }

    pub fn is_soft_pedal_engaged(&self) -> bool {
        self.soft_pedal >= 64
    }

    pub fn is_pitch_bend_centered(&self) -> bool {
        self.pitch_bend == MIDI_PITCH_BEND_CENTER
    }

    pub fn is_quiesced(&self) -> bool {
        self.active_notes.is_empty()
            && self.sustain_pedal == 0
            && self.sostenuto_pedal == 0
            && self.soft_pedal == 0
            && self.modulation == 0
            && self.expression == MIDI_EXPRESSION_DEFAULT
            && self.pitch_bend == MIDI_PITCH_BEND_CENTER
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortStateSnapshot {
    pub channels: [ChannelRuntimeState; MIDI_CHANNEL_COUNT],
    pub total_active_notes: u32,
    pub active_channel_mask: u16,
    pub sustain_channel_mask: u16,
    pub sostenuto_channel_mask: u16,
    pub soft_pedal_channel_mask: u16,
    pub pitch_bend_offset_mask: u16,
    pub modulation_active_mask: u16,
    pub expression_attenuated_mask: u16,
}

impl PortStateSnapshot {
    pub fn from_channels(channels: [ChannelRuntimeState; MIDI_CHANNEL_COUNT]) -> Self {
        let mut total_active_notes: u32 = 0;
        let mut active_channel_mask: u16 = 0;
        let mut sustain_channel_mask: u16 = 0;
        let mut sostenuto_channel_mask: u16 = 0;
        let mut soft_pedal_channel_mask: u16 = 0;
        let mut pitch_bend_offset_mask: u16 = 0;
        let mut modulation_active_mask: u16 = 0;
        let mut expression_attenuated_mask: u16 = 0;

        for (index, state) in channels.iter().enumerate() {
            let bit = channel_bit(index);
            let note_count = state.active_notes.active_count();
            total_active_notes += u32::from(note_count);
            if note_count > 0 {
                active_channel_mask |= bit;
            }
            if state.sustain_pedal > 0 {
                sustain_channel_mask |= bit;
            }
            if state.sostenuto_pedal > 0 {
                sostenuto_channel_mask |= bit;
            }
            if state.soft_pedal > 0 {
                soft_pedal_channel_mask |= bit;
            }
            if state.pitch_bend != MIDI_PITCH_BEND_CENTER {
                pitch_bend_offset_mask |= bit;
            }
            if state.modulation > 0 {
                modulation_active_mask |= bit;
            }
            if state.expression != MIDI_EXPRESSION_DEFAULT {
                expression_attenuated_mask |= bit;
            }
        }

        Self {
            channels,
            total_active_notes,
            active_channel_mask,
            sustain_channel_mask,
            sostenuto_channel_mask,
            soft_pedal_channel_mask,
            pitch_bend_offset_mask,
            modulation_active_mask,
            expression_attenuated_mask,
        }
    }

    pub fn is_fully_quiesced(&self, channel_mask: u16) -> bool {
        for index in 0..MIDI_CHANNEL_COUNT {
            if (channel_mask & channel_bit(index)) == 0 {
                continue;
            }
            if !self.channels[index].is_quiesced() {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiChannelTracker {
    channels: [ChannelRuntimeState; MIDI_CHANNEL_COUNT],
}

impl Default for MidiChannelTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiChannelTracker {
    pub const fn new() -> Self {
        Self {
            channels: [ChannelRuntimeState::new(); MIDI_CHANNEL_COUNT],
        }
    }

    pub fn note_on(&mut self, channel: u8, note: u8, velocity: u8) -> Result<(), PanicResetError> {
        let index = validate_channel(channel)?;
        validate_note(note)?;
        validate_data_byte("力度", velocity)?;
        if velocity == 0 {
            self.channels[index].active_notes.clear(note)?;
        } else {
            self.channels[index].active_notes.set(note)?;
        }
        Ok(())
    }

    pub fn note_off(&mut self, channel: u8, note: u8) -> Result<bool, PanicResetError> {
        let index = validate_channel(channel)?;
        self.channels[index].active_notes.clear(note)
    }

    pub fn set_control_change(
        &mut self,
        channel: u8,
        controller: u8,
        value: u8,
    ) -> Result<(), PanicResetError> {
        let index = validate_channel(channel)?;
        validate_controller(controller)?;
        validate_data_byte("控制器数值", value)?;
        let state = &mut self.channels[index];
        match controller {
            MIDI_CC_MODULATION => state.modulation = value,
            MIDI_CC_EXPRESSION => state.expression = value,
            MIDI_CC_SUSTAIN_PEDAL => state.sustain_pedal = value,
            MIDI_CC_SOSTENUTO_PEDAL => state.sostenuto_pedal = value,
            MIDI_CC_SOFT_PEDAL => state.soft_pedal = value,
            MIDI_CC_ALL_SOUND_OFF | MIDI_CC_ALL_NOTES_OFF => {
                if value == 0 {
                    state.active_notes.clear_all();
                }
            }
            MIDI_CC_RESET_ALL_CONTROLLERS => {
                if value == 0 {
                    state.sustain_pedal = 0;
                    state.sostenuto_pedal = 0;
                    state.soft_pedal = 0;
                    state.modulation = 0;
                    state.expression = MIDI_EXPRESSION_DEFAULT;
                    state.pitch_bend = MIDI_PITCH_BEND_CENTER;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn set_pitch_bend(&mut self, channel: u8, value: u16) -> Result<(), PanicResetError> {
        let index = validate_channel(channel)?;
        validate_pitch_bend(value)?;
        self.channels[index].pitch_bend = value;
        Ok(())
    }

    pub fn set_pitch_bend_lsb_msb(
        &mut self,
        channel: u8,
        lsb: u8,
        msb: u8,
    ) -> Result<u16, PanicResetError> {
        validate_data_byte("弯音低位字节", lsb)?;
        validate_data_byte("弯音高位字节", msb)?;
        let combined = u16::from(lsb) | (u16::from(msb) << 7);
        self.set_pitch_bend(channel, combined)?;
        Ok(combined)
    }

    pub fn is_note_active(&self, channel: u8, note: u8) -> Result<bool, PanicResetError> {
        let index = validate_channel(channel)?;
        self.channels[index].active_notes.is_set(note)
    }

    pub fn channel_state(&self, channel: u8) -> Result<&ChannelRuntimeState, PanicResetError> {
        let index = validate_channel(channel)?;
        Ok(&self.channels[index])
    }

    pub fn channel_active_note_count(&self, channel: u8) -> Result<u16, PanicResetError> {
        let index = validate_channel(channel)?;
        Ok(self.channels[index].active_notes.active_count())
    }

    pub fn active_notes_for_channel(&self, channel: u8) -> Result<Vec<u8>, PanicResetError> {
        let index = validate_channel(channel)?;
        Ok(self.channels[index].active_notes.active_notes())
    }

    pub fn total_active_notes(&self) -> u32 {
        let mut total: u32 = 0;
        for state in &self.channels {
            total += u32::from(state.active_notes.active_count());
        }
        total
    }

    pub fn snapshot(&self) -> PortStateSnapshot {
        PortStateSnapshot::from_channels(self.channels)
    }

    pub fn apply_frame(&mut self, frame: &MidiFrame) -> Result<(), PanicResetError> {
        let status_high = frame.status & 0xF0;
        match status_high {
            MIDI_STATUS_NOTE_OFF => {
                self.note_off(frame.channel, frame.data1)?;
            }
            MIDI_STATUS_NOTE_ON => {
                self.note_on(frame.channel, frame.data1, frame.data2)?;
            }
            MIDI_STATUS_CONTROL_CHANGE => {
                self.set_control_change(frame.channel, frame.data1, frame.data2)?;
            }
            MIDI_STATUS_PITCH_BEND => {
                self.set_pitch_bend_lsb_msb(frame.channel, frame.data1, frame.data2)?;
            }
            _ => {
                return Err(PanicResetError::InvalidDataByte {
                    label: "状态字节".to_owned(),
                    value: frame.status,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanicMode {
    SoftAllNotesOff,
    StandardPanic,
    HardEmergencyReset,
}

impl PanicMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SoftAllNotesOff => "柔和全音符关闭",
            Self::StandardPanic => "标准紧急复位",
            Self::HardEmergencyReset => "硬紧急复位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanicFrameKind {
    ExplicitNoteOff,
    SustainPedalReset,
    SostenutoPedalReset,
    SoftPedalReset,
    AllNotesOff,
    AllSoundOff,
    ResetAllControllers,
    PitchBendCenter,
    ModulationReset,
    ExpressionReset,
}

impl PanicFrameKind {
    pub const fn priority(self) -> u8 {
        match self {
            Self::ExplicitNoteOff => 0,
            Self::SustainPedalReset => 1,
            Self::SostenutoPedalReset => 2,
            Self::SoftPedalReset => 3,
            Self::AllNotesOff => 4,
            Self::AllSoundOff => 5,
            Self::ResetAllControllers => 6,
            Self::PitchBendCenter => 7,
            Self::ModulationReset => 8,
            Self::ExpressionReset => 9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiFrame {
    pub channel: u8,
    pub status: u8,
    pub data1: u8,
    pub data2: u8,
    pub kind: PanicFrameKind,
    pub scheduled_offset_us: u64,
    pub priority: u8,
}

impl MidiFrame {
    pub fn note_off(channel: u8, note: u8) -> Result<Self, PanicResetError> {
        validate_channel(channel)?;
        validate_note(note)?;
        let kind = PanicFrameKind::ExplicitNoteOff;
        Ok(Self {
            channel,
            status: MIDI_STATUS_NOTE_OFF | channel,
            data1: note,
            data2: 0,
            kind,
            scheduled_offset_us: 0,
            priority: kind.priority(),
        })
    }

    pub fn control_change(
        channel: u8,
        controller: u8,
        value: u8,
        kind: PanicFrameKind,
    ) -> Result<Self, PanicResetError> {
        validate_channel(channel)?;
        validate_controller(controller)?;
        validate_data_byte("控制器数值", value)?;
        Ok(Self {
            channel,
            status: MIDI_STATUS_CONTROL_CHANGE | channel,
            data1: controller,
            data2: value,
            kind,
            scheduled_offset_us: 0,
            priority: kind.priority(),
        })
    }

    pub fn pitch_bend_center(channel: u8) -> Result<Self, PanicResetError> {
        validate_channel(channel)?;
        let kind = PanicFrameKind::PitchBendCenter;
        Ok(Self {
            channel,
            status: MIDI_STATUS_PITCH_BEND | channel,
            data1: MIDI_PITCH_BEND_CENTER_LSB,
            data2: MIDI_PITCH_BEND_CENTER_MSB,
            kind,
            scheduled_offset_us: 0,
            priority: kind.priority(),
        })
    }

    pub const fn to_bytes(&self) -> [u8; 3] {
        [self.status, self.data1, self.data2]
    }

    pub fn is_valid_wire_frame(&self) -> bool {
        let status_high = self.status & 0xF0;
        let status_channel = self.status & 0x0F;
        let valid_status = status_high == MIDI_STATUS_NOTE_OFF
            || status_high == MIDI_STATUS_NOTE_ON
            || status_high == MIDI_STATUS_CONTROL_CHANGE
            || status_high == MIDI_STATUS_PITCH_BEND;
        valid_status
            && status_channel == self.channel
            && self.channel < MIDI_CHANNEL_COUNT as u8
            && self.data1 <= MIDI_VALUE_MAX
            && self.data2 <= MIDI_VALUE_MAX
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanicResetPolicy {
    pub mode: PanicMode,
    pub channel_mask: u16,
    pub emit_explicit_note_offs: bool,
    pub reset_sustain_pedal: bool,
    pub reset_sostenuto_pedal: bool,
    pub reset_soft_pedal: bool,
    pub reset_pitch_bend: bool,
    pub reset_modulation: bool,
    pub reset_expression: bool,
    pub include_cc120_all_sound_off: bool,
    pub include_cc121_reset_all_controllers: bool,
    pub include_cc123_all_notes_off: bool,
    pub repeat_count: u8,
}

impl PanicResetPolicy {
    pub const fn soft_default() -> Self {
        Self {
            mode: PanicMode::SoftAllNotesOff,
            channel_mask: MIDI_ALL_CHANNELS_MASK,
            emit_explicit_note_offs: true,
            reset_sustain_pedal: true,
            reset_sostenuto_pedal: false,
            reset_soft_pedal: false,
            reset_pitch_bend: false,
            reset_modulation: false,
            reset_expression: false,
            include_cc120_all_sound_off: false,
            include_cc121_reset_all_controllers: false,
            include_cc123_all_notes_off: true,
            repeat_count: 1,
        }
    }

    pub const fn standard_panic() -> Self {
        Self {
            mode: PanicMode::StandardPanic,
            channel_mask: MIDI_ALL_CHANNELS_MASK,
            emit_explicit_note_offs: true,
            reset_sustain_pedal: true,
            reset_sostenuto_pedal: true,
            reset_soft_pedal: true,
            reset_pitch_bend: true,
            reset_modulation: true,
            reset_expression: true,
            include_cc120_all_sound_off: true,
            include_cc121_reset_all_controllers: true,
            include_cc123_all_notes_off: true,
            repeat_count: 1,
        }
    }

    pub const fn hard_emergency() -> Self {
        Self {
            mode: PanicMode::HardEmergencyReset,
            channel_mask: MIDI_ALL_CHANNELS_MASK,
            emit_explicit_note_offs: true,
            reset_sustain_pedal: true,
            reset_sostenuto_pedal: true,
            reset_soft_pedal: true,
            reset_pitch_bend: true,
            reset_modulation: true,
            reset_expression: true,
            include_cc120_all_sound_off: true,
            include_cc121_reset_all_controllers: true,
            include_cc123_all_notes_off: true,
            repeat_count: 2,
        }
    }

    pub fn validate(&self) -> Result<(), PanicResetError> {
        if self.channel_mask == 0 {
            return Err(PanicResetError::EmptyChannelMask);
        }
        if self.repeat_count == 0 || self.repeat_count > MAX_PANIC_REPEAT_COUNT {
            return Err(PanicResetError::InvalidRepeatCount {
                repeat_count: self.repeat_count,
            });
        }
        Ok(())
    }
}

pub fn build_panic_reset_frames(
    snapshot: &PortStateSnapshot,
    policy: &PanicResetPolicy,
) -> Result<Vec<MidiFrame>, PanicResetError> {
    policy.validate()?;
    let mut frames = Vec::new();
    let repeats = usize::from(policy.repeat_count);

    for _round in 0..repeats {
        for channel_index in 0..MIDI_CHANNEL_COUNT {
            if (policy.channel_mask & channel_bit(channel_index)) == 0 {
                continue;
            }
            let channel = channel_index as u8;
            let state = &snapshot.channels[channel_index];

            if policy.emit_explicit_note_offs {
                for note in state.active_notes.active_notes() {
                    frames.push(MidiFrame::note_off(channel, note)?);
                }
            }

            if policy.reset_sustain_pedal {
                frames.push(MidiFrame::control_change(
                    channel,
                    MIDI_CC_SUSTAIN_PEDAL,
                    0,
                    PanicFrameKind::SustainPedalReset,
                )?);
            }

            if policy.reset_sostenuto_pedal {
                frames.push(MidiFrame::control_change(
                    channel,
                    MIDI_CC_SOSTENUTO_PEDAL,
                    0,
                    PanicFrameKind::SostenutoPedalReset,
                )?);
            }

            if policy.reset_soft_pedal {
                frames.push(MidiFrame::control_change(
                    channel,
                    MIDI_CC_SOFT_PEDAL,
                    0,
                    PanicFrameKind::SoftPedalReset,
                )?);
            }

            if policy.include_cc123_all_notes_off {
                frames.push(MidiFrame::control_change(
                    channel,
                    MIDI_CC_ALL_NOTES_OFF,
                    0,
                    PanicFrameKind::AllNotesOff,
                )?);
            }

            if policy.include_cc120_all_sound_off {
                frames.push(MidiFrame::control_change(
                    channel,
                    MIDI_CC_ALL_SOUND_OFF,
                    0,
                    PanicFrameKind::AllSoundOff,
                )?);
            }

            if policy.include_cc121_reset_all_controllers {
                frames.push(MidiFrame::control_change(
                    channel,
                    MIDI_CC_RESET_ALL_CONTROLLERS,
                    0,
                    PanicFrameKind::ResetAllControllers,
                )?);
            }

            if policy.reset_pitch_bend {
                frames.push(MidiFrame::pitch_bend_center(channel)?);
            }

            if policy.reset_modulation {
                frames.push(MidiFrame::control_change(
                    channel,
                    MIDI_CC_MODULATION,
                    0,
                    PanicFrameKind::ModulationReset,
                )?);
            }

            if policy.reset_expression {
                frames.push(MidiFrame::control_change(
                    channel,
                    MIDI_CC_EXPRESSION,
                    MIDI_EXPRESSION_DEFAULT,
                    PanicFrameKind::ExpressionReset,
                )?);
            }
        }
    }

    Ok(frames)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortRateLimitConfig {
    pub port_id: u16,
    pub port_name: String,
    pub max_frames_per_tick: usize,
    pub min_inter_frame_us: u64,
    pub tick_interval_us: u64,
    pub max_drain_duration_us: u64,
    pub max_queue_capacity: usize,
}

impl PortRateLimitConfig {
    pub fn classic_din(port_id: u16, port_name: impl Into<String>) -> Self {
        Self {
            port_id,
            port_name: port_name.into(),
            max_frames_per_tick: 4,
            min_inter_frame_us: MIDI_CLASSIC_FRAME_INTERVAL_US,
            tick_interval_us: 4_000,
            max_drain_duration_us: 500_000,
            max_queue_capacity: 4_096,
        }
    }

    pub fn usb_high_speed(port_id: u16, port_name: impl Into<String>) -> Self {
        Self {
            port_id,
            port_name: port_name.into(),
            max_frames_per_tick: 32,
            min_inter_frame_us: 120,
            tick_interval_us: 1_000,
            max_drain_duration_us: 100_000,
            max_queue_capacity: 8_192,
        }
    }

    pub fn validate(&self) -> Result<(), PanicResetError> {
        if self.port_name.trim().is_empty() {
            return Err(PanicResetError::EmptyPortName);
        }
        if self.max_frames_per_tick == 0 {
            return Err(PanicResetError::InvalidRateLimit {
                field: "单周期最大帧数".to_owned(),
                value: 0,
            });
        }
        if self.min_inter_frame_us == 0 {
            return Err(PanicResetError::InvalidRateLimit {
                field: "最小帧间隔微秒数".to_owned(),
                value: 0,
            });
        }
        if self.tick_interval_us == 0 {
            return Err(PanicResetError::InvalidRateLimit {
                field: "调度周期微秒数".to_owned(),
                value: 0,
            });
        }
        if self.max_drain_duration_us == 0 {
            return Err(PanicResetError::InvalidRateLimit {
                field: "最大排空预算微秒数".to_owned(),
                value: 0,
            });
        }
        if self.max_queue_capacity == 0 {
            return Err(PanicResetError::InvalidRateLimit {
                field: "最大队列容量".to_owned(),
                value: 0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrainScheduleBatch {
    pub batch_index: usize,
    pub window_start_us: u64,
    pub window_end_us: u64,
    pub frames: Vec<MidiFrame>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrainSchedulePlan {
    pub port_id: u16,
    pub port_name: String,
    pub total_frames: usize,
    pub total_batches: usize,
    pub estimated_duration_us: u64,
    pub wire_bytes_total: usize,
    pub batches: Vec<DrainScheduleBatch>,
}

impl DrainSchedulePlan {
    pub fn validate_monotonic_timestamps(&self) -> Result<(), PanicResetError> {
        let mut previous: Option<u64> = None;
        for batch in &self.batches {
            for frame in &batch.frames {
                if let Some(prev_us) = previous
                    && frame.scheduled_offset_us < prev_us
                {
                    return Err(PanicResetError::InvalidFrameOrder {
                        previous_us: prev_us,
                        current_us: frame.scheduled_offset_us,
                    });
                }
                previous = Some(frame.scheduled_offset_us);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortDrainScheduler {
    config: PortRateLimitConfig,
    pending: Vec<MidiFrame>,
    dispatched_count: usize,
    next_batch_index: usize,
    next_earliest_frame_us: u64,
}

impl PortDrainScheduler {
    pub fn new(config: PortRateLimitConfig) -> Result<Self, PanicResetError> {
        config.validate()?;
        Ok(Self {
            config,
            pending: Vec::new(),
            dispatched_count: 0,
            next_batch_index: 0,
            next_earliest_frame_us: 0,
        })
    }

    pub fn config(&self) -> &PortRateLimitConfig {
        &self.config
    }

    pub fn remaining_frames(&self) -> usize {
        self.pending.len()
    }

    pub fn dispatched_count(&self) -> usize {
        self.dispatched_count
    }

    pub fn is_drained(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn enqueue_frames(&mut self, frames: Vec<MidiFrame>) -> Result<(), PanicResetError> {
        let requested = self.pending.len().saturating_add(frames.len());
        if requested > self.config.max_queue_capacity {
            return Err(PanicResetError::QueueCapacityExceeded {
                port_id: self.config.port_id,
                capacity: self.config.max_queue_capacity,
                requested,
            });
        }
        self.pending.extend(frames);
        Ok(())
    }

    pub fn pop_next_batch(&mut self, window_start_us: u64) -> Option<DrainScheduleBatch> {
        if self.pending.is_empty() {
            return None;
        }
        let take_count = self.config.max_frames_per_tick.min(self.pending.len());
        let mut cursor_us = window_start_us.max(self.next_earliest_frame_us);
        let drained: Vec<MidiFrame> = self.pending.drain(0..take_count).collect();
        let mut scheduled = Vec::with_capacity(drained.len());

        for mut frame in drained {
            frame.scheduled_offset_us = cursor_us;
            cursor_us = cursor_us.saturating_add(self.config.min_inter_frame_us);
            scheduled.push(frame);
        }

        let last_frame_us = scheduled
            .last()
            .map_or(window_start_us, |item| item.scheduled_offset_us);
        let window_end_us =
            last_frame_us.max(window_start_us.saturating_add(self.config.tick_interval_us));

        let batch = DrainScheduleBatch {
            batch_index: self.next_batch_index,
            window_start_us,
            window_end_us,
            frames: scheduled,
        };

        self.dispatched_count += batch.frames.len();
        self.next_batch_index += 1;
        self.next_earliest_frame_us = cursor_us;
        Some(batch)
    }

    pub fn build_drain_plan(
        &self,
        frames: Vec<MidiFrame>,
        start_us: u64,
    ) -> Result<DrainSchedulePlan, PanicResetError> {
        if frames.len() > self.config.max_queue_capacity {
            return Err(PanicResetError::QueueCapacityExceeded {
                port_id: self.config.port_id,
                capacity: self.config.max_queue_capacity,
                requested: frames.len(),
            });
        }

        let total_frames = frames.len();
        let mut batches = Vec::new();
        let mut frame_iter = frames.into_iter();
        let mut batch_index = 0usize;
        let mut next_frame_us = start_us;
        let mut last_offset_us = start_us;

        loop {
            let mut batch_frames = Vec::with_capacity(self.config.max_frames_per_tick);
            let window_start_us = start_us
                .saturating_add((batch_index as u64).saturating_mul(self.config.tick_interval_us));
            let mut cursor_us = window_start_us.max(next_frame_us);

            for _ in 0..self.config.max_frames_per_tick {
                let Some(mut frame) = frame_iter.next() else {
                    break;
                };
                frame.scheduled_offset_us = cursor_us;
                last_offset_us = cursor_us;
                cursor_us = cursor_us.saturating_add(self.config.min_inter_frame_us);
                batch_frames.push(frame);
            }

            if batch_frames.is_empty() {
                break;
            }

            let window_end_us =
                last_offset_us.max(window_start_us.saturating_add(self.config.tick_interval_us));
            batches.push(DrainScheduleBatch {
                batch_index,
                window_start_us,
                window_end_us,
                frames: batch_frames,
            });
            next_frame_us = cursor_us;
            batch_index += 1;
        }

        let estimated_duration_us = if total_frames == 0 {
            0
        } else {
            last_offset_us
                .saturating_sub(start_us)
                .saturating_add(self.config.min_inter_frame_us)
        };

        if estimated_duration_us > self.config.max_drain_duration_us {
            return Err(PanicResetError::DrainBudgetExceeded {
                port_id: self.config.port_id,
                estimated_us: estimated_duration_us,
                budget_us: self.config.max_drain_duration_us,
            });
        }

        let plan = DrainSchedulePlan {
            port_id: self.config.port_id,
            port_name: self.config.port_name.clone(),
            total_frames,
            total_batches: batches.len(),
            estimated_duration_us,
            wire_bytes_total: total_frames.saturating_mul(3),
            batches,
        };
        plan.validate_monotonic_timestamps()?;
        Ok(plan)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelResetDiff {
    pub channel: u8,
    pub notes_before: u16,
    pub notes_after: u16,
    pub cleared_note_count: u16,
    pub sustain_cleared: bool,
    pub sostenuto_cleared: bool,
    pub soft_pedal_cleared: bool,
    pub pitch_bend_before: u16,
    pub pitch_bend_after: u16,
    pub pitch_bend_centered: bool,
    pub modulation_before: u8,
    pub modulation_after: u8,
    pub expression_before: u8,
    pub expression_after: u8,
    pub frames_emitted: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanicResetAuditReport {
    pub port_id: u16,
    pub port_name: String,
    pub mode: PanicMode,
    pub targeted_channel_mask: u16,
    pub before_snapshot: PortStateSnapshot,
    pub after_snapshot: PortStateSnapshot,
    pub channel_diffs: Vec<ChannelResetDiff>,
    pub total_frames_planned: usize,
    pub total_frames_dispatched: usize,
    pub total_batches: usize,
    pub estimated_duration_us: u64,
    pub total_cleared_notes: u32,
    pub cleared_sustain_channels: u8,
    pub centered_pitch_bend_channels: u8,
    pub is_fully_quiesced: bool,
    pub residual_active_notes: u32,
    pub residual_sustain_mask: u16,
    pub residual_pitch_bend_mask: u16,
}

impl PanicResetAuditReport {
    pub fn format_summary_zh(&self) -> String {
        let status_label = if self.is_fully_quiesced {
            "已完全静默"
        } else {
            "存在残留状态"
        };
        format!(
            "端口 {}({}) 执行「{}」完成：{}，共调度 {} 帧（{} 批次，预计 {} 微秒），清除音符 {} 个，释放延音通道 {} 个，归中弯音通道 {} 个，残留音符 {} 个",
            self.port_id,
            self.port_name,
            self.mode.label_zh(),
            status_label,
            self.total_frames_dispatched,
            self.total_batches,
            self.estimated_duration_us,
            self.total_cleared_notes,
            self.cleared_sustain_channels,
            self.centered_pitch_bend_channels,
            self.residual_active_notes,
        )
    }
}

pub fn build_reset_audit_report(
    config: &PortRateLimitConfig,
    policy: &PanicResetPolicy,
    before_snapshot: PortStateSnapshot,
    after_snapshot: PortStateSnapshot,
    plan: &DrainSchedulePlan,
    total_frames_dispatched: usize,
) -> Result<PanicResetAuditReport, PanicResetError> {
    config.validate()?;
    policy.validate()?;

    let mut per_channel_frames = [0usize; MIDI_CHANNEL_COUNT];
    for batch in &plan.batches {
        for frame in &batch.frames {
            let index = validate_channel(frame.channel)?;
            per_channel_frames[index] += 1;
        }
    }

    let mut channel_diffs = Vec::new();
    let mut total_cleared_notes: u32 = 0;
    let mut cleared_sustain_channels: u8 = 0;
    let mut centered_pitch_bend_channels: u8 = 0;
    let mut residual_active_notes: u32 = 0;
    let mut residual_sustain_mask: u16 = 0;
    let mut residual_pitch_bend_mask: u16 = 0;

    for index in 0..MIDI_CHANNEL_COUNT {
        let bit = channel_bit(index);
        if (policy.channel_mask & bit) == 0 {
            continue;
        }
        let before = &before_snapshot.channels[index];
        let after = &after_snapshot.channels[index];
        let notes_before = before.active_notes.active_count();
        let notes_after = after.active_notes.active_count();
        let cleared_note_count = notes_before.saturating_sub(notes_after);
        let sustain_cleared = before.sustain_pedal > 0 && after.sustain_pedal == 0;
        let sostenuto_cleared = before.sostenuto_pedal > 0 && after.sostenuto_pedal == 0;
        let soft_pedal_cleared = before.soft_pedal > 0 && after.soft_pedal == 0;
        let pitch_bend_centered = before.pitch_bend != MIDI_PITCH_BEND_CENTER
            && after.pitch_bend == MIDI_PITCH_BEND_CENTER;

        total_cleared_notes += u32::from(cleared_note_count);
        if sustain_cleared {
            cleared_sustain_channels += 1;
        }
        if pitch_bend_centered {
            centered_pitch_bend_channels += 1;
        }

        residual_active_notes += u32::from(notes_after);
        if after.sustain_pedal > 0 {
            residual_sustain_mask |= bit;
        }
        if after.pitch_bend != MIDI_PITCH_BEND_CENTER {
            residual_pitch_bend_mask |= bit;
        }

        channel_diffs.push(ChannelResetDiff {
            channel: index as u8,
            notes_before,
            notes_after,
            cleared_note_count,
            sustain_cleared,
            sostenuto_cleared,
            soft_pedal_cleared,
            pitch_bend_before: before.pitch_bend,
            pitch_bend_after: after.pitch_bend,
            pitch_bend_centered,
            modulation_before: before.modulation,
            modulation_after: after.modulation,
            expression_before: before.expression,
            expression_after: after.expression,
            frames_emitted: per_channel_frames[index],
        });
    }

    let is_fully_quiesced = after_snapshot.is_fully_quiesced(policy.channel_mask);

    Ok(PanicResetAuditReport {
        port_id: config.port_id,
        port_name: config.port_name.clone(),
        mode: policy.mode,
        targeted_channel_mask: policy.channel_mask,
        before_snapshot,
        after_snapshot,
        channel_diffs,
        total_frames_planned: plan.total_frames,
        total_frames_dispatched,
        total_batches: plan.total_batches,
        estimated_duration_us: plan.estimated_duration_us,
        total_cleared_notes,
        cleared_sustain_channels,
        centered_pitch_bend_channels,
        is_fully_quiesced,
        residual_active_notes,
        residual_sustain_mask,
        residual_pitch_bend_mask,
    })
}

pub fn execute_panic_reset_session(
    tracker: &mut MidiChannelTracker,
    config: &PortRateLimitConfig,
    policy: &PanicResetPolicy,
    start_us: u64,
) -> Result<(DrainSchedulePlan, PanicResetAuditReport), PanicResetError> {
    config.validate()?;
    policy.validate()?;

    let before_snapshot = tracker.snapshot();
    let frames = build_panic_reset_frames(&before_snapshot, policy)?;
    let scheduler = PortDrainScheduler::new(config.clone())?;
    let plan = scheduler.build_drain_plan(frames, start_us)?;

    let mut dispatched = 0usize;
    for batch in &plan.batches {
        for frame in &batch.frames {
            tracker.apply_frame(frame)?;
            dispatched += 1;
        }
    }

    let after_snapshot = tracker.snapshot();
    let report = build_reset_audit_report(
        config,
        policy,
        before_snapshot,
        after_snapshot,
        &plan,
        dispatched,
    )?;

    Ok((plan, report))
}

#[cfg(test)]
mod tests;
