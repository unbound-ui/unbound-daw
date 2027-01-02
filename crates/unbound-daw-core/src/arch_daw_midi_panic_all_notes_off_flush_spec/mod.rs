use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiPanicError {
    InvalidChannel {
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    InvalidController {
        controller: u8,
    },
    InvalidDataValue {
        value: u8,
    },
    InvalidPitchBend {
        value: u16,
    },
    EmptyPortId,
    DuplicatePort {
        port: String,
    },
    PortNotFound {
        port: String,
    },
    InvalidPolicy {
        reason: String,
    },
    InvalidMpeZone {
        reason: String,
    },
    FlushBudgetExceeded {
        port: String,
        required: usize,
        limit: usize,
    },
    ActiveNoteUnderflow {
        port: String,
        channel: u8,
        note: u8,
    },
    ChannelNotClean {
        port: String,
        channel: u8,
        active_notes: usize,
    },
    InvalidTimestampOrder {
        previous_us: u64,
        current_us: u64,
    },
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
}

impl MidiPanicError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidChannel { channel } => {
                format!("无效的 MIDI 通道编号：{channel}，有效范围为 0 到 15")
            }
            Self::InvalidNote { note } => {
                format!("无效的 MIDI 音符号：{note}，有效范围为 0 到 127")
            }
            Self::InvalidController { controller } => {
                format!("无效的 MIDI 控制器编号：{controller}，有效范围为 0 到 127")
            }
            Self::InvalidDataValue { value } => {
                format!("无效的 MIDI 数据值：{value}，有效范围为 0 到 127")
            }
            Self::InvalidPitchBend { value } => {
                format!("无效的弯音值：{value}，有效范围为 0 到 16383")
            }
            Self::EmptyPortId => "MIDI 端口标识不能为空".to_string(),
            Self::DuplicatePort { port } => format!("MIDI 端口已存在：{port}"),
            Self::PortNotFound { port } => format!("未找到目标 MIDI 端口：{port}"),
            Self::InvalidPolicy { reason } => format!("止音策略配置无效：{reason}"),
            Self::InvalidMpeZone { reason } => format!("MPE 分区配置无效：{reason}"),
            Self::FlushBudgetExceeded {
                port,
                required,
                limit,
            } => {
                format!("端口 {port} 止音报文超出单轮预算：需要 {required} 条，上限 {limit} 条")
            }
            Self::ActiveNoteUnderflow {
                port,
                channel,
                note,
            } => {
                format!("端口 {port} 通道 {channel} 音符 {note} 发生关闭下溢，当前无对应活跃发音")
            }
            Self::ChannelNotClean {
                port,
                channel,
                active_notes,
            } => {
                format!("端口 {port} 通道 {channel} 尚未完全复位，仍残留 {active_notes} 个活跃音符")
            }
            Self::InvalidTimestampOrder {
                previous_us,
                current_us,
            } => {
                format!("时间戳顺序倒退：上一次 {previous_us} 微秒，当前 {current_us} 微秒")
            }
            Self::ChecksumMismatch { expected, actual } => {
                format!("止音报告校验和不匹配：预期 {expected:#018x}，实际 {actual:#018x}")
            }
        }
    }
}

