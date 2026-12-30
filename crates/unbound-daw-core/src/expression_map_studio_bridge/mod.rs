use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::expression_map_compiler::{
    ArticulationGroupBlueprint, ArticulationMode as CompilerArticulationMode,
    ArticulationSlotBlueprint, ArticulationSpanInput, CcCurveShape, CompileError,
    CompileTimelineOutput, CompileTimelineRequest, CompiledMapBlueprint, DynamicCrossfadeSpec,
    EXPRESSION_MAP_SCHEMA_VERSION, LegatoConfig, LookaheadClampPolicy as CompilerClampPolicy,
    LookaheadSpec as CompilerLookaheadSpec, LookaheadUnit as CompilerLookaheadUnit, TempoSegment,
    TimelineNoteInput, TriggerAction as CompilerTriggerAction, compile_timeline,
    decode_expressionmap_xml, encode_expressionmap_xml,
};
use crate::expression_map_model::{
    ArticulationMode as ModelArticulationMode, ArticulationSlot, DynamicCrossfadeRule,
    EXPRESSION_MAPS_STUDIO_EXTENSION_KEY, EXPRESSION_MAPS_STUDIO_SCHEMA_VERSION,
    ExpressionMapError, ExpressionMapPreset, ExpressionMapsStudioState,
    LookaheadClampPolicy as ModelClampPolicy, LookaheadCompensationSpec,
    LookaheadUnit as ModelLookaheadUnit, OrchestralSectionPreset,
    TriggerAction as ModelTriggerAction, load_expression_maps_from_project,
    load_or_default_expression_maps_from_project, save_expression_maps_to_project,
};
use crate::model::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpressionMapExtensionHealth {
    pub present: bool,
    pub valid_schema: bool,
    pub checksum_valid: bool,
    pub preset_count: usize,
    pub binding_count: usize,
    pub diagnostic: String,
}

#[must_use]
pub fn expression_map_health_check(project: &Project) -> ExpressionMapExtensionHealth {
    if !project
        .extra_fields
        .contains_key(EXPRESSION_MAPS_STUDIO_EXTENSION_KEY)
    {
        return ExpressionMapExtensionHealth {
            present: false,
            valid_schema: true,
            checksum_valid: true,
            preset_count: 0,
            binding_count: 0,
            diagnostic: "工程未启用管弦乐演奏法映射扩展，将按需载入默认五声部库".to_string(),
        };
    }

    match load_expression_maps_from_project(project) {
        Ok(Some(state)) => {
            let checksum_valid = state
                .compute_checksum()
                .map(|expected| state.checksum_fnv1a == expected)
                .unwrap_or(false);
            let schema_ok = state.schema_version == EXPRESSION_MAPS_STUDIO_SCHEMA_VERSION;
            let diagnostic = if schema_ok && checksum_valid {
                format!(
                    "校验正常：{} 套声部映射，{} 条轨道绑定",
                    state.presets.len(),
                    state.track_bindings.len()
                )
            } else {
                "演奏法映射状态校验未通过".to_string()
            };
            ExpressionMapExtensionHealth {
                present: true,
                valid_schema: schema_ok,
                checksum_valid,
                preset_count: state.presets.len(),
                binding_count: state.track_bindings.len(),
                diagnostic,
            }
        }
        Ok(None) => ExpressionMapExtensionHealth {
            present: false,
            valid_schema: true,
            checksum_valid: true,
            preset_count: 0,
            binding_count: 0,
            diagnostic: "工程未启用管弦乐演奏法映射扩展".to_string(),
        },
        Err(err) => ExpressionMapExtensionHealth {
            present: true,
            valid_schema: false,
            checksum_valid: false,
            preset_count: 0,
            binding_count: 0,
            diagnostic: format!("演奏法映射扩展解析异常：{err}"),
        },
    }
}

pub fn load_project_expression_maps(
    project: &Project,
) -> Result<Option<ExpressionMapsStudioState>, ExpressionMapError> {
    load_expression_maps_from_project(project)
}

