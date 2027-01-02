use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_DATA: u8 = 127;
const MIN_MIDI_CHANNEL: u8 = 1;
const MAX_MIDI_CHANNEL: u8 = 16;
const MIN_VELOCITY_NON_ZERO: u8 = 1;
const MAX_SHORT_LABEL_CHARS: usize = 16;
const MAX_NAME_CHARS: usize = 96;
const MAX_COMPOSITE_STEPS: usize = 16;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyswitchMapError {
    InvalidMidiNote(u8),
    InvalidMidiChannel(u8),
    InvalidMidiCc(u8),
    InvalidMidiValue7(u8),
    InvalidMidiProgram(u8),
    InvalidNoteRange {
        low: u8,
        high: u8,
    },
    InvalidVelocityRange {
        low: u8,
        high: u8,
    },
    InvalidIdentifier {
        field: String,
        reason: String,
    },
    InvalidName {
        field: String,
        reason: String,
    },
    InvalidSchemaVersion(u32),
    InvalidCompositeAction(String),
    DuplicateGroupId(String),
    DuplicateArticulationId(String),
    MissingGroupId(String),
    MissingArticulationId(String),
    EmptyArticulationMap,
    EmptyTriggerActions(String),
    KeyswitchOverlapsPlayableRange {
        slot_id: String,
        note: u8,
    },
    KeyswitchTriggerConflict {
        first_slot: String,
        second_slot: String,
        detail: String,
    },
    RemoteTriggerConflict {
        first_slot: String,
        second_slot: String,
        detail: String,
    },
    InvalidKeyswitchZone {
        zone_low: u8,
        zone_high: u8,
        playable_low: u8,
        playable_high: u8,
    },
    SlotOutOfKeyswitchZone {
        slot_id: String,
        note: u8,
    },
    InvalidGroupDefault {
        group_id: String,
        slot_id: String,
    },
    InvalidMapDefault(String),
    InvalidTranspose(i8),
    InvalidVelocityOffset(i8),
    InvalidDurationTick {
        note_id: u64,
    },
    NoteOrderingViolation {
        prev_tick: u64,
        current_tick: u64,
    },
    MapValidationFailed(String),
}

impl KeyswitchMapError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidMidiNote(v) => format!("无效的 MIDI 音高值：{v}，必须在 0..=127 范围内"),
            Self::InvalidMidiChannel(v) => format!("无效的 MIDI 通道号：{v}，必须在 1..=16 范围内"),
            Self::InvalidMidiCc(v) => {
                format!("无效的 MIDI CC 控制器编号：{v}，必须在 0..=127 范围内")
            }
            Self::InvalidMidiValue7(v) => {
                format!("无效的 7 位 MIDI 数值：{v}，必须在 0..=127 范围内")
            }
            Self::InvalidMidiProgram(v) => {
                format!("无效的 MIDI 音色编号：{v}，必须在 0..=127 范围内")
            }
            Self::InvalidNoteRange { low, high } => {
                format!("无效的音域范围：下限 {low} 大于上限 {high} 或超出 0..=127")
            }
            Self::InvalidVelocityRange { low, high } => {
                format!(
                    "无效的力度范围：下限 {low} 或上限 {high} 不合法，需满足 1 <= 下限 <= 上限 <= 127"
                )
            }
            Self::InvalidIdentifier { field, reason } => {
                format!("标识符字段「{field}」无效：{reason}")
            }
            Self::InvalidName { field, reason } => format!("名称字段「{field}」无效：{reason}"),
            Self::InvalidSchemaVersion(v) => format!("无效的规范版本号：{v}，必须大于 0"),
            Self::InvalidCompositeAction(reason) => format!("复合触发动作无效：{reason}"),
            Self::DuplicateGroupId(id) => format!("演奏法分组标识重复：「{id}」"),
            Self::DuplicateArticulationId(id) => format!("演奏法槽位标识重复：「{id}」"),
            Self::MissingGroupId(id) => format!("找不到指定的演奏法分组：「{id}」"),
            Self::MissingArticulationId(id) => format!("找不到指定的演奏法槽位：「{id}」"),
            Self::EmptyArticulationMap => "键位切换与演奏法映射表不能为空".to_string(),
            Self::EmptyTriggerActions(id) => format!("演奏法槽位「{id}」缺少任何触发动作"),
            Self::KeyswitchOverlapsPlayableRange { slot_id, note } => {
                format!("演奏法槽位「{slot_id}」的键位切换音符 {note} 与可演奏音域冲突")
            }
            Self::KeyswitchTriggerConflict {
                first_slot,
                second_slot,
                detail,
            } => format!("演奏法槽位「{first_slot}」与「{second_slot}」存在触发冲突：{detail}"),
            Self::RemoteTriggerConflict {
                first_slot,
                second_slot,
                detail,
            } => format!("演奏法槽位「{first_slot}」与「{second_slot}」存在遥控触发冲突：{detail}"),
            Self::InvalidKeyswitchZone {
                zone_low,
                zone_high,
                playable_low,
                playable_high,
            } => format!(
                "键位切换区 [{zone_low}..={zone_high}] 与可演奏音域 [{playable_low}..={playable_high}] 存在重叠"
            ),
            Self::SlotOutOfKeyswitchZone { slot_id, note } => {
                format!("演奏法槽位「{slot_id}」的键位切换音符 {note} 超出声明的键位切换区")
            }
            Self::InvalidGroupDefault { group_id, slot_id } => {
                format!("分组「{group_id}」的默认演奏法「{slot_id}」不存在或不属于该分组")
            }
            Self::InvalidMapDefault(id) => format!("映射表的默认演奏法「{id}」不存在"),
            Self::InvalidTranspose(v) => format!("无效的移调半音偏移：{v}，必须在 -48..=48 范围内"),
            Self::InvalidVelocityOffset(v) => {
                format!("无效的力度偏移：{v}，必须在 -127..=127 范围内")
            }
            Self::InvalidDurationTick { note_id } => {
                format!("音符请求 #{note_id} 的时值无效，必须大于 0 tick")
            }
            Self::NoteOrderingViolation {
                prev_tick,
                current_tick,
            } => format!(
                "音符序列时间未按非递减排序：前序 {prev_tick} tick > 当前 {current_tick} tick"
            ),
            Self::MapValidationFailed(detail) => format!("映射表校验未通过：{detail}"),
        }
    }
}

impl fmt::Display for KeyswitchMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for KeyswitchMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiNote(u8);

