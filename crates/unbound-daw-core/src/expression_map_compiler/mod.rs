use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;

pub mod cc_mapper;
pub mod conflict_resolver;
pub mod error;
pub mod legato_detector;
pub mod lookahead;
pub mod xml_exchange;

#[cfg(test)]
mod tests;

pub use cc_mapper::{CcCrossfadeGenerator, evaluate_velocity_curve};
pub use conflict_resolver::{
    ConflictResolutionDiagnostic, ResolvedNoteArticulation, ResolvedTimelinePlan,
    resolve_articulation_conflicts,
};
pub use error::CompileError;
pub use legato_detector::{LegatoDetectionResult, LegatoOverlapDetector, LegatoTransition};
pub use lookahead::{CompiledTempoTimeline, LookaheadClampDiagnostic, NoteTimingResult};
pub use xml_exchange::{
    blueprint_fingerprint, decode_blueprint_json, decode_expressionmap_xml, encode_blueprint_json,
    encode_expressionmap_xml,
};

pub const MAX_MUTUAL_EXCLUSION_GROUPS: u8 = 8;
pub const MAX_TRIGGERS_PER_SLOT: usize = 8;
pub const DEFAULT_PPQ: u32 = 960;
pub const DEFAULT_KEYSWITCH_LEAD_MS: f64 = 2.0;
pub const EXPRESSION_MAP_SCHEMA_VERSION: u32 = 1;