pub fn load_or_default_project_expression_maps(
    project: &Project,
) -> Result<ExpressionMapsStudioState, ExpressionMapError> {
    load_or_default_expression_maps_from_project(project)
}

pub fn validate_expression_map_studio_state(
    state: &ExpressionMapsStudioState,
) -> Result<(), ExpressionMapError> {
    state.validate()
}

pub fn store_project_expression_maps_optional(
    project: &mut Project,
    state: Option<&ExpressionMapsStudioState>,
) -> Result<(), ExpressionMapError> {
    match state {
        Some(value) => {
            let checked = value.clone().with_computed_checksum()?;
            checked.validate()?;
            save_expression_maps_to_project(project, &checked)
        }
        None => {
            let _ = project
                .extra_fields
                .remove(EXPRESSION_MAPS_STUDIO_EXTENSION_KEY);
            Ok(())
        }
    }
}

#[must_use]
pub fn preset_by_section(
    state: &ExpressionMapsStudioState,
    section: OrchestralSectionPreset,
) -> Option<&ExpressionMapPreset> {
    state.presets.get(section.preset_id()).or_else(|| {
        state
            .presets
            .values()
            .find(|preset| preset.section == section)
    })
}

fn convert_mode(mode: ModelArticulationMode) -> CompilerArticulationMode {
    match mode {
        ModelArticulationMode::Attribute => CompilerArticulationMode::Attribute,
        ModelArticulationMode::Direction => CompilerArticulationMode::Direction,
    }
}

fn convert_lookahead_unit(unit: ModelLookaheadUnit) -> CompilerLookaheadUnit {
    match unit {
        ModelLookaheadUnit::Milliseconds(ms) => CompilerLookaheadUnit::Milliseconds(ms),
        ModelLookaheadUnit::Samples(samples) => CompilerLookaheadUnit::Samples(samples),
        ModelLookaheadUnit::Ticks(ticks) => CompilerLookaheadUnit::Ticks(ticks),
    }
}

fn convert_lookahead_spec(spec: LookaheadCompensationSpec, enabled: bool) -> CompilerLookaheadSpec {
    if !enabled {
        return CompilerLookaheadSpec {
            note_pre_delay: CompilerLookaheadUnit::Milliseconds(0.0),
            keyswitch_lead: CompilerLookaheadUnit::Milliseconds(0.0),
            clamp_policy: CompilerClampPolicy::ClampToFloor,
        };
    }
    let clamp_policy = match spec.clamp_policy {
        ModelClampPolicy::ClampToFloor => CompilerClampPolicy::ClampToFloor,
        ModelClampPolicy::DropPreDelayPreserveKeyswitch | ModelClampPolicy::RejectOnOverflow => {
            CompilerClampPolicy::ClampAndWarn
        }
    };
    CompilerLookaheadSpec {
        note_pre_delay: convert_lookahead_unit(spec.note_pre_delay),
        keyswitch_lead: convert_lookahead_unit(spec.keyswitch_lead),
        clamp_policy,
    }
}

fn convert_trigger(trigger: ModelTriggerAction) -> CompilerTriggerAction {
    match trigger {
        ModelTriggerAction::KeyswitchNote {
            pitch,
            velocity,
            latch,
        } => CompilerTriggerAction::KeyswitchNote {
            pitch,
            velocity,
            latch,
        },
        ModelTriggerAction::ControlChange { controller, value } => {
            CompilerTriggerAction::ControlChange { controller, value }
        }
        ModelTriggerAction::ProgramChange {
            bank_msb,
            bank_lsb,
            program,
        } => CompilerTriggerAction::ProgramChange {
            bank_msb,
            bank_lsb,
            program,
        },
        ModelTriggerAction::MidiChannelRoute { channel } => {
            CompilerTriggerAction::MidiChannelRoute { channel }
        }
    }
}

