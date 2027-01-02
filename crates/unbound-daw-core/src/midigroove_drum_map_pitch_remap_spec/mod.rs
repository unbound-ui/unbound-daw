use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_PITCH_MAX: u8 = 127;
const MIDI_VELOCITY_MAX: u8 = 127;
const MIDI_CHANNEL_MIN: u8 = 1;
const MIDI_CHANNEL_MAX: u8 = 16;
const GM_PERCUSSION_CHANNEL: u8 = 10;
const MAX_ENTRIES: usize = 128;
const MAX_OUTPUT_PORTS: u8 = 15;
const MAX_CHOKE_GROUP: u8 = 16;
const VELOCITY_OFFSET_MIN: i16 = -127;
const VELOCITY_OFFSET_MAX: i16 = 127;
const MAX_QUANTIZE_GRID_TICKS: u32 = 15_360;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DrumRemapError {
    EmptyMapName,
    EmptyEntryLabel {
        input_pitch: u8,
    },
    InvalidInputPitch {
        pitch: u8,
    },
    InvalidOutputPitch {
        input_pitch: u8,
        output_pitch: u8,
    },
    InvalidChannel {
        input_pitch: u8,
        channel: u8,
    },
    InvalidOutputPort {
        input_pitch: u8,
        port_id: u8,
    },
    InvalidChokeGroup {
        input_pitch: u8,
        group: u8,
    },
    InvalidVelocityRange {
        input_pitch: u8,
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidVelocityOffset {
        input_pitch: u8,
        offset: i16,
    },
    InvalidQuantizeGridTicks {
        input_pitch: u8,
        ticks: u32,
    },
    DuplicateInputPitch {
        input_pitch: u8,
    },
    TooManyEntries {
        count: usize,
        max: usize,
    },
    OutputPitchCollision {
        output_key: OutputRouteKey,
        first_input: u8,
        second_input: u8,
    },
    ChokeGroupPortConflict {
        group: u8,
        first_port: u8,
        second_port: u8,
    },
    InvalidDefaultChannel {
        channel: u8,
    },
    InvalidDefaultPort {
        port_id: u8,
    },
    InvalidPortPolicyChannel {
        port_id: u8,
        channel: u8,
    },
    ChannelNotAllowedForPort {
        port_id: u8,
        channel: u8,
    },
    MissingMapping {
        input_pitch: u8,
    },
    InvalidNoteVelocity {
        velocity: u8,
    },
}

impl fmt::Display for DrumRemapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMapName => write!(f, "鼓组映射名称不能为空"),
            Self::EmptyEntryLabel { input_pitch } => {
                write!(f, "输入音高 {input_pitch} 的鼓组条目名称不能为空")
            }
            Self::InvalidInputPitch { pitch } => {
                write!(f, "输入音高 {pitch} 超出合法范围 0..={MIDI_PITCH_MAX}")
            }
            Self::InvalidOutputPitch {
                input_pitch,
                output_pitch,
            } => write!(
                f,
                "输入音高 {input_pitch} 的输出音高 {output_pitch} 超出合法范围 0..={MIDI_PITCH_MAX}"
            ),
            Self::InvalidChannel {
                input_pitch,
                channel,
            } => write!(
                f,
                "输入音高 {input_pitch} 的输出通道 {channel} 超出合法范围 {MIDI_CHANNEL_MIN}..={MIDI_CHANNEL_MAX}"
            ),
            Self::InvalidOutputPort {
                input_pitch,
                port_id,
            } => write!(
                f,
                "输入音高 {input_pitch} 的输出端口 {port_id} 超出合法范围 0..={MAX_OUTPUT_PORTS}"
            ),
            Self::InvalidChokeGroup { input_pitch, group } => write!(
                f,
                "输入音高 {input_pitch} 的止音组 {group} 超出合法范围 1..={MAX_CHOKE_GROUP}"
            ),
            Self::InvalidVelocityRange {
                input_pitch,
                min_velocity,
                max_velocity,
            } => write!(
                f,
                "输入音高 {input_pitch} 的力度区间 {min_velocity}..={max_velocity} 非法"
            ),
            Self::InvalidVelocityOffset {
                input_pitch,
                offset,
            } => write!(
                f,
                "输入音高 {input_pitch} 的力度偏移 {offset} 超出合法范围 {VELOCITY_OFFSET_MIN}..={VELOCITY_OFFSET_MAX}"
            ),
            Self::InvalidQuantizeGridTicks { input_pitch, ticks } => write!(
                f,
                "输入音高 {input_pitch} 的量化网格步长 {ticks} 超出合法范围 1..={MAX_QUANTIZE_GRID_TICKS}"
            ),
            Self::DuplicateInputPitch { input_pitch } => {
                write!(f, "鼓组映射中存在重复的输入音高 {input_pitch}")
            }
            Self::TooManyEntries { count, max } => {
                write!(f, "鼓组映射条目数量 {count} 超过上限 {max}")
            }
            Self::OutputPitchCollision {
                output_key,
                first_input,
                second_input,
            } => write!(
                f,
                "输出路由端口 {} 通道 {} 音高 {} 被输入音高 {first_input} 与 {second_input} 冲突占用",
                output_key.port_id, output_key.channel, output_key.pitch
            ),
            Self::ChokeGroupPortConflict {
                group,
                first_port,
                second_port,
            } => write!(
                f,
                "止音组 {group} 跨越了不同输出端口 {first_port} 与 {second_port}"
            ),
            Self::InvalidDefaultChannel { channel } => write!(
                f,
                "默认输出通道 {channel} 超出合法范围 {MIDI_CHANNEL_MIN}..={MIDI_CHANNEL_MAX}"
            ),
            Self::InvalidDefaultPort { port_id } => {
                write!(
                    f,
                    "默认输出端口 {port_id} 超出合法范围 0..={MAX_OUTPUT_PORTS}"
                )
            }
            Self::InvalidPortPolicyChannel { port_id, channel } => write!(
                f,
                "端口 {port_id} 的通道白名单包含非法通道 {channel}，合法范围为 {MIDI_CHANNEL_MIN}..={MIDI_CHANNEL_MAX}"
            ),
            Self::ChannelNotAllowedForPort { port_id, channel } => {
                write!(f, "输出端口 {port_id} 未允许路由至通道 {channel}")
            }
            Self::MissingMapping { input_pitch } => {
                write!(f, "未找到输入音高 {input_pitch} 对应的鼓组映射条目")
            }
            Self::InvalidNoteVelocity { velocity } => {
                write!(
                    f,
                    "输入音符力度 {velocity} 超出合法范围 0..={MIDI_VELOCITY_MAX}"
                )
            }
        }
    }
}

