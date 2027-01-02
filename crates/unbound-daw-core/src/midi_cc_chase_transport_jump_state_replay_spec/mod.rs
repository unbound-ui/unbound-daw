use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const STANDARD_PPQ: u32 = 960;
const MAX_SUPPORTED_PPQ: u32 = 9600;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA: u8 = 127;
const MIN_PITCH_BEND: i16 = -8192;
const MAX_PITCH_BEND: i16 = 8191;
const PITCH_BEND_CENTER_U16: i32 = 8192;
const CC_BANK_SELECT_MSB: u8 = 0;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_VOLUME: u8 = 7;
const CC_PAN: u8 = 10;
const CC_EXPRESSION: u8 = 11;
const CC_BANK_SELECT_LSB: u8 = 32;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_SOSTENUTO_PEDAL: u8 = 66;
const CC_SOFT_PEDAL: u8 = 67;
const CC_TIMBRE_SLIDE: u8 = 74;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const CC_ALL_SOUND_OFF: u8 = 120;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackChannelKey {
    pub track_id: TrackId,
    pub channel: u8,
}

impl TrackChannelKey {
    pub fn new(track_id: TrackId, channel: u8) -> Result<Self, ChaseError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(ChaseError::InvalidChannel { channel });
        }
        Ok(Self { track_id, channel })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChaseError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidController {
        controller: u8,
    },
    InvalidValue {
        label: &'static str,
        value: u8,
    },
    InvalidPitchBend {
        value: i16,
    },
    InvalidPitchBendRange {
        range_semitones: u8,
    },
    InvalidThreshold {
        threshold: u8,
    },
    InvalidLoopRegion {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidConfigLimit {
        label: &'static str,
        value: usize,
    },
    DuplicateEventId {
        event_id: EventId,
    },
    TrackLimitExceeded {
        count: usize,
        limit: usize,
    },
    TrackEventLimitExceeded {
        track_id: TrackId,
        count: usize,
        limit: usize,
    },
    ReplayLimitExceeded {
        count: usize,
        limit: usize,
    },
    LegacyTickOverflow {
        raw_tick: u64,
        source_ppq: u32,
    },
    FingerprintMismatch {
        expected: u64,
        actual: u64,
    },
    ReplayInvariantViolation {
        detail: String,
    },
}

impl fmt::Display for ChaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "无效的时钟精度 PPQ：{ppq}（允许范围 1..={MAX_SUPPORTED_PPQ}）"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(
                    f,
                    "无效的 MIDI 通道：{channel}（允许范围 0..={MAX_MIDI_CHANNEL}）"
                )
            }
            Self::InvalidController { controller } => {
                write!(
                    f,
                    "无效的控制器编号 CC{controller}（允许范围 0..={MAX_MIDI_DATA}）"
                )
            }
            Self::InvalidValue { label, value } => {
                write!(
                    f,
                    "{label}数值越界：{value}（允许范围 0..={MAX_MIDI_DATA}）"
                )
            }
            Self::InvalidPitchBend { value } => {
                write!(
                    f,
                    "弯音数值越界：{value}（允许范围 {MIN_PITCH_BEND}..={MAX_PITCH_BEND}）"
                )
            }
            Self::InvalidPitchBendRange { range_semitones } => {
                write!(f, "弯音半音范围无效：{range_semitones}（允许范围 1..=96）")
            }
            Self::InvalidThreshold { threshold } => {
                write!(
                    f,
                    "踏板触发阈值越界：{threshold}（允许范围 1..={MAX_MIDI_DATA}）"
                )
            }
            Self::InvalidLoopRegion {
                start_tick,
                end_tick,
            } => {
                write!(f, "循环区间无效：起点 {start_tick} 必须小于终点 {end_tick}")
            }
            Self::InvalidConfigLimit { label, value } => {
                write!(f, "配置上限 {label} 无效：{value}（必须大于 0）")
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "检测到重复的事件编号：{}", event_id.0)
            }
            Self::TrackLimitExceeded { count, limit } => {
                write!(f, "轨道数量超限：当前 {count}，上限 {limit}")
            }
            Self::TrackEventLimitExceeded {
                track_id,
                count,
                limit,
            } => {
                write!(
                    f,
                    "轨道 {} 事件数量超限：当前 {count}，上限 {limit}",
                    track_id.0
                )
            }
            Self::ReplayLimitExceeded { count, limit } => {
                write!(f, "追赶重放指令数量超限：当前 {count}，上限 {limit}")
            }
            Self::LegacyTickOverflow {
                raw_tick,
                source_ppq,
            } => {
                write!(
                    f,
                    "历史时间刻换算溢出：raw_tick={raw_tick}, source_ppq={source_ppq}"
                )
            }
            Self::FingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "重放计划指纹不一致：预期 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::ReplayInvariantViolation { detail } => {
                write!(f, "重放不变量校验失败：{detail}")
            }
        }
    }
}

