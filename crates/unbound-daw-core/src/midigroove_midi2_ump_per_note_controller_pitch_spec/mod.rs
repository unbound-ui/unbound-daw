use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const UMP_MT_MIDI2_VOICE: u32 = 0x4;
const OPCODE_REGISTERED_PER_NOTE_CTRL: u32 = 0x0;
const OPCODE_ASSIGNABLE_PER_NOTE_CTRL: u32 = 0x1;
const OPCODE_PER_NOTE_PITCH_BEND: u32 = 0x6;
const OPCODE_PER_NOTE_MANAGEMENT: u32 = 0xF;

const PITCH_725_FRAC_BITS: u32 = 25;
const PITCH_725_FRAC_MASK: u32 = (1 << PITCH_725_FRAC_BITS) - 1;
const PITCH_725_FRAC_SCALE: f64 = 33_554_432.0;
const U32_CENTER_VALUE: u32 = 0x8000_0000;
const U32_MAX_F64: f64 = 4_294_967_295.0;

const FLAG_RESET_PER_NOTE: u8 = 0x01;
const FLAG_DETACH_PER_NOTE: u8 = 0x02;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PerNoteControllerError {
    pub message: String,
}

impl PerNoteControllerError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for PerNoteControllerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PerNoteControllerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteKey {
    pub group: u8,
    pub channel: u8,
    pub note: u8,
}