impl fmt::Display for MidiPanicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for MidiPanicError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(channel: u8) -> Result<Self, MidiPanicError> {
        if channel < 16 {
            Ok(Self(channel))
        } else {
            Err(MidiPanicError::InvalidChannel { channel })
        }
    }

    pub fn index(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiNote(u8);

impl MidiNote {
    pub fn new(note: u8) -> Result<Self, MidiPanicError> {
        if note < 128 {
            Ok(Self(note))
        } else {
            Err(MidiPanicError::InvalidNote { note })
        }
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiValue(u8);

impl MidiValue {
    pub fn new(value: u8) -> Result<Self, MidiPanicError> {
        if value < 128 {
            Ok(Self(value))
        } else {
            Err(MidiPanicError::InvalidDataValue { value })
        }
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiPortId(String);

impl MidiPortId {
    pub fn new(id: impl Into<String>) -> Result<Self, MidiPanicError> {
        let raw = id.into();
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(MidiPanicError::EmptyPortId);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for MidiPortId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanicSeverity {
    SoftAllNotesOff,
    StandardChannelReset,
    FullControllerReset,
    HardAllSoundOff,
    EmergencyTransportStop,
}

impl PanicSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SoftAllNotesOff => "柔和全音符关闭",
            Self::StandardChannelReset => "标准通道复位",
            Self::FullControllerReset => "全量控制器复位",
            Self::HardAllSoundOff => "强制全声音关闭",
            Self::EmergencyTransportStop => "紧急走带停止",
        }
    }

    pub fn includes_all_sound_off(self) -> bool {
        matches!(self, Self::HardAllSoundOff | Self::EmergencyTransportStop)
    }

    pub fn includes_controller_reset(self) -> bool {
        matches!(
            self,
            Self::StandardChannelReset
                | Self::FullControllerReset
                | Self::HardAllSoundOff
                | Self::EmergencyTransportStop
        )
    }

    pub fn includes_expression_reset(self) -> bool {
        matches!(
            self,
            Self::FullControllerReset | Self::HardAllSoundOff | Self::EmergencyTransportStop
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanicTriggerSource {
    UserHotkey,
    TransportStop,
    TrackMute,
    AudioDeviceReset,
    PluginCrashRecovery,
    LoopWraparound,
    ExternalCc123,
    SessionClose,
}

impl PanicTriggerSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UserHotkey => "用户快捷键触发",
            Self::TransportStop => "走带停止触发",
            Self::TrackMute => "轨道静音触发",
            Self::AudioDeviceReset => "音频设备重置触发",
            Self::PluginCrashRecovery => "插件崩溃恢复触发",
            Self::LoopWraparound => "循环回绕边界触发",
            Self::ExternalCc123 => "外部 CC123 指令触发",
            Self::SessionClose => "工程会话关闭触发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiMessageKind {
    CcSustainPedal,
    CcSostenutoPedal,
    CcSoftPedal,
    NoteOff,
    CcAllNotesOff,
    CcAllSoundOff,
    CcResetAllControllers,
    PitchBendCenter,
    ChannelPressureZero,
    PolyPressureZero,
    CcModulation,
    CcExpression,
    CcCustom,
}

impl MidiMessageKind {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::CcSustainPedal => 10,
            Self::CcSostenutoPedal => 11,
            Self::CcSoftPedal => 12,
            Self::NoteOff => 20,
            Self::CcAllNotesOff => 30,
            Self::CcAllSoundOff => 40,
            Self::CcResetAllControllers => 50,
            Self::PitchBendCenter => 60,
            Self::ChannelPressureZero => 70,
            Self::PolyPressureZero => 75,
            Self::CcModulation => 80,
            Self::CcExpression => 85,
            Self::CcCustom => 90,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CcSustainPedal => "延音踏板归零(CC64)",
            Self::CcSostenutoPedal => "持续音踏板归零(CC66)",
            Self::CcSoftPedal => "弱音踏板归零(CC67)",
            Self::NoteOff => "显式音符关闭",
            Self::CcAllNotesOff => "全音符关闭(CC123)",
            Self::CcAllSoundOff => "全声音关闭(CC120)",
            Self::CcResetAllControllers => "重置全部控制器(CC121)",
            Self::PitchBendCenter => "弯音归中",
            Self::ChannelPressureZero => "通道触后归零",
            Self::PolyPressureZero => "复音触后归零",
            Self::CcModulation => "调制轮归零(CC1)",
            Self::CcExpression => "表情踏板归满(CC11)",
            Self::CcCustom => "自定义控制器复位",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiFlushPacket {
    pub sequence: u64,
    pub port: MidiPortId,
    pub channel: MidiChannel,
    pub kind: MidiMessageKind,
    pub data1: u8,
    pub data2: u8,
    pub timestamp_us: u64,
    pub priority: u8,
}

impl MidiFlushPacket {
    pub fn encode_raw_bytes(&self) -> [u8; 3] {
        let ch = self.channel.index() & 0x0F;
        match self.kind {
            MidiMessageKind::NoteOff => [0x80 | ch, self.data1 & 0x7F, self.data2 & 0x7F],
            MidiMessageKind::PolyPressureZero => [0xA0 | ch, self.data1 & 0x7F, self.data2 & 0x7F],
            MidiMessageKind::ChannelPressureZero => [0xD0 | ch, self.data1 & 0x7F, 0x00],
            MidiMessageKind::PitchBendCenter => [0xE0 | ch, self.data1 & 0x7F, self.data2 & 0x7F],
            _ => [0xB0 | ch, self.data1 & 0x7F, self.data2 & 0x7F],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveNoteEntry {
    pub voice_count: u32,
    pub max_velocity: u8,
    pub first_onset_us: u64,
    pub sustained_by_pedal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelVoiceState {
    pub active_notes: BTreeMap<u8, ActiveNoteEntry>,
    pub sustain_pedal: u8,
    pub sostenuto_pedal: u8,
    pub soft_pedal: u8,
    pub modulation: u8,
    pub expression: u8,
    pub pitch_bend: u16,
    pub channel_pressure: u8,
    pub poly_pressure: BTreeMap<u8, u8>,
    pub custom_controllers: BTreeMap<u8, u8>,
    pub last_event_us: u64,
}

impl Default for ChannelVoiceState {
    fn default() -> Self {
        Self {
            active_notes: BTreeMap::new(),
            sustain_pedal: 0,
            sostenuto_pedal: 0,
            soft_pedal: 0,
            modulation: 0,
            expression: 127,
            pitch_bend: 8192,
            channel_pressure: 0,
            poly_pressure: BTreeMap::new(),
            custom_controllers: BTreeMap::new(),
            last_event_us: 0,
        }
    }
}

impl ChannelVoiceState {
    pub fn active_note_slots(&self) -> usize {
        self.active_notes.len()
    }

    pub fn total_active_voices(&self) -> u64 {
        let mut total = 0u64;
        for entry in self.active_notes.values() {
            total = total.saturating_add(u64::from(entry.voice_count));
        }
        total
    }

    pub fn has_pedals_active(&self) -> bool {
        self.sustain_pedal > 0 || self.sostenuto_pedal > 0 || self.soft_pedal > 0
    }

    pub fn is_dirty(&self) -> bool {
        !self.active_notes.is_empty()
            || self.has_pedals_active()
            || self.modulation > 0
            || self.expression != 127
            || self.pitch_bend != 8192
            || self.channel_pressure > 0
            || !self.poly_pressure.is_empty()
            || !self.custom_controllers.is_empty()
    }

    pub fn reset_clean(&mut self, now_us: u64) {
        self.active_notes.clear();
        self.sustain_pedal = 0;
        self.sostenuto_pedal = 0;
        self.soft_pedal = 0;
        self.modulation = 0;
        self.expression = 127;
        self.pitch_bend = 8192;
        self.channel_pressure = 0;
        self.poly_pressure.clear();
        self.custom_controllers.clear();
        if now_us >= self.last_event_us {
            self.last_event_us = now_us;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneSpec {
    pub master_channel: MidiChannel,
    pub member_channels: BTreeSet<u8>,
}

impl MpeZoneSpec {
    pub fn lower_zone(member_count: u8) -> Result<Self, MidiPanicError> {
        if member_count == 0 || member_count > 15 {
            return Err(MidiPanicError::InvalidMpeZone {
                reason: format!("下分区成员通道数必须在 1 到 15 之间，收到 {member_count}"),
            });
        }
        let mut members = BTreeSet::new();
        for ch in 1..=member_count {
            members.insert(ch);
        }
        Ok(Self {
            master_channel: MidiChannel::new(0)?,
            member_channels: members,
        })
    }

    pub fn upper_zone(member_count: u8) -> Result<Self, MidiPanicError> {
        if member_count == 0 || member_count > 15 {
            return Err(MidiPanicError::InvalidMpeZone {
                reason: format!("上分区成员通道数必须在 1 到 15 之间，收到 {member_count}"),
            });
        }
        let mut members = BTreeSet::new();
        let start = 15u8.saturating_sub(member_count);
        for ch in start..15 {
            members.insert(ch);
        }
        Ok(Self {
            master_channel: MidiChannel::new(15)?,
            member_channels: members,
        })
    }

    pub fn validate(&self) -> Result<(), MidiPanicError> {
        if self.member_channels.is_empty() {
            return Err(MidiPanicError::InvalidMpeZone {
                reason: "成员通道集合不能为空".to_string(),
            });
        }
        if self.member_channels.contains(&self.master_channel.index()) {
            return Err(MidiPanicError::InvalidMpeZone {
                reason: "主通道不能同时出现在成员通道集合中".to_string(),
            });
        }
        for &ch in &self.member_channels {
            if ch >= 16 {
                return Err(MidiPanicError::InvalidChannel { channel: ch });
            }
        }
        Ok(())
    }

    pub fn all_channels(&self) -> BTreeSet<u8> {
        let mut result = self.member_channels.clone();
        result.insert(self.master_channel.index());
        result
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanicFlushPolicy {
    pub send_explicit_note_offs: bool,
    pub send_cc123_all_notes_off: bool,
    pub send_cc120_all_sound_off: bool,
    pub send_cc121_reset_controllers: bool,
    pub release_pedals_before_notes: bool,
    pub reset_pitch_bend: bool,
    pub reset_pressure: bool,
    pub reset_mod_and_expression: bool,
    pub flush_only_dirty_channels: bool,
    pub max_packets_per_port: usize,
    pub inter_packet_spacing_us: u64,
    pub max_stuck_note_duration_us: u64,
    pub custom_reset_controllers: BTreeMap<u8, u8>,
}

impl PanicFlushPolicy {
    pub fn soft_notes_off() -> Self {
        Self {
            send_explicit_note_offs: true,
            send_cc123_all_notes_off: true,
            send_cc120_all_sound_off: false,
            send_cc121_reset_controllers: false,
            release_pedals_before_notes: true,
            reset_pitch_bend: false,
            reset_pressure: false,
            reset_mod_and_expression: false,
            flush_only_dirty_channels: true,
            max_packets_per_port: 512,
            inter_packet_spacing_us: 0,
            max_stuck_note_duration_us: 30_000_000,
            custom_reset_controllers: BTreeMap::new(),
        }
    }

    pub fn standard_panic() -> Self {
        Self {
            send_explicit_note_offs: true,
            send_cc123_all_notes_off: true,
            send_cc120_all_sound_off: false,
            send_cc121_reset_controllers: true,
            release_pedals_before_notes: true,
            reset_pitch_bend: true,
            reset_pressure: true,
            reset_mod_and_expression: true,
            flush_only_dirty_channels: true,
            max_packets_per_port: 2048,
            inter_packet_spacing_us: 0,
            max_stuck_note_duration_us: 30_000_000,
            custom_reset_controllers: BTreeMap::new(),
        }
    }

    pub fn hard_emergency_kill() -> Self {
        Self {
            send_explicit_note_offs: true,
            send_cc123_all_notes_off: true,
            send_cc120_all_sound_off: true,
            send_cc121_reset_controllers: true,
            release_pedals_before_notes: true,
            reset_pitch_bend: true,
            reset_pressure: true,
            reset_mod_and_expression: true,
            flush_only_dirty_channels: false,
            max_packets_per_port: 4096,
            inter_packet_spacing_us: 0,
            max_stuck_note_duration_us: 15_000_000,
            custom_reset_controllers: BTreeMap::new(),
        }
    }

    pub fn vintage_synth_safe() -> Self {
        Self {
            send_explicit_note_offs: true,
            send_cc123_all_notes_off: true,
            send_cc120_all_sound_off: false,
            send_cc121_reset_controllers: true,
            release_pedals_before_notes: true,
            reset_pitch_bend: true,
            reset_pressure: true,
            reset_mod_and_expression: true,
            flush_only_dirty_channels: false,
            max_packets_per_port: 4096,
            inter_packet_spacing_us: 320,
            max_stuck_note_duration_us: 20_000_000,
            custom_reset_controllers: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), MidiPanicError> {
        if self.max_packets_per_port == 0 {
            return Err(MidiPanicError::InvalidPolicy {
                reason: "单端口报文预算上限必须大于 0".to_string(),
            });
        }
        if !self.send_explicit_note_offs
            && !self.send_cc123_all_notes_off
            && !self.send_cc120_all_sound_off
        {
            return Err(MidiPanicError::InvalidPolicy {
                reason: "至少需启用显式音符关闭、CC123 或 CC120 之一".to_string(),
            });
        }
        if self.inter_packet_spacing_us > 50_000 {
            return Err(MidiPanicError::InvalidPolicy {
                reason: "报文间隔不得超过 50000 微秒".to_string(),
            });
        }
        for (&cc, &val) in &self.custom_reset_controllers {
            if cc >= 128 {
                return Err(MidiPanicError::InvalidController { controller: cc });
            }
            if val >= 128 {
                return Err(MidiPanicError::InvalidDataValue { value: val });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortChannelBank {
    pub port: MidiPortId,
    pub online: bool,
    pub channels: BTreeMap<u8, ChannelVoiceState>,
    pub mpe_zones: Vec<MpeZoneSpec>,
}

impl PortChannelBank {
    pub fn new(port: MidiPortId) -> Self {
        let mut channels = BTreeMap::new();
        for ch in 0u8..16 {
            channels.insert(ch, ChannelVoiceState::default());
        }
        Self {
            port,
            online: true,
            channels,
            mpe_zones: Vec::new(),
        }
    }

    pub fn dirty_channel_count(&self) -> usize {
        self.channels.values().filter(|s| s.is_dirty()).count()
    }

    pub fn active_note_slot_count(&self) -> usize {
        self.channels.values().map(|s| s.active_note_slots()).sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StuckNoteAlert {
    pub port: MidiPortId,
    pub channel: MidiChannel,
    pub note: MidiNote,
    pub voice_count: u32,
    pub held_duration_us: u64,
    pub sustained_by_pedal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanicFlushReport {
    pub flush_id: u64,
    pub trigger: PanicTriggerSource,
    pub severity: PanicSeverity,
    pub executed_at_us: u64,
    pub ports_flushed: BTreeSet<MidiPortId>,
    pub channels_flushed: usize,
    pub notes_silenced: usize,
    pub voices_silenced: u64,
    pub pedals_released: usize,
    pub controllers_reset: usize,
    pub packets: Vec<MidiFlushPacket>,
    pub checksum_fnv1a64: u64,
    pub dry_run: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanicAuditEntry {
    pub flush_id: u64,
    pub trigger: PanicTriggerSource,
    pub severity: PanicSeverity,
    pub executed_at_us: u64,
    pub packet_count: usize,
    pub notes_silenced: usize,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiPanicEngine {
    ports: BTreeMap<MidiPortId, PortChannelBank>,
    next_flush_id: u64,
    next_sequence: u64,
    last_timestamp_us: u64,
    max_audit_entries: usize,
    audit_log: Vec<PanicAuditEntry>,
}

impl Default for MidiPanicEngine {
    fn default() -> Self {
        Self::new(64)
    }
}

impl MidiPanicEngine {
    pub fn new(max_audit_entries: usize) -> Self {
        Self {
            ports: BTreeMap::new(),
            next_flush_id: 1,
            next_sequence: 1,
            last_timestamp_us: 0,
            max_audit_entries: max_audit_entries.max(1),
            audit_log: Vec::new(),
        }
    }

    pub fn register_port(&mut self, port: MidiPortId) -> Result<(), MidiPanicError> {
        if self.ports.contains_key(&port) {
            return Err(MidiPanicError::DuplicatePort {
                port: port.as_str().to_string(),
            });
        }
        self.ports.insert(port.clone(), PortChannelBank::new(port));
        Ok(())
    }

    pub fn set_port_online(
        &mut self,
        port: &MidiPortId,
        online: bool,
    ) -> Result<(), MidiPanicError> {
        let bank = self
            .ports
            .get_mut(port)
            .ok_or_else(|| MidiPanicError::PortNotFound {
                port: port.as_str().to_string(),
            })?;
        bank.online = online;
        Ok(())
    }

    pub fn attach_mpe_zone(
        &mut self,
        port: &MidiPortId,
        zone: MpeZoneSpec,
    ) -> Result<(), MidiPanicError> {
        zone.validate()?;
        let bank = self
            .ports
            .get_mut(port)
            .ok_or_else(|| MidiPanicError::PortNotFound {
                port: port.as_str().to_string(),
            })?;
        bank.mpe_zones.push(zone);
        Ok(())
    }

    pub fn port_count(&self) -> usize {
        self.ports.len()
    }

    pub fn audit_log(&self) -> &[PanicAuditEntry] {
        &self.audit_log
    }

    pub fn channel_state(
        &self,
        port: &MidiPortId,
        channel: MidiChannel,
    ) -> Result<&ChannelVoiceState, MidiPanicError> {
        let bank = self
            .ports
            .get(port)
            .ok_or_else(|| MidiPanicError::PortNotFound {
                port: port.as_str().to_string(),
            })?;
        bank.channels
            .get(&channel.index())
            .ok_or(MidiPanicError::InvalidChannel {
                channel: channel.index(),
            })
    }

    fn advance_timestamp(&mut self, timestamp_us: u64) -> Result<(), MidiPanicError> {
        if timestamp_us < self.last_timestamp_us {
            return Err(MidiPanicError::InvalidTimestampOrder {
                previous_us: self.last_timestamp_us,
                current_us: timestamp_us,
            });
        }
        self.last_timestamp_us = timestamp_us;
        Ok(())
    }

    pub fn record_note_on(
        &mut self,
        port: &MidiPortId,
        channel: MidiChannel,
        note: MidiNote,
        velocity: MidiValue,
        timestamp_us: u64,
    ) -> Result<(), MidiPanicError> {
        if velocity.value() == 0 {
            return self.record_note_off(port, channel, note, timestamp_us);
        }
        self.advance_timestamp(timestamp_us)?;
        let bank = self
            .ports
            .get_mut(port)
            .ok_or_else(|| MidiPanicError::PortNotFound {
                port: port.as_str().to_string(),
            })?;
        let state =
            bank.channels
                .get_mut(&channel.index())
                .ok_or(MidiPanicError::InvalidChannel {
                    channel: channel.index(),
                })?;
        state.last_event_us = timestamp_us;
        match state.active_notes.get_mut(&note.value()) {
            Some(entry) => {
                entry.voice_count = entry.voice_count.saturating_add(1);
                if velocity.value() > entry.max_velocity {
                    entry.max_velocity = velocity.value();
                }
                entry.sustained_by_pedal = false;
            }
            None => {
                state.active_notes.insert(
                    note.value(),
                    ActiveNoteEntry {
                        voice_count: 1,
                        max_velocity: velocity.value(),
                        first_onset_us: timestamp_us,
                        sustained_by_pedal: false,
                    },
                );
            }
        }
        Ok(())
    }

    pub fn record_note_off(
        &mut self,
        port: &MidiPortId,
        channel: MidiChannel,
        note: MidiNote,
        timestamp_us: u64,
    ) -> Result<(), MidiPanicError> {
        self.advance_timestamp(timestamp_us)?;
        let bank = self
            .ports
            .get_mut(port)
            .ok_or_else(|| MidiPanicError::PortNotFound {
                port: port.as_str().to_string(),
            })?;
        let state =
            bank.channels
                .get_mut(&channel.index())
                .ok_or(MidiPanicError::InvalidChannel {
                    channel: channel.index(),
                })?;
        state.last_event_us = timestamp_us;
        let pedal_held = state.sustain_pedal >= 64 || state.sostenuto_pedal >= 64;
        let Some(entry) = state.active_notes.get_mut(&note.value()) else {
            return Err(MidiPanicError::ActiveNoteUnderflow {
                port: port.as_str().to_string(),
                channel: channel.index(),
                note: note.value(),
            });
        };
        if pedal_held {
            entry.sustained_by_pedal = true;
            return Ok(());
        }
        if entry.voice_count > 1 {
            entry.voice_count -= 1;
        } else {
            state.active_notes.remove(&note.value());
        }
        Ok(())
    }

    pub fn record_cc(
        &mut self,
        port: &MidiPortId,
        channel: MidiChannel,
        controller: u8,
        value: MidiValue,
        timestamp_us: u64,
    ) -> Result<(), MidiPanicError> {
        if controller >= 128 {
            return Err(MidiPanicError::InvalidController { controller });
        }
        self.advance_timestamp(timestamp_us)?;
        let bank = self
            .ports
            .get_mut(port)
            .ok_or_else(|| MidiPanicError::PortNotFound {
                port: port.as_str().to_string(),
            })?;
        let state =
            bank.channels
                .get_mut(&channel.index())
                .ok_or(MidiPanicError::InvalidChannel {
                    channel: channel.index(),
                })?;
        state.last_event_us = timestamp_us;
        let v = value.value();
        match controller {
            1 => state.modulation = v,
            11 => state.expression = v,
            64 => {
                let was_held = state.sustain_pedal >= 64;
                state.sustain_pedal = v;
                if was_held && v < 64 && state.sostenuto_pedal < 64 {
                    state
                        .active_notes
                        .retain(|_, entry| !entry.sustained_by_pedal);
                }
            }
            66 => {
                let was_held = state.sostenuto_pedal >= 64;
                state.sostenuto_pedal = v;
                if was_held && v < 64 && state.sustain_pedal < 64 {
                    state
                        .active_notes
                        .retain(|_, entry| !entry.sustained_by_pedal);
                }
            }
            67 => state.soft_pedal = v,
            120 | 123 => {
                state.active_notes.clear();
            }
            121 => {
                state.sustain_pedal = 0;
                state.sostenuto_pedal = 0;
                state.soft_pedal = 0;
                state.modulation = 0;
                state.expression = 127;
                state.pitch_bend = 8192;
                state.channel_pressure = 0;
                state.poly_pressure.clear();
            }
            other => {
                state.custom_controllers.insert(other, v);
            }
        }
        Ok(())
    }

    pub fn record_pitch_bend(
        &mut self,
        port: &MidiPortId,
        channel: MidiChannel,
        value: u16,
        timestamp_us: u64,
    ) -> Result<(), MidiPanicError> {
        if value > 16383 {
            return Err(MidiPanicError::InvalidPitchBend { value });
        }
        self.advance_timestamp(timestamp_us)?;
        let bank = self
            .ports
            .get_mut(port)
            .ok_or_else(|| MidiPanicError::PortNotFound {
                port: port.as_str().to_string(),
            })?;
        let state =
            bank.channels
                .get_mut(&channel.index())
                .ok_or(MidiPanicError::InvalidChannel {
                    channel: channel.index(),
                })?;
        state.last_event_us = timestamp_us;
        state.pitch_bend = value;
        Ok(())
    }

    pub fn record_channel_pressure(
        &mut self,
        port: &MidiPortId,
        channel: MidiChannel,
        pressure: MidiValue,
        timestamp_us: u64,
    ) -> Result<(), MidiPanicError> {
        self.advance_timestamp(timestamp_us)?;
        let bank = self
            .ports
            .get_mut(port)
            .ok_or_else(|| MidiPanicError::PortNotFound {
                port: port.as_str().to_string(),
            })?;
        let state =
            bank.channels
                .get_mut(&channel.index())
                .ok_or(MidiPanicError::InvalidChannel {
                    channel: channel.index(),
                })?;
        state.last_event_us = timestamp_us;
        state.channel_pressure = pressure.value();
        Ok(())
    }

    pub fn record_poly_pressure(
        &mut self,
        port: &MidiPortId,
        channel: MidiChannel,
        note: MidiNote,
        pressure: MidiValue,
        timestamp_us: u64,
    ) -> Result<(), MidiPanicError> {
        self.advance_timestamp(timestamp_us)?;
        let bank = self
            .ports
            .get_mut(port)
            .ok_or_else(|| MidiPanicError::PortNotFound {
                port: port.as_str().to_string(),
            })?;
        let state =
            bank.channels
                .get_mut(&channel.index())
                .ok_or(MidiPanicError::InvalidChannel {
                    channel: channel.index(),
                })?;
        state.last_event_us = timestamp_us;
        if pressure.value() == 0 {
            state.poly_pressure.remove(&note.value());
        } else {
            state.poly_pressure.insert(note.value(), pressure.value());
        }
        Ok(())
    }

    pub fn detect_stuck_notes(&self, now_us: u64, max_hold_us: u64) -> Vec<StuckNoteAlert> {
        let mut alerts = Vec::new();
        for (port_id, bank) in &self.ports {
            for (&ch_idx, state) in &bank.channels {
                let Ok(channel) = MidiChannel::new(ch_idx) else {
                    continue;
                };
                for (&note_num, entry) in &state.active_notes {
                    let held = now_us.saturating_sub(entry.first_onset_us);
                    if held >= max_hold_us {
                        if let Ok(note) = MidiNote::new(note_num) {
                            alerts.push(StuckNoteAlert {
                                port: port_id.clone(),
                                channel,
                                note,
                                voice_count: entry.voice_count,
                                held_duration_us: held,
                                sustained_by_pedal: entry.sustained_by_pedal,
                            });
                        }
                    }
                }
            }
        }
        alerts
    }

    pub fn verify_all_channels_clean(&self) -> Result<(), MidiPanicError> {
        for (port_id, bank) in &self.ports {
            for (&ch_idx, state) in &bank.channels {
                if state.is_dirty() {
                    return Err(MidiPanicError::ChannelNotClean {
                        port: port_id.as_str().to_string(),
                        channel: ch_idx,
                        active_notes: state.active_note_slots(),
                    });
                }
            }
        }
        Ok(())
    }

    pub fn plan_dry_run_panic(
        &self,
        trigger: PanicTriggerSource,
        severity: PanicSeverity,
        policy: &PanicFlushPolicy,
        target_ports: Option<&BTreeSet<MidiPortId>>,
        now_us: u64,
    ) -> Result<PanicFlushReport, MidiPanicError> {
        self.build_flush_report(trigger, severity, policy, target_ports, now_us, true)
    }

    pub fn execute_panic(
        &mut self,
        trigger: PanicTriggerSource,
        severity: PanicSeverity,
        policy: &PanicFlushPolicy,
        target_ports: Option<&BTreeSet<MidiPortId>>,
        now_us: u64,
    ) -> Result<PanicFlushReport, MidiPanicError> {
        self.advance_timestamp(now_us)?;
        let report =
            self.build_flush_report(trigger, severity, policy, target_ports, now_us, false)?;
        for port_id in &report.ports_flushed {
            if let Some(bank) = self.ports.get_mut(port_id) {
                for state in bank.channels.values_mut() {
                    state.reset_clean(now_us);
                }
            }
        }
        self.next_flush_id = self.next_flush_id.saturating_add(1);
        self.next_sequence = self
            .next_sequence
            .saturating_add(report.packets.len() as u64);
        self.audit_log.push(PanicAuditEntry {
            flush_id: report.flush_id,
            trigger: report.trigger,
            severity: report.severity,
            executed_at_us: report.executed_at_us,
            packet_count: report.packets.len(),
            notes_silenced: report.notes_silenced,
            checksum_fnv1a64: report.checksum_fnv1a64,
        });
        if self.audit_log.len() > self.max_audit_entries {
            let drain_count = self.audit_log.len() - self.max_audit_entries;
            self.audit_log.drain(0..drain_count);
        }
        Ok(report)
    }

    fn build_flush_report(
        &self,
        trigger: PanicTriggerSource,
        severity: PanicSeverity,
        policy: &PanicFlushPolicy,
        target_ports: Option<&BTreeSet<MidiPortId>>,
        now_us: u64,
        dry_run: bool,
    ) -> Result<PanicFlushReport, MidiPanicError> {
        policy.validate()?;
        let mut selected_ports = BTreeSet::new();
        match target_ports {
            Some(targets) => {
                for p in targets {
                    if !self.ports.contains_key(p) {
                        return Err(MidiPanicError::PortNotFound {
                            port: p.as_str().to_string(),
                        });
                    }
                    selected_ports.insert(p.clone());
                }
            }
            None => {
                for p in self.ports.keys() {
                    selected_ports.insert(p.clone());
                }
            }
        }

        let mut packets = Vec::new();
        let mut seq = self.next_sequence;
        let mut channels_flushed = 0usize;
        let mut notes_silenced = 0usize;
        let mut voices_silenced = 0u64;
        let mut pedals_released = 0usize;
        let mut controllers_reset = 0usize;
        let mut current_ts = now_us;

        for port_id in &selected_ports {
            let bank = match self.ports.get(port_id) {
                Some(b) => b,
                None => continue,
            };
            let mut port_packets: Vec<MidiFlushPacket> = Vec::new();
            let mut mpe_channels = BTreeSet::new();
            for zone in &bank.mpe_zones {
                for ch in zone.all_channels() {
                    mpe_channels.insert(ch);
                }
            }

            for (&ch_idx, state) in &bank.channels {
                let is_mpe = mpe_channels.contains(&ch_idx);
                let must_flush = !policy.flush_only_dirty_channels
                    || state.is_dirty()
                    || (is_mpe && severity.includes_all_sound_off());
                if !must_flush {
                    continue;
                }
                let channel = MidiChannel::new(ch_idx)?;
                channels_flushed += 1;
                notes_silenced += state.active_note_slots();
                voices_silenced = voices_silenced.saturating_add(state.total_active_voices());

                let mut channel_packets: Vec<(MidiMessageKind, u8, u8)> = Vec::new();

                if policy.release_pedals_before_notes {
                    if state.sustain_pedal > 0 || !policy.flush_only_dirty_channels {
                        channel_packets.push((MidiMessageKind::CcSustainPedal, 64, 0));
                        if state.sustain_pedal > 0 {
                            pedals_released += 1;
                        }
                    }
                    if state.sostenuto_pedal > 0 || !policy.flush_only_dirty_channels {
                        channel_packets.push((MidiMessageKind::CcSostenutoPedal, 66, 0));
                        if state.sostenuto_pedal > 0 {
                            pedals_released += 1;
                        }
                    }
                    if state.soft_pedal > 0 || !policy.flush_only_dirty_channels {
                        channel_packets.push((MidiMessageKind::CcSoftPedal, 67, 0));
                        if state.soft_pedal > 0 {
                            pedals_released += 1;
                        }
                    }
                }

                if policy.send_explicit_note_offs {
                    for &note_num in state.active_notes.keys() {
                        channel_packets.push((MidiMessageKind::NoteOff, note_num, 0));
                    }
                }

                if policy.send_cc123_all_notes_off {
                    channel_packets.push((MidiMessageKind::CcAllNotesOff, 123, 0));
                }

                if policy.send_cc120_all_sound_off || severity.includes_all_sound_off() {
                    channel_packets.push((MidiMessageKind::CcAllSoundOff, 120, 0));
                }

                if policy.send_cc121_reset_controllers && severity.includes_controller_reset() {
                    channel_packets.push((MidiMessageKind::CcResetAllControllers, 121, 0));
                    controllers_reset += 1;
                }

                if policy.reset_pitch_bend
                    && severity.includes_controller_reset()
                    && (state.pitch_bend != 8192 || !policy.flush_only_dirty_channels)
                {
                    channel_packets.push((MidiMessageKind::PitchBendCenter, 0x00, 0x40));
                    controllers_reset += 1;
                }

                if policy.reset_pressure && severity.includes_controller_reset() {
                    if state.channel_pressure > 0 || !policy.flush_only_dirty_channels {
                        channel_packets.push((MidiMessageKind::ChannelPressureZero, 0, 0));
                        controllers_reset += 1;
                    }
                    for &note_num in state.poly_pressure.keys() {
                        channel_packets.push((MidiMessageKind::PolyPressureZero, note_num, 0));
                        controllers_reset += 1;
                    }
                }

                if policy.reset_mod_and_expression && severity.includes_expression_reset() {
                    if state.modulation > 0 || !policy.flush_only_dirty_channels {
                        channel_packets.push((MidiMessageKind::CcModulation, 1, 0));
                        controllers_reset += 1;
                    }
                    if state.expression != 127 || !policy.flush_only_dirty_channels {
                        channel_packets.push((MidiMessageKind::CcExpression, 11, 127));
                        controllers_reset += 1;
                    }
                }

                for (&cc, &val) in &policy.custom_reset_controllers {
                    channel_packets.push((MidiMessageKind::CcCustom, cc, val));
                    controllers_reset += 1;
                }

                channel_packets.sort_by_key(|(kind, data1, _)| (kind.priority_rank(), *data1));

                for (kind, data1, data2) in channel_packets {
                    let priority = kind.priority_rank();
                    port_packets.push(MidiFlushPacket {
                        sequence: seq,
                        port: port_id.clone(),
                        channel,
                        kind,
                        data1,
                        data2,
                        timestamp_us: current_ts,
                        priority,
                    });
                    seq = seq.saturating_add(1);
                    current_ts = current_ts.saturating_add(policy.inter_packet_spacing_us);
                }
            }

            if port_packets.len() > policy.max_packets_per_port {
                return Err(MidiPanicError::FlushBudgetExceeded {
                    port: port_id.as_str().to_string(),
                    required: port_packets.len(),
                    limit: policy.max_packets_per_port,
                });
            }

            packets.extend(port_packets);
        }

        let checksum_fnv1a64 = compute_packets_checksum_fnv1a64(&packets);
        Ok(PanicFlushReport {
            flush_id: self.next_flush_id,
            trigger,
            severity,
            executed_at_us: now_us,
            ports_flushed: selected_ports,
            channels_flushed,
            notes_silenced,
            voices_silenced,
            pedals_released,
            controllers_reset,
            packets,
            checksum_fnv1a64,
            dry_run,
        })
    }

    pub fn export_manifest_text(&self, report: &PanicFlushReport) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "MIDI紧急止音清单 批次={} 触发={} 级别={} 时间={}微秒 端口数={} 通道数={} 止音数={} 报文数={} 预演={} 校验={:#018x}\n",
            report.flush_id,
            report.trigger.label_zh(),
            report.severity.label_zh(),
            report.executed_at_us,
            report.ports_flushed.len(),
            report.channels_flushed,
            report.notes_silenced,
            report.packets.len(),
            if report.dry_run { "是" } else { "否" },
            report.checksum_fnv1a64
        ));
        for pkt in &report.packets {
            let bytes = pkt.encode_raw_bytes();
            out.push_str(&format!(
                "序号={} 端口={} 通道={} 类型={} 字节=[{:#04x},{:#04x},{:#04x}] 时间={}微秒\n",
                pkt.sequence,
                pkt.port,
                pkt.channel.index(),
                pkt.kind.label_zh(),
                bytes[0],
                bytes[1],
                bytes[2],
                pkt.timestamp_us
            ));
        }
        out
    }
}

pub fn compute_packets_checksum_fnv1a64(packets: &[MidiFlushPacket]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    for pkt in packets {
        let bytes = pkt.encode_raw_bytes();
        for b in pkt.sequence.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(prime);
        }
        for b in pkt.port.as_str().as_bytes() {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(prime);
        }
        for b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(prime);
        }
        for b in pkt.timestamp_us.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(prime);
        }
    }
    hash
}

pub fn verify_report_checksum(report: &PanicFlushReport) -> Result<(), MidiPanicError> {
    let actual = compute_packets_checksum_fnv1a64(&report.packets);
    if actual == report.checksum_fnv1a64 {
        Ok(())
    } else {
        Err(MidiPanicError::ChecksumMismatch {
            expected: report.checksum_fnv1a64,
            actual,
        })
    }
}

#[cfg(test)]
mod tests;