impl std::error::Error for DrumRemapError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRoutingMode {
    PassThrough,
    FixedChannel(u8),
    ForceGmPercussion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollisionPolicy {
    Reject,
    AllowMerge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnmappedPitchPolicy {
    PassThrough,
    Drop,
    Reject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OutputRouteKey {
    pub port_id: u8,
    pub channel: u8,
    pub pitch: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumMapEntry {
    pub input_pitch: u8,
    pub output_pitch: u8,
    pub label: String,
    pub channel_mode: ChannelRoutingMode,
    pub output_port: u8,
    pub velocity_min: u8,
    pub velocity_max: u8,
    pub velocity_offset: i16,
    pub choke_group: Option<u8>,
    pub muted: bool,
    pub solo: bool,
    pub quantize_grid_ticks: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumMapSpec {
    pub map_name: String,
    pub default_port: u8,
    pub default_channel: u8,
    pub allow_duplicate_outputs: CollisionPolicy,
    pub unmapped_policy: UnmappedPitchPolicy,
    pub port_allowed_channels: BTreeMap<u8, BTreeSet<u8>>,
    pub entries: Vec<DrumMapEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiNoteInput {
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub tick: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoutedDrumNote {
    pub source_pitch: u8,
    pub output_pitch: u8,
    pub output_port: u8,
    pub output_channel: u8,
    pub output_velocity: u8,
    pub tick: u64,
    pub quantized_tick: u64,
    pub choke_group: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteOutcome {
    Routed(RoutedDrumNote),
    SuppressedMuted { input_pitch: u8 },
    SuppressedSolo { input_pitch: u8 },
    SuppressedUnmapped { input_pitch: u8 },
    SuppressedVelocityGate { input_pitch: u8, velocity: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumMapAuditReport {
    pub entry_count: usize,
    pub active_count: usize,
    pub muted_count: usize,
    pub solo_count: usize,
    pub used_ports: BTreeSet<u8>,
    pub used_channels: BTreeSet<u8>,
    pub choke_groups: BTreeMap<u8, BTreeSet<u8>>,
    pub output_collision_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledDrumMap {
    by_input: BTreeMap<u8, DrumMapEntry>,
    default_port: u8,
    default_channel: u8,
    unmapped_policy: UnmappedPitchPolicy,
    port_allowed_channels: BTreeMap<u8, BTreeSet<u8>>,
    has_solo: bool,
    audit: DrumMapAuditReport,
}

pub fn max_entry_count() -> usize {
    MAX_ENTRIES
}

pub fn max_output_ports() -> u8 {
    MAX_OUTPUT_PORTS
}

pub fn midi_pitch_max() -> u8 {
    MIDI_PITCH_MAX
}

pub fn gm_percussion_channel() -> u8 {
    GM_PERCUSSION_CHANNEL
}

pub fn resolve_output_channel(mode: ChannelRoutingMode, input_channel: u8) -> u8 {
    match mode {
        ChannelRoutingMode::PassThrough => input_channel,
        ChannelRoutingMode::FixedChannel(channel) => channel,
        ChannelRoutingMode::ForceGmPercussion => GM_PERCUSSION_CHANNEL,
    }
}

pub fn apply_velocity_offset(velocity: u8, offset: i16) -> u8 {
    let adjusted = i16::from(velocity) + offset;
    adjusted.clamp(1, i16::from(MIDI_VELOCITY_MAX)) as u8
}

pub fn snap_tick_to_grid(tick: u64, grid_ticks: u32) -> u64 {
    if grid_ticks == 0 {
        return tick;
    }
    let step = u64::from(grid_ticks);
    let rem = tick % step;
    if rem * 2 >= step {
        tick.saturating_add(step - rem)
    } else {
        tick - rem
    }
}

pub fn validate_drum_map(spec: &DrumMapSpec) -> Result<DrumMapAuditReport, DrumRemapError> {
    if spec.map_name.trim().is_empty() {
        return Err(DrumRemapError::EmptyMapName);
    }
    if spec.default_port > MAX_OUTPUT_PORTS {
        return Err(DrumRemapError::InvalidDefaultPort {
            port_id: spec.default_port,
        });
    }
    if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&spec.default_channel) {
        return Err(DrumRemapError::InvalidDefaultChannel {
            channel: spec.default_channel,
        });
    }
    if spec.entries.len() > MAX_ENTRIES {
        return Err(DrumRemapError::TooManyEntries {
            count: spec.entries.len(),
            max: MAX_ENTRIES,
        });
    }

    for (port_id, allowed) in &spec.port_allowed_channels {
        if *port_id > MAX_OUTPUT_PORTS {
            return Err(DrumRemapError::InvalidDefaultPort { port_id: *port_id });
        }
        for channel in allowed {
            if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(channel) {
                return Err(DrumRemapError::InvalidPortPolicyChannel {
                    port_id: *port_id,
                    channel: *channel,
                });
            }
        }
    }

    if let Some(allowed) = spec.port_allowed_channels.get(&spec.default_port)
        && !allowed.contains(&spec.default_channel)
    {
        return Err(DrumRemapError::ChannelNotAllowedForPort {
            port_id: spec.default_port,
            channel: spec.default_channel,
        });
    }

    let mut seen_inputs = BTreeSet::new();
    let mut seen_outputs: BTreeMap<OutputRouteKey, u8> = BTreeMap::new();
    let mut choke_port_owner: BTreeMap<u8, u8> = BTreeMap::new();
    let mut choke_groups: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
    let mut used_ports = BTreeSet::new();
    let mut used_channels = BTreeSet::new();
    let mut muted_count = 0_usize;
    let mut solo_count = 0_usize;
    let mut active_count = 0_usize;
    let mut output_collision_count = 0_usize;

    for entry in &spec.entries {
        if entry.input_pitch > MIDI_PITCH_MAX {
            return Err(DrumRemapError::InvalidInputPitch {
                pitch: entry.input_pitch,
            });
        }
        if entry.output_pitch > MIDI_PITCH_MAX {
            return Err(DrumRemapError::InvalidOutputPitch {
                input_pitch: entry.input_pitch,
                output_pitch: entry.output_pitch,
            });
        }
        if entry.label.trim().is_empty() {
            return Err(DrumRemapError::EmptyEntryLabel {
                input_pitch: entry.input_pitch,
            });
        }
        if entry.output_port > MAX_OUTPUT_PORTS {
            return Err(DrumRemapError::InvalidOutputPort {
                input_pitch: entry.input_pitch,
                port_id: entry.output_port,
            });
        }
        if !(VELOCITY_OFFSET_MIN..=VELOCITY_OFFSET_MAX).contains(&entry.velocity_offset) {
            return Err(DrumRemapError::InvalidVelocityOffset {
                input_pitch: entry.input_pitch,
                offset: entry.velocity_offset,
            });
        }
        if entry.velocity_min > entry.velocity_max || entry.velocity_max > MIDI_VELOCITY_MAX {
            return Err(DrumRemapError::InvalidVelocityRange {
                input_pitch: entry.input_pitch,
                min_velocity: entry.velocity_min,
                max_velocity: entry.velocity_max,
            });
        }
        if let Some(ticks) = entry.quantize_grid_ticks
            && (ticks == 0 || ticks > MAX_QUANTIZE_GRID_TICKS)
        {
            return Err(DrumRemapError::InvalidQuantizeGridTicks {
                input_pitch: entry.input_pitch,
                ticks,
            });
        }

        let resolved_channel = resolve_output_channel(entry.channel_mode, spec.default_channel);
        if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&resolved_channel) {
            return Err(DrumRemapError::InvalidChannel {
                input_pitch: entry.input_pitch,
                channel: resolved_channel,
            });
        }
        if let Some(allowed) = spec.port_allowed_channels.get(&entry.output_port)
            && !allowed.contains(&resolved_channel)
        {
            return Err(DrumRemapError::ChannelNotAllowedForPort {
                port_id: entry.output_port,
                channel: resolved_channel,
            });
        }

        if !seen_inputs.insert(entry.input_pitch) {
            return Err(DrumRemapError::DuplicateInputPitch {
                input_pitch: entry.input_pitch,
            });
        }

        if let Some(group) = entry.choke_group {
            if group == 0 || group > MAX_CHOKE_GROUP {
                return Err(DrumRemapError::InvalidChokeGroup {
                    input_pitch: entry.input_pitch,
                    group,
                });
            }
            if let Some(existing_port) = choke_port_owner.get(&group)
                && *existing_port != entry.output_port
            {
                return Err(DrumRemapError::ChokeGroupPortConflict {
                    group,
                    first_port: *existing_port,
                    second_port: entry.output_port,
                });
            }
            choke_port_owner.insert(group, entry.output_port);
            choke_groups
                .entry(group)
                .or_default()
                .insert(entry.input_pitch);
        }

        let output_key = OutputRouteKey {
            port_id: entry.output_port,
            channel: resolved_channel,
            pitch: entry.output_pitch,
        };
        if let Some(first_input) = seen_outputs.get(&output_key) {
            if spec.allow_duplicate_outputs == CollisionPolicy::Reject {
                return Err(DrumRemapError::OutputPitchCollision {
                    output_key,
                    first_input: *first_input,
                    second_input: entry.input_pitch,
                });
            }
            output_collision_count = output_collision_count.saturating_add(1);
        } else {
            seen_outputs.insert(output_key, entry.input_pitch);
        }

        used_ports.insert(entry.output_port);
        used_channels.insert(resolved_channel);
        if entry.muted {
            muted_count = muted_count.saturating_add(1);
        } else {
            active_count = active_count.saturating_add(1);
        }
        if entry.solo {
            solo_count = solo_count.saturating_add(1);
        }
    }

    Ok(DrumMapAuditReport {
        entry_count: spec.entries.len(),
        active_count,
        muted_count,
        solo_count,
        used_ports,
        used_channels,
        choke_groups,
        output_collision_count,
    })
}

pub fn compile_drum_map(spec: &DrumMapSpec) -> Result<CompiledDrumMap, DrumRemapError> {
    let audit = validate_drum_map(spec)?;
    let mut by_input = BTreeMap::new();
    for entry in &spec.entries {
        by_input.insert(entry.input_pitch, entry.clone());
    }
    let has_solo = audit.solo_count > 0;
    Ok(CompiledDrumMap {
        by_input,
        default_port: spec.default_port,
        default_channel: spec.default_channel,
        unmapped_policy: spec.unmapped_policy,
        port_allowed_channels: spec.port_allowed_channels.clone(),
        has_solo,
        audit,
    })
}

impl CompiledDrumMap {
    pub fn audit(&self) -> &DrumMapAuditReport {
        &self.audit
    }

    pub fn route_note(&self, note: MidiNoteInput) -> Result<RouteOutcome, DrumRemapError> {
        if note.pitch > MIDI_PITCH_MAX {
            return Err(DrumRemapError::InvalidInputPitch { pitch: note.pitch });
        }
        if note.velocity > MIDI_VELOCITY_MAX {
            return Err(DrumRemapError::InvalidNoteVelocity {
                velocity: note.velocity,
            });
        }
        if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&note.channel) {
            return Err(DrumRemapError::InvalidChannel {
                input_pitch: note.pitch,
                channel: note.channel,
            });
        }

        let Some(entry) = self.by_input.get(&note.pitch) else {
            return match self.unmapped_policy {
                UnmappedPitchPolicy::PassThrough => {
                    if let Some(allowed) = self.port_allowed_channels.get(&self.default_port)
                        && !allowed.contains(&self.default_channel)
                    {
                        return Err(DrumRemapError::ChannelNotAllowedForPort {
                            port_id: self.default_port,
                            channel: self.default_channel,
                        });
                    }
                    Ok(RouteOutcome::Routed(RoutedDrumNote {
                        source_pitch: note.pitch,
                        output_pitch: note.pitch,
                        output_port: self.default_port,
                        output_channel: self.default_channel,
                        output_velocity: note.velocity,
                        tick: note.tick,
                        quantized_tick: note.tick,
                        choke_group: None,
                    }))
                }
                UnmappedPitchPolicy::Drop => Ok(RouteOutcome::SuppressedUnmapped {
                    input_pitch: note.pitch,
                }),
                UnmappedPitchPolicy::Reject => Err(DrumRemapError::MissingMapping {
                    input_pitch: note.pitch,
                }),
            };
        };

        if entry.muted {
            return Ok(RouteOutcome::SuppressedMuted {
                input_pitch: note.pitch,
            });
        }
        if self.has_solo && !entry.solo {
            return Ok(RouteOutcome::SuppressedSolo {
                input_pitch: note.pitch,
            });
        }
        if note.velocity < entry.velocity_min || note.velocity > entry.velocity_max {
            return Ok(RouteOutcome::SuppressedVelocityGate {
                input_pitch: note.pitch,
                velocity: note.velocity,
            });
        }

        let output_channel = resolve_output_channel(entry.channel_mode, note.channel);
        if let Some(allowed) = self.port_allowed_channels.get(&entry.output_port)
            && !allowed.contains(&output_channel)
        {
            return Err(DrumRemapError::ChannelNotAllowedForPort {
                port_id: entry.output_port,
                channel: output_channel,
            });
        }

        let output_velocity = if note.velocity == 0 {
            0
        } else {
            apply_velocity_offset(note.velocity, entry.velocity_offset)
        };
        let quantized_tick = match entry.quantize_grid_ticks {
            Some(grid) => snap_tick_to_grid(note.tick, grid),
            None => note.tick,
        };

        Ok(RouteOutcome::Routed(RoutedDrumNote {
            source_pitch: note.pitch,
            output_pitch: entry.output_pitch,
            output_port: entry.output_port,
            output_channel,
            output_velocity,
            tick: note.tick,
            quantized_tick,
            choke_group: entry.choke_group,
        }))
    }

    pub fn route_batch(
        &self,
        notes: &[MidiNoteInput],
    ) -> Result<Vec<RouteOutcome>, DrumRemapError> {
        let mut outcomes = Vec::with_capacity(notes.len());
        for note in notes {
            outcomes.push(self.route_note(*note)?);
        }
        Ok(outcomes)
    }

    pub fn inverse_lookup_inputs(&self, key: OutputRouteKey) -> Vec<u8> {
        let mut matches = Vec::new();
        for (input_pitch, entry) in &self.by_input {
            let resolved_channel = resolve_output_channel(entry.channel_mode, self.default_channel);
            if entry.output_port == key.port_id
                && resolved_channel == key.channel
                && entry.output_pitch == key.pitch
            {
                matches.push(*input_pitch);
            }
        }
        matches
    }
}

pub fn gm_standard_drum_map() -> DrumMapSpec {
    let presets: &[(u8, u8, &str, Option<u8>)] = &[
        (36, 36, "底鼓", None),
        (38, 38, "军鼓", None),
        (42, 42, "闭合踩镲", Some(1)),
        (44, 44, "踩踏踩镲", Some(1)),
        (45, 45, "低音通鼓", None),
        (46, 46, "开放踩镲", Some(1)),
        (47, 47, "中音通鼓", None),
        (49, 49, "碎音镲", None),
        (50, 50, "高音通鼓", None),
        (51, 51, "叮叮镲", None),
    ];

    let mut entries = Vec::with_capacity(presets.len());
    for (input_pitch, output_pitch, label, choke_group) in presets {
        entries.push(DrumMapEntry {
            input_pitch: *input_pitch,
            output_pitch: *output_pitch,
            label: (*label).to_string(),
            channel_mode: ChannelRoutingMode::ForceGmPercussion,
            output_port: 0,
            velocity_min: 1,
            velocity_max: MIDI_VELOCITY_MAX,
            velocity_offset: 0,
            choke_group: *choke_group,
            muted: false,
            solo: false,
            quantize_grid_ticks: None,
        });
    }

    DrumMapSpec {
        map_name: "标准 GM 鼓组映射".to_string(),
        default_port: 0,
        default_channel: GM_PERCUSSION_CHANNEL,
        allow_duplicate_outputs: CollisionPolicy::Reject,
        unmapped_policy: UnmappedPitchPolicy::PassThrough,
        port_allowed_channels: BTreeMap::new(),
        entries,
    }
}

#[cfg(test)]
mod tests;
