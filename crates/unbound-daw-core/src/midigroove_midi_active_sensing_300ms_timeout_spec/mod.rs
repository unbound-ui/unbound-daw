use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const MIDI_ACTIVE_SENSING_STATUS: u8 = 0xFE;
const MIDI_SYSTEM_REALTIME_MIN: u8 = 0xF8;
const DEFAULT_TIMEOUT_US: u64 = 300_000;
const MIN_TIMEOUT_US: u64 = 100_000;
const MAX_TIMEOUT_US: u64 = 1_000_000;
const DEFAULT_EXPECTED_INTERVAL_US: u64 = 200_000;
const MAX_MIDI_CHANNELS: u8 = 16;
const MAX_MIDI_NOTE: u8 = 127;
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_SOSTENUTO_PEDAL: u8 = 66;
const CC_ALL_SOUND_OFF: u8 = 120;
const CC_RESET_ALL_CONTROLLERS: u8 = 121;
const CC_ALL_NOTES_OFF: u8 = 123;
const PITCH_BEND_CENTER: u16 = 8_192;
const DEFAULT_AUDIT_CAPACITY: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiveSensingError {
    InvalidTimeout {
        timeout_us: u64,
        min_us: u64,
        max_us: u64,
    },
    InvalidInterval {
        interval_us: u64,
        timeout_us: u64,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    InvalidPortId,
    EmptyPortLabel,
    InvalidAuditCapacity {
        capacity: usize,
    },
    InvalidTimestamp {
        timestamp_us: u64,
        last_timestamp_us: u64,
    },
    PortAlreadyRegistered {
        port_id: u32,
    },
    PortNotFound {
        port_id: u32,
    },
}

impl fmt::Display for ActiveSensingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeout {
                timeout_us,
                min_us,
                max_us,
            } => write!(
                f,
                "超时阈值 {timeout_us} 微秒超出合法范围 [{min_us}..={max_us}]"
            ),
            Self::InvalidInterval {
                interval_us,
                timeout_us,
            } => write!(
                f,
                "预期心跳间隔 {interval_us} 微秒必须大于 0 且小于超时阈值 {timeout_us} 微秒"
            ),
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道 {channel} 超出合法范围 [0..=15]")
            }
            Self::InvalidNote { note } => {
                write!(f, "MIDI 音高 {note} 超出合法范围 [0..=127]")
            }
            Self::InvalidPortId => write!(f, "MIDI 端口标识不能为 0"),
            Self::EmptyPortLabel => write!(f, "MIDI 端口名称不能为空"),
            Self::InvalidAuditCapacity { capacity } => {
                write!(f, "审计日志容量 {capacity} 必须大于 0")
            }
            Self::InvalidTimestamp {
                timestamp_us,
                last_timestamp_us,
            } => write!(
                f,
                "事件时间戳 {timestamp_us} 微秒早于上次记录时间 {last_timestamp_us} 微秒"
            ),
            Self::PortAlreadyRegistered { port_id } => {
                write!(f, "MIDI 端口 {port_id} 已注册")
            }
            Self::PortNotFound { port_id } => {
                write!(f, "未找到 MIDI 端口 {port_id}")
            }
        }
    }
}