fn convert_dynamic_rule(rule: DynamicCrossfadeRule) -> DynamicCrossfadeSpec {
    DynamicCrossfadeSpec {
        enable_velocity_to_cc1: rule.enable_velocity_to_cc1,
        enable_velocity_to_cc11: rule.enable_velocity_to_cc11,
        cc1_gamma: rule.cc1_gamma,
        cc1_min: 0,
        cc1_max: 127,
        cc11_floor: rule.cc11_floor,
        cc11_ceil: rule.cc11_ceil,
        curve_shape: if (rule.cc1_gamma - 1.0).abs() < 1e-4 {
            CcCurveShape::Linear
        } else {
            CcCurveShape::Power
        },
        min_delta_threshold: 1,
        cc21_vibrato_default: rule.cc21_vibrato_default,
    }
}

fn convert_slot(slot: &ArticulationSlot, lookahead_enabled: bool) -> ArticulationSlotBlueprint {
    ArticulationSlotBlueprint {
        id: slot.id,
        name: slot.name.clone(),
        short_label: slot.short_label.clone(),
        group_id: slot.group_id.get(),
        mode: convert_mode(slot.mode),
        triggers: slot.triggers.iter().copied().map(convert_trigger).collect(),
        release_triggers: slot
            .release_triggers
            .iter()
            .copied()
            .map(convert_trigger)
            .collect(),
        lookahead: convert_lookahead_spec(slot.lookahead, lookahead_enabled),
        dynamic_rule: convert_dynamic_rule(slot.dynamic_rule),
        retrigger_on_same_slot: slot.retrigger_on_same_slot,
        legato_eligible: slot.legato_eligible,
        priority: slot.priority,
    }
}

#[must_use]
pub fn preset_to_compiled_blueprint(
    preset: &ExpressionMapPreset,
    global_lookahead_enabled: bool,
) -> CompiledMapBlueprint {
    let mut groups = BTreeMap::new();
    for (&group_id, group) in &preset.groups {
        groups.insert(
            group_id.get(),
            ArticulationGroupBlueprint {
                id: group.id.get(),
                name: group.name.clone(),
                default_slot_id: group.default_slot_id,
            },
        );
    }

    let mut slots = BTreeMap::new();
    let mut default_legato_slot_id = None;
    for (&slot_id, slot) in &preset.slots {
        if default_legato_slot_id.is_none() && slot.legato_eligible {
            default_legato_slot_id = Some(slot_id);
        }
        slots.insert(slot_id, convert_slot(slot, global_lookahead_enabled));
    }

    CompiledMapBlueprint {
        schema_version: EXPRESSION_MAP_SCHEMA_VERSION,
        name: preset.name.clone(),
        groups,
        slots,
        default_legato_slot_id,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn compile_preset_timeline(
    preset: &ExpressionMapPreset,
    notes: Vec<TimelineNoteInput>,
    articulation_spans: Vec<ArticulationSpanInput>,
    tempo_segments: Vec<TempoSegment>,
    ppq: u32,
    sample_rate: u32,
    floor_sample: u64,
    legato_config: LegatoConfig,
    global_lookahead_enabled: bool,
) -> Result<CompileTimelineOutput, CompileError> {
    let map_blueprint = preset_to_compiled_blueprint(preset, global_lookahead_enabled);
    let request = CompileTimelineRequest {
        notes,
        articulation_spans,
        map_blueprint,
        tempo_segments,
        ppq,
        sample_rate,
        floor_sample,
        legato_config,
    };
    compile_timeline(&request)
}

pub fn export_preset_to_expressionmap_xml(
    preset: &ExpressionMapPreset,
    global_lookahead_enabled: bool,
) -> Result<String, CompileError> {
    let blueprint = preset_to_compiled_blueprint(preset, global_lookahead_enabled);
    encode_expressionmap_xml(&blueprint)
}

pub fn import_expressionmap_xml_blueprint(xml: &str) -> Result<CompiledMapBlueprint, CompileError> {
    decode_expressionmap_xml(xml)
}

#[must_use]
pub const fn clamp_tick_to_film_cue_floor(
    note_start_tick: u64,
    lookahead_ticks: u64,
    cue_floor_tick: u64,
) -> (u64, bool) {
    let desired = note_start_tick.saturating_sub(lookahead_ticks);
    if desired < cue_floor_tick {
        (cue_floor_tick, true)
    } else {
        (desired, false)
    }
}