impl NoteKey {
    pub fn new(group: u8, channel: u8, note: u8) -> Result<Self, PerNoteControllerError> {
        validate_group(group)?;
        validate_channel(channel)?;
        validate_note(note)?;
        Ok(Self {
            group,
            channel,
            note,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegisteredPerNoteController {
    Modulation,
    Breath,
    Pitch725,
    Volume,
    Balance,
    Pan,
    Expression,
    SoundController1,
    SoundController2,
    SoundController3,
    SoundController4,
    SoundController5,
    SoundController6,
    SoundController7,
    SoundController8,
    SoundController9,
    SoundController10,
    Effects1Depth,
    Effects2Depth,
    Effects3Depth,
    Effects4Depth,
    Effects5Depth,
    Custom(u8),
}

impl RegisteredPerNoteController {
    pub fn from_index(index: u8) -> Result<Self, PerNoteControllerError> {
        validate_controller_index(index)?;
        let kind = match index {
            1 => Self::Modulation,
            2 => Self::Breath,
            3 => Self::Pitch725,
            7 => Self::Volume,
            8 => Self::Balance,
            10 => Self::Pan,
            11 => Self::Expression,
            70 => Self::SoundController1,
            71 => Self::SoundController2,
            72 => Self::SoundController3,
            73 => Self::SoundController4,
            74 => Self::SoundController5,
            75 => Self::SoundController6,
            76 => Self::SoundController7,
            77 => Self::SoundController8,
            78 => Self::SoundController9,
            79 => Self::SoundController10,
            91 => Self::Effects1Depth,
            92 => Self::Effects2Depth,
            93 => Self::Effects3Depth,
            94 => Self::Effects4Depth,
            95 => Self::Effects5Depth,
            other => Self::Custom(other),
        };
        Ok(kind)
    }

    pub fn index(self) -> u8 {
        match self {
            Self::Modulation => 1,
            Self::Breath => 2,
            Self::Pitch725 => 3,
            Self::Volume => 7,
            Self::Balance => 8,
            Self::Pan => 10,
            Self::Expression => 11,
            Self::SoundController1 => 70,
            Self::SoundController2 => 71,
            Self::SoundController3 => 72,
            Self::SoundController4 => 73,
            Self::SoundController5 => 74,
            Self::SoundController6 => 75,
            Self::SoundController7 => 76,
            Self::SoundController8 => 77,
            Self::SoundController9 => 78,
            Self::SoundController10 => 79,
            Self::Effects1Depth => 91,
            Self::Effects2Depth => 92,
            Self::Effects3Depth => 93,
            Self::Effects4Depth => 94,
            Self::Effects5Depth => 95,
            Self::Custom(idx) => idx,
        }
    }

    pub fn is_bipolar_default(self) -> bool {
        matches!(self, Self::Balance | Self::Pan)
    }

    pub fn default_value(self) -> u32 {
        match self {
            Self::Volume | Self::Expression => u32::MAX,
            Self::Balance | Self::Pan => U32_CENTER_VALUE,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Pitch725(u32);

impl Pitch725 {
    pub fn from_parts(note: u8, frac: u32) -> Result<Self, PerNoteControllerError> {
        validate_note(note)?;
        if frac > PITCH_725_FRAC_MASK {
            return Err(PerNoteControllerError::new(format!(
                "7.25 定点音高小数部分超出 25 位范围：{frac}（允许 0..={PITCH_725_FRAC_MASK}）"
            )));
        }
        Ok(Self(((note as u32) << PITCH_725_FRAC_BITS) | frac))
    }

    pub fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    pub fn raw(self) -> u32 {
        self.0
    }

    pub fn semitone(self) -> u8 {
        ((self.0 >> PITCH_725_FRAC_BITS) & 0x7F) as u8
    }

    pub fn fraction(self) -> u32 {
        self.0 & PITCH_725_FRAC_MASK
    }

    pub fn to_semitones_f64(self) -> f64 {
        (self.semitone() as f64) + ((self.fraction() as f64) / PITCH_725_FRAC_SCALE)
    }

    pub fn from_semitones_f64(semitones: f64) -> Result<Self, PerNoteControllerError> {
        if !semitones.is_finite() {
            return Err(PerNoteControllerError::new(
                "7.25 定点音高转换失败：输入半音值不是有限数值",
            ));
        }
        let max_semitones = 127.0 + ((PITCH_725_FRAC_MASK as f64) / PITCH_725_FRAC_SCALE);
        if semitones < 0.0 || semitones > max_semitones {
            return Err(PerNoteControllerError::new(format!(
                "7.25 定点音高超出允许半音范围：{semitones:.6}（允许 0.0..={max_semitones:.6}）"
            )));
        }
        let note_floor = semitones.floor();
        let note = note_floor as u8;
        let frac_f64 = ((semitones - note_floor) * PITCH_725_FRAC_SCALE).round();
        let mut frac = frac_f64 as u64;
        let mut final_note = note as u32;
        if frac > PITCH_725_FRAC_MASK as u64 {
            if final_note < 127 {
                final_note += 1;
                frac = 0;
            } else {
                frac = PITCH_725_FRAC_MASK as u64;
            }
        }
        Self::from_parts(final_note as u8, frac as u32)
    }

    pub fn cents_offset(self, base_note: u8) -> f64 {
        (self.to_semitones_f64() - (base_note as f64)) * 100.0
    }

    pub fn to_frequency_hz(self, a4_hz: f64) -> Result<f64, PerNoteControllerError> {
        validate_a4_hz(a4_hz)?;
        Ok(a4_hz * 2.0_f64.powf((self.to_semitones_f64() - 69.0) / 12.0))
    }

    pub fn from_frequency_hz(freq_hz: f64, a4_hz: f64) -> Result<Self, PerNoteControllerError> {
        validate_a4_hz(a4_hz)?;
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(PerNoteControllerError::new(format!(
                "目标频率必须为有限正数：{freq_hz}"
            )));
        }
        let semitones = 69.0 + 12.0 * (freq_hz / a4_hz).log2();
        Self::from_semitones_f64(semitones)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerNoteManagementFlags {
    pub reset: bool,
    pub detach: bool,
}

impl PerNoteManagementFlags {
    pub fn from_byte(flags: u8) -> Result<Self, PerNoteControllerError> {
        if (flags & !(FLAG_RESET_PER_NOTE | FLAG_DETACH_PER_NOTE)) != 0 {
            return Err(PerNoteControllerError::new(format!(
                "单音管理标志包含未定义保留位：0x{flags:02X}"
            )));
        }
        Ok(Self {
            reset: (flags & FLAG_RESET_PER_NOTE) != 0,
            detach: (flags & FLAG_DETACH_PER_NOTE) != 0,
        })
    }

    pub fn to_byte(self) -> u8 {
        let mut out = 0u8;
        if self.reset {
            out |= FLAG_RESET_PER_NOTE;
        }
        if self.detach {
            out |= FLAG_DETACH_PER_NOTE;
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerNoteUmpMessage {
    RegisteredController {
        key: NoteKey,
        controller: RegisteredPerNoteController,
        value: u32,
    },
    AssignableController {
        key: NoteKey,
        index: u8,
        value: u32,
    },
    PitchBend {
        key: NoteKey,
        value: u32,
    },
    Management {
        key: NoteKey,
        flags: PerNoteManagementFlags,
    },
}

impl PerNoteUmpMessage {
    pub fn key(self) -> NoteKey {
        match self {
            Self::RegisteredController { key, .. }
            | Self::AssignableController { key, .. }
            | Self::PitchBend { key, .. }
            | Self::Management { key, .. } => key,
        }
    }

    pub fn encode(self) -> Result<[u32; 2], PerNoteControllerError> {
        match self {
            Self::RegisteredController {
                key,
                controller,
                value,
            } => {
                validate_note_key(key)?;
                let idx = controller.index();
                validate_controller_index(idx)?;
                let w0 = pack_word0(
                    key.group,
                    OPCODE_REGISTERED_PER_NOTE_CTRL,
                    key.channel,
                    key.note,
                    idx,
                );
                Ok([w0, value])
            }
            Self::AssignableController { key, index, value } => {
                validate_note_key(key)?;
                validate_controller_index(index)?;
                let w0 = pack_word0(
                    key.group,
                    OPCODE_ASSIGNABLE_PER_NOTE_CTRL,
                    key.channel,
                    key.note,
                    index,
                );
                Ok([w0, value])
            }
            Self::PitchBend { key, value } => {
                validate_note_key(key)?;
                let w0 = pack_word0(
                    key.group,
                    OPCODE_PER_NOTE_PITCH_BEND,
                    key.channel,
                    key.note,
                    0,
                );
                Ok([w0, value])
            }
            Self::Management { key, flags } => {
                validate_note_key(key)?;
                let w0 = pack_word0(
                    key.group,
                    OPCODE_PER_NOTE_MANAGEMENT,
                    key.channel,
                    key.note,
                    flags.to_byte(),
                );
                Ok([w0, 0])
            }
        }
    }

    pub fn decode(word0: u32, word1: u32) -> Result<Self, PerNoteControllerError> {
        let mt = (word0 >> 28) & 0x0F;
        if mt != UMP_MT_MIDI2_VOICE {
            return Err(PerNoteControllerError::new(format!(
                "非 MIDI 2.0 通道语音消息类型：0x{mt:X}（期望 0x4）"
            )));
        }
        let group = ((word0 >> 24) & 0x0F) as u8;
        let opcode = (word0 >> 20) & 0x0F;
        let channel = ((word0 >> 16) & 0x0F) as u8;
        let note = ((word0 >> 8) & 0xFF) as u8;
        let index_or_flags = (word0 & 0xFF) as u8;
        let key = NoteKey::new(group, channel, note)?;

        match opcode {
            OPCODE_REGISTERED_PER_NOTE_CTRL => Ok(Self::RegisteredController {
                key,
                controller: RegisteredPerNoteController::from_index(index_or_flags)?,
                value: word1,
            }),
            OPCODE_ASSIGNABLE_PER_NOTE_CTRL => {
                validate_controller_index(index_or_flags)?;
                Ok(Self::AssignableController {
                    key,
                    index: index_or_flags,
                    value: word1,
                })
            }
            OPCODE_PER_NOTE_PITCH_BEND => {
                if index_or_flags != 0 {
                    return Err(PerNoteControllerError::new(format!(
                        "单音弯音消息保留字节必须为 0：实得 0x{index_or_flags:02X}"
                    )));
                }
                Ok(Self::PitchBend { key, value: word1 })
            }
            OPCODE_PER_NOTE_MANAGEMENT => Ok(Self::Management {
                key,
                flags: PerNoteManagementFlags::from_byte(index_or_flags)?,
            }),
            other => Err(PerNoteControllerError::new(format!(
                "不支持的 MIDI 2.0 单音操作码：0x{other:X}"
            ))),
        }
    }
}

pub fn scale_7bit_to_32bit(value: u8) -> Result<u32, PerNoteControllerError> {
    if value > 127 {
        return Err(PerNoteControllerError::new(format!(
            "MIDI 1.0 7-bit 控制器值越界：{value}（允许 0..=127）"
        )));
    }
    if value == 0 {
        return Ok(0);
    }
    if value <= 64 {
        return Ok((value as u32) << 25);
    }
    let scale_bits = (value as u32) << 25;
    let rep_1 = (value as u32) & 0x3F;
    Ok(scale_bits | (rep_1 << 19) | (rep_1 << 13) | (rep_1 << 7) | (rep_1 << 1) | (rep_1 >> 5))
}

pub fn scale_14bit_to_32bit(value: u16) -> Result<u32, PerNoteControllerError> {
    if value > 16_383 {
        return Err(PerNoteControllerError::new(format!(
            "MIDI 1.0 14-bit 控制器值越界：{value}（允许 0..=16383）"
        )));
    }
    if value == 0 {
        return Ok(0);
    }
    if value <= 8_192 {
        return Ok((value as u32) << 18);
    }
    let scale_bits = (value as u32) << 18;
    let rep = (value as u32) & 0x1FFF;
    Ok(scale_bits | (rep << 5) | (rep >> 8))
}

pub fn scale_32bit_to_7bit(value: u32) -> u8 {
    (value >> 25) as u8
}

pub fn scale_32bit_to_14bit(value: u32) -> u16 {
    (value >> 18) as u16
}

pub fn u32_to_normalized_f64(value: u32) -> f64 {
    (value as f64) / U32_MAX_F64
}

pub fn normalized_f64_to_u32(value: f64) -> Result<u32, PerNoteControllerError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(PerNoteControllerError::new(format!(
            "归一化单音控制器值超出 0.0..=1.0 范围：{value}"
        )));
    }
    Ok((value * U32_MAX_F64).round() as u32)
}

pub fn u32_to_bipolar_f64(value: u32) -> f64 {
    if value == U32_CENTER_VALUE {
        return 0.0;
    }
    if value < U32_CENTER_VALUE {
        ((value as f64) - (U32_CENTER_VALUE as f64)) / (U32_CENTER_VALUE as f64)
    } else {
        ((value as f64) - (U32_CENTER_VALUE as f64)) / ((u32::MAX - U32_CENTER_VALUE) as f64)
    }
}

pub fn bipolar_f64_to_u32(value: f64) -> Result<u32, PerNoteControllerError> {
    if !value.is_finite() || !(-1.0..=1.0).contains(&value) {
        return Err(PerNoteControllerError::new(format!(
            "双极性单音控制器值超出 -1.0..=1.0 范围：{value}"
        )));
    }
    if value == 0.0 {
        return Ok(U32_CENTER_VALUE);
    }
    if value < 0.0 {
        Ok(((U32_CENTER_VALUE as f64) + value * (U32_CENTER_VALUE as f64)).round() as u32)
    } else {
        Ok(
            ((U32_CENTER_VALUE as f64) + value * ((u32::MAX - U32_CENTER_VALUE) as f64)).round()
                as u32,
        )
    }
}

pub fn per_note_pitch_bend_semitones(
    value: u32,
    bend_range_semitones: f64,
) -> Result<f64, PerNoteControllerError> {
    if !bend_range_semitones.is_finite() || bend_range_semitones <= 0.0 {
        return Err(PerNoteControllerError::new(format!(
            "单音弯音范围必须为有限正半音数：{bend_range_semitones}"
        )));
    }
    Ok(u32_to_bipolar_f64(value) * bend_range_semitones)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteControllerSnapshot {
    pub registered: BTreeMap<u8, u32>,
    pub assignable: BTreeMap<u8, u32>,
    pub pitch_725: Option<Pitch725>,
    pub pitch_bend: u32,
    pub detached: bool,
    pub active_registered_indices: BTreeSet<u8>,
    pub active_assignable_indices: BTreeSet<u8>,
}

impl Default for NoteControllerSnapshot {
    fn default() -> Self {
        Self {
            registered: BTreeMap::new(),
            assignable: BTreeMap::new(),
            pitch_725: None,
            pitch_bend: U32_CENTER_VALUE,
            detached: false,
            active_registered_indices: BTreeSet::new(),
            active_assignable_indices: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppliedPerNoteEvent {
    RegisteredUpdated {
        key: NoteKey,
        controller: RegisteredPerNoteController,
        value: u32,
    },
    AssignableUpdated {
        key: NoteKey,
        index: u8,
        value: u32,
    },
    PitchBendUpdated {
        key: NoteKey,
        value: u32,
    },
    Managed {
        key: NoteKey,
        flags: PerNoteManagementFlags,
    },
}

#[derive(Debug, Clone, Default)]
pub struct PerNoteControllerState {
    notes: BTreeMap<NoteKey, NoteControllerSnapshot>,
    assignable_labels: BTreeMap<u8, String>,
}

impl PerNoteControllerState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_assignable_label(
        &mut self,
        index: u8,
        label: impl Into<String>,
    ) -> Result<(), PerNoteControllerError> {
        validate_controller_index(index)?;
        let text = label.into();
        if text.trim().is_empty() {
            return Err(PerNoteControllerError::new(
                "自定义可分配单音控制器标签不能为空",
            ));
        }
        self.assignable_labels.insert(index, text);
        Ok(())
    }

    pub fn assignable_label(&self, index: u8) -> Option<&str> {
        self.assignable_labels.get(&index).map(String::as_str)
    }

    pub fn apply_ump_packet(
        &mut self,
        word0: u32,
        word1: u32,
    ) -> Result<AppliedPerNoteEvent, PerNoteControllerError> {
        let msg = PerNoteUmpMessage::decode(word0, word1)?;
        self.apply_message(msg)
    }

    pub fn apply_message(
        &mut self,
        msg: PerNoteUmpMessage,
    ) -> Result<AppliedPerNoteEvent, PerNoteControllerError> {
        match msg {
            PerNoteUmpMessage::RegisteredController {
                key,
                controller,
                value,
            } => {
                validate_note_key(key)?;
                let idx = controller.index();
                validate_controller_index(idx)?;
                let entry = self.notes.entry(key).or_default();
                entry.detached = false;
                entry.registered.insert(idx, value);
                entry.active_registered_indices.insert(idx);
                if controller == RegisteredPerNoteController::Pitch725 {
                    entry.pitch_725 = Some(Pitch725::from_raw(value));
                }
                Ok(AppliedPerNoteEvent::RegisteredUpdated {
                    key,
                    controller,
                    value,
                })
            }
            PerNoteUmpMessage::AssignableController { key, index, value } => {
                validate_note_key(key)?;
                validate_controller_index(index)?;
                let entry = self.notes.entry(key).or_default();
                entry.detached = false;
                entry.assignable.insert(index, value);
                entry.active_assignable_indices.insert(index);
                Ok(AppliedPerNoteEvent::AssignableUpdated { key, index, value })
            }
            PerNoteUmpMessage::PitchBend { key, value } => {
                validate_note_key(key)?;
                let entry = self.notes.entry(key).or_default();
                entry.detached = false;
                entry.pitch_bend = value;
                Ok(AppliedPerNoteEvent::PitchBendUpdated { key, value })
            }
            PerNoteUmpMessage::Management { key, flags } => {
                validate_note_key(key)?;
                let entry = self.notes.entry(key).or_default();
                if flags.reset {
                    entry.registered.clear();
                    entry.assignable.clear();
                    entry.pitch_725 = None;
                    entry.pitch_bend = U32_CENTER_VALUE;
                    entry.active_registered_indices.clear();
                    entry.active_assignable_indices.clear();
                }
                if flags.detach {
                    entry.detached = true;
                }
                Ok(AppliedPerNoteEvent::Managed { key, flags })
            }
        }
    }

    pub fn snapshot(&self, key: NoteKey) -> Option<&NoteControllerSnapshot> {
        self.notes.get(&key)
    }

    pub fn effective_pitch_semitones(
        &self,
        key: NoteKey,
        bend_range_semitones: f64,
    ) -> Result<f64, PerNoteControllerError> {
        validate_note_key(key)?;
        if let Some(snap) = self.notes.get(&key) {
            let base = snap
                .pitch_725
                .map(Pitch725::to_semitones_f64)
                .unwrap_or(key.note as f64);
            let bend = per_note_pitch_bend_semitones(snap.pitch_bend, bend_range_semitones)?;
            Ok(base + bend)
        } else {
            let _ = per_note_pitch_bend_semitones(U32_CENTER_VALUE, bend_range_semitones)?;
            Ok(key.note as f64)
        }
    }

    pub fn clear_channel(
        &mut self,
        group: u8,
        channel: u8,
    ) -> Result<usize, PerNoteControllerError> {
        validate_group(group)?;
        validate_channel(channel)?;
        let keys_to_remove: Vec<NoteKey> = self
            .notes
            .keys()
            .copied()
            .filter(|k| k.group == group && k.channel == channel)
            .collect();
        let removed = keys_to_remove.len();
        for key in keys_to_remove {
            self.notes.remove(&key);
        }
        Ok(removed)
    }

    pub fn active_note_count(&self) -> usize {
        self.notes.len()
    }
}

fn pack_word0(group: u8, opcode: u32, channel: u8, note: u8, index_or_flags: u8) -> u32 {
    (UMP_MT_MIDI2_VOICE << 28)
        | (((group & 0x0F) as u32) << 24)
        | ((opcode & 0x0F) << 20)
        | (((channel & 0x0F) as u32) << 16)
        | ((note as u32) << 8)
        | (index_or_flags as u32)
}

fn validate_group(group: u8) -> Result<(), PerNoteControllerError> {
    if group > 15 {
        return Err(PerNoteControllerError::new(format!(
            "UMP 分组编号越界：{group}（允许 0..=15）"
        )));
    }
    Ok(())
}

fn validate_channel(channel: u8) -> Result<(), PerNoteControllerError> {
    if channel > 15 {
        return Err(PerNoteControllerError::new(format!(
            "MIDI 通道编号越界：{channel}（允许 0..=15）"
        )));
    }
    Ok(())
}

fn validate_note(note: u8) -> Result<(), PerNoteControllerError> {
    if note > 127 {
        return Err(PerNoteControllerError::new(format!(
            "MIDI 音符号越界：{note}（允许 0..=127）"
        )));
    }
    Ok(())
}

fn validate_controller_index(index: u8) -> Result<(), PerNoteControllerError> {
    if index > 127 {
        return Err(PerNoteControllerError::new(format!(
            "单音控制器索引越界：{index}（允许 0..=127）"
        )));
    }
    Ok(())
}

fn validate_note_key(key: NoteKey) -> Result<(), PerNoteControllerError> {
    validate_group(key.group)?;
    validate_channel(key.channel)?;
    validate_note(key.note)?;
    Ok(())
}

fn validate_a4_hz(a4_hz: f64) -> Result<(), PerNoteControllerError> {
    if !a4_hz.is_finite() || a4_hz <= 0.0 {
        return Err(PerNoteControllerError::new(format!(
            "基准音高 A4 频率必须为有限正数：{a4_hz}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