pub const SORT_ORDER_NOTE_OFF: u8 = 5;
pub const SORT_ORDER_RELEASE_TRIGGER: u8 = 8;
pub const SORT_ORDER_KEYSWITCH_ON: u8 = 10;
pub const SORT_ORDER_KEYSWITCH_OFF: u8 = 15;
pub const SORT_ORDER_BANK_MSB: u8 = 20;
pub const SORT_ORDER_BANK_LSB: u8 = 21;
pub const SORT_ORDER_PROGRAM_CHANGE: u8 = 25;
pub const SORT_ORDER_CC: u8 = 30;
pub const SORT_ORDER_NOTE_ON: u8 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ArticulationMode {
    Attribute,
    Direction,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum LookaheadUnit {
    Milliseconds(f64),
    Samples(u32),
    Ticks(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LookaheadClampPolicy {
    ClampToFloor,
    ClampAndWarn,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LookaheadSpec {
    pub note_pre_delay: LookaheadUnit,
    pub keyswitch_lead: LookaheadUnit,
    pub clamp_policy: LookaheadClampPolicy,
}

impl Default for LookaheadSpec {
    fn default() -> Self {
        Self {
            note_pre_delay: LookaheadUnit::Milliseconds(0.0),
            keyswitch_lead: LookaheadUnit::Milliseconds(DEFAULT_KEYSWITCH_LEAD_MS),
            clamp_policy: LookaheadClampPolicy::ClampAndWarn,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TriggerAction {
    KeyswitchNote {
        pitch: u8,
        velocity: u8,
        latch: bool,
    },
    ControlChange {
        controller: u8,
        value: u8,
    },
    ProgramChange {
        bank_msb: Option<u8>,
        bank_lsb: Option<u8>,
        program: u8,
    },
    MidiChannelRoute {
        channel: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CcCurveShape {
    Linear,
    Power,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DynamicCrossfadeSpec {
    pub enable_velocity_to_cc1: bool,
    pub enable_velocity_to_cc11: bool,
    pub cc1_gamma: f64,
    pub cc1_min: u8,
    pub cc1_max: u8,
    pub cc11_floor: u8,
    pub cc11_ceil: u8,
    pub curve_shape: CcCurveShape,
    pub min_delta_threshold: u8,
    pub cc21_vibrato_default: Option<u8>,
}

impl Default for DynamicCrossfadeSpec {
    fn default() -> Self {
        Self {
            enable_velocity_to_cc1: false,
            enable_velocity_to_cc11: false,
            cc1_gamma: 1.0,
            cc1_min: 0,
            cc1_max: 127,
            cc11_floor: 0,
            cc11_ceil: 127,
            curve_shape: CcCurveShape::Linear,
            min_delta_threshold: 0,
            cc21_vibrato_default: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArticulationSlotBlueprint {
    pub id: u32,
    pub name: String,
    pub short_label: String,
    pub group_id: u8,
    pub mode: ArticulationMode,
    pub triggers: Vec<TriggerAction>,
    pub release_triggers: Vec<TriggerAction>,
    pub lookahead: LookaheadSpec,
    pub dynamic_rule: DynamicCrossfadeSpec,
    pub retrigger_on_same_slot: bool,
    pub legato_eligible: bool,
    pub priority: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArticulationGroupBlueprint {
    pub id: u8,
    pub name: String,
    pub default_slot_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledMapBlueprint {
    pub schema_version: u32,
    pub name: String,
    pub groups: BTreeMap<u8, ArticulationGroupBlueprint>,
    pub slots: BTreeMap<u32, ArticulationSlotBlueprint>,
    pub default_legato_slot_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineNoteInput {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub attribute_slot_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArticulationSpanInput {
    pub start_tick: u64,
    pub end_tick: Option<u64>,
    pub slot_id: u32,
    pub channel: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TempoSegment {
    pub start_tick: u64,
    pub start_bpm: f64,
    pub end_bpm: Option<f64>,
    pub time_signature_num: u8,
    pub time_signature_den: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegatoConfig {
    pub enabled: bool,
    pub min_overlap_ticks: u64,
    pub max_legato_interval_semitones: u8,
    pub target_legato_slot_id: Option<u32>,
    pub legato_trim_ticks: Option<u64>,
}

impl Default for LegatoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            min_overlap_ticks: 15,
            max_legato_interval_semitones: 12,
            target_legato_slot_id: None,
            legato_trim_ticks: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompileTimelineRequest {
    pub notes: Vec<TimelineNoteInput>,
    pub articulation_spans: Vec<ArticulationSpanInput>,
    pub map_blueprint: CompiledMapBlueprint,
    pub tempo_segments: Vec<TempoSegment>,
    pub ppq: u32,
    pub sample_rate: u32,
    pub floor_sample: u64,
    pub legato_config: LegatoConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CompiledMidiKind {
    KeyswitchNoteOn {
        pitch: u8,
        velocity: u8,
    },
    KeyswitchNoteOff {
        pitch: u8,
    },
    BankSelectMsb {
        value: u8,
    },
    BankSelectLsb {
        value: u8,
    },
    ProgramChange {
        program: u8,
    },
    ControlChange {
        controller: u8,
        value: u8,
    },
    NoteOn {
        note_id: u64,
        pitch: u8,
        velocity: u8,
    },
    NoteOff {
        note_id: u64,
        pitch: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledMidiEvent {
    pub sample_frame: u64,
    pub tick: i64,
    pub sort_order: u8,
    pub channel: u8,
    pub kind: CompiledMidiKind,
    pub source_slot_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CompiledCcCurvePoint {
    pub sample_frame: u64,
    pub tick: i64,
    pub channel: u8,
    pub controller: u8,
    pub midi_value: u8,
    pub normalized_value: f64,
    pub curve_shape: CcCurveShape,
    pub source_slot_id: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompileTimelineOutput {
    pub events: Vec<CompiledMidiEvent>,
    pub cc_curves: Vec<CompiledCcCurvePoint>,
    pub clamp_diagnostics: Vec<LookaheadClampDiagnostic>,
    pub legato_transitions: Vec<LegatoTransition>,
    pub conflict_diagnostics: Vec<ConflictResolutionDiagnostic>,
    pub suppressed_redundant_triggers: usize,
    pub output_fingerprint: u64,
}

pub fn validate_blueprint(blueprint: &CompiledMapBlueprint) -> Result<(), CompileError> {
    for (&group_key, group) in &blueprint.groups {
        if group_key >= MAX_MUTUAL_EXCLUSION_GROUPS {
            return Err(CompileError::InvalidGroupId {
                group_id: group_key,
                max: MAX_MUTUAL_EXCLUSION_GROUPS - 1,
            });
        }
        if group.id != group_key {
            return Err(CompileError::InvalidGroupId {
                group_id: group.id,
                max: MAX_MUTUAL_EXCLUSION_GROUPS - 1,
            });
        }
        if let Some(default_slot_id) = group.default_slot_id
            && !blueprint.slots.contains_key(&default_slot_id)
        {
            return Err(CompileError::UnknownSlotId(default_slot_id));
        }
    }

    if let Some(legato_slot_id) = blueprint.default_legato_slot_id
        && !blueprint.slots.contains_key(&legato_slot_id)
    {
        return Err(CompileError::UnknownSlotId(legato_slot_id));
    }

    for (&slot_key, slot) in &blueprint.slots {
        if slot.id != slot_key {
            return Err(CompileError::DuplicateSlotId(slot.id));
        }
        if slot.group_id >= MAX_MUTUAL_EXCLUSION_GROUPS {
            return Err(CompileError::InvalidGroupId {
                group_id: slot.group_id,
                max: MAX_MUTUAL_EXCLUSION_GROUPS - 1,
            });
        }
        if slot.triggers.len() > MAX_TRIGGERS_PER_SLOT {
            return Err(CompileError::TooManyTriggers {
                slot_id: slot.id,
                count: slot.triggers.len(),
                max: MAX_TRIGGERS_PER_SLOT,
            });
        }
        if slot.release_triggers.len() > MAX_TRIGGERS_PER_SLOT {
            return Err(CompileError::TooManyTriggers {
                slot_id: slot.id,
                count: slot.release_triggers.len(),
                max: MAX_TRIGGERS_PER_SLOT,
            });
        }
        for trigger in slot.triggers.iter().chain(slot.release_triggers.iter()) {
            validate_trigger_action(*trigger)?;
        }
        validate_lookahead(slot.id, &slot.lookahead)?;
        validate_dynamic_rule(slot.id, &slot.dynamic_rule)?;
    }

    Ok(())
}

fn validate_trigger_action(action: TriggerAction) -> Result<(), CompileError> {
    match action {
        TriggerAction::KeyswitchNote {
            pitch, velocity, ..
        } => {
            if pitch > 127 {
                return Err(CompileError::InvalidMidiValue {
                    field: "keyswitch_pitch",
                    value: u32::from(pitch),
                    max: 127,
                });
            }
            if velocity > 127 {
                return Err(CompileError::InvalidMidiValue {
                    field: "keyswitch_velocity",
                    value: u32::from(velocity),
                    max: 127,
                });
            }
        }
        TriggerAction::ControlChange { controller, value } => {
            if controller > 127 {
                return Err(CompileError::InvalidMidiValue {
                    field: "cc_controller",
                    value: u32::from(controller),
                    max: 127,
                });
            }
            if value > 127 {
                return Err(CompileError::InvalidMidiValue {
                    field: "cc_value",
                    value: u32::from(value),
                    max: 127,
                });
            }
        }
        TriggerAction::ProgramChange {
            bank_msb,
            bank_lsb,
            program,
        } => {
            if let Some(msb) = bank_msb
                && msb > 127
            {
                return Err(CompileError::InvalidMidiValue {
                    field: "bank_msb",
                    value: u32::from(msb),
                    max: 127,
                });
            }
            if let Some(lsb) = bank_lsb
                && lsb > 127
            {
                return Err(CompileError::InvalidMidiValue {
                    field: "bank_lsb",
                    value: u32::from(lsb),
                    max: 127,
                });
            }
            if program > 127 {
                return Err(CompileError::InvalidMidiValue {
                    field: "program",
                    value: u32::from(program),
                    max: 127,
                });
            }
        }
        TriggerAction::MidiChannelRoute { channel } => {
            if channel > 15 {
                return Err(CompileError::InvalidMidiValue {
                    field: "midi_channel",
                    value: u32::from(channel),
                    max: 15,
                });
            }
        }
    }
    Ok(())
}

fn validate_lookahead(slot_id: u32, spec: &LookaheadSpec) -> Result<(), CompileError> {
    if let LookaheadUnit::Milliseconds(ms) = spec.note_pre_delay
        && (!ms.is_finite() || ms < 0.0)
    {
        return Err(CompileError::InvalidLookahead {
            slot_id,
            reason: "note_pre_delay ms must be finite and non-negative".to_string(),
        });
    }
    if let LookaheadUnit::Milliseconds(ms) = spec.keyswitch_lead
        && (!ms.is_finite() || ms < 0.0)
    {
        return Err(CompileError::InvalidLookahead {
            slot_id,
            reason: "keyswitch_lead ms must be finite and non-negative".to_string(),
        });
    }
    Ok(())
}

fn validate_dynamic_rule(slot_id: u32, rule: &DynamicCrossfadeSpec) -> Result<(), CompileError> {
    if !rule.cc1_gamma.is_finite() || rule.cc1_gamma <= 0.0 {
        return Err(CompileError::InvalidDynamicRule {
            slot_id,
            reason: "cc1_gamma must be finite and positive".to_string(),
        });
    }
    if rule.cc1_min > 127 || rule.cc1_max > 127 || rule.cc1_min > rule.cc1_max {
        return Err(CompileError::InvalidDynamicRule {
            slot_id,
            reason: "cc1_min/cc1_max out of range or inverted".to_string(),
        });
    }
    if rule.cc11_floor > 127 || rule.cc11_ceil > 127 || rule.cc11_floor > rule.cc11_ceil {
        return Err(CompileError::InvalidDynamicRule {
            slot_id,
            reason: "cc11_floor/cc11_ceil out of range or inverted".to_string(),
        });
    }
    if rule.min_delta_threshold > 127 {
        return Err(CompileError::InvalidDynamicRule {
            slot_id,
            reason: "min_delta_threshold must be <= 127".to_string(),
        });
    }
    if let Some(v21) = rule.cc21_vibrato_default
        && v21 > 127
    {
        return Err(CompileError::InvalidDynamicRule {
            slot_id,
            reason: "cc21_vibrato_default must be <= 127".to_string(),
        });
    }
    Ok(())
}

fn validate_request(request: &CompileTimelineRequest) -> Result<(), CompileError> {
    if !(8_000..=384_000).contains(&request.sample_rate) {
        return Err(CompileError::InvalidSampleRate(request.sample_rate));
    }
    if request.ppq == 0 {
        return Err(CompileError::InvalidPpq(request.ppq));
    }
    validate_blueprint(&request.map_blueprint)?;

    if let Some(target_legato) = request.legato_config.target_legato_slot_id
        && !request.map_blueprint.slots.contains_key(&target_legato)
    {
        return Err(CompileError::UnknownSlotId(target_legato));
    }

    for (index, note) in request.notes.iter().enumerate() {
        if note.duration_ticks == 0 {
            return Err(CompileError::InvalidNote {
                index,
                reason: "duration_ticks must be > 0".to_string(),
            });
        }
        if note.pitch > 127 {
            return Err(CompileError::InvalidMidiValue {
                field: "note_pitch",
                value: u32::from(note.pitch),
                max: 127,
            });
        }
        if note.velocity > 127 {
            return Err(CompileError::InvalidMidiValue {
                field: "note_velocity",
                value: u32::from(note.velocity),
                max: 127,
            });
        }
        if note.channel > 15 {
            return Err(CompileError::InvalidMidiValue {
                field: "note_channel",
                value: u32::from(note.channel),
                max: 15,
            });
        }
        for &slot_id in &note.attribute_slot_ids {
            if !request.map_blueprint.slots.contains_key(&slot_id) {
                return Err(CompileError::UnknownSlotId(slot_id));
            }
        }
    }

    for (index, span) in request.articulation_spans.iter().enumerate() {
        if !request.map_blueprint.slots.contains_key(&span.slot_id) {
            return Err(CompileError::UnknownSlotId(span.slot_id));
        }
        if let Some(end_tick) = span.end_tick
            && end_tick <= span.start_tick
        {
            return Err(CompileError::InvalidSpan {
                index,
                reason: "end_tick must be greater than start_tick".to_string(),
            });
        }
        if let Some(ch) = span.channel
            && ch > 15
        {
            return Err(CompileError::InvalidMidiValue {
                field: "span_channel",
                value: u32::from(ch),
                max: 15,
            });
        }
    }

    Ok(())
}

pub fn compile_timeline(
    request: &CompileTimelineRequest,
) -> Result<CompileTimelineOutput, CompileError> {
    validate_request(request)?;

    let timeline =
        CompiledTempoTimeline::new(&request.tempo_segments, request.ppq, request.sample_rate)?;

    let legato_result = LegatoOverlapDetector::detect(
        &request.notes,
        &request.map_blueprint,
        &request.legato_config,
    )?;

    let resolved_plan = resolve_articulation_conflicts(
        &request.notes,
        &request.articulation_spans,
        &request.map_blueprint,
        &legato_result.injected_slots,
    )?;

    let mut events = Vec::new();
    let mut cc_generator = CcCrossfadeGenerator::new();
    let mut clamp_diagnostics = Vec::new();

    for resolved in &resolved_plan.notes {
        let Some(note) = request.notes.get(resolved.note_index) else {
            continue;
        };
        let effective_duration = legato_result
            .effective_durations
            .get(&resolved.note_index)
            .copied()
            .unwrap_or(note.duration_ticks);
        let note_end_tick = note.start_tick.saturating_add(effective_duration);

        let primary_slot = resolved
            .primary_slot_id
            .and_then(|id| request.map_blueprint.slots.get(&id));
        let lookahead_spec = primary_slot.map(|slot| slot.lookahead).unwrap_or_default();
        let primary_slot_id = resolved.primary_slot_id.unwrap_or(0);

        let timing = timeline.compute_note_timing(
            resolved.note_index,
            note.note_id,
            primary_slot_id,
            note.start_tick,
            note_end_tick,
            &lookahead_spec,
            request.floor_sample,
        );

        if let Some(diag) = timing.clamp_diagnostic {
            clamp_diagnostics.push(diag);
        }

        let target_channel = resolved.routed_channel;

        for &slot_id in &resolved.slots_to_trigger {
            if let Some(slot) = request.map_blueprint.slots.get(&slot_id) {
                emit_slot_triggers(
                    &mut events,
                    &slot.triggers,
                    timing.ks_sample,
                    timing.ks_tick,
                    timing.note_end_sample,
                    note_end_tick as i64,
                    target_channel,
                    slot.id,
                    false,
                );
            }
        }

        if let Some(slot) = primary_slot {
            let cc_events = cc_generator.generate_for_note(
                note.velocity,
                timing.ks_sample,
                timing.ks_tick,
                target_channel,
                slot.id,
                &slot.dynamic_rule,
            );
            events.extend(cc_events);
        }

        events.push(CompiledMidiEvent {
            sample_frame: timing.note_start_sample,
            tick: timing.note_start_tick,
            sort_order: SORT_ORDER_NOTE_ON,
            channel: target_channel,
            kind: CompiledMidiKind::NoteOn {
                note_id: note.note_id,
                pitch: note.pitch,
                velocity: note.velocity,
            },
            source_slot_id: primary_slot_id,
        });

        events.push(CompiledMidiEvent {
            sample_frame: timing.note_end_sample,
            tick: note_end_tick as i64,
            sort_order: SORT_ORDER_NOTE_OFF,
            channel: target_channel,
            kind: CompiledMidiKind::NoteOff {
                note_id: note.note_id,
                pitch: note.pitch,
            },
            source_slot_id: primary_slot_id,
        });

        for &slot_id in &resolved.active_slot_ids {
            if let Some(slot) = request.map_blueprint.slots.get(&slot_id)
                && !slot.release_triggers.is_empty()
            {
                emit_slot_triggers(
                    &mut events,
                    &slot.release_triggers,
                    timing.note_end_sample,
                    note_end_tick as i64,
                    timing.note_end_sample,
                    note_end_tick as i64,
                    target_channel,
                    slot.id,
                    true,
                );
            }
        }
    }

    events.sort_by(|a, b| {
        a.sample_frame
            .cmp(&b.sample_frame)
            .then_with(|| a.sort_order.cmp(&b.sort_order))
            .then_with(|| a.channel.cmp(&b.channel))
            .then_with(|| a.source_slot_id.cmp(&b.source_slot_id))
            .then_with(|| a.kind.cmp(&b.kind))
    });

    let cc_curves = cc_generator.into_points();
    let fingerprint = compute_output_fingerprint(&events, &cc_curves, &clamp_diagnostics);

    Ok(CompileTimelineOutput {
        events,
        cc_curves,
        clamp_diagnostics,
        legato_transitions: legato_result.transitions,
        conflict_diagnostics: resolved_plan.conflict_diagnostics,
        suppressed_redundant_triggers: resolved_plan.suppressed_redundant_triggers,
        output_fingerprint: fingerprint,
    })
}

#[allow(clippy::too_many_arguments)]
fn emit_slot_triggers(
    events: &mut Vec<CompiledMidiEvent>,
    triggers: &[TriggerAction],
    sample_frame: u64,
    tick: i64,
    note_end_sample: u64,
    note_end_tick: i64,
    channel: u8,
    slot_id: u32,
    is_release: bool,
) {
    let base_sort = if is_release {
        SORT_ORDER_RELEASE_TRIGGER
    } else {
        0
    };
    for &action in triggers {
        match action {
            TriggerAction::KeyswitchNote {
                pitch,
                velocity,
                latch,
            } => {
                events.push(CompiledMidiEvent {
                    sample_frame,
                    tick,
                    sort_order: if is_release {
                        base_sort
                    } else {
                        SORT_ORDER_KEYSWITCH_ON
                    },
                    channel,
                    kind: CompiledMidiKind::KeyswitchNoteOn { pitch, velocity },
                    source_slot_id: slot_id,
                });
                if !latch && !is_release {
                    let ks_off_sample = sample_frame.max(note_end_sample);
                    events.push(CompiledMidiEvent {
                        sample_frame: ks_off_sample,
                        tick: note_end_tick,
                        sort_order: SORT_ORDER_KEYSWITCH_OFF,
                        channel,
                        kind: CompiledMidiKind::KeyswitchNoteOff { pitch },
                        source_slot_id: slot_id,
                    });
                }
            }
            TriggerAction::ControlChange { controller, value } => {
                events.push(CompiledMidiEvent {
                    sample_frame,
                    tick,
                    sort_order: if is_release { base_sort } else { SORT_ORDER_CC },
                    channel,
                    kind: CompiledMidiKind::ControlChange { controller, value },
                    source_slot_id: slot_id,
                });
            }
            TriggerAction::ProgramChange {
                bank_msb,
                bank_lsb,
                program,
            } => {
                if let Some(msb) = bank_msb {
                    events.push(CompiledMidiEvent {
                        sample_frame,
                        tick,
                        sort_order: if is_release {
                            base_sort
                        } else {
                            SORT_ORDER_BANK_MSB
                        },
                        channel,
                        kind: CompiledMidiKind::BankSelectMsb { value: msb },
                        source_slot_id: slot_id,
                    });
                }
                if let Some(lsb) = bank_lsb {
                    events.push(CompiledMidiEvent {
                        sample_frame,
                        tick,
                        sort_order: if is_release {
                            base_sort
                        } else {
                            SORT_ORDER_BANK_LSB
                        },
                        channel,
                        kind: CompiledMidiKind::BankSelectLsb { value: lsb },
                        source_slot_id: slot_id,
                    });
                }
                events.push(CompiledMidiEvent {
                    sample_frame,
                    tick,
                    sort_order: if is_release {
                        base_sort
                    } else {
                        SORT_ORDER_PROGRAM_CHANGE
                    },
                    channel,
                    kind: CompiledMidiKind::ProgramChange { program },
                    source_slot_id: slot_id,
                });
            }
            TriggerAction::MidiChannelRoute { .. } => {}
        }
    }
}

fn compute_output_fingerprint(
    events: &[CompiledMidiEvent],
    cc_curves: &[CompiledCcCurvePoint],
    clamp_diagnostics: &[LookaheadClampDiagnostic],
) -> u64 {
    let mut bytes = Vec::new();
    if let Ok(ev_bytes) = serde_json::to_vec(events) {
        bytes.extend_from_slice(&ev_bytes);
    }
    bytes.push(0x1e);
    if let Ok(cc_bytes) = serde_json::to_vec(cc_curves) {
        bytes.extend_from_slice(&cc_bytes);
    }
    bytes.push(0x1e);
    if let Ok(diag_bytes) = serde_json::to_vec(clamp_diagnostics) {
        bytes.extend_from_slice(&diag_bytes);
    }
    fnv1a_64(&bytes)
}