impl MidiNote {
    pub fn new(value: u8) -> Result<Self, KeyswitchMapError> {
        if value > MAX_MIDI_DATA {
            return Err(KeyswitchMapError::InvalidMidiNote(value));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn transpose_clamped(self, semitones: i8) -> Self {
        let shifted = i16::from(self.0) + i16::from(semitones);
        let clamped = shifted.clamp(0, i16::from(MAX_MIDI_DATA));
        Self(clamped as u8)
    }

    pub fn format_name(self) -> String {
        let pitch_classes = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let pc = usize::from(self.0 % 12);
        let octave = i16::from(self.0 / 12) - 1;
        format!("{}{}", pitch_classes[pc], octave)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(one_based: u8) -> Result<Self, KeyswitchMapError> {
        if !(MIN_MIDI_CHANNEL..=MAX_MIDI_CHANNEL).contains(&one_based) {
            return Err(KeyswitchMapError::InvalidMidiChannel(one_based));
        }
        Ok(Self(one_based))
    }

    pub fn one_based(self) -> u8 {
        self.0
    }

    pub fn zero_based(self) -> u8 {
        self.0 - 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiCcNumber(u8);

impl MidiCcNumber {
    pub fn new(value: u8) -> Result<Self, KeyswitchMapError> {
        if value > MAX_MIDI_DATA {
            return Err(KeyswitchMapError::InvalidMidiCc(value));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiValue7(u8);

impl MidiValue7 {
    pub fn new(value: u8) -> Result<Self, KeyswitchMapError> {
        if value > MAX_MIDI_DATA {
            return Err(KeyswitchMapError::InvalidMidiValue7(value));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn apply_offset_clamped(self, offset: i8, min_val: u8) -> Self {
        let shifted = i16::from(self.0) + i16::from(offset);
        let clamped = shifted.clamp(i16::from(min_val), i16::from(MAX_MIDI_DATA));
        Self(clamped as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiProgram(u8);

impl MidiProgram {
    pub fn new(value: u8) -> Result<Self, KeyswitchMapError> {
        if value > MAX_MIDI_DATA {
            return Err(KeyswitchMapError::InvalidMidiProgram(value));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NoteRange {
    pub low: MidiNote,
    pub high: MidiNote,
}

impl NoteRange {
    pub fn new(low: MidiNote, high: MidiNote) -> Result<Self, KeyswitchMapError> {
        if low.get() > high.get() {
            return Err(KeyswitchMapError::InvalidNoteRange {
                low: low.get(),
                high: high.get(),
            });
        }
        Ok(Self { low, high })
    }

    pub fn contains(self, note: MidiNote) -> bool {
        note.get() >= self.low.get() && note.get() <= self.high.get()
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.low.get() <= other.high.get() && other.low.get() <= self.high.get()
    }

    pub fn len_semitones(self) -> u8 {
        self.high.get() - self.low.get() + 1
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let low = self.low.get().max(other.low.get());
        let high = self.high.get().min(other.high.get());
        if low <= high {
            Some(Self {
                low: MidiNote(low),
                high: MidiNote(high),
            })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VelocityRange {
    pub low: u8,
    pub high: u8,
}

impl VelocityRange {
    pub fn new(low: u8, high: u8) -> Result<Self, KeyswitchMapError> {
        if low < MIN_VELOCITY_NON_ZERO || high > MAX_MIDI_DATA || low > high {
            return Err(KeyswitchMapError::InvalidVelocityRange { low, high });
        }
        Ok(Self { low, high })
    }

    pub fn full() -> Self {
        Self {
            low: MIN_VELOCITY_NON_ZERO,
            high: MAX_MIDI_DATA,
        }
    }

    pub fn contains(self, velocity: u8) -> bool {
        velocity >= self.low && velocity <= self.high
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.low <= other.high && other.low <= self.high
    }

    pub fn midpoint(self) -> MidiValue7 {
        MidiValue7(self.low + (self.high - self.low) / 2)
    }
}

fn validate_identifier(field: &str, raw: &str) -> Result<String, KeyswitchMapError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(KeyswitchMapError::InvalidIdentifier {
            field: field.to_string(),
            reason: "不能为空".to_string(),
        });
    }
    if trimmed.len() > 64 {
        return Err(KeyswitchMapError::InvalidIdentifier {
            field: field.to_string(),
            reason: "长度不能超过 64 字节".to_string(),
        });
    }
    for ch in trimmed.chars() {
        let allowed = ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '.';
        if !allowed {
            return Err(KeyswitchMapError::InvalidIdentifier {
                field: field.to_string(),
                reason: format!("包含非法字符「{ch}」，仅允许 ASCII 字母、数字及 _ - ."),
            });
        }
    }
    Ok(trimmed.to_string())
}

fn validate_display_name(
    field: &str,
    raw: &str,
    max_chars: usize,
) -> Result<String, KeyswitchMapError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(KeyswitchMapError::InvalidName {
            field: field.to_string(),
            reason: "不能为空".to_string(),
        });
    }
    if trimmed.chars().count() > max_chars {
        return Err(KeyswitchMapError::InvalidName {
            field: field.to_string(),
            reason: format!("字符数超出上限 {max_chars}"),
        });
    }
    Ok(trimmed.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArticulationId(String);

impl ArticulationId {
    pub fn new(raw: &str) -> Result<Self, KeyswitchMapError> {
        Ok(Self(validate_identifier("articulation_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(String);

impl GroupId {
    pub fn new(raw: &str) -> Result<Self, KeyswitchMapError> {
        Ok(Self(validate_identifier("group_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArticulationCategory {
    Sustain,
    Legato,
    Staccato,
    Spiccato,
    Pizzicato,
    Tremolo,
    Trill,
    Harmonics,
    Sordino,
    Accent,
    Crescendo,
    Diminuendo,
    Effects,
    Custom,
}

impl ArticulationCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sustain => "长音延续",
            Self::Legato => "连奏",
            Self::Staccato => "断奏",
            Self::Spiccato => "跳弓",
            Self::Pizzicato => "拨弦",
            Self::Tremolo => "震音",
            Self::Trill => "颤音",
            Self::Harmonics => "泛音",
            Self::Sordino => "弱音器",
            Self::Accent => "重音",
            Self::Crescendo => "渐强",
            Self::Diminuendo => "渐弱",
            Self::Effects => "音效",
            Self::Custom => "自定义",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlaybackBehavior {
    Latching,
    Momentary,
    AttributePerNote,
    DirectionSticky,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyswitchHoldMode {
    Latch,
    Hold,
    Toggle,
    Retrigger,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriggerAction {
    KeyswitchNote {
        note: MidiNote,
        velocity: MidiValue7,
        pre_roll_ticks: u32,
        duration_ticks: u32,
        hold_mode: KeyswitchHoldMode,
    },
    KeyswitchVelocityRange {
        note: MidiNote,
        velocity_range: VelocityRange,
        pre_roll_ticks: u32,
    },
    ControlChange {
        controller: MidiCcNumber,
        value: MidiValue7,
        channel_override: Option<MidiChannel>,
    },
    ControlChangeRange {
        controller: MidiCcNumber,
        min_value: MidiValue7,
        max_value: MidiValue7,
    },
    ProgramChange {
        bank_msb: Option<MidiValue7>,
        bank_lsb: Option<MidiValue7>,
        program: MidiProgram,
    },
    ChannelSwitch {
        target_channel: MidiChannel,
    },
    Composite {
        steps: Vec<TriggerAction>,
    },
}

impl TriggerAction {
    pub fn validate(&self) -> Result<(), KeyswitchMapError> {
        match self {
            Self::ControlChangeRange {
                min_value,
                max_value,
                ..
            } => {
                if min_value.get() > max_value.get() {
                    return Err(KeyswitchMapError::MapValidationFailed(format!(
                        "CC 范围下限 {} 大于上限 {}",
                        min_value.get(),
                        max_value.get()
                    )));
                }
                Ok(())
            }
            Self::Composite { steps } => {
                if steps.is_empty() {
                    return Err(KeyswitchMapError::InvalidCompositeAction(
                        "复合动作步骤列表不能为空".to_string(),
                    ));
                }
                if steps.len() > MAX_COMPOSITE_STEPS {
                    return Err(KeyswitchMapError::InvalidCompositeAction(format!(
                        "复合动作步骤数量超出上限 {MAX_COMPOSITE_STEPS}"
                    )));
                }
                for step in steps {
                    if matches!(step, Self::Composite { .. }) {
                        return Err(KeyswitchMapError::InvalidCompositeAction(
                            "禁止嵌套复合触发动作".to_string(),
                        ));
                    }
                    step.validate()?;
                }
                Ok(())
            }
            Self::KeyswitchNote { .. }
            | Self::KeyswitchVelocityRange { .. }
            | Self::ControlChange { .. }
            | Self::ProgramChange { .. }
            | Self::ChannelSwitch { .. } => Ok(()),
        }
    }

    pub fn flatten_into(&self, out: &mut Vec<TriggerAction>) {
        match self {
            Self::Composite { steps } => {
                for step in steps {
                    step.flatten_into(out);
                }
            }
            other => out.push(other.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RemoteTrigger {
    RemoteNote {
        note: MidiNote,
        velocity_range: VelocityRange,
    },
    RemoteCc {
        controller: MidiCcNumber,
        value: MidiValue7,
    },
    RemoteProgram {
        program: MidiProgram,
    },
    RemoteNone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticulationSlot {
    pub id: ArticulationId,
    pub name: String,
    pub short_label: String,
    pub category: ArticulationCategory,
    pub group_id: Option<GroupId>,
    pub playback_behavior: PlaybackBehavior,
    pub priority: u16,
    pub symbol_code: String,
    pub pre_roll_ticks: u32,
    pub release_delay_ticks: u32,
    pub transpose_semitones: i8,
    pub velocity_offset: i8,
    pub expression_cc: Option<MidiCcNumber>,
    pub dynamics_cc: Option<MidiCcNumber>,
    pub actions: Vec<TriggerAction>,
    pub remote: RemoteTrigger,
    pub tags: BTreeSet<String>,
}

impl ArticulationSlot {
    pub fn validate(&self) -> Result<(), KeyswitchMapError> {
        validate_display_name("slot.name", &self.name, MAX_NAME_CHARS)?;
        validate_display_name("slot.short_label", &self.short_label, MAX_SHORT_LABEL_CHARS)?;
        if self.actions.is_empty() {
            return Err(KeyswitchMapError::EmptyTriggerActions(
                self.id.as_str().to_string(),
            ));
        }
        if !(-48..=48).contains(&self.transpose_semitones) {
            return Err(KeyswitchMapError::InvalidTranspose(
                self.transpose_semitones,
            ));
        }
        for action in &self.actions {
            action.validate()?;
        }
        Ok(())
    }

    pub fn flattened_actions(&self) -> Vec<TriggerAction> {
        let mut flat = Vec::new();
        for action in &self.actions {
            action.flatten_into(&mut flat);
        }
        flat
    }

    pub fn keyswitch_notes(&self) -> BTreeSet<MidiNote> {
        let mut notes = BTreeSet::new();
        for action in self.flattened_actions() {
            match action {
                TriggerAction::KeyswitchNote { note, .. }
                | TriggerAction::KeyswitchVelocityRange { note, .. } => {
                    notes.insert(note);
                }
                TriggerAction::ControlChange { .. }
                | TriggerAction::ControlChangeRange { .. }
                | TriggerAction::ProgramChange { .. }
                | TriggerAction::ChannelSwitch { .. }
                | TriggerAction::Composite { .. } => {}
            }
        }
        notes
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticulationGroup {
    pub id: GroupId,
    pub name: String,
    pub default_slot: Option<ArticulationId>,
    pub mutually_exclusive: bool,
    pub fallback_to_default: bool,
}

impl ArticulationGroup {
    pub fn validate(&self) -> Result<(), KeyswitchMapError> {
        validate_display_name("group.name", &self.name, MAX_NAME_CHARS)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictResolutionPolicy {
    RejectOnOverlap,
    PreferHigherPriority,
    PreferLatestSlot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChasePolicy {
    pub chase_keyswitches: bool,
    pub chase_controllers: bool,
    pub reset_on_stop: bool,
    pub reset_to_default_on_seek: bool,
    pub send_pre_roll_before_note: bool,
    pub min_gap_ticks_between_switches: u32,
}

impl Default for ChasePolicy {
    fn default() -> Self {
        Self {
            chase_keyswitches: true,
            chase_controllers: true,
            reset_on_stop: true,
            reset_to_default_on_seek: true,
            send_pre_roll_before_note: true,
            min_gap_ticks_between_switches: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyswitchArticulationMap {
    pub map_id: String,
    pub name: String,
    pub library_vendor: String,
    pub instrument_family: String,
    pub schema_version: u32,
    pub base_channel: MidiChannel,
    pub playable_range: NoteRange,
    pub keyswitch_zone: Option<NoteRange>,
    pub conflict_policy: ConflictResolutionPolicy,
    pub chase_policy: ChasePolicy,
    pub default_articulation: Option<ArticulationId>,
    pub groups: BTreeMap<GroupId, ArticulationGroup>,
    pub slots: BTreeMap<ArticulationId, ArticulationSlot>,
}

impl KeyswitchArticulationMap {
    pub fn new(
        map_id: &str,
        name: &str,
        library_vendor: &str,
        instrument_family: &str,
        schema_version: u32,
        base_channel: MidiChannel,
        playable_range: NoteRange,
        keyswitch_zone: Option<NoteRange>,
    ) -> Result<Self, KeyswitchMapError> {
        let valid_id = validate_identifier("map_id", map_id)?;
        let valid_name = validate_display_name("map.name", name, MAX_NAME_CHARS)?;
        let valid_vendor =
            validate_display_name("map.library_vendor", library_vendor, MAX_NAME_CHARS)?;
        let valid_family =
            validate_display_name("map.instrument_family", instrument_family, MAX_NAME_CHARS)?;
        if schema_version == 0 {
            return Err(KeyswitchMapError::InvalidSchemaVersion(schema_version));
        }
        if let Some(zone) = keyswitch_zone
            && zone.overlaps(playable_range)
        {
            return Err(KeyswitchMapError::InvalidKeyswitchZone {
                zone_low: zone.low.get(),
                zone_high: zone.high.get(),
                playable_low: playable_range.low.get(),
                playable_high: playable_range.high.get(),
            });
        }
        Ok(Self {
            map_id: valid_id,
            name: valid_name,
            library_vendor: valid_vendor,
            instrument_family: valid_family,
            schema_version,
            base_channel,
            playable_range,
            keyswitch_zone,
            conflict_policy: ConflictResolutionPolicy::RejectOnOverlap,
            chase_policy: ChasePolicy::default(),
            default_articulation: None,
            groups: BTreeMap::new(),
            slots: BTreeMap::new(),
        })
    }

    pub fn register_group(&mut self, group: ArticulationGroup) -> Result<(), KeyswitchMapError> {
        group.validate()?;
        if self.groups.contains_key(&group.id) {
            return Err(KeyswitchMapError::DuplicateGroupId(
                group.id.as_str().to_string(),
            ));
        }
        self.groups.insert(group.id.clone(), group);
        Ok(())
    }

    pub fn register_slot(&mut self, slot: ArticulationSlot) -> Result<(), KeyswitchMapError> {
        slot.validate()?;
        if self.slots.contains_key(&slot.id) {
            return Err(KeyswitchMapError::DuplicateArticulationId(
                slot.id.as_str().to_string(),
            ));
        }
        if let Some(group_id) = &slot.group_id
            && !self.groups.contains_key(group_id)
        {
            return Err(KeyswitchMapError::MissingGroupId(
                group_id.as_str().to_string(),
            ));
        }
        for note in slot.keyswitch_notes() {
            if self.playable_range.contains(note) {
                return Err(KeyswitchMapError::KeyswitchOverlapsPlayableRange {
                    slot_id: slot.id.as_str().to_string(),
                    note: note.get(),
                });
            }
            if let Some(zone) = self.keyswitch_zone
                && !zone.contains(note)
            {
                return Err(KeyswitchMapError::SlotOutOfKeyswitchZone {
                    slot_id: slot.id.as_str().to_string(),
                    note: note.get(),
                });
            }
        }
        self.slots.insert(slot.id.clone(), slot);
        Ok(())
    }

    pub fn remove_slot(
        &mut self,
        id: &ArticulationId,
    ) -> Result<ArticulationSlot, KeyswitchMapError> {
        let removed = self
            .slots
            .remove(id)
            .ok_or_else(|| KeyswitchMapError::MissingArticulationId(id.as_str().to_string()))?;
        if self.default_articulation.as_ref() == Some(id) {
            self.default_articulation = None;
        }
        for group in self.groups.values_mut() {
            if group.default_slot.as_ref() == Some(id) {
                group.default_slot = None;
            }
        }
        Ok(removed)
    }

    pub fn set_default_articulation(
        &mut self,
        id: &ArticulationId,
    ) -> Result<(), KeyswitchMapError> {
        if !self.slots.contains_key(id) {
            return Err(KeyswitchMapError::MissingArticulationId(
                id.as_str().to_string(),
            ));
        }
        self.default_articulation = Some(id.clone());
        Ok(())
    }

    pub fn set_group_default(
        &mut self,
        group_id: &GroupId,
        slot_id: &ArticulationId,
    ) -> Result<(), KeyswitchMapError> {
        let slot = self.slots.get(slot_id).ok_or_else(|| {
            KeyswitchMapError::MissingArticulationId(slot_id.as_str().to_string())
        })?;
        if slot.group_id.as_ref() != Some(group_id) {
            return Err(KeyswitchMapError::InvalidGroupDefault {
                group_id: group_id.as_str().to_string(),
                slot_id: slot_id.as_str().to_string(),
            });
        }
        let group = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| KeyswitchMapError::MissingGroupId(group_id.as_str().to_string()))?;
        group.default_slot = Some(slot_id.clone());
        Ok(())
    }

    pub fn validate(&self) -> Result<(), KeyswitchMapError> {
        validate_identifier("map_id", &self.map_id)?;
        validate_display_name("map.name", &self.name, MAX_NAME_CHARS)?;
        validate_display_name("map.library_vendor", &self.library_vendor, MAX_NAME_CHARS)?;
        validate_display_name(
            "map.instrument_family",
            &self.instrument_family,
            MAX_NAME_CHARS,
        )?;
        if self.schema_version == 0 {
            return Err(KeyswitchMapError::InvalidSchemaVersion(self.schema_version));
        }
        if let Some(zone) = self.keyswitch_zone
            && zone.overlaps(self.playable_range)
        {
            return Err(KeyswitchMapError::InvalidKeyswitchZone {
                zone_low: zone.low.get(),
                zone_high: zone.high.get(),
                playable_low: self.playable_range.low.get(),
                playable_high: self.playable_range.high.get(),
            });
        }
        if self.slots.is_empty() {
            return Err(KeyswitchMapError::EmptyArticulationMap);
        }
        if let Some(default_id) = &self.default_articulation
            && !self.slots.contains_key(default_id)
        {
            return Err(KeyswitchMapError::InvalidMapDefault(
                default_id.as_str().to_string(),
            ));
        }
        for group in self.groups.values() {
            group.validate()?;
            if let Some(default_slot) = &group.default_slot {
                match self.slots.get(default_slot) {
                    Some(slot) if slot.group_id.as_ref() == Some(&group.id) => {}
                    _ => {
                        return Err(KeyswitchMapError::InvalidGroupDefault {
                            group_id: group.id.as_str().to_string(),
                            slot_id: default_slot.as_str().to_string(),
                        });
                    }
                }
            }
        }
        for slot in self.slots.values() {
            slot.validate()?;
            if let Some(gid) = &slot.group_id
                && !self.groups.contains_key(gid)
            {
                return Err(KeyswitchMapError::MissingGroupId(gid.as_str().to_string()));
            }
            for note in slot.keyswitch_notes() {
                if self.playable_range.contains(note) {
                    return Err(KeyswitchMapError::KeyswitchOverlapsPlayableRange {
                        slot_id: slot.id.as_str().to_string(),
                        note: note.get(),
                    });
                }
                if let Some(zone) = self.keyswitch_zone
                    && !zone.contains(note)
                {
                    return Err(KeyswitchMapError::SlotOutOfKeyswitchZone {
                        slot_id: slot.id.as_str().to_string(),
                        note: note.get(),
                    });
                }
            }
        }

        if self.conflict_policy == ConflictResolutionPolicy::RejectOnOverlap {
            self.check_trigger_conflicts()?;
            self.check_remote_conflicts()?;
        }
        Ok(())
    }

    fn check_trigger_conflicts(&self) -> Result<(), KeyswitchMapError> {
        let slots: Vec<&ArticulationSlot> = self.slots.values().collect();
        for i in 0..slots.len() {
            let a = slots[i];
            let a_actions = a.flattened_actions();
            for b in slots.iter().skip(i + 1) {
                if let (Some(ga), Some(gb)) = (&a.group_id, &b.group_id)
                    && ga != gb
                {
                    continue;
                }
                let b_actions = b.flattened_actions();
                for aa in &a_actions {
                    for ba in &b_actions {
                        if let Some(detail) = actions_conflict(aa, ba) {
                            return Err(KeyswitchMapError::KeyswitchTriggerConflict {
                                first_slot: a.id.as_str().to_string(),
                                second_slot: b.id.as_str().to_string(),
                                detail,
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn check_remote_conflicts(&self) -> Result<(), KeyswitchMapError> {
        let slots: Vec<&ArticulationSlot> = self.slots.values().collect();
        for i in 0..slots.len() {
            let a = slots[i];
            for b in slots.iter().skip(i + 1) {
                if let Some(detail) = remotes_conflict(&a.remote, &b.remote) {
                    return Err(KeyswitchMapError::RemoteTriggerConflict {
                        first_slot: a.id.as_str().to_string(),
                        second_slot: b.id.as_str().to_string(),
                        detail,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn find_by_category(&self, category: ArticulationCategory) -> Vec<&ArticulationSlot> {
        self.slots
            .values()
            .filter(|slot| slot.category == category)
            .collect()
    }

    pub fn find_by_tag(&self, tag: &str) -> Vec<&ArticulationSlot> {
        let normalized = tag.trim();
        self.slots
            .values()
            .filter(|slot| slot.tags.contains(normalized))
            .collect()
    }

    pub fn slots_in_group(&self, group_id: &GroupId) -> Vec<&ArticulationSlot> {
        self.slots
            .values()
            .filter(|slot| slot.group_id.as_ref() == Some(group_id))
            .collect()
    }

    pub fn lookup_by_remote_note(&self, note: MidiNote, velocity: u8) -> Option<&ArticulationSlot> {
        let mut best: Option<&ArticulationSlot> = None;
        for slot in self.slots.values() {
            if let RemoteTrigger::RemoteNote {
                note: target,
                velocity_range,
            } = &slot.remote
                && *target == note
                && velocity_range.contains(velocity)
            {
                best = select_preferred_slot(best, slot, self.conflict_policy);
            }
        }
        best
    }

    pub fn lookup_by_remote_cc(
        &self,
        controller: MidiCcNumber,
        value: MidiValue7,
    ) -> Option<&ArticulationSlot> {
        let mut best: Option<&ArticulationSlot> = None;
        for slot in self.slots.values() {
            if let RemoteTrigger::RemoteCc {
                controller: target_cc,
                value: target_val,
            } = &slot.remote
                && *target_cc == controller
                && *target_val == value
            {
                best = select_preferred_slot(best, slot, self.conflict_policy);
            }
        }
        best
    }

    pub fn lookup_by_remote_program(&self, program: MidiProgram) -> Option<&ArticulationSlot> {
        let mut best: Option<&ArticulationSlot> = None;
        for slot in self.slots.values() {
            if let RemoteTrigger::RemoteProgram { program: target } = &slot.remote
                && *target == program
            {
                best = select_preferred_slot(best, slot, self.conflict_policy);
            }
        }
        best
    }

    pub fn compile_sequence(
        &self,
        requests: &[MusicalNoteRequest],
    ) -> Result<Vec<ResolvedMidiEvent>, KeyswitchMapError> {
        self.validate()?;
        let mut events = Vec::new();
        let mut last_tick: u64 = 0;
        let mut active_by_group: BTreeMap<String, ArticulationId> = BTreeMap::new();
        let mut active_channel = self.base_channel;

        for (idx, req) in requests.iter().enumerate() {
            if req.duration_ticks == 0 {
                return Err(KeyswitchMapError::InvalidDurationTick {
                    note_id: req.note_id,
                });
            }
            if idx > 0 && req.start_tick < last_tick {
                return Err(KeyswitchMapError::NoteOrderingViolation {
                    prev_tick: last_tick,
                    current_tick: req.start_tick,
                });
            }
            last_tick = req.start_tick;

            let target_slot_id = match &req.articulation_id {
                Some(id) => Some(id),
                None => self.default_articulation.as_ref(),
            };

            let mut note_channel = req.channel;
            let mut transpose_semitones: i8 = 0;
            let mut velocity_offset: i8 = 0;

            if let Some(slot_id) = target_slot_id {
                let slot = self.slots.get(slot_id).ok_or_else(|| {
                    KeyswitchMapError::MissingArticulationId(slot_id.as_str().to_string())
                })?;
                transpose_semitones = slot.transpose_semitones;
                velocity_offset = slot.velocity_offset;

                let group_key = match &slot.group_id {
                    Some(gid) => gid.as_str().to_string(),
                    None => "__global__".to_string(),
                };
                let already_active = active_by_group.get(&group_key) == Some(&slot.id);
                let must_emit = match slot.playback_behavior {
                    PlaybackBehavior::Latching | PlaybackBehavior::DirectionSticky => {
                        !already_active
                    }
                    PlaybackBehavior::Momentary | PlaybackBehavior::AttributePerNote => true,
                };

                if must_emit {
                    let mut order_seq: u16 = 0;
                    for action in slot.flattened_actions() {
                        match action {
                            TriggerAction::KeyswitchNote {
                                note,
                                velocity,
                                pre_roll_ticks,
                                duration_ticks,
                                hold_mode,
                            } => {
                                let eff_pre = if self.chase_policy.send_pre_roll_before_note {
                                    pre_roll_ticks.max(slot.pre_roll_ticks)
                                } else {
                                    0
                                };
                                let trigger_tick =
                                    req.start_tick.saturating_sub(u64::from(eff_pre));
                                events.push(ResolvedMidiEvent {
                                    tick: trigger_tick,
                                    order: order_seq,
                                    channel: active_channel,
                                    kind: ResolvedMidiEventKind::KeyswitchNoteOn { note, velocity },
                                    source_articulation: Some(slot.id.clone()),
                                });
                                order_seq = order_seq.saturating_add(1);

                                let off_tick = match hold_mode {
                                    KeyswitchHoldMode::Hold => req
                                        .start_tick
                                        .saturating_add(req.duration_ticks)
                                        .saturating_add(u64::from(slot.release_delay_ticks)),
                                    KeyswitchHoldMode::Latch
                                    | KeyswitchHoldMode::Toggle
                                    | KeyswitchHoldMode::Retrigger => {
                                        let dur = if duration_ticks == 0 {
                                            10
                                        } else {
                                            duration_ticks
                                        };
                                        trigger_tick.saturating_add(u64::from(dur))
                                    }
                                };
                                events.push(ResolvedMidiEvent {
                                    tick: off_tick,
                                    order: 900,
                                    channel: active_channel,
                                    kind: ResolvedMidiEventKind::KeyswitchNoteOff { note },
                                    source_articulation: Some(slot.id.clone()),
                                });
                            }
                            TriggerAction::KeyswitchVelocityRange {
                                note,
                                velocity_range,
                                pre_roll_ticks,
                            } => {
                                let eff_pre = if self.chase_policy.send_pre_roll_before_note {
                                    pre_roll_ticks.max(slot.pre_roll_ticks)
                                } else {
                                    0
                                };
                                let trigger_tick =
                                    req.start_tick.saturating_sub(u64::from(eff_pre));
                                let vel = velocity_range.midpoint();
                                events.push(ResolvedMidiEvent {
                                    tick: trigger_tick,
                                    order: order_seq,
                                    channel: active_channel,
                                    kind: ResolvedMidiEventKind::KeyswitchNoteOn {
                                        note,
                                        velocity: vel,
                                    },
                                    source_articulation: Some(slot.id.clone()),
                                });
                                order_seq = order_seq.saturating_add(1);
                                events.push(ResolvedMidiEvent {
                                    tick: trigger_tick.saturating_add(10),
                                    order: 900,
                                    channel: active_channel,
                                    kind: ResolvedMidiEventKind::KeyswitchNoteOff { note },
                                    source_articulation: Some(slot.id.clone()),
                                });
                            }
                            TriggerAction::ControlChange {
                                controller,
                                value,
                                channel_override,
                            } => {
                                let ch = match channel_override {
                                    Some(c) => c,
                                    None => active_channel,
                                };
                                let trigger_tick = req
                                    .start_tick
                                    .saturating_sub(u64::from(slot.pre_roll_ticks));
                                events.push(ResolvedMidiEvent {
                                    tick: trigger_tick,
                                    order: order_seq,
                                    channel: ch,
                                    kind: ResolvedMidiEventKind::ControlChange {
                                        controller,
                                        value,
                                    },
                                    source_articulation: Some(slot.id.clone()),
                                });
                                order_seq = order_seq.saturating_add(1);
                            }
                            TriggerAction::ControlChangeRange {
                                controller,
                                min_value,
                                max_value,
                            } => {
                                let mid = min_value.get() + (max_value.get() - min_value.get()) / 2;
                                let trigger_tick = req
                                    .start_tick
                                    .saturating_sub(u64::from(slot.pre_roll_ticks));
                                events.push(ResolvedMidiEvent {
                                    tick: trigger_tick,
                                    order: order_seq,
                                    channel: active_channel,
                                    kind: ResolvedMidiEventKind::ControlChange {
                                        controller,
                                        value: MidiValue7(mid),
                                    },
                                    source_articulation: Some(slot.id.clone()),
                                });
                                order_seq = order_seq.saturating_add(1);
                            }
                            TriggerAction::ProgramChange {
                                bank_msb,
                                bank_lsb,
                                program,
                            } => {
                                let trigger_tick = req
                                    .start_tick
                                    .saturating_sub(u64::from(slot.pre_roll_ticks));
                                if let Some(msb) = bank_msb {
                                    events.push(ResolvedMidiEvent {
                                        tick: trigger_tick,
                                        order: order_seq,
                                        channel: active_channel,
                                        kind: ResolvedMidiEventKind::ControlChange {
                                            controller: MidiCcNumber(0),
                                            value: msb,
                                        },
                                        source_articulation: Some(slot.id.clone()),
                                    });
                                    order_seq = order_seq.saturating_add(1);
                                }
                                if let Some(lsb) = bank_lsb {
                                    events.push(ResolvedMidiEvent {
                                        tick: trigger_tick,
                                        order: order_seq,
                                        channel: active_channel,
                                        kind: ResolvedMidiEventKind::ControlChange {
                                            controller: MidiCcNumber(32),
                                            value: lsb,
                                        },
                                        source_articulation: Some(slot.id.clone()),
                                    });
                                    order_seq = order_seq.saturating_add(1);
                                }
                                events.push(ResolvedMidiEvent {
                                    tick: trigger_tick,
                                    order: order_seq,
                                    channel: active_channel,
                                    kind: ResolvedMidiEventKind::ProgramChange { program },
                                    source_articulation: Some(slot.id.clone()),
                                });
                                order_seq = order_seq.saturating_add(1);
                            }
                            TriggerAction::ChannelSwitch { target_channel } => {
                                active_channel = target_channel;
                                note_channel = target_channel;
                                events.push(ResolvedMidiEvent {
                                    tick: req.start_tick,
                                    order: order_seq,
                                    channel: target_channel,
                                    kind: ResolvedMidiEventKind::ChannelRouteChange {
                                        target_channel,
                                    },
                                    source_articulation: Some(slot.id.clone()),
                                });
                                order_seq = order_seq.saturating_add(1);
                            }
                            TriggerAction::Composite { .. } => {}
                        }
                    }

                    if matches!(
                        slot.playback_behavior,
                        PlaybackBehavior::Latching | PlaybackBehavior::DirectionSticky
                    ) {
                        active_by_group.insert(group_key, slot.id.clone());
                    }
                }
            }

            let out_note = req.note.transpose_clamped(transpose_semitones);
            let out_vel = req
                .velocity
                .apply_offset_clamped(velocity_offset, MIN_VELOCITY_NON_ZERO);
            events.push(ResolvedMidiEvent {
                tick: req.start_tick,
                order: 500,
                channel: note_channel,
                kind: ResolvedMidiEventKind::PlayNoteOn {
                    note_id: req.note_id,
                    note: out_note,
                    velocity: out_vel,
                },
                source_articulation: target_slot_id.cloned(),
            });
            events.push(ResolvedMidiEvent {
                tick: req.start_tick.saturating_add(req.duration_ticks),
                order: 400,
                channel: note_channel,
                kind: ResolvedMidiEventKind::PlayNoteOff {
                    note_id: req.note_id,
                    note: out_note,
                },
                source_articulation: target_slot_id.cloned(),
            });
        }

        events.sort_by_key(|ev| (ev.tick, ev.order, ev.channel.one_based()));
        Ok(events)
    }

    pub fn compute_chase_state(
        &self,
        seek_tick: u64,
        requests: &[MusicalNoteRequest],
    ) -> Result<BTreeMap<String, ArticulationId>, KeyswitchMapError> {
        let mut active: BTreeMap<String, ArticulationId> = BTreeMap::new();
        if self.chase_policy.reset_to_default_on_seek {
            if let Some(def_id) = &self.default_articulation
                && let Some(slot) = self.slots.get(def_id)
            {
                let key = match &slot.group_id {
                    Some(gid) => gid.as_str().to_string(),
                    None => "__global__".to_string(),
                };
                active.insert(key, def_id.clone());
            }
            for group in self.groups.values() {
                if let Some(def_id) = &group.default_slot {
                    active.insert(group.id.as_str().to_string(), def_id.clone());
                }
            }
        }
        if !self.chase_policy.chase_keyswitches && !self.chase_policy.chase_controllers {
            return Ok(active);
        }
        for req in requests {
            if req.start_tick > seek_tick {
                continue;
            }
            if let Some(slot_id) = &req.articulation_id {
                let slot = self.slots.get(slot_id).ok_or_else(|| {
                    KeyswitchMapError::MissingArticulationId(slot_id.as_str().to_string())
                })?;
                if matches!(
                    slot.playback_behavior,
                    PlaybackBehavior::Latching | PlaybackBehavior::DirectionSticky
                ) {
                    let key = match &slot.group_id {
                        Some(gid) => gid.as_str().to_string(),
                        None => "__global__".to_string(),
                    };
                    active.insert(key, slot.id.clone());
                }
            }
        }
        Ok(active)
    }

    pub fn audit(&self) -> MapAuditReport {
        let mut findings = Vec::new();
        let mut keyswitch_count: usize = 0;
        let mut cc_action_count: usize = 0;
        let mut pc_action_count: usize = 0;
        let mut conflict_count: usize = 0;

        if self.slots.is_empty() {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "MAP_EMPTY".to_string(),
                message_zh: "映射表未定义任何演奏法槽位".to_string(),
                related_slot: None,
            });
        }

        if let Some(zone) = self.keyswitch_zone
            && zone.overlaps(self.playable_range)
        {
            findings.push(AuditFinding {
                severity: AuditSeverity::Error,
                code: "ZONE_OVERLAP".to_string(),
                message_zh: "键位切换区与可演奏音域存在重叠".to_string(),
                related_slot: None,
            });
        }

        for slot in self.slots.values() {
            if slot.actions.is_empty() {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Error,
                    code: "SLOT_NO_ACTIONS".to_string(),
                    message_zh: format!("槽位「{}」未配置任何触发动作", slot.id.as_str()),
                    related_slot: Some(slot.id.clone()),
                });
            }
            for action in slot.flattened_actions() {
                match action {
                    TriggerAction::KeyswitchNote { note, .. }
                    | TriggerAction::KeyswitchVelocityRange { note, .. } => {
                        keyswitch_count += 1;
                        if self.playable_range.contains(note) {
                            conflict_count += 1;
                            findings.push(AuditFinding {
                                severity: AuditSeverity::Error,
                                code: "KS_PLAYABLE_COLLISION".to_string(),
                                message_zh: format!(
                                    "槽位「{}」的键位切换音符 {} 落入可演奏音域",
                                    slot.id.as_str(),
                                    note.format_name()
                                ),
                                related_slot: Some(slot.id.clone()),
                            });
                        }
                    }
                    TriggerAction::ControlChange { .. }
                    | TriggerAction::ControlChangeRange { .. } => {
                        cc_action_count += 1;
                    }
                    TriggerAction::ProgramChange { .. } => {
                        pc_action_count += 1;
                    }
                    TriggerAction::ChannelSwitch { .. } | TriggerAction::Composite { .. } => {}
                }
            }
            if matches!(slot.remote, RemoteTrigger::RemoteNone) {
                findings.push(AuditFinding {
                    severity: AuditSeverity::Info,
                    code: "REMOTE_UNBOUND".to_string(),
                    message_zh: format!("槽位「{}」尚未绑定遥控触发条件", slot.id.as_str()),
                    related_slot: Some(slot.id.clone()),
                });
            }
        }

        let slots: Vec<&ArticulationSlot> = self.slots.values().collect();
        for i in 0..slots.len() {
            let a = slots[i];
            let a_actions = a.flattened_actions();
            for b in slots.iter().skip(i + 1) {
                if let (Some(ga), Some(gb)) = (&a.group_id, &b.group_id)
                    && ga != gb
                {
                    continue;
                }
                let b_actions = b.flattened_actions();
                for aa in &a_actions {
                    for ba in &b_actions {
                        if let Some(detail) = actions_conflict(aa, ba) {
                            conflict_count += 1;
                            findings.push(AuditFinding {
                                severity: AuditSeverity::Error,
                                code: "TRIGGER_CONFLICT".to_string(),
                                message_zh: format!(
                                    "槽位「{}」与「{}」存在触发冲突：{detail}",
                                    a.id.as_str(),
                                    b.id.as_str()
                                ),
                                related_slot: Some(a.id.clone()),
                            });
                        }
                    }
                }
            }
        }

        let fp = self.fingerprint_u64();
        MapAuditReport {
            findings,
            total_slots: self.slots.len(),
            total_groups: self.groups.len(),
            keyswitch_count,
            cc_action_count,
            pc_action_count,
            conflict_count,
            fingerprint_hex: format!("{fp:016x}"),
        }
    }

    pub fn diff(&self, other: &Self) -> MapDiff {
        let mut added_slots = BTreeSet::new();
        let mut removed_slots = BTreeSet::new();
        let mut modified_slots = BTreeSet::new();
        let mut added_groups = BTreeSet::new();
        let mut removed_groups = BTreeSet::new();
        let mut metadata_changed = Vec::new();

        if self.name != other.name {
            metadata_changed.push("名称".to_string());
        }
        if self.library_vendor != other.library_vendor {
            metadata_changed.push("音源厂商".to_string());
        }
        if self.instrument_family != other.instrument_family {
            metadata_changed.push("乐器族".to_string());
        }
        if self.schema_version != other.schema_version {
            metadata_changed.push("规范版本".to_string());
        }
        if self.base_channel != other.base_channel {
            metadata_changed.push("基础通道".to_string());
        }
        if self.playable_range != other.playable_range {
            metadata_changed.push("可演奏音域".to_string());
        }
        if self.keyswitch_zone != other.keyswitch_zone {
            metadata_changed.push("键位切换区".to_string());
        }
        if self.default_articulation != other.default_articulation {
            metadata_changed.push("默认演奏法".to_string());
        }

        for id in other.groups.keys() {
            if !self.groups.contains_key(id) {
                added_groups.insert(id.clone());
            }
        }
        for id in self.groups.keys() {
            if !other.groups.contains_key(id) {
                removed_groups.insert(id.clone());
            }
        }
        for (id, slot) in &other.slots {
            match self.slots.get(id) {
                None => {
                    added_slots.insert(id.clone());
                }
                Some(prev) => {
                    if prev != slot {
                        modified_slots.insert(id.clone());
                    }
                }
            }
        }
        for id in self.slots.keys() {
            if !other.slots.contains_key(id) {
                removed_slots.insert(id.clone());
            }
        }

        MapDiff {
            added_slots,
            removed_slots,
            modified_slots,
            added_groups,
            removed_groups,
            metadata_changed,
        }
    }

    pub fn fingerprint_u64(&self) -> u64 {
        let mut h = FnvHasher::new();
        h.write_str(&self.map_id);
        h.write_str(&self.name);
        h.write_str(&self.library_vendor);
        h.write_str(&self.instrument_family);
        h.write_u32(self.schema_version);
        h.write_u8(self.base_channel.one_based());
        h.write_u8(self.playable_range.low.get());
        h.write_u8(self.playable_range.high.get());
        match self.keyswitch_zone {
            Some(z) => {
                h.write_u8(1);
                h.write_u8(z.low.get());
                h.write_u8(z.high.get());
            }
            None => h.write_u8(0),
        }
        h.write_u8(self.conflict_policy as u8);
        h.write_bool(self.chase_policy.chase_keyswitches);
        h.write_bool(self.chase_policy.chase_controllers);
        h.write_bool(self.chase_policy.reset_on_stop);
        h.write_bool(self.chase_policy.reset_to_default_on_seek);
        h.write_bool(self.chase_policy.send_pre_roll_before_note);
        h.write_u32(self.chase_policy.min_gap_ticks_between_switches);
        match &self.default_articulation {
            Some(id) => {
                h.write_u8(1);
                h.write_str(id.as_str());
            }
            None => h.write_u8(0),
        }
        h.write_u64(self.groups.len() as u64);
        for (gid, group) in &self.groups {
            h.write_str(gid.as_str());
            h.write_str(&group.name);
            h.write_bool(group.mutually_exclusive);
            h.write_bool(group.fallback_to_default);
            match &group.default_slot {
                Some(id) => {
                    h.write_u8(1);
                    h.write_str(id.as_str());
                }
                None => h.write_u8(0),
            }
        }
        h.write_u64(self.slots.len() as u64);
        for (sid, slot) in &self.slots {
            h.write_str(sid.as_str());
            h.write_str(&slot.name);
            h.write_str(&slot.short_label);
            h.write_u8(slot.category as u8);
            match &slot.group_id {
                Some(g) => {
                    h.write_u8(1);
                    h.write_str(g.as_str());
                }
                None => h.write_u8(0),
            }
            h.write_u8(slot.playback_behavior as u8);
            h.write_u16(slot.priority);
            h.write_str(&slot.symbol_code);
            h.write_u32(slot.pre_roll_ticks);
            h.write_u32(slot.release_delay_ticks);
            h.write_u8(slot.transpose_semitones as u8);
            h.write_u8(slot.velocity_offset as u8);
            h.write_u64(slot.actions.len() as u64);
            for action in &slot.actions {
                hash_action(&mut h, action);
            }
            hash_remote(&mut h, &slot.remote);
            h.write_u64(slot.tags.len() as u64);
            for tag in &slot.tags {
                h.write_str(tag);
            }
        }
        h.finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicalNoteRequest {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub note: MidiNote,
    pub velocity: MidiValue7,
    pub channel: MidiChannel,
    pub articulation_id: Option<ArticulationId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedMidiEventKind {
    KeyswitchNoteOn {
        note: MidiNote,
        velocity: MidiValue7,
    },
    KeyswitchNoteOff {
        note: MidiNote,
    },
    ControlChange {
        controller: MidiCcNumber,
        value: MidiValue7,
    },
    ProgramChange {
        program: MidiProgram,
    },
    ChannelRouteChange {
        target_channel: MidiChannel,
    },
    PlayNoteOn {
        note_id: u64,
        note: MidiNote,
        velocity: MidiValue7,
    },
    PlayNoteOff {
        note_id: u64,
        note: MidiNote,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMidiEvent {
    pub tick: u64,
    pub order: u16,
    pub channel: MidiChannel,
    pub kind: ResolvedMidiEventKind,
    pub source_articulation: Option<ArticulationId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub severity: AuditSeverity,
    pub code: String,
    pub message_zh: String,
    pub related_slot: Option<ArticulationId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapAuditReport {
    pub findings: Vec<AuditFinding>,
    pub total_slots: usize,
    pub total_groups: usize,
    pub keyswitch_count: usize,
    pub cc_action_count: usize,
    pub pc_action_count: usize,
    pub conflict_count: usize,
    pub fingerprint_hex: String,
}

impl MapAuditReport {
    pub fn has_errors(&self) -> bool {
        self.findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapDiff {
    pub added_slots: BTreeSet<ArticulationId>,
    pub removed_slots: BTreeSet<ArticulationId>,
    pub modified_slots: BTreeSet<ArticulationId>,
    pub added_groups: BTreeSet<GroupId>,
    pub removed_groups: BTreeSet<GroupId>,
    pub metadata_changed: Vec<String>,
}

impl MapDiff {
    pub fn is_empty(&self) -> bool {
        self.added_slots.is_empty()
            && self.removed_slots.is_empty()
            && self.modified_slots.is_empty()
            && self.added_groups.is_empty()
            && self.removed_groups.is_empty()
            && self.metadata_changed.is_empty()
    }
}

fn select_preferred_slot<'a>(
    current: Option<&'a ArticulationSlot>,
    candidate: &'a ArticulationSlot,
    policy: ConflictResolutionPolicy,
) -> Option<&'a ArticulationSlot> {
    match current {
        None => Some(candidate),
        Some(prev) => match policy {
            ConflictResolutionPolicy::PreferHigherPriority => {
                if candidate.priority > prev.priority {
                    Some(candidate)
                } else {
                    Some(prev)
                }
            }
            ConflictResolutionPolicy::PreferLatestSlot => Some(candidate),
            ConflictResolutionPolicy::RejectOnOverlap => Some(prev),
        },
    }
}

fn actions_conflict(a: &TriggerAction, b: &TriggerAction) -> Option<String> {
    match (a, b) {
        (
            TriggerAction::KeyswitchNote { note: na, .. },
            TriggerAction::KeyswitchNote { note: nb, .. },
        ) if na == nb => Some(format!("重复使用键位切换音符 {}", na.format_name())),
        (
            TriggerAction::KeyswitchVelocityRange {
                note: na,
                velocity_range: va,
                ..
            },
            TriggerAction::KeyswitchVelocityRange {
                note: nb,
                velocity_range: vb,
                ..
            },
        ) if na == nb && va.overlaps(*vb) => {
            Some(format!("键位 {} 的力度分段区间存在重叠", na.format_name()))
        }
        (
            TriggerAction::KeyswitchNote { note: na, .. },
            TriggerAction::KeyswitchVelocityRange { note: nb, .. },
        )
        | (
            TriggerAction::KeyswitchVelocityRange { note: na, .. },
            TriggerAction::KeyswitchNote { note: nb, .. },
        ) if na == nb => Some(format!(
            "键位 {} 同时被单音与力度分段占用",
            na.format_name()
        )),
        (
            TriggerAction::ControlChange {
                controller: ca,
                value: va,
                channel_override: cha,
            },
            TriggerAction::ControlChange {
                controller: cb,
                value: vb,
                channel_override: chb,
            },
        ) if ca == cb && va == vb && cha == chb => {
            Some(format!("重复使用 CC{}={}", ca.get(), va.get()))
        }
        (
            TriggerAction::ProgramChange {
                bank_msb: ma,
                bank_lsb: la,
                program: pa,
            },
            TriggerAction::ProgramChange {
                bank_msb: mb,
                bank_lsb: lb,
                program: pb,
            },
        ) if ma == mb && la == lb && pa == pb => Some(format!("重复使用音色切换 PC{}", pa.get())),
        _ => None,
    }
}

fn remotes_conflict(a: &RemoteTrigger, b: &RemoteTrigger) -> Option<String> {
    match (a, b) {
        (
            RemoteTrigger::RemoteNote {
                note: na,
                velocity_range: va,
            },
            RemoteTrigger::RemoteNote {
                note: nb,
                velocity_range: vb,
            },
        ) if na == nb && va.overlaps(*vb) => {
            Some(format!("遥控音符 {} 力度区间重叠", na.format_name()))
        }
        (
            RemoteTrigger::RemoteCc {
                controller: ca,
                value: va,
            },
            RemoteTrigger::RemoteCc {
                controller: cb,
                value: vb,
            },
        ) if ca == cb && va == vb => Some(format!("遥控 CC{}={} 重复", ca.get(), va.get())),
        (
            RemoteTrigger::RemoteProgram { program: pa },
            RemoteTrigger::RemoteProgram { program: pb },
        ) if pa == pb => Some(format!("遥控音色 PC{} 重复", pa.get())),
        _ => None,
    }
}

struct FnvHasher {
    state: u64,
}

impl FnvHasher {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_u8(&mut self, byte: u8) {
        self.state ^= u64::from(byte);
        self.state = self.state.wrapping_mul(FNV_PRIME);
    }

    fn write_bool(&mut self, value: bool) {
        self.write_u8(u8::from(value));
    }

    fn write_u16(&mut self, value: u16) {
        for b in value.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_u32(&mut self, value: u32) {
        for b in value.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_u64(&mut self, value: u64) {
        for b in value.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        for b in s.as_bytes() {
            self.write_u8(*b);
        }
    }

    fn finish(self) -> u64 {
        self.state
    }
}

fn hash_action(h: &mut FnvHasher, action: &TriggerAction) {
    match action {
        TriggerAction::KeyswitchNote {
            note,
            velocity,
            pre_roll_ticks,
            duration_ticks,
            hold_mode,
        } => {
            h.write_u8(1);
            h.write_u8(note.get());
            h.write_u8(velocity.get());
            h.write_u32(*pre_roll_ticks);
            h.write_u32(*duration_ticks);
            h.write_u8(*hold_mode as u8);
        }
        TriggerAction::KeyswitchVelocityRange {
            note,
            velocity_range,
            pre_roll_ticks,
        } => {
            h.write_u8(2);
            h.write_u8(note.get());
            h.write_u8(velocity_range.low);
            h.write_u8(velocity_range.high);
            h.write_u32(*pre_roll_ticks);
        }
        TriggerAction::ControlChange {
            controller,
            value,
            channel_override,
        } => {
            h.write_u8(3);
            h.write_u8(controller.get());
            h.write_u8(value.get());
            match channel_override {
                Some(ch) => {
                    h.write_u8(1);
                    h.write_u8(ch.one_based());
                }
                None => h.write_u8(0),
            }
        }
        TriggerAction::ControlChangeRange {
            controller,
            min_value,
            max_value,
        } => {
            h.write_u8(4);
            h.write_u8(controller.get());
            h.write_u8(min_value.get());
            h.write_u8(max_value.get());
        }
        TriggerAction::ProgramChange {
            bank_msb,
            bank_lsb,
            program,
        } => {
            h.write_u8(5);
            match bank_msb {
                Some(v) => {
                    h.write_u8(1);
                    h.write_u8(v.get());
                }
                None => h.write_u8(0),
            }
            match bank_lsb {
                Some(v) => {
                    h.write_u8(1);
                    h.write_u8(v.get());
                }
                None => h.write_u8(0),
            }
            h.write_u8(program.get());
        }
        TriggerAction::ChannelSwitch { target_channel } => {
            h.write_u8(6);
            h.write_u8(target_channel.one_based());
        }
        TriggerAction::Composite { steps } => {
            h.write_u8(7);
            h.write_u64(steps.len() as u64);
            for step in steps {
                hash_action(h, step);
            }
        }
    }
}

fn hash_remote(h: &mut FnvHasher, remote: &RemoteTrigger) {
    match remote {
        RemoteTrigger::RemoteNote {
            note,
            velocity_range,
        } => {
            h.write_u8(1);
            h.write_u8(note.get());
            h.write_u8(velocity_range.low);
            h.write_u8(velocity_range.high);
        }
        RemoteTrigger::RemoteCc { controller, value } => {
            h.write_u8(2);
            h.write_u8(controller.get());
            h.write_u8(value.get());
        }
        RemoteTrigger::RemoteProgram { program } => {
            h.write_u8(3);
            h.write_u8(program.get());
        }
        RemoteTrigger::RemoteNone => h.write_u8(0),
    }
}

pub fn preset_orchestral_strings_map() -> Result<KeyswitchArticulationMap, KeyswitchMapError> {
    let mut map = KeyswitchArticulationMap::new(
        "preset.orchestral.strings",
        "管弦乐弦乐组键位切换映射",
        "UnboundFactory",
        "Strings",
        1,
        MidiChannel::new(1)?,
        NoteRange::new(MidiNote::new(40)?, MidiNote::new(103)?)?,
        Some(NoteRange::new(MidiNote::new(12)?, MidiNote::new(35)?)?),
    )?;

    let main_group = GroupId::new("bowing_mode")?;
    map.register_group(ArticulationGroup {
        id: main_group.clone(),
        name: "运弓演奏法".to_string(),
        default_slot: None,
        mutually_exclusive: true,
        fallback_to_default: true,
    })?;

    let specs = [
        (
            "sustain",
            "长音延续",
            "SUS",
            ArticulationCategory::Sustain,
            12u8,
            100u16,
            12u8,
            PlaybackBehavior::Latching,
            KeyswitchHoldMode::Latch,
        ),
        (
            "legato",
            "连奏",
            "LEG",
            ArticulationCategory::Legato,
            13u8,
            110u16,
            13u8,
            PlaybackBehavior::Latching,
            KeyswitchHoldMode::Latch,
        ),
        (
            "staccato",
            "断奏",
            "STAC",
            ArticulationCategory::Staccato,
            14u8,
            95u16,
            14u8,
            PlaybackBehavior::Latching,
            KeyswitchHoldMode::Latch,
        ),
        (
            "spiccato",
            "跳弓",
            "SPIC",
            ArticulationCategory::Spiccato,
            15u8,
            90u16,
            15u8,
            PlaybackBehavior::Latching,
            KeyswitchHoldMode::Latch,
        ),
        (
            "pizzicato",
            "拨弦",
            "PIZZ",
            ArticulationCategory::Pizzicato,
            16u8,
            85u16,
            16u8,
            PlaybackBehavior::Latching,
            KeyswitchHoldMode::Latch,
        ),
        (
            "tremolo",
            "震音",
            "TREM",
            ArticulationCategory::Tremolo,
            17u8,
            80u16,
            17u8,
            PlaybackBehavior::Momentary,
            KeyswitchHoldMode::Hold,
        ),
        (
            "harmonics",
            "泛音",
            "HARM",
            ArticulationCategory::Harmonics,
            18u8,
            75u16,
            18u8,
            PlaybackBehavior::Latching,
            KeyswitchHoldMode::Latch,
        ),
    ];

    for (id_s, name, short, category, ks_note, priority, remote_note, behavior, hold_mode) in specs
    {
        let mut tags = BTreeSet::new();
        tags.insert("strings".to_string());
        tags.insert(id_s.to_string());
        map.register_slot(ArticulationSlot {
            id: ArticulationId::new(id_s)?,
            name: name.to_string(),
            short_label: short.to_string(),
            category,
            group_id: Some(main_group.clone()),
            playback_behavior: behavior,
            priority,
            symbol_code: short.to_string(),
            pre_roll_ticks: 12,
            release_delay_ticks: 6,
            transpose_semitones: 0,
            velocity_offset: 0,
            expression_cc: Some(MidiCcNumber::new(11)?),
            dynamics_cc: Some(MidiCcNumber::new(1)?),
            actions: vec![TriggerAction::KeyswitchNote {
                note: MidiNote::new(ks_note)?,
                velocity: MidiValue7::new(100)?,
                pre_roll_ticks: 12,
                duration_ticks: 16,
                hold_mode,
            }],
            remote: RemoteTrigger::RemoteNote {
                note: MidiNote::new(remote_note)?,
                velocity_range: VelocityRange::full(),
            },
            tags,
        })?;
    }

    let sus_id = ArticulationId::new("sustain")?;
    map.set_default_articulation(&sus_id)?;
    map.set_group_default(&main_group, &sus_id)?;
    map.validate()?;
    Ok(map)
}

pub fn preset_solo_brass_map() -> Result<KeyswitchArticulationMap, KeyswitchMapError> {
    let mut map = KeyswitchArticulationMap::new(
        "preset.solo.brass",
        "独奏铜管键位切换映射",
        "UnboundFactory",
        "Brass",
        1,
        MidiChannel::new(2)?,
        NoteRange::new(MidiNote::new(48)?, MidiNote::new(96)?)?,
        Some(NoteRange::new(MidiNote::new(24)?, MidiNote::new(35)?)?),
    )?;

    let main_group = GroupId::new("brass_technique")?;
    map.register_group(ArticulationGroup {
        id: main_group.clone(),
        name: "铜管演奏技法".to_string(),
        default_slot: None,
        mutually_exclusive: true,
        fallback_to_default: true,
    })?;

    let specs = [
        (
            "sustain",
            "长音",
            "SUS",
            ArticulationCategory::Sustain,
            24u8,
            0u8,
        ),
        (
            "legato",
            "连奏",
            "LEG",
            ArticulationCategory::Legato,
            25u8,
            1u8,
        ),
        (
            "staccato",
            "断奏",
            "STAC",
            ArticulationCategory::Staccato,
            26u8,
            2u8,
        ),
        (
            "accent",
            "重音",
            "ACC",
            ArticulationCategory::Accent,
            27u8,
            3u8,
        ),
        (
            "sordino",
            "弱音器",
            "MUTE",
            ArticulationCategory::Sordino,
            28u8,
            4u8,
        ),
        (
            "trill",
            "颤音",
            "TR",
            ArticulationCategory::Trill,
            29u8,
            5u8,
        ),
    ];

    for (id_s, name, short, category, ks_note, cc_val) in specs {
        let mut tags = BTreeSet::new();
        tags.insert("brass".to_string());
        map.register_slot(ArticulationSlot {
            id: ArticulationId::new(id_s)?,
            name: name.to_string(),
            short_label: short.to_string(),
            category,
            group_id: Some(main_group.clone()),
            playback_behavior: PlaybackBehavior::Latching,
            priority: 100,
            symbol_code: short.to_string(),
            pre_roll_ticks: 8,
            release_delay_ticks: 4,
            transpose_semitones: 0,
            velocity_offset: 0,
            expression_cc: Some(MidiCcNumber::new(11)?),
            dynamics_cc: Some(MidiCcNumber::new(1)?),
            actions: vec![TriggerAction::Composite {
                steps: vec![
                    TriggerAction::KeyswitchNote {
                        note: MidiNote::new(ks_note)?,
                        velocity: MidiValue7::new(110)?,
                        pre_roll_ticks: 8,
                        duration_ticks: 12,
                        hold_mode: KeyswitchHoldMode::Latch,
                    },
                    TriggerAction::ControlChange {
                        controller: MidiCcNumber::new(32)?,
                        value: MidiValue7::new(cc_val)?,
                        channel_override: None,
                    },
                ],
            }],
            remote: RemoteTrigger::RemoteCc {
                controller: MidiCcNumber::new(58)?,
                value: MidiValue7::new(cc_val)?,
            },
            tags,
        })?;
    }

    let sus_id = ArticulationId::new("sustain")?;
    map.set_default_articulation(&sus_id)?;
    map.set_group_default(&main_group, &sus_id)?;
    map.validate()?;
    Ok(map)
}

pub fn preset_acoustic_guitar_map() -> Result<KeyswitchArticulationMap, KeyswitchMapError> {
    let mut map = KeyswitchArticulationMap::new(
        "preset.acoustic.guitar",
        "木吉他演奏法映射",
        "UnboundFactory",
        "Guitar",
        1,
        MidiChannel::new(3)?,
        NoteRange::new(MidiNote::new(40)?, MidiNote::new(88)?)?,
        Some(NoteRange::new(MidiNote::new(12)?, MidiNote::new(23)?)?),
    )?;

    let main_group = GroupId::new("guitar_mode")?;
    map.register_group(ArticulationGroup {
        id: main_group.clone(),
        name: "吉他演奏模式".to_string(),
        default_slot: None,
        mutually_exclusive: true,
        fallback_to_default: true,
    })?;

    let specs = [
        (
            "open_sustain",
            "开放长音",
            "OPEN",
            ArticulationCategory::Sustain,
            12u8,
            0u8,
        ),
        (
            "palm_mute",
            "闷音断奏",
            "PM",
            ArticulationCategory::Staccato,
            13u8,
            1u8,
        ),
        (
            "harmonics",
            "自然泛音",
            "HARM",
            ArticulationCategory::Harmonics,
            14u8,
            2u8,
        ),
        (
            "slide_fx",
            "滑音音效",
            "SLD",
            ArticulationCategory::Effects,
            15u8,
            3u8,
        ),
    ];

    for (id_s, name, short, category, ks_note, prog) in specs {
        let mut tags = BTreeSet::new();
        tags.insert("guitar".to_string());
        map.register_slot(ArticulationSlot {
            id: ArticulationId::new(id_s)?,
            name: name.to_string(),
            short_label: short.to_string(),
            category,
            group_id: Some(main_group.clone()),
            playback_behavior: PlaybackBehavior::Latching,
            priority: 100,
            symbol_code: short.to_string(),
            pre_roll_ticks: 6,
            release_delay_ticks: 0,
            transpose_semitones: 0,
            velocity_offset: 0,
            expression_cc: Some(MidiCcNumber::new(11)?),
            dynamics_cc: None,
            actions: vec![TriggerAction::KeyswitchNote {
                note: MidiNote::new(ks_note)?,
                velocity: MidiValue7::new(100)?,
                pre_roll_ticks: 6,
                duration_ticks: 10,
                hold_mode: KeyswitchHoldMode::Latch,
            }],
            remote: RemoteTrigger::RemoteProgram {
                program: MidiProgram::new(prog)?,
            },
            tags,
        })?;
    }

    let open_id = ArticulationId::new("open_sustain")?;
    map.set_default_articulation(&open_id)?;
    map.set_group_default(&main_group, &open_id)?;
    map.validate()?;
    Ok(map)
}

#[cfg(test)]
mod tests;