impl Error for ActiveSensingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatchdogState {
    Dormant,
    Armed,
    TimedOut,
    Recovered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetMode {
    AllNotesOffOnly,
    StandardPanic,
    HardEmergency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetCommandKind {
    NoteOff { note: u8 },
    ControlChange { controller: u8, value: u8 },
    PitchBendCenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiResetCommand {
    pub port_id: u32,
    pub channel: u8,
    pub kind: ResetCommandKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ActiveNoteKey {
    pub channel: u8,
    pub note: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditEventKind {
    Registered,
    ActiveSensingReceived,
    TimeoutTriggered,
    ResetDispatched,
    Recovered,
    ManualPanic,
    Unregistered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub timestamp_us: u64,
    pub port_id: u32,
    pub kind: AuditEventKind,
    pub active_note_count: usize,
    pub emitted_commands: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeoutCheckReport {
    pub timestamp_us: u64,
    pub timed_out_ports: Vec<u32>,
    pub commands: Vec<MidiResetCommand>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortSnapshot {
    pub port_id: u32,
    pub label: String,
    pub state: WatchdogState,
    pub last_fe_us: Option<u64>,
    pub active_note_count: usize,
    pub sustain_channel_count: usize,
    pub sostenuto_channel_count: usize,
    pub dirty_pitch_bend_count: usize,
    pub fe_count: u64,
    pub timeout_count: u64,
    pub reset_command_count: u64,
    pub max_observed_gap_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogConfig {
    pub timeout_us: u64,
    pub expected_interval_us: u64,
    pub reset_mode: ResetMode,
    pub auto_rearm_on_fe: bool,
    pub emit_sustain_release: bool,
    pub emit_per_note_off: bool,
    pub audit_capacity: usize,
}

impl Default for WatchdogConfig {
    fn default() -> Self {
        Self {
            timeout_us: DEFAULT_TIMEOUT_US,
            expected_interval_us: DEFAULT_EXPECTED_INTERVAL_US,
            reset_mode: ResetMode::StandardPanic,
            auto_rearm_on_fe: true,
            emit_sustain_release: true,
            emit_per_note_off: true,
            audit_capacity: DEFAULT_AUDIT_CAPACITY,
        }
    }
}

impl WatchdogConfig {
    pub fn validate(&self) -> Result<(), ActiveSensingError> {
        if self.timeout_us < MIN_TIMEOUT_US || self.timeout_us > MAX_TIMEOUT_US {
            return Err(ActiveSensingError::InvalidTimeout {
                timeout_us: self.timeout_us,
                min_us: MIN_TIMEOUT_US,
                max_us: MAX_TIMEOUT_US,
            });
        }
        if self.expected_interval_us == 0 || self.expected_interval_us >= self.timeout_us {
            return Err(ActiveSensingError::InvalidInterval {
                interval_us: self.expected_interval_us,
                timeout_us: self.timeout_us,
            });
        }
        if self.audit_capacity == 0 {
            return Err(ActiveSensingError::InvalidAuditCapacity {
                capacity: self.audit_capacity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct PortWatchdog {
    port_id: u32,
    label: String,
    state: WatchdogState,
    last_timestamp_us: Option<u64>,
    last_fe_us: Option<u64>,
    active_notes: BTreeSet<ActiveNoteKey>,
    sustain_down_channels: BTreeSet<u8>,
    sostenuto_down_channels: BTreeSet<u8>,
    dirty_pitch_bend_channels: BTreeSet<u8>,
    fe_count: u64,
    timeout_count: u64,
    reset_command_count: u64,
    max_observed_gap_us: u64,
}

impl PortWatchdog {
    fn new(port_id: u32, label: String) -> Self {
        Self {
            port_id,
            label,
            state: WatchdogState::Dormant,
            last_timestamp_us: None,
            last_fe_us: None,
            active_notes: BTreeSet::new(),
            sustain_down_channels: BTreeSet::new(),
            sostenuto_down_channels: BTreeSet::new(),
            dirty_pitch_bend_channels: BTreeSet::new(),
            fe_count: 0,
            timeout_count: 0,
            reset_command_count: 0,
            max_observed_gap_us: 0,
        }
    }

    fn advance_timestamp(&mut self, timestamp_us: u64) -> Result<(), ActiveSensingError> {
        if let Some(last) = self.last_timestamp_us
            && timestamp_us < last
        {
            return Err(ActiveSensingError::InvalidTimestamp {
                timestamp_us,
                last_timestamp_us: last,
            });
        }
        self.last_timestamp_us = Some(timestamp_us);
        Ok(())
    }

    fn collect_reset_commands(&mut self, config: &WatchdogConfig) -> Vec<MidiResetCommand> {
        let mut commands = Vec::new();
        let mut touched_channels = BTreeSet::new();

        for key in &self.active_notes {
            touched_channels.insert(key.channel);
        }
        for ch in &self.sustain_down_channels {
            touched_channels.insert(*ch);
        }
        for ch in &self.sostenuto_down_channels {
            touched_channels.insert(*ch);
        }
        for ch in &self.dirty_pitch_bend_channels {
            touched_channels.insert(*ch);
        }

        if config.reset_mode == ResetMode::HardEmergency {
            for ch in 0..MAX_MIDI_CHANNELS {
                touched_channels.insert(ch);
            }
        }

        if config.emit_per_note_off && config.reset_mode != ResetMode::AllNotesOffOnly {
            for key in &self.active_notes {
                commands.push(MidiResetCommand {
                    port_id: self.port_id,
                    channel: key.channel,
                    kind: ResetCommandKind::NoteOff { note: key.note },
                });
            }
        }

        for ch in touched_channels {
            if config.emit_sustain_release && config.reset_mode != ResetMode::AllNotesOffOnly {
                if self.sustain_down_channels.contains(&ch)
                    || config.reset_mode == ResetMode::HardEmergency
                {
                    commands.push(MidiResetCommand {
                        port_id: self.port_id,
                        channel: ch,
                        kind: ResetCommandKind::ControlChange {
                            controller: CC_SUSTAIN_PEDAL,
                            value: 0,
                        },
                    });
                }
                if self.sostenuto_down_channels.contains(&ch)
                    || config.reset_mode == ResetMode::HardEmergency
                {
                    commands.push(MidiResetCommand {
                        port_id: self.port_id,
                        channel: ch,
                        kind: ResetCommandKind::ControlChange {
                            controller: CC_SOSTENUTO_PEDAL,
                            value: 0,
                        },
                    });
                }
            }

            if self.dirty_pitch_bend_channels.contains(&ch)
                || config.reset_mode == ResetMode::HardEmergency
            {
                commands.push(MidiResetCommand {
                    port_id: self.port_id,
                    channel: ch,
                    kind: ResetCommandKind::PitchBendCenter,
                });
            }

            commands.push(MidiResetCommand {
                port_id: self.port_id,
                channel: ch,
                kind: ResetCommandKind::ControlChange {
                    controller: CC_ALL_NOTES_OFF,
                    value: 0,
                },
            });

            if config.reset_mode == ResetMode::HardEmergency {
                commands.push(MidiResetCommand {
                    port_id: self.port_id,
                    channel: ch,
                    kind: ResetCommandKind::ControlChange {
                        controller: CC_RESET_ALL_CONTROLLERS,
                        value: 0,
                    },
                });
                commands.push(MidiResetCommand {
                    port_id: self.port_id,
                    channel: ch,
                    kind: ResetCommandKind::ControlChange {
                        controller: CC_ALL_SOUND_OFF,
                        value: 0,
                    },
                });
            }
        }

        self.active_notes.clear();
        self.sustain_down_channels.clear();
        self.sostenuto_down_channels.clear();
        self.dirty_pitch_bend_channels.clear();
        self.reset_command_count = self
            .reset_command_count
            .saturating_add(commands.len() as u64);
        commands
    }

    fn snapshot(&self) -> PortSnapshot {
        PortSnapshot {
            port_id: self.port_id,
            label: self.label.clone(),
            state: self.state,
            last_fe_us: self.last_fe_us,
            active_note_count: self.active_notes.len(),
            sustain_channel_count: self.sustain_down_channels.len(),
            sostenuto_channel_count: self.sostenuto_down_channels.len(),
            dirty_pitch_bend_count: self.dirty_pitch_bend_channels.len(),
            fe_count: self.fe_count,
            timeout_count: self.timeout_count,
            reset_command_count: self.reset_command_count,
            max_observed_gap_us: self.max_observed_gap_us,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActiveSensingWatchdogRegistry {
    config: WatchdogConfig,
    ports: BTreeMap<u32, PortWatchdog>,
    audit_log: VecDeque<AuditEntry>,
    next_audit_seq: u64,
}

impl ActiveSensingWatchdogRegistry {
    pub fn new(config: WatchdogConfig) -> Result<Self, ActiveSensingError> {
        config.validate()?;
        Ok(Self {
            config,
            ports: BTreeMap::new(),
            audit_log: VecDeque::new(),
            next_audit_seq: 1,
        })
    }

    pub fn config(&self) -> &WatchdogConfig {
        &self.config
    }

    pub fn register_port(
        &mut self,
        port_id: u32,
        label: impl Into<String>,
    ) -> Result<(), ActiveSensingError> {
        if port_id == 0 {
            return Err(ActiveSensingError::InvalidPortId);
        }
        let label_text = label.into();
        if label_text.trim().is_empty() {
            return Err(ActiveSensingError::EmptyPortLabel);
        }
        if self.ports.contains_key(&port_id) {
            return Err(ActiveSensingError::PortAlreadyRegistered { port_id });
        }
        self.ports
            .insert(port_id, PortWatchdog::new(port_id, label_text));
        self.push_audit(0, port_id, AuditEventKind::Registered, 0, 0);
        Ok(())
    }

    pub fn unregister_port(
        &mut self,
        port_id: u32,
        now_us: u64,
    ) -> Result<PortSnapshot, ActiveSensingError> {
        let port = self
            .ports
            .remove(&port_id)
            .ok_or(ActiveSensingError::PortNotFound { port_id })?;
        let snap = port.snapshot();
        self.push_audit(
            now_us,
            port_id,
            AuditEventKind::Unregistered,
            snap.active_note_count,
            0,
        );
        Ok(snap)
    }

    pub fn ingest_raw_status(
        &mut self,
        port_id: u32,
        status_byte: u8,
        timestamp_us: u64,
    ) -> Result<bool, ActiveSensingError> {
        if !is_active_sensing_byte(status_byte) {
            return Ok(false);
        }
        let auto_rearm = self.config.auto_rearm_on_fe;
        let (event_kind, active_count) = {
            let port = self
                .ports
                .get_mut(&port_id)
                .ok_or(ActiveSensingError::PortNotFound { port_id })?;
            port.advance_timestamp(timestamp_us)?;
            if let Some(prev_fe) = port.last_fe_us {
                let gap = timestamp_us.saturating_sub(prev_fe);
                if gap > port.max_observed_gap_us {
                    port.max_observed_gap_us = gap;
                }
            }
            port.last_fe_us = Some(timestamp_us);
            port.fe_count = port.fe_count.saturating_add(1);
            let event_kind = match port.state {
                WatchdogState::Dormant => {
                    port.state = WatchdogState::Armed;
                    AuditEventKind::ActiveSensingReceived
                }
                WatchdogState::TimedOut if auto_rearm => {
                    port.state = WatchdogState::Recovered;
                    AuditEventKind::Recovered
                }
                WatchdogState::TimedOut => AuditEventKind::ActiveSensingReceived,
                WatchdogState::Armed | WatchdogState::Recovered => {
                    AuditEventKind::ActiveSensingReceived
                }
            };
            (event_kind, port.active_notes.len())
        };
        self.push_audit(timestamp_us, port_id, event_kind, active_count, 0);
        Ok(true)
    }

    pub fn record_note_on(
        &mut self,
        port_id: u32,
        channel: u8,
        note: u8,
        velocity: u8,
        timestamp_us: u64,
    ) -> Result<(), ActiveSensingError> {
        validate_channel_and_note(channel, note)?;
        let port = self
            .ports
            .get_mut(&port_id)
            .ok_or(ActiveSensingError::PortNotFound { port_id })?;
        port.advance_timestamp(timestamp_us)?;
        let key = ActiveNoteKey { channel, note };
        if velocity == 0 {
            port.active_notes.remove(&key);
        } else {
            port.active_notes.insert(key);
        }
        Ok(())
    }

    pub fn record_note_off(
        &mut self,
        port_id: u32,
        channel: u8,
        note: u8,
        timestamp_us: u64,
    ) -> Result<(), ActiveSensingError> {
        validate_channel_and_note(channel, note)?;
        let port = self
            .ports
            .get_mut(&port_id)
            .ok_or(ActiveSensingError::PortNotFound { port_id })?;
        port.advance_timestamp(timestamp_us)?;
        port.active_notes.remove(&ActiveNoteKey { channel, note });
        Ok(())
    }

    pub fn record_control_change(
        &mut self,
        port_id: u32,
        channel: u8,
        controller: u8,
        value: u8,
        timestamp_us: u64,
    ) -> Result<(), ActiveSensingError> {
        validate_channel(channel)?;
        let port = self
            .ports
            .get_mut(&port_id)
            .ok_or(ActiveSensingError::PortNotFound { port_id })?;
        port.advance_timestamp(timestamp_us)?;
        match controller {
            CC_SUSTAIN_PEDAL => {
                if value >= 64 {
                    port.sustain_down_channels.insert(channel);
                } else {
                    port.sustain_down_channels.remove(&channel);
                }
            }
            CC_SOSTENUTO_PEDAL => {
                if value >= 64 {
                    port.sostenuto_down_channels.insert(channel);
                } else {
                    port.sostenuto_down_channels.remove(&channel);
                }
            }
            CC_ALL_NOTES_OFF | CC_ALL_SOUND_OFF => {
                port.active_notes.retain(|key| key.channel != channel);
            }
            _ => {}
        }
        Ok(())
    }

    pub fn record_pitch_bend(
        &mut self,
        port_id: u32,
        channel: u8,
        value_14bit: u16,
        timestamp_us: u64,
    ) -> Result<(), ActiveSensingError> {
        validate_channel(channel)?;
        let port = self
            .ports
            .get_mut(&port_id)
            .ok_or(ActiveSensingError::PortNotFound { port_id })?;
        port.advance_timestamp(timestamp_us)?;
        if value_14bit == PITCH_BEND_CENTER {
            port.dirty_pitch_bend_channels.remove(&channel);
        } else {
            port.dirty_pitch_bend_channels.insert(channel);
        }
        Ok(())
    }

    pub fn poll_timeouts(&mut self, now_us: u64) -> TimeoutCheckReport {
        let mut timed_out_ports = Vec::new();
        let mut commands = Vec::new();
        let mut pending_audits = Vec::new();
        let timeout_us = self.config.timeout_us;
        let config_snapshot = self.config.clone();

        for (port_id, port) in &mut self.ports {
            if !matches!(port.state, WatchdogState::Armed | WatchdogState::Recovered) {
                continue;
            }
            let Some(last_fe_us) = port.last_fe_us else {
                continue;
            };
            if !is_timed_out(last_fe_us, now_us, timeout_us) {
                continue;
            }
            let gap = now_us.saturating_sub(last_fe_us);
            if gap > port.max_observed_gap_us {
                port.max_observed_gap_us = gap;
            }
            port.last_timestamp_us = Some(
                port.last_timestamp_us
                    .map_or(now_us, |prev| prev.max(now_us)),
            );
            port.state = WatchdogState::TimedOut;
            port.timeout_count = port.timeout_count.saturating_add(1);
            let active_count = port.active_notes.len();
            let port_commands = port.collect_reset_commands(&config_snapshot);
            let emitted = port_commands.len();
            timed_out_ports.push(*port_id);
            pending_audits.push((*port_id, active_count, emitted));
            commands.extend(port_commands);
        }

        for (port_id, active_count, emitted) in pending_audits {
            self.push_audit(
                now_us,
                port_id,
                AuditEventKind::TimeoutTriggered,
                active_count,
                emitted,
            );
            if emitted > 0 {
                self.push_audit(now_us, port_id, AuditEventKind::ResetDispatched, 0, emitted);
            }
        }

        TimeoutCheckReport {
            timestamp_us: now_us,
            timed_out_ports,
            commands,
        }
    }

    pub fn manual_panic_port(
        &mut self,
        port_id: u32,
        now_us: u64,
    ) -> Result<Vec<MidiResetCommand>, ActiveSensingError> {
        let config_snapshot = self.config.clone();
        let (active_count, commands) = {
            let port = self
                .ports
                .get_mut(&port_id)
                .ok_or(ActiveSensingError::PortNotFound { port_id })?;
            port.last_timestamp_us = Some(
                port.last_timestamp_us
                    .map_or(now_us, |prev| prev.max(now_us)),
            );
            let active_count = port.active_notes.len();
            let commands = port.collect_reset_commands(&config_snapshot);
            (active_count, commands)
        };
        let emitted = commands.len();
        self.push_audit(
            now_us,
            port_id,
            AuditEventKind::ManualPanic,
            active_count,
            emitted,
        );
        Ok(commands)
    }

    pub fn manual_panic_all(&mut self, now_us: u64) -> Vec<MidiResetCommand> {
        let port_ids: Vec<u32> = self.ports.keys().copied().collect();
        let mut all_commands = Vec::new();
        for port_id in port_ids {
            if let Ok(cmds) = self.manual_panic_port(port_id, now_us) {
                all_commands.extend(cmds);
            }
        }
        all_commands
    }

    pub fn snapshot(&self, port_id: u32) -> Result<PortSnapshot, ActiveSensingError> {
        let port = self
            .ports
            .get(&port_id)
            .ok_or(ActiveSensingError::PortNotFound { port_id })?;
        Ok(port.snapshot())
    }

    pub fn all_snapshots(&self) -> Vec<PortSnapshot> {
        self.ports.values().map(PortWatchdog::snapshot).collect()
    }

    pub fn audit_entries(&self) -> &VecDeque<AuditEntry> {
        &self.audit_log
    }

    fn push_audit(
        &mut self,
        timestamp_us: u64,
        port_id: u32,
        kind: AuditEventKind,
        active_note_count: usize,
        emitted_commands: usize,
    ) {
        if self.audit_log.len() >= self.config.audit_capacity {
            self.audit_log.pop_front();
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push_back(AuditEntry {
            seq,
            timestamp_us,
            port_id,
            kind,
            active_note_count,
            emitted_commands,
        });
    }
}

pub fn active_sensing_status_byte() -> u8 {
    MIDI_ACTIVE_SENSING_STATUS
}

pub fn default_timeout_us() -> u64 {
    DEFAULT_TIMEOUT_US
}

pub fn default_expected_interval_us() -> u64 {
    DEFAULT_EXPECTED_INTERVAL_US
}

pub fn all_notes_off_cc() -> u8 {
    CC_ALL_NOTES_OFF
}

pub fn all_sound_off_cc() -> u8 {
    CC_ALL_SOUND_OFF
}

pub fn reset_all_controllers_cc() -> u8 {
    CC_RESET_ALL_CONTROLLERS
}

pub fn is_active_sensing_byte(byte: u8) -> bool {
    byte == MIDI_ACTIVE_SENSING_STATUS
}

pub fn is_system_realtime_byte(byte: u8) -> bool {
    byte >= MIDI_SYSTEM_REALTIME_MIN
}

pub fn is_timed_out(last_fe_us: u64, now_us: u64, timeout_us: u64) -> bool {
    now_us.saturating_sub(last_fe_us) >= timeout_us
}

pub fn remaining_deadline_us(last_fe_us: u64, now_us: u64, timeout_us: u64) -> u64 {
    let elapsed = now_us.saturating_sub(last_fe_us);
    timeout_us.saturating_sub(elapsed)
}

fn validate_channel(channel: u8) -> Result<(), ActiveSensingError> {
    if channel >= MAX_MIDI_CHANNELS {
        return Err(ActiveSensingError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_channel_and_note(channel: u8, note: u8) -> Result<(), ActiveSensingError> {
    validate_channel(channel)?;
    if note > MAX_MIDI_NOTE {
        return Err(ActiveSensingError::InvalidNote { note });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