impl Error for ChaseError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JumpReplayPolicy {
    FullChase,
    ResetThenChase,
    DiffFromLiveState,
    ResetOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReplayGroupOrder {
    BankProgramFirst,
    ControllersFirst,
    PedalsLast,
    PitchBendLast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JumpReason {
    Seek,
    LoopWrap,
    StartPlayback,
    PunchIn,
    CycleRestart,
    UndoRestore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReplayPhase {
    Cleanup,
    BankAndProgram,
    ParameterNumbers,
    Controllers,
    PitchAndPressure,
    Pedals,
    BoundaryNull,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChaseEventKind {
    ControlChange {
        controller: u8,
        value: u8,
    },
    PitchBend {
        value: i16,
    },
    ChannelPressure {
        pressure: u8,
    },
    ProgramChange {
        program: u8,
    },
    Rpn {
        msb: u8,
        lsb: u8,
        data_msb: u8,
        data_lsb: Option<u8>,
    },
    Nrpn {
        msb: u8,
        lsb: u8,
        data_msb: u8,
        data_lsb: Option<u8>,
    },
    AllSoundOff,
    ResetAllControllers,
    AllNotesOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChaseEvent {
    pub id: EventId,
    pub track_id: TrackId,
    pub channel: u8,
    pub tick: u64,
    pub seq: u32,
    pub kind: ChaseEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveNoteSpan {
    pub track_id: TrackId,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegion {
    pub start_tick: u64,
    pub end_tick: u64,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportJumpRequest {
    pub from_tick: u64,
    pub to_tick: u64,
    pub reason: JumpReason,
    pub active_loop: Option<LoopRegion>,
    pub target_tracks: Option<BTreeSet<TrackId>>,
    pub target_channels: Option<BTreeSet<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaseConfig {
    pub ppq: u32,
    pub max_tracks: usize,
    pub max_events_per_track: usize,
    pub max_replay_events: usize,
    pub max_pitch_bend_range_semitones: u8,
    pub chase_cc: bool,
    pub chase_pitch_bend: bool,
    pub chase_channel_pressure: bool,
    pub chase_program_change: bool,
    pub chase_sustain_pedal: bool,
    pub chase_sostenuto_pedal: bool,
    pub chase_soft_pedal: bool,
    pub chase_rpn_nrpn: bool,
    pub reset_unmatched_controllers: bool,
    pub reset_pitch_bend_when_missing: bool,
    pub reset_pedals_on_jump: bool,
    pub emit_all_notes_off_on_jump: bool,
    pub only_chase_active_channels: bool,
    pub skip_unchanged_from_live_state: bool,
    pub include_boundary_tick: bool,
    pub curve_step_interpolation_ticks: u64,
    pub default_cc_values: BTreeMap<u8, u8>,
    pub ignored_ccs: BTreeSet<u8>,
    pub reset_only_ccs: BTreeSet<u8>,
    pub preserve_bank_select_order: bool,
    pub preserve_rpn_order: bool,
    pub null_rpn_after_replay: bool,
    pub preserve_nrpn_order: bool,
    pub null_nrpn_after_replay: bool,
    pub jump_policy: JumpReplayPolicy,
    pub sustain_threshold: u8,
    pub half_pedal_enabled: bool,
    pub priority_order: ReplayGroupOrder,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChannelState {
    pub cc: BTreeMap<u8, u8>,
    pub pitch_bend: i16,
    pub channel_pressure: u8,
    pub program: Option<u8>,
    pub bank_msb: Option<u8>,
    pub bank_lsb: Option<u8>,
    pub rpn_values: BTreeMap<(u8, u8), (u8, Option<u8>)>,
    pub nrpn_values: BTreeMap<(u8, u8), (u8, Option<u8>)>,
    pub sustain_down: bool,
    pub sostenuto_down: bool,
    pub soft_down: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LiveMidiState {
    pub channels: BTreeMap<TrackChannelKey, ChannelState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplayCommand {
    pub order_index: usize,
    pub track_id: TrackId,
    pub channel: u8,
    pub target_tick: u64,
    pub source_tick: Option<u64>,
    pub source_event_id: Option<EventId>,
    pub phase: ReplayPhase,
    pub interpolated: bool,
    pub is_reset: bool,
    pub kind: ChaseEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReplayStats {
    pub scanned_events: usize,
    pub emitted_commands: usize,
    pub skipped_unchanged: usize,
    pub interpolated_commands: usize,
    pub reset_commands: usize,
    pub cleanup_commands: usize,
    pub bank_program_commands: usize,
    pub rpn_nrpn_commands: usize,
    pub cc_commands: usize,
    pub pitch_bend_commands: usize,
    pub pressure_commands: usize,
    pub pedal_commands: usize,
    pub affected_channels: usize,
    pub ignored_events: usize,
    pub out_of_scope_events: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayPlan {
    pub from_tick: u64,
    pub to_tick: u64,
    pub reason: JumpReason,
    pub commands: Vec<ReplayCommand>,
    pub resulting_state: LiveMidiState,
    pub stats: ReplayStats,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateDiffEntry {
    pub key: TrackChannelKey,
    pub field: &'static str,
    pub detail: String,
}

pub fn default_gm_cc_values() -> BTreeMap<u8, u8> {
    let mut map = BTreeMap::new();
    map.insert(1, 0);
    map.insert(2, 127);
    map.insert(5, 0);
    map.insert(CC_VOLUME, 100);
    map.insert(CC_PAN, 64);
    map.insert(CC_EXPRESSION, 127);
    map.insert(CC_SUSTAIN_PEDAL, 0);
    map.insert(65, 0);
    map.insert(CC_SOSTENUTO_PEDAL, 0);
    map.insert(CC_SOFT_PEDAL, 0);
    map.insert(CC_TIMBRE_SLIDE, 64);
    map.insert(91, 0);
    map.insert(93, 0);
    map
}

pub fn default_studio_config() -> ChaseConfig {
    let mut ignored = BTreeSet::new();
    let mut cc = CC_ALL_SOUND_OFF;
    while cc <= MAX_MIDI_DATA {
        ignored.insert(cc);
        if cc == MAX_MIDI_DATA {
            break;
        }
        cc += 1;
    }
    ChaseConfig {
        ppq: STANDARD_PPQ,
        max_tracks: 256,
        max_events_per_track: 65536,
        max_replay_events: 16384,
        max_pitch_bend_range_semitones: 2,
        chase_cc: true,
        chase_pitch_bend: true,
        chase_channel_pressure: true,
        chase_program_change: true,
        chase_sustain_pedal: true,
        chase_sostenuto_pedal: true,
        chase_soft_pedal: true,
        chase_rpn_nrpn: true,
        reset_unmatched_controllers: false,
        reset_pitch_bend_when_missing: true,
        reset_pedals_on_jump: false,
        emit_all_notes_off_on_jump: true,
        only_chase_active_channels: false,
        skip_unchanged_from_live_state: false,
        include_boundary_tick: true,
        curve_step_interpolation_ticks: 0,
        default_cc_values: default_gm_cc_values(),
        ignored_ccs: ignored,
        reset_only_ccs: BTreeSet::new(),
        preserve_bank_select_order: true,
        preserve_rpn_order: true,
        null_rpn_after_replay: true,
        preserve_nrpn_order: true,
        null_nrpn_after_replay: true,
        jump_policy: JumpReplayPolicy::FullChase,
        sustain_threshold: 64,
        half_pedal_enabled: true,
        priority_order: ReplayGroupOrder::BankProgramFirst,
    }
}

pub fn default_live_config() -> ChaseConfig {
    let mut cfg = default_studio_config();
    cfg.emit_all_notes_off_on_jump = true;
    cfg.skip_unchanged_from_live_state = true;
    cfg.reset_unmatched_controllers = false;
    cfg.jump_policy = JumpReplayPolicy::DiffFromLiveState;
    cfg.null_rpn_after_replay = false;
    cfg.null_nrpn_after_replay = false;
    cfg
}

pub fn default_minimal_pedal_config() -> ChaseConfig {
    let mut cfg = default_studio_config();
    cfg.chase_cc = false;
    cfg.chase_pitch_bend = true;
    cfg.chase_channel_pressure = false;
    cfg.chase_program_change = false;
    cfg.chase_rpn_nrpn = false;
    cfg.chase_sustain_pedal = true;
    cfg.chase_sostenuto_pedal = true;
    cfg.chase_soft_pedal = true;
    cfg.half_pedal_enabled = false;
    cfg.emit_all_notes_off_on_jump = false;
    cfg.priority_order = ReplayGroupOrder::PedalsLast;
    cfg
}

pub fn is_pedal_cc(controller: u8) -> bool {
    controller == CC_SUSTAIN_PEDAL
        || controller == CC_SOSTENUTO_PEDAL
        || controller == CC_SOFT_PEDAL
}

pub fn is_system_mode_cc(controller: u8) -> bool {
    controller >= CC_ALL_SOUND_OFF && controller <= MAX_MIDI_DATA
}

pub fn is_bank_select_cc(controller: u8) -> bool {
    controller == CC_BANK_SELECT_MSB || controller == CC_BANK_SELECT_LSB
}

pub fn is_rpn_nrpn_cc(controller: u8) -> bool {
    matches!(
        controller,
        CC_DATA_ENTRY_MSB | CC_DATA_ENTRY_LSB | CC_NRPN_LSB | CC_NRPN_MSB | CC_RPN_LSB | CC_RPN_MSB
    )
}

pub fn scale_tick_to_ppq960(raw_tick: u64, source_ppq: u32) -> Result<u64, ChaseError> {
    if source_ppq == 0 || source_ppq > MAX_SUPPORTED_PPQ {
        return Err(ChaseError::InvalidPpq { ppq: source_ppq });
    }
    if source_ppq == STANDARD_PPQ {
        return Ok(raw_tick);
    }
    let target = u128::from(STANDARD_PPQ);
    let source = u128::from(source_ppq);
    if target % source == 0 {
        let factor = target / source;
        let scaled =
            u128::from(raw_tick)
                .checked_mul(factor)
                .ok_or(ChaseError::LegacyTickOverflow {
                    raw_tick,
                    source_ppq,
                })?;
        return u64::try_from(scaled).map_err(|_| ChaseError::LegacyTickOverflow {
            raw_tick,
            source_ppq,
        });
    }
    let numerator =
        u128::from(raw_tick)
            .checked_mul(target)
            .ok_or(ChaseError::LegacyTickOverflow {
                raw_tick,
                source_ppq,
            })?;
    let rounded = (numerator + source / 2) / source;
    u64::try_from(rounded).map_err(|_| ChaseError::LegacyTickOverflow {
        raw_tick,
        source_ppq,
    })
}

pub fn encode_pitch_bend_14bit(value: i16) -> Result<(u8, u8), ChaseError> {
    if !(MIN_PITCH_BEND..=MAX_PITCH_BEND).contains(&value) {
        return Err(ChaseError::InvalidPitchBend { value });
    }
    let unsigned = (i32::from(value) + PITCH_BEND_CENTER_U16) as u16;
    let lsb = (unsigned & 0x7f) as u8;
    let msb = ((unsigned >> 7) & 0x7f) as u8;
    Ok((lsb, msb))
}

pub fn decode_pitch_bend_14bit(lsb: u8, msb: u8) -> Result<i16, ChaseError> {
    if lsb > MAX_MIDI_DATA {
        return Err(ChaseError::InvalidValue {
            label: "弯音 LSB",
            value: lsb,
        });
    }
    if msb > MAX_MIDI_DATA {
        return Err(ChaseError::InvalidValue {
            label: "弯音 MSB",
            value: msb,
        });
    }
    let unsigned = ((i32::from(msb)) << 7) | i32::from(lsb);
    Ok((unsigned - PITCH_BEND_CENTER_U16) as i16)
}

pub fn pitch_bend_to_semitones(value: i16, range_semitones: u8) -> Result<f64, ChaseError> {
    if !(MIN_PITCH_BEND..=MAX_PITCH_BEND).contains(&value) {
        return Err(ChaseError::InvalidPitchBend { value });
    }
    if range_semitones == 0 || range_semitones > 96 {
        return Err(ChaseError::InvalidPitchBendRange { range_semitones });
    }
    let denom = if value < 0 { 8192.0 } else { 8191.0 };
    Ok((f64::from(value) / denom) * f64::from(range_semitones))
}

pub fn validate_config(config: &ChaseConfig) -> Result<(), ChaseError> {
    if config.ppq == 0 || config.ppq > MAX_SUPPORTED_PPQ {
        return Err(ChaseError::InvalidPpq { ppq: config.ppq });
    }
    if config.max_tracks == 0 {
        return Err(ChaseError::InvalidConfigLimit {
            label: "max_tracks",
            value: config.max_tracks,
        });
    }
    if config.max_events_per_track == 0 {
        return Err(ChaseError::InvalidConfigLimit {
            label: "max_events_per_track",
            value: config.max_events_per_track,
        });
    }
    if config.max_replay_events == 0 {
        return Err(ChaseError::InvalidConfigLimit {
            label: "max_replay_events",
            value: config.max_replay_events,
        });
    }
    if config.max_pitch_bend_range_semitones == 0 || config.max_pitch_bend_range_semitones > 96 {
        return Err(ChaseError::InvalidPitchBendRange {
            range_semitones: config.max_pitch_bend_range_semitones,
        });
    }
    if config.sustain_threshold == 0 || config.sustain_threshold > MAX_MIDI_DATA {
        return Err(ChaseError::InvalidThreshold {
            threshold: config.sustain_threshold,
        });
    }
    for (&controller, &value) in &config.default_cc_values {
        if controller > MAX_MIDI_DATA {
            return Err(ChaseError::InvalidController { controller });
        }
        if value > MAX_MIDI_DATA {
            return Err(ChaseError::InvalidValue {
                label: "默认控制器值",
                value,
            });
        }
    }
    for &controller in &config.ignored_ccs {
        if controller > MAX_MIDI_DATA {
            return Err(ChaseError::InvalidController { controller });
        }
    }
    for &controller in &config.reset_only_ccs {
        if controller > MAX_MIDI_DATA {
            return Err(ChaseError::InvalidController { controller });
        }
    }
    Ok(())
}

pub fn validate_event(event: &ChaseEvent) -> Result<(), ChaseError> {
    if event.channel > MAX_MIDI_CHANNEL {
        return Err(ChaseError::InvalidChannel {
            channel: event.channel,
        });
    }
    validate_event_kind(&event.kind)
}

pub fn validate_event_kind(kind: &ChaseEventKind) -> Result<(), ChaseError> {
    match *kind {
        ChaseEventKind::ControlChange { controller, value } => {
            if controller > MAX_MIDI_DATA {
                return Err(ChaseError::InvalidController { controller });
            }
            if value > MAX_MIDI_DATA {
                return Err(ChaseError::InvalidValue {
                    label: "控制器值",
                    value,
                });
            }
        }
        ChaseEventKind::PitchBend { value } => {
            if !(MIN_PITCH_BEND..=MAX_PITCH_BEND).contains(&value) {
                return Err(ChaseError::InvalidPitchBend { value });
            }
        }
        ChaseEventKind::ChannelPressure { pressure } => {
            if pressure > MAX_MIDI_DATA {
                return Err(ChaseError::InvalidValue {
                    label: "通道触后",
                    value: pressure,
                });
            }
        }
        ChaseEventKind::ProgramChange { program } => {
            if program > MAX_MIDI_DATA {
                return Err(ChaseError::InvalidValue {
                    label: "音色程序号",
                    value: program,
                });
            }
        }
        ChaseEventKind::Rpn {
            msb,
            lsb,
            data_msb,
            data_lsb,
        } => {
            if msb > MAX_MIDI_DATA || lsb > MAX_MIDI_DATA {
                return Err(ChaseError::InvalidValue {
                    label: "RPN 编号",
                    value: msb.max(lsb),
                });
            }
            if data_msb > MAX_MIDI_DATA {
                return Err(ChaseError::InvalidValue {
                    label: "RPN 数据 MSB",
                    value: data_msb,
                });
            }
            if let Some(d_lsb) = data_lsb
                && d_lsb > MAX_MIDI_DATA
            {
                return Err(ChaseError::InvalidValue {
                    label: "RPN 数据 LSB",
                    value: d_lsb,
                });
            }
        }
        ChaseEventKind::Nrpn {
            msb,
            lsb,
            data_msb,
            data_lsb,
        } => {
            if msb > MAX_MIDI_DATA || lsb > MAX_MIDI_DATA {
                return Err(ChaseError::InvalidValue {
                    label: "NRPN 编号",
                    value: msb.max(lsb),
                });
            }
            if data_msb > MAX_MIDI_DATA {
                return Err(ChaseError::InvalidValue {
                    label: "NRPN 数据 MSB",
                    value: data_msb,
                });
            }
            if let Some(d_lsb) = data_lsb
                && d_lsb > MAX_MIDI_DATA
            {
                return Err(ChaseError::InvalidValue {
                    label: "NRPN 数据 LSB",
                    value: d_lsb,
                });
            }
        }
        ChaseEventKind::AllSoundOff
        | ChaseEventKind::ResetAllControllers
        | ChaseEventKind::AllNotesOff => {}
    }
    Ok(())
}

pub fn validate_events(events: &[ChaseEvent], config: &ChaseConfig) -> Result<(), ChaseError> {
    let mut seen_ids = BTreeSet::new();
    let mut track_counts: BTreeMap<TrackId, usize> = BTreeMap::new();
    for event in events {
        validate_event(event)?;
        if !seen_ids.insert(event.id) {
            return Err(ChaseError::DuplicateEventId { event_id: event.id });
        }
        let entry = track_counts.entry(event.track_id).or_insert(0);
        *entry += 1;
        if *entry > config.max_events_per_track {
            return Err(ChaseError::TrackEventLimitExceeded {
                track_id: event.track_id,
                count: *entry,
                limit: config.max_events_per_track,
            });
        }
    }
    if track_counts.len() > config.max_tracks {
        return Err(ChaseError::TrackLimitExceeded {
            count: track_counts.len(),
            limit: config.max_tracks,
        });
    }
    Ok(())
}

fn validate_request(request: &TransportJumpRequest) -> Result<(), ChaseError> {
    if let Some(loop_region) = request.active_loop
        && loop_region.enabled
        && loop_region.start_tick >= loop_region.end_tick
    {
        return Err(ChaseError::InvalidLoopRegion {
            start_tick: loop_region.start_tick,
            end_tick: loop_region.end_tick,
        });
    }
    if let Some(ref channels) = request.target_channels {
        for &channel in channels {
            if channel > MAX_MIDI_CHANNEL {
                return Err(ChaseError::InvalidChannel { channel });
            }
        }
    }
    Ok(())
}

fn should_chase_cc(controller: u8, config: &ChaseConfig) -> bool {
    if controller == CC_SUSTAIN_PEDAL {
        return config.chase_sustain_pedal;
    }
    if controller == CC_SOSTENUTO_PEDAL {
        return config.chase_sostenuto_pedal;
    }
    if controller == CC_SOFT_PEDAL {
        return config.chase_soft_pedal;
    }
    if is_bank_select_cc(controller) {
        return config.chase_program_change || config.chase_cc;
    }
    config.chase_cc
}

fn normalize_pedal_value(controller: u8, value: u8, config: &ChaseConfig) -> u8 {
    if controller == CC_SUSTAIN_PEDAL && !config.half_pedal_enabled {
        if value >= config.sustain_threshold {
            MAX_MIDI_DATA
        } else {
            0
        }
    } else if controller == CC_SOSTENUTO_PEDAL || controller == CC_SOFT_PEDAL {
        if value >= config.sustain_threshold {
            MAX_MIDI_DATA
        } else {
            0
        }
    } else {
        value
    }
}

fn interpolate_u8(
    prev_tick: u64,
    prev_val: u8,
    next_tick: u64,
    next_val: u8,
    target_tick: u64,
) -> u8 {
    if next_tick <= prev_tick || target_tick <= prev_tick {
        return prev_val;
    }
    if target_tick >= next_tick {
        return next_val;
    }
    let span = u128::from(next_tick - prev_tick);
    let elapsed = u128::from(target_tick - prev_tick);
    let delta = i128::from(next_val) - i128::from(prev_val);
    let scaled = delta * (elapsed as i128);
    let rounded = if scaled >= 0 {
        (scaled + (span as i128) / 2) / (span as i128)
    } else {
        (scaled - (span as i128) / 2) / (span as i128)
    };
    let result = i128::from(prev_val) + rounded;
    result.clamp(0, i128::from(MAX_MIDI_DATA)) as u8
}

fn interpolate_i16(
    prev_tick: u64,
    prev_val: i16,
    next_tick: u64,
    next_val: i16,
    target_tick: u64,
) -> i16 {
    if next_tick <= prev_tick || target_tick <= prev_tick {
        return prev_val;
    }
    if target_tick >= next_tick {
        return next_val;
    }
    let span = u128::from(next_tick - prev_tick);
    let elapsed = u128::from(target_tick - prev_tick);
    let delta = i128::from(next_val) - i128::from(prev_val);
    let scaled = delta * (elapsed as i128);
    let rounded = if scaled >= 0 {
        (scaled + (span as i128) / 2) / (span as i128)
    } else {
        (scaled - (span as i128) / 2) / (span as i128)
    };
    let result = i128::from(prev_val) + rounded;
    result.clamp(i128::from(MIN_PITCH_BEND), i128::from(MAX_PITCH_BEND)) as i16
}

#[derive(Debug, Clone, Default)]
struct ChannelReplayCandidate {
    cc: BTreeMap<u8, (ChaseEvent, u8, bool)>,
    pitch_bend: Option<(ChaseEvent, i16, bool)>,
    pressure: Option<(ChaseEvent, u8, bool)>,
    program: Option<ChaseEvent>,
    bank_msb: Option<ChaseEvent>,
    bank_lsb: Option<ChaseEvent>,
    rpn: BTreeMap<(u8, u8), ChaseEvent>,
    nrpn: BTreeMap<(u8, u8), ChaseEvent>,
}

#[derive(Debug, Clone, Copy)]
struct NextValueU8 {
    tick: u64,
    value: u8,
}

#[derive(Debug, Clone, Copy)]
struct NextValueI16 {
    tick: u64,
    value: i16,
}

#[derive(Debug, Clone, Default)]
struct ChannelNextCandidate {
    cc: BTreeMap<u8, NextValueU8>,
    pitch_bend: Option<NextValueI16>,
    pressure: Option<NextValueU8>,
}

fn phase_rank(phase: ReplayPhase, order: ReplayGroupOrder) -> u8 {
    match phase {
        ReplayPhase::Cleanup => 0,
        ReplayPhase::BoundaryNull => 9,
        ReplayPhase::BankAndProgram => match order {
            ReplayGroupOrder::BankProgramFirst => 1,
            ReplayGroupOrder::ControllersFirst => 2,
            ReplayGroupOrder::PedalsLast => 1,
            ReplayGroupOrder::PitchBendLast => 1,
        },
        ReplayPhase::ParameterNumbers => match order {
            ReplayGroupOrder::BankProgramFirst => 2,
            ReplayGroupOrder::ControllersFirst => 3,
            ReplayGroupOrder::PedalsLast => 2,
            ReplayGroupOrder::PitchBendLast => 2,
        },
        ReplayPhase::Controllers => match order {
            ReplayGroupOrder::BankProgramFirst => 3,
            ReplayGroupOrder::ControllersFirst => 1,
            ReplayGroupOrder::PedalsLast => 3,
            ReplayGroupOrder::PitchBendLast => 3,
        },
        ReplayPhase::PitchAndPressure => match order {
            ReplayGroupOrder::BankProgramFirst => 4,
            ReplayGroupOrder::ControllersFirst => 4,
            ReplayGroupOrder::PedalsLast => 4,
            ReplayGroupOrder::PitchBendLast => 6,
        },
        ReplayPhase::Pedals => match order {
            ReplayGroupOrder::BankProgramFirst => 5,
            ReplayGroupOrder::ControllersFirst => 5,
            ReplayGroupOrder::PedalsLast => 6,
            ReplayGroupOrder::PitchBendLast => 5,
        },
    }
}

fn push_command(
    commands: &mut Vec<ReplayCommand>,
    config: &ChaseConfig,
    track_id: TrackId,
    channel: u8,
    target_tick: u64,
    source_tick: Option<u64>,
    source_event_id: Option<EventId>,
    phase: ReplayPhase,
    interpolated: bool,
    is_reset: bool,
    kind: ChaseEventKind,
) -> Result<(), ChaseError> {
    if commands.len() >= config.max_replay_events {
        return Err(ChaseError::ReplayLimitExceeded {
            count: commands.len() + 1,
            limit: config.max_replay_events,
        });
    }
    let idx = commands.len();
    commands.push(ReplayCommand {
        order_index: idx,
        track_id,
        channel,
        target_tick,
        source_tick,
        source_event_id,
        phase,
        interpolated,
        is_reset,
        kind,
    });
    Ok(())
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn compute_replay_fingerprint(commands: &[ReplayCommand], to_tick: u64) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, &to_tick.to_le_bytes());
    fnv1a_update_bytes(&mut hash, &(commands.len() as u64).to_le_bytes());
    for cmd in commands {
        fnv1a_update_bytes(&mut hash, &cmd.track_id.0.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &[cmd.channel, cmd.phase as u8]);
        fnv1a_update_bytes(&mut hash, &cmd.target_tick.to_le_bytes());
        fnv1a_update_bytes(
            &mut hash,
            &[u8::from(cmd.interpolated), u8::from(cmd.is_reset)],
        );
        match cmd.kind {
            ChaseEventKind::ControlChange { controller, value } => {
                fnv1a_update_bytes(&mut hash, &[1, controller, value]);
            }
            ChaseEventKind::PitchBend { value } => {
                fnv1a_update_bytes(&mut hash, &[2]);
                fnv1a_update_bytes(&mut hash, &value.to_le_bytes());
            }
            ChaseEventKind::ChannelPressure { pressure } => {
                fnv1a_update_bytes(&mut hash, &[3, pressure]);
            }
            ChaseEventKind::ProgramChange { program } => {
                fnv1a_update_bytes(&mut hash, &[4, program]);
            }
            ChaseEventKind::Rpn {
                msb,
                lsb,
                data_msb,
                data_lsb,
            } => {
                fnv1a_update_bytes(
                    &mut hash,
                    &[
                        5,
                        msb,
                        lsb,
                        data_msb,
                        match data_lsb {
                            Some(v) => v,
                            None => 255,
                        },
                    ],
                );
            }
            ChaseEventKind::Nrpn {
                msb,
                lsb,
                data_msb,
                data_lsb,
            } => {
                fnv1a_update_bytes(
                    &mut hash,
                    &[
                        6,
                        msb,
                        lsb,
                        data_msb,
                        match data_lsb {
                            Some(v) => v,
                            None => 255,
                        },
                    ],
                );
            }
            ChaseEventKind::AllSoundOff => {
                fnv1a_update_bytes(&mut hash, &[7]);
            }
            ChaseEventKind::ResetAllControllers => {
                fnv1a_update_bytes(&mut hash, &[8]);
            }
            ChaseEventKind::AllNotesOff => {
                fnv1a_update_bytes(&mut hash, &[9]);
            }
        }
    }
    hash
}

fn apply_kind_to_channel_state(
    state: &mut ChannelState,
    kind: ChaseEventKind,
    config: &ChaseConfig,
) {
    match kind {
        ChaseEventKind::ControlChange { controller, value } => {
            if controller == CC_BANK_SELECT_MSB {
                state.bank_msb = Some(value);
            } else if controller == CC_BANK_SELECT_LSB {
                state.bank_lsb = Some(value);
            } else if controller == CC_SUSTAIN_PEDAL {
                state.sustain_down = value >= config.sustain_threshold;
            } else if controller == CC_SOSTENUTO_PEDAL {
                state.sostenuto_down = value >= config.sustain_threshold;
            } else if controller == CC_SOFT_PEDAL {
                state.soft_down = value >= config.sustain_threshold;
            }
            state.cc.insert(controller, value);
        }
        ChaseEventKind::PitchBend { value } => {
            state.pitch_bend = value;
        }
        ChaseEventKind::ChannelPressure { pressure } => {
            state.channel_pressure = pressure;
        }
        ChaseEventKind::ProgramChange { program } => {
            state.program = Some(program);
        }
        ChaseEventKind::Rpn {
            msb,
            lsb,
            data_msb,
            data_lsb,
        } => {
            state.rpn_values.insert((msb, lsb), (data_msb, data_lsb));
        }
        ChaseEventKind::Nrpn {
            msb,
            lsb,
            data_msb,
            data_lsb,
        } => {
            state.nrpn_values.insert((msb, lsb), (data_msb, data_lsb));
        }
        ChaseEventKind::ResetAllControllers => {
            state.pitch_bend = 0;
            state.channel_pressure = 0;
            state.sustain_down = false;
            state.sostenuto_down = false;
            state.soft_down = false;
            state.cc.insert(CC_SUSTAIN_PEDAL, 0);
            state.cc.insert(CC_SOSTENUTO_PEDAL, 0);
            state.cc.insert(CC_SOFT_PEDAL, 0);
        }
        ChaseEventKind::AllSoundOff | ChaseEventKind::AllNotesOff => {}
    }
}

pub fn apply_replay_plan(live_state: &LiveMidiState, plan: &ReplayPlan) -> LiveMidiState {
    let mut updated = live_state.clone();
    let cfg = default_studio_config();
    for cmd in &plan.commands {
        let key = TrackChannelKey {
            track_id: cmd.track_id,
            channel: cmd.channel,
        };
        let ch = updated.channels.entry(key).or_default();
        apply_kind_to_channel_state(ch, cmd.kind, &cfg);
    }
    updated
}

pub fn plan_transport_jump_chase(
    events: &[ChaseEvent],
    active_notes: &[ActiveNoteSpan],
    live_state: &LiveMidiState,
    request: &TransportJumpRequest,
    config: &ChaseConfig,
) -> Result<ReplayPlan, ChaseError> {
    validate_config(config)?;
    validate_request(request)?;
    validate_events(events, config)?;

    let mut stats = ReplayStats {
        scanned_events: events.len(),
        ..ReplayStats::default()
    };

    let mut active_channels: BTreeSet<TrackChannelKey> = BTreeSet::new();
    for span in active_notes {
        if span.channel <= MAX_MIDI_CHANNEL
            && span.start_tick <= request.to_tick
            && request.to_tick < span.end_tick
        {
            active_channels.insert(TrackChannelKey {
                track_id: span.track_id,
                channel: span.channel,
            });
        }
    }

    let mut sorted_events: Vec<ChaseEvent> = events.to_vec();
    sorted_events.sort_by_key(|ev| (ev.tick, ev.seq, ev.id.0));

    let mut candidates: BTreeMap<TrackChannelKey, ChannelReplayCandidate> = BTreeMap::new();
    let mut next_candidates: BTreeMap<TrackChannelKey, ChannelNextCandidate> = BTreeMap::new();
    let mut known_channels: BTreeSet<TrackChannelKey> =
        live_state.channels.keys().copied().collect();

    for ev in &sorted_events {
        if let Some(ref tracks) = request.target_tracks
            && !tracks.contains(&ev.track_id)
        {
            stats.out_of_scope_events += 1;
            continue;
        }
        if let Some(ref channels) = request.target_channels
            && !channels.contains(&ev.channel)
        {
            stats.out_of_scope_events += 1;
            continue;
        }
        let key = TrackChannelKey {
            track_id: ev.track_id,
            channel: ev.channel,
        };
        if config.only_chase_active_channels && !active_channels.contains(&key) {
            stats.out_of_scope_events += 1;
            continue;
        }

        known_channels.insert(key);

        let is_before_or_at = if config.include_boundary_tick {
            ev.tick <= request.to_tick
        } else {
            ev.tick < request.to_tick
        };

        if is_before_or_at {
            let slot = candidates.entry(key).or_default();
            match ev.kind {
                ChaseEventKind::ControlChange { controller, value } => {
                    if config.ignored_ccs.contains(&controller) || is_system_mode_cc(controller) {
                        stats.ignored_events += 1;
                        continue;
                    }
                    if config.reset_only_ccs.contains(&controller) {
                        let reset_val = match config.default_cc_values.get(&controller).copied() {
                            Some(v) => v,
                            None => 0,
                        };
                        slot.cc.insert(controller, (*ev, reset_val, false));
                        continue;
                    }
                    if !should_chase_cc(controller, config) {
                        stats.ignored_events += 1;
                        continue;
                    }
                    if controller == CC_BANK_SELECT_MSB {
                        slot.bank_msb = Some(*ev);
                    } else if controller == CC_BANK_SELECT_LSB {
                        slot.bank_lsb = Some(*ev);
                    } else {
                        let normalized = normalize_pedal_value(controller, value, config);
                        slot.cc.insert(controller, (*ev, normalized, false));
                    }
                }
                ChaseEventKind::PitchBend { value } => {
                    if config.chase_pitch_bend {
                        slot.pitch_bend = Some((*ev, value, false));
                    } else {
                        stats.ignored_events += 1;
                    }
                }
                ChaseEventKind::ChannelPressure { pressure } => {
                    if config.chase_channel_pressure {
                        slot.pressure = Some((*ev, pressure, false));
                    } else {
                        stats.ignored_events += 1;
                    }
                }
                ChaseEventKind::ProgramChange { program } => {
                    let _ = program;
                    if config.chase_program_change {
                        slot.program = Some(*ev);
                    } else {
                        stats.ignored_events += 1;
                    }
                }
                ChaseEventKind::Rpn { msb, lsb, .. } => {
                    if config.chase_rpn_nrpn {
                        slot.rpn.insert((msb, lsb), *ev);
                    } else {
                        stats.ignored_events += 1;
                    }
                }
                ChaseEventKind::Nrpn { msb, lsb, .. } => {
                    if config.chase_rpn_nrpn {
                        slot.nrpn.insert((msb, lsb), *ev);
                    } else {
                        stats.ignored_events += 1;
                    }
                }
                ChaseEventKind::ResetAllControllers => {
                    slot.pitch_bend = None;
                    slot.pressure = None;
                    slot.cc.retain(|&cc, _| is_bank_select_cc(cc));
                }
                ChaseEventKind::AllSoundOff | ChaseEventKind::AllNotesOff => {
                    stats.ignored_events += 1;
                }
            }
        } else if config.curve_step_interpolation_ticks > 0 {
            let gap = ev.tick.saturating_sub(request.to_tick);
            if gap <= config.curve_step_interpolation_ticks {
                let next_slot = next_candidates.entry(key).or_default();
                match ev.kind {
                    ChaseEventKind::ControlChange { controller, value } => {
                        if !config.ignored_ccs.contains(&controller)
                            && !is_system_mode_cc(controller)
                            && !is_pedal_cc(controller)
                            && !is_bank_select_cc(controller)
                            && should_chase_cc(controller, config)
                        {
                            next_slot.cc.entry(controller).or_insert(NextValueU8 {
                                tick: ev.tick,
                                value,
                            });
                        }
                    }
                    ChaseEventKind::PitchBend { value } => {
                        if config.chase_pitch_bend && next_slot.pitch_bend.is_none() {
                            next_slot.pitch_bend = Some(NextValueI16 {
                                tick: ev.tick,
                                value,
                            });
                        }
                    }
                    ChaseEventKind::ChannelPressure { pressure } => {
                        if config.chase_channel_pressure && next_slot.pressure.is_none() {
                            next_slot.pressure = Some(NextValueU8 {
                                tick: ev.tick,
                                value: pressure,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    if config.curve_step_interpolation_ticks > 0 {
        for (key, slot) in &mut candidates {
            if let Some(next_slot) = next_candidates.get(key) {
                for (&cc, (ev, val, is_interp)) in &mut slot.cc {
                    if !is_pedal_cc(cc)
                        && let Some(next_v) = next_slot.cc.get(&cc)
                        && request.to_tick > ev.tick
                        && next_v.tick.saturating_sub(ev.tick)
                            <= config.curve_step_interpolation_ticks
                    {
                        let new_val = interpolate_u8(
                            ev.tick,
                            *val,
                            next_v.tick,
                            next_v.value,
                            request.to_tick,
                        );
                        if new_val != *val {
                            *val = new_val;
                            *is_interp = true;
                        }
                    }
                }
                if let Some((ev, val, is_interp)) = &mut slot.pitch_bend
                    && let Some(next_pb) = next_slot.pitch_bend
                    && request.to_tick > ev.tick
                    && next_pb.tick.saturating_sub(ev.tick) <= config.curve_step_interpolation_ticks
                {
                    let new_val = interpolate_i16(
                        ev.tick,
                        *val,
                        next_pb.tick,
                        next_pb.value,
                        request.to_tick,
                    );
                    if new_val != *val {
                        *val = new_val;
                        *is_interp = true;
                    }
                }
                if let Some((ev, val, is_interp)) = &mut slot.pressure
                    && let Some(next_pr) = next_slot.pressure
                    && request.to_tick > ev.tick
                    && next_pr.tick.saturating_sub(ev.tick) <= config.curve_step_interpolation_ticks
                {
                    let new_val =
                        interpolate_u8(ev.tick, *val, next_pr.tick, next_pr.value, request.to_tick);
                    if new_val != *val {
                        *val = new_val;
                        *is_interp = true;
                    }
                }
            }
        }
    }

    let mut target_scope_channels = BTreeSet::new();
    for key in &known_channels {
        if let Some(ref tracks) = request.target_tracks
            && !tracks.contains(&key.track_id)
        {
            continue;
        }
        if let Some(ref channels) = request.target_channels
            && !channels.contains(&key.channel)
        {
            continue;
        }
        if config.only_chase_active_channels && !active_channels.contains(key) {
            continue;
        }
        target_scope_channels.insert(*key);
    }

    let mut raw_commands: Vec<ReplayCommand> = Vec::new();
    let skip_diff = config.skip_unchanged_from_live_state
        || config.jump_policy == JumpReplayPolicy::DiffFromLiveState;

    for key in &target_scope_channels {
        let live_ch = live_state.channels.get(key);
        let cand = candidates.get(key);

        if config.emit_all_notes_off_on_jump {
            push_command(
                &mut raw_commands,
                config,
                key.track_id,
                key.channel,
                request.to_tick,
                None,
                None,
                ReplayPhase::Cleanup,
                false,
                true,
                ChaseEventKind::AllNotesOff,
            )?;
            stats.cleanup_commands += 1;
            stats.reset_commands += 1;
        }

        if config.jump_policy == JumpReplayPolicy::ResetOnly
            || config.jump_policy == JumpReplayPolicy::ResetThenChase
        {
            push_command(
                &mut raw_commands,
                config,
                key.track_id,
                key.channel,
                request.to_tick,
                None,
                None,
                ReplayPhase::Cleanup,
                false,
                true,
                ChaseEventKind::ResetAllControllers,
            )?;
            stats.cleanup_commands += 1;
            stats.reset_commands += 1;
        }

        if config.jump_policy == JumpReplayPolicy::ResetOnly {
            continue;
        }

        if let Some(slot) = cand {
            if config.chase_program_change {
                if config.preserve_bank_select_order {
                    if let Some(ev) = slot.bank_msb
                        && let ChaseEventKind::ControlChange { value, .. } = ev.kind
                    {
                        let unchanged = skip_diff
                            && live_ch.and_then(|c| c.bank_msb) == Some(value)
                            && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                        if unchanged {
                            stats.skipped_unchanged += 1;
                        } else {
                            push_command(
                                &mut raw_commands,
                                config,
                                key.track_id,
                                key.channel,
                                request.to_tick,
                                Some(ev.tick),
                                Some(ev.id),
                                ReplayPhase::BankAndProgram,
                                false,
                                false,
                                ChaseEventKind::ControlChange {
                                    controller: CC_BANK_SELECT_MSB,
                                    value,
                                },
                            )?;
                            stats.bank_program_commands += 1;
                        }
                    }
                    if let Some(ev) = slot.bank_lsb
                        && let ChaseEventKind::ControlChange { value, .. } = ev.kind
                    {
                        let unchanged = skip_diff
                            && live_ch.and_then(|c| c.bank_lsb) == Some(value)
                            && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                        if unchanged {
                            stats.skipped_unchanged += 1;
                        } else {
                            push_command(
                                &mut raw_commands,
                                config,
                                key.track_id,
                                key.channel,
                                request.to_tick,
                                Some(ev.tick),
                                Some(ev.id),
                                ReplayPhase::BankAndProgram,
                                false,
                                false,
                                ChaseEventKind::ControlChange {
                                    controller: CC_BANK_SELECT_LSB,
                                    value,
                                },
                            )?;
                            stats.bank_program_commands += 1;
                        }
                    }
                }
                if let Some(ev) = slot.program
                    && let ChaseEventKind::ProgramChange { program } = ev.kind
                {
                    let unchanged = skip_diff
                        && live_ch.and_then(|c| c.program) == Some(program)
                        && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                    if unchanged {
                        stats.skipped_unchanged += 1;
                    } else {
                        push_command(
                            &mut raw_commands,
                            config,
                            key.track_id,
                            key.channel,
                            request.to_tick,
                            Some(ev.tick),
                            Some(ev.id),
                            ReplayPhase::BankAndProgram,
                            false,
                            false,
                            ChaseEventKind::ProgramChange { program },
                        )?;
                        stats.bank_program_commands += 1;
                    }
                }
            }

            if config.chase_rpn_nrpn {
                let mut had_rpn = false;
                for (&(msb, lsb), &ev) in &slot.rpn {
                    if let ChaseEventKind::Rpn {
                        data_msb, data_lsb, ..
                    } = ev.kind
                    {
                        let unchanged = skip_diff
                            && live_ch.and_then(|c| c.rpn_values.get(&(msb, lsb)).copied())
                                == Some((data_msb, data_lsb))
                            && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                        if unchanged {
                            stats.skipped_unchanged += 1;
                        } else {
                            push_command(
                                &mut raw_commands,
                                config,
                                key.track_id,
                                key.channel,
                                request.to_tick,
                                Some(ev.tick),
                                Some(ev.id),
                                ReplayPhase::ParameterNumbers,
                                false,
                                false,
                                ev.kind,
                            )?;
                            stats.rpn_nrpn_commands += 1;
                            had_rpn = true;
                        }
                    }
                }
                if had_rpn && config.preserve_rpn_order && config.null_rpn_after_replay {
                    push_command(
                        &mut raw_commands,
                        config,
                        key.track_id,
                        key.channel,
                        request.to_tick,
                        None,
                        None,
                        ReplayPhase::BoundaryNull,
                        false,
                        true,
                        ChaseEventKind::ControlChange {
                            controller: CC_RPN_MSB,
                            value: MAX_MIDI_DATA,
                        },
                    )?;
                    push_command(
                        &mut raw_commands,
                        config,
                        key.track_id,
                        key.channel,
                        request.to_tick,
                        None,
                        None,
                        ReplayPhase::BoundaryNull,
                        false,
                        true,
                        ChaseEventKind::ControlChange {
                            controller: CC_RPN_LSB,
                            value: MAX_MIDI_DATA,
                        },
                    )?;
                    stats.rpn_nrpn_commands += 2;
                    stats.reset_commands += 2;
                }

                let mut had_nrpn = false;
                for (&(msb, lsb), &ev) in &slot.nrpn {
                    if let ChaseEventKind::Nrpn {
                        data_msb, data_lsb, ..
                    } = ev.kind
                    {
                        let unchanged = skip_diff
                            && live_ch.and_then(|c| c.nrpn_values.get(&(msb, lsb)).copied())
                                == Some((data_msb, data_lsb))
                            && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                        if unchanged {
                            stats.skipped_unchanged += 1;
                        } else {
                            push_command(
                                &mut raw_commands,
                                config,
                                key.track_id,
                                key.channel,
                                request.to_tick,
                                Some(ev.tick),
                                Some(ev.id),
                                ReplayPhase::ParameterNumbers,
                                false,
                                false,
                                ev.kind,
                            )?;
                            stats.rpn_nrpn_commands += 1;
                            had_nrpn = true;
                        }
                    }
                }
                if had_nrpn && config.preserve_nrpn_order && config.null_nrpn_after_replay {
                    push_command(
                        &mut raw_commands,
                        config,
                        key.track_id,
                        key.channel,
                        request.to_tick,
                        None,
                        None,
                        ReplayPhase::BoundaryNull,
                        false,
                        true,
                        ChaseEventKind::ControlChange {
                            controller: CC_NRPN_MSB,
                            value: MAX_MIDI_DATA,
                        },
                    )?;
                    push_command(
                        &mut raw_commands,
                        config,
                        key.track_id,
                        key.channel,
                        request.to_tick,
                        None,
                        None,
                        ReplayPhase::BoundaryNull,
                        false,
                        true,
                        ChaseEventKind::ControlChange {
                            controller: CC_NRPN_LSB,
                            value: MAX_MIDI_DATA,
                        },
                    )?;
                    stats.rpn_nrpn_commands += 2;
                    stats.reset_commands += 2;
                }
            }

            for (&controller, &(ev, value, is_interp)) in &slot.cc {
                if is_pedal_cc(controller) {
                    if config.reset_pedals_on_jump {
                        let unchanged = skip_diff
                            && live_ch.and_then(|c| c.cc.get(&controller).copied()) == Some(0)
                            && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                        if unchanged {
                            stats.skipped_unchanged += 1;
                        } else {
                            push_command(
                                &mut raw_commands,
                                config,
                                key.track_id,
                                key.channel,
                                request.to_tick,
                                None,
                                None,
                                ReplayPhase::Pedals,
                                false,
                                true,
                                ChaseEventKind::ControlChange {
                                    controller,
                                    value: 0,
                                },
                            )?;
                            stats.pedal_commands += 1;
                            stats.reset_commands += 1;
                        }
                        continue;
                    }
                    let unchanged = skip_diff
                        && live_ch.and_then(|c| c.cc.get(&controller).copied()) == Some(value)
                        && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                    if unchanged {
                        stats.skipped_unchanged += 1;
                    } else {
                        push_command(
                            &mut raw_commands,
                            config,
                            key.track_id,
                            key.channel,
                            request.to_tick,
                            Some(ev.tick),
                            Some(ev.id),
                            ReplayPhase::Pedals,
                            false,
                            false,
                            ChaseEventKind::ControlChange { controller, value },
                        )?;
                        stats.pedal_commands += 1;
                    }
                } else {
                    let unchanged = skip_diff
                        && live_ch.and_then(|c| c.cc.get(&controller).copied()) == Some(value)
                        && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                    if unchanged {
                        stats.skipped_unchanged += 1;
                    } else {
                        push_command(
                            &mut raw_commands,
                            config,
                            key.track_id,
                            key.channel,
                            request.to_tick,
                            Some(ev.tick),
                            Some(ev.id),
                            ReplayPhase::Controllers,
                            is_interp,
                            false,
                            ChaseEventKind::ControlChange { controller, value },
                        )?;
                        stats.cc_commands += 1;
                        if is_interp {
                            stats.interpolated_commands += 1;
                        }
                    }
                }
            }

            if config.chase_pitch_bend {
                if let Some((ev, value, is_interp)) = slot.pitch_bend {
                    let unchanged = skip_diff
                        && live_ch.map(|c| c.pitch_bend) == Some(value)
                        && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                    if unchanged {
                        stats.skipped_unchanged += 1;
                    } else {
                        push_command(
                            &mut raw_commands,
                            config,
                            key.track_id,
                            key.channel,
                            request.to_tick,
                            Some(ev.tick),
                            Some(ev.id),
                            ReplayPhase::PitchAndPressure,
                            is_interp,
                            false,
                            ChaseEventKind::PitchBend { value },
                        )?;
                        stats.pitch_bend_commands += 1;
                        if is_interp {
                            stats.interpolated_commands += 1;
                        }
                    }
                } else if config.reset_pitch_bend_when_missing
                    && match live_ch {
                        Some(c) => c.pitch_bend,
                        None => 0,
                    } != 0
                {
                    push_command(
                        &mut raw_commands,
                        config,
                        key.track_id,
                        key.channel,
                        request.to_tick,
                        None,
                        None,
                        ReplayPhase::PitchAndPressure,
                        false,
                        true,
                        ChaseEventKind::PitchBend { value: 0 },
                    )?;
                    stats.pitch_bend_commands += 1;
                    stats.reset_commands += 1;
                }
            }

            if config.chase_channel_pressure
                && let Some((ev, pressure, is_interp)) = slot.pressure
            {
                let unchanged = skip_diff
                    && live_ch.map(|c| c.channel_pressure) == Some(pressure)
                    && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                if unchanged {
                    stats.skipped_unchanged += 1;
                } else {
                    push_command(
                        &mut raw_commands,
                        config,
                        key.track_id,
                        key.channel,
                        request.to_tick,
                        Some(ev.tick),
                        Some(ev.id),
                        ReplayPhase::PitchAndPressure,
                        is_interp,
                        false,
                        ChaseEventKind::ChannelPressure { pressure },
                    )?;
                    stats.pressure_commands += 1;
                    if is_interp {
                        stats.interpolated_commands += 1;
                    }
                }
            }
        } else {
            if config.chase_pitch_bend
                && config.reset_pitch_bend_when_missing
                && match live_ch {
                    Some(c) => c.pitch_bend,
                    None => 0,
                } != 0
            {
                push_command(
                    &mut raw_commands,
                    config,
                    key.track_id,
                    key.channel,
                    request.to_tick,
                    None,
                    None,
                    ReplayPhase::PitchAndPressure,
                    false,
                    true,
                    ChaseEventKind::PitchBend { value: 0 },
                )?;
                stats.pitch_bend_commands += 1;
                stats.reset_commands += 1;
            }
        }

        if config.reset_unmatched_controllers {
            for (&controller, &default_val) in &config.default_cc_values {
                if config.ignored_ccs.contains(&controller) || is_system_mode_cc(controller) {
                    continue;
                }
                if !should_chase_cc(controller, config) {
                    continue;
                }
                let matched = cand.is_some_and(|c| c.cc.contains_key(&controller));
                if matched {
                    continue;
                }
                let unchanged = skip_diff
                    && live_ch.and_then(|c| c.cc.get(&controller).copied()) == Some(default_val)
                    && config.jump_policy != JumpReplayPolicy::ResetThenChase;
                if unchanged {
                    stats.skipped_unchanged += 1;
                    continue;
                }
                let phase = if is_pedal_cc(controller) {
                    ReplayPhase::Pedals
                } else {
                    ReplayPhase::Controllers
                };
                push_command(
                    &mut raw_commands,
                    config,
                    key.track_id,
                    key.channel,
                    request.to_tick,
                    None,
                    None,
                    phase,
                    false,
                    true,
                    ChaseEventKind::ControlChange {
                        controller,
                        value: default_val,
                    },
                )?;
                stats.reset_commands += 1;
                if is_pedal_cc(controller) {
                    stats.pedal_commands += 1;
                } else {
                    stats.cc_commands += 1;
                }
            }
        }
    }

    raw_commands.sort_by_key(|cmd| {
        let bank_sub_order = match cmd.kind {
            ChaseEventKind::ControlChange { controller, .. }
                if controller == CC_BANK_SELECT_MSB =>
            {
                0
            }
            ChaseEventKind::ControlChange { controller, .. }
                if controller == CC_BANK_SELECT_LSB =>
            {
                1
            }
            ChaseEventKind::ProgramChange { .. } => 2,
            ChaseEventKind::ControlChange { controller, .. } if controller == CC_RPN_MSB => 0,
            ChaseEventKind::ControlChange { controller, .. } if controller == CC_RPN_LSB => 1,
            ChaseEventKind::ControlChange { controller, .. } if controller == CC_NRPN_MSB => 2,
            ChaseEventKind::ControlChange { controller, .. } if controller == CC_NRPN_LSB => 3,
            _ => 4,
        };
        let detail_key = match cmd.kind {
            ChaseEventKind::ControlChange { controller, .. } => u32::from(controller),
            ChaseEventKind::Rpn { msb, lsb, .. } => 1000 + (u32::from(msb) << 7) + u32::from(lsb),
            ChaseEventKind::Nrpn { msb, lsb, .. } => 20000 + (u32::from(msb) << 7) + u32::from(lsb),
            ChaseEventKind::PitchBend { .. } => 40000,
            ChaseEventKind::ChannelPressure { .. } => 40001,
            ChaseEventKind::ProgramChange { .. } => 40002,
            ChaseEventKind::AllNotesOff => 50000,
            ChaseEventKind::AllSoundOff => 50001,
            ChaseEventKind::ResetAllControllers => 50002,
        };
        (
            cmd.track_id.0,
            cmd.channel,
            phase_rank(cmd.phase, config.priority_order),
            bank_sub_order,
            detail_key,
        )
    });

    for (idx, cmd) in raw_commands.iter_mut().enumerate() {
        cmd.order_index = idx;
    }

    let mut affected = BTreeSet::new();
    for cmd in &raw_commands {
        affected.insert((cmd.track_id, cmd.channel));
    }

    stats.emitted_commands = raw_commands.len();
    stats.affected_channels = affected.len();

    let mut resulting_state = live_state.clone();
    for cmd in &raw_commands {
        let key = TrackChannelKey {
            track_id: cmd.track_id,
            channel: cmd.channel,
        };
        let ch = resulting_state.channels.entry(key).or_default();
        apply_kind_to_channel_state(ch, cmd.kind, config);
    }

    let fingerprint = compute_replay_fingerprint(&raw_commands, request.to_tick);

    Ok(ReplayPlan {
        from_tick: request.from_tick,
        to_tick: request.to_tick,
        reason: request.reason,
        commands: raw_commands,
        resulting_state,
        stats,
        fingerprint,
    })
}

pub fn plan_loop_wrap_chase(
    events: &[ChaseEvent],
    active_notes: &[ActiveNoteSpan],
    live_state: &LiveMidiState,
    loop_region: LoopRegion,
    config: &ChaseConfig,
) -> Result<ReplayPlan, ChaseError> {
    if !loop_region.enabled || loop_region.start_tick >= loop_region.end_tick {
        return Err(ChaseError::InvalidLoopRegion {
            start_tick: loop_region.start_tick,
            end_tick: loop_region.end_tick,
        });
    }
    let request = TransportJumpRequest {
        from_tick: loop_region.end_tick,
        to_tick: loop_region.start_tick,
        reason: JumpReason::LoopWrap,
        active_loop: Some(loop_region),
        target_tracks: None,
        target_channels: None,
    };
    plan_transport_jump_chase(events, active_notes, live_state, &request, config)
}

pub fn verify_replay_plan(plan: &ReplayPlan, config: &ChaseConfig) -> Result<(), ChaseError> {
    validate_config(config)?;
    if plan.commands.len() > config.max_replay_events {
        return Err(ChaseError::ReplayLimitExceeded {
            count: plan.commands.len(),
            limit: config.max_replay_events,
        });
    }
    for (idx, cmd) in plan.commands.iter().enumerate() {
        if cmd.order_index != idx {
            return Err(ChaseError::ReplayInvariantViolation {
                detail: format!("指令顺序索引不连续：位置 {idx}，索引 {}", cmd.order_index),
            });
        }
        if cmd.channel > MAX_MIDI_CHANNEL {
            return Err(ChaseError::InvalidChannel {
                channel: cmd.channel,
            });
        }
        if cmd.target_tick != plan.to_tick {
            return Err(ChaseError::ReplayInvariantViolation {
                detail: format!(
                    "指令目标时间刻不一致：预期 {}，实际 {}",
                    plan.to_tick, cmd.target_tick
                ),
            });
        }
        validate_event_kind(&cmd.kind)?;
    }
    if plan.stats.emitted_commands != plan.commands.len() {
        return Err(ChaseError::ReplayInvariantViolation {
            detail: format!(
                "统计输出指令数不一致：stats={}，actual={}",
                plan.stats.emitted_commands,
                plan.commands.len()
            ),
        });
    }
    let computed = compute_replay_fingerprint(&plan.commands, plan.to_tick);
    if computed != plan.fingerprint {
        return Err(ChaseError::FingerprintMismatch {
            expected: plan.fingerprint,
            actual: computed,
        });
    }
    Ok(())
}

pub fn diff_live_states(before: &LiveMidiState, after: &LiveMidiState) -> Vec<StateDiffEntry> {
    let mut keys = BTreeSet::new();
    for &k in before.channels.keys() {
        keys.insert(k);
    }
    for &k in after.channels.keys() {
        keys.insert(k);
    }
    let default_state = ChannelState::default();
    let mut diffs = Vec::new();
    for key in keys {
        let lhs = match before.channels.get(&key) {
            Some(v) => v,
            None => &default_state,
        };
        let rhs = match after.channels.get(&key) {
            Some(v) => v,
            None => &default_state,
        };
        if lhs.pitch_bend != rhs.pitch_bend {
            diffs.push(StateDiffEntry {
                key,
                field: "pitch_bend",
                detail: format!("{} -> {}", lhs.pitch_bend, rhs.pitch_bend),
            });
        }
        if lhs.channel_pressure != rhs.channel_pressure {
            diffs.push(StateDiffEntry {
                key,
                field: "channel_pressure",
                detail: format!("{} -> {}", lhs.channel_pressure, rhs.channel_pressure),
            });
        }
        if lhs.program != rhs.program {
            diffs.push(StateDiffEntry {
                key,
                field: "program",
                detail: format!("{:?} -> {:?}", lhs.program, rhs.program),
            });
        }
        if lhs.bank_msb != rhs.bank_msb || lhs.bank_lsb != rhs.bank_lsb {
            diffs.push(StateDiffEntry {
                key,
                field: "bank",
                detail: format!(
                    "({:?},{:?}) -> ({:?},{:?})",
                    lhs.bank_msb, lhs.bank_lsb, rhs.bank_msb, rhs.bank_lsb
                ),
            });
        }
        let mut all_ccs = BTreeSet::new();
        for &cc in lhs.cc.keys() {
            all_ccs.insert(cc);
        }
        for &cc in rhs.cc.keys() {
            all_ccs.insert(cc);
        }
        for cc in all_ccs {
            let lv = lhs.cc.get(&cc).copied();
            let rv = rhs.cc.get(&cc).copied();
            if lv != rv {
                diffs.push(StateDiffEntry {
                    key,
                    field: "cc",
                    detail: format!("CC{cc}: {lv:?} -> {rv:?}"),
                });
            }
        }
        if lhs.sustain_down != rhs.sustain_down {
            diffs.push(StateDiffEntry {
                key,
                field: "sustain_down",
                detail: format!("{} -> {}", lhs.sustain_down, rhs.sustain_down),
            });
        }
    }
    diffs
}

#[cfg(test)]
mod tests;
