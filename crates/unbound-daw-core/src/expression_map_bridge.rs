use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::TrackId;
use crate::expression_map_compiler::{
    ArticulationSpanInput, CompileError, CompileTimelineOutput, CompiledMapBlueprint, LegatoConfig,
    TempoSegment, TimelineNoteInput,
};
use crate::expression_map_model::{
    ArticulationGroupId, ArticulationMode, ExpressionMapError, ExpressionMapPreset,
    ExpressionMapsStudioState, LookaheadUnit, OrchestralSectionPreset, TrackExpressionMapBinding,
    decode_expression_maps_json, encode_expression_maps_json,
};
use crate::expression_map_studio_bridge::{
    ExpressionMapExtensionHealth, compile_preset_timeline, export_preset_to_expressionmap_xml,
    expression_map_health_check, import_expressionmap_xml_blueprint,
    load_or_default_project_expression_maps, preset_by_section, preset_to_compiled_blueprint,
    store_project_expression_maps_optional,
};
use crate::model::Project;

#[derive(Debug, Clone, PartialEq)]
pub enum ExpressionMapBridgeError {
    Model(ExpressionMapError),
    Compiler(CompileError),
    PresetNotFound {
        preset_id: String,
    },
    SectionPresetNotFound {
        section_name: &'static str,
    },
    TrackBindingNotFound {
        track_id: TrackId,
    },
    TrackBindingDisabled {
        track_id: TrackId,
    },
    SlotNotFound {
        preset_id: String,
        slot_id: u32,
    },
    GroupNotFound {
        preset_id: String,
        group_id: u8,
    },
    SlotNotDirectionMode {
        slot_id: u32,
    },
    SlotGroupMismatch {
        slot_id: u32,
        expected_group_id: u8,
        actual_group_id: u8,
    },
}

impl fmt::Display for ExpressionMapBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Model(err) => write!(f, "演奏法映射模型错误：{err}"),
            Self::Compiler(err) => write!(f, "演奏法映射编译错误：{err}"),
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到指定演奏法映射预设：{preset_id}")
            }
            Self::SectionPresetNotFound { section_name } => {
                write!(f, "未找到指定声部预设：{section_name}")
            }
            Self::TrackBindingNotFound { track_id } => {
                write!(f, "轨道 {} 尚未绑定演奏法映射", track_id.get())
            }
            Self::TrackBindingDisabled { track_id } => {
                write!(f, "轨道 {} 的演奏法映射已停用", track_id.get())
            }
            Self::SlotNotFound { preset_id, slot_id } => {
                write!(f, "预设 {preset_id} 中不存在演奏法槽位 {slot_id}")
            }
            Self::GroupNotFound {
                preset_id,
                group_id,
            } => {
                write!(f, "预设 {preset_id} 中不存在互斥组 {group_id}")
            }
            Self::SlotNotDirectionMode { slot_id } => {
                write!(f, "槽位 {slot_id} 不是持续型技法，无法设为当前方向槽位")
            }
            Self::SlotGroupMismatch {
                slot_id,
                expected_group_id,
                actual_group_id,
            } => {
                write!(
                    f,
                    "槽位 {slot_id} 所属互斥组不匹配：期望 {expected_group_id}，实际 {actual_group_id}"
                )
            }
        }
    }
}

impl std::error::Error for ExpressionMapBridgeError {}

impl From<ExpressionMapError> for ExpressionMapBridgeError {
    fn from(value: ExpressionMapError) -> Self {
        Self::Model(value)
    }
}

impl From<CompileError> for ExpressionMapBridgeError {
    fn from(value: CompileError) -> Self {
        Self::Compiler(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpressionMapBridgeSnapshot {
    pub schema_version: u32,
    pub checksum_fnv1a: u64,
    pub global_lookahead_enabled: bool,
    pub preset_count: usize,
    pub binding_count: usize,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionMapBridge {
    state: ExpressionMapsStudioState,
}

impl Default for ExpressionMapBridge {
    fn default() -> Self {
        Self::new_with_builtins()
    }
}

impl ExpressionMapBridge {
    #[must_use]
    pub fn new_with_builtins() -> Self {
        Self {
            state: ExpressionMapsStudioState::default_with_builtin_presets(),
        }
    }

    pub fn from_state(state: ExpressionMapsStudioState) -> Result<Self, ExpressionMapBridgeError> {
        let checked = state.with_computed_checksum()?;
        checked.validate()?;
        Ok(Self { state: checked })
    }

    pub fn from_project(project: &Project) -> Result<Self, ExpressionMapBridgeError> {
        let state = load_or_default_project_expression_maps(project)?;
        Self::from_state(state)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), ExpressionMapBridgeError> {
        store_project_expression_maps_optional(project, Some(&self.state))?;
        Ok(())
    }

    #[must_use]
    pub fn health_check(project: &Project) -> ExpressionMapExtensionHealth {
        expression_map_health_check(project)
    }

    #[must_use]
    pub fn state(&self) -> &ExpressionMapsStudioState {
        &self.state
    }

    #[must_use]
    pub const fn global_lookahead_enabled(&self) -> bool {
        self.state.global_lookahead_enabled
    }

    pub fn set_global_lookahead_enabled(
        &mut self,
        enabled: bool,
    ) -> Result<(), ExpressionMapBridgeError> {
        self.state.global_lookahead_enabled = enabled;
        self.refresh_checksum()
    }

    pub fn snapshot(&self) -> Result<ExpressionMapBridgeSnapshot, ExpressionMapBridgeError> {
        let checksum_fnv1a = self.state.compute_checksum()?;
        let preset_count = self.state.presets.len();
        let binding_count = self.state.track_bindings.len();
        let lookahead_label = if self.state.global_lookahead_enabled {
            "提前量补偿已启用"
        } else {
            "提前量补偿已关闭"
        };
        let summary_zh = format!(
            "已加载 {preset_count} 套管弦乐演奏法预设，{binding_count} 条轨道绑定，{lookahead_label}"
        );
        Ok(ExpressionMapBridgeSnapshot {
            schema_version: self.state.schema_version,
            checksum_fnv1a,
            global_lookahead_enabled: self.state.global_lookahead_enabled,
            preset_count,
            binding_count,
            summary_zh,
        })
    }

    pub fn validate_all(&self) -> Result<(), ExpressionMapBridgeError> {
        self.state.validate()?;
        Ok(())
    }

    #[must_use]
    pub fn section_preset(&self, section: OrchestralSectionPreset) -> Option<&ExpressionMapPreset> {
        preset_by_section(&self.state, section)
    }

    #[must_use]
    pub fn preset_by_id(&self, preset_id: &str) -> Option<&ExpressionMapPreset> {
        self.state.presets.get(preset_id)
    }

    #[must_use]
    pub fn list_presets(&self) -> Vec<(&str, &str, OrchestralSectionPreset)> {
        self.state
            .presets
            .iter()
            .map(|(id, preset)| (id.as_str(), preset.name.as_str(), preset.section))
            .collect()
    }

    #[must_use]
    pub fn preset_slot_counts(&self) -> BTreeMap<String, usize> {
        self.state
            .presets
            .iter()
            .map(|(id, preset)| (id.clone(), preset.slots.len()))
            .collect()
    }

    pub fn register_preset(
        &mut self,
        preset: ExpressionMapPreset,
    ) -> Result<(), ExpressionMapBridgeError> {
        preset.validate()?;
        self.state.presets.insert(preset.preset_id.clone(), preset);
        self.refresh_checksum()
    }

    pub fn bind_track(
        &mut self,
        track_id: TrackId,
        preset_id: &str,
        enabled: bool,
        track_lookahead_override_ms: Option<f64>,
    ) -> Result<(), ExpressionMapBridgeError> {
        if !self.state.presets.contains_key(preset_id) {
            return Err(ExpressionMapBridgeError::PresetNotFound {
                preset_id: preset_id.to_string(),
            });
        }
        if let Some(override_ms) = track_lookahead_override_ms {
            LookaheadUnit::Milliseconds(override_ms)
                .validate("binding.track_lookahead_override_ms")?;
        }
        let binding = TrackExpressionMapBinding {
            preset_id: preset_id.to_string(),
            enabled,
            active_direction_slots: BTreeMap::new(),
            track_lookahead_override_ms,
        };
        binding.validate_against(track_id.get(), &self.state.presets)?;
        self.state.track_bindings.insert(track_id, binding);
        self.refresh_checksum()
    }

    pub fn unbind_track(&mut self, track_id: TrackId) -> Result<bool, ExpressionMapBridgeError> {
        let removed = self.state.track_bindings.remove(&track_id).is_some();
        if removed {
            self.refresh_checksum()?;
        }
        Ok(removed)
    }

    pub fn set_track_direction_slot(
        &mut self,
        track_id: TrackId,
        group_id: ArticulationGroupId,
        slot_id: u32,
    ) -> Result<(), ExpressionMapBridgeError> {
        let preset_id = self
            .state
            .track_bindings
            .get(&track_id)
            .ok_or(ExpressionMapBridgeError::TrackBindingNotFound { track_id })?
            .preset_id
            .clone();
        let preset = self.state.presets.get(&preset_id).ok_or_else(|| {
            ExpressionMapBridgeError::PresetNotFound {
                preset_id: preset_id.clone(),
            }
        })?;
        if !preset.groups.contains_key(&group_id) {
            return Err(ExpressionMapBridgeError::GroupNotFound {
                preset_id,
                group_id: group_id.get(),
            });
        }
        let slot = preset
            .slots
            .get(&slot_id)
            .ok_or(ExpressionMapBridgeError::SlotNotFound { preset_id, slot_id })?;
        if slot.group_id != group_id {
            return Err(ExpressionMapBridgeError::SlotGroupMismatch {
                slot_id,
                expected_group_id: group_id.get(),
                actual_group_id: slot.group_id.get(),
            });
        }
        if slot.mode != ArticulationMode::Direction {
            return Err(ExpressionMapBridgeError::SlotNotDirectionMode { slot_id });
        }
        let binding = self
            .state
            .track_bindings
            .get_mut(&track_id)
            .ok_or(ExpressionMapBridgeError::TrackBindingNotFound { track_id })?;
        binding.active_direction_slots.insert(group_id, slot_id);
        self.refresh_checksum()
    }

    pub fn clear_track_direction_slot(
        &mut self,
        track_id: TrackId,
        group_id: ArticulationGroupId,
    ) -> Result<(), ExpressionMapBridgeError> {
        let binding = self
            .state
            .track_bindings
            .get_mut(&track_id)
            .ok_or(ExpressionMapBridgeError::TrackBindingNotFound { track_id })?;
        let removed = binding.active_direction_slots.remove(&group_id).is_some();
        if removed {
            self.refresh_checksum()?;
        }
        Ok(())
    }

    pub fn active_group_ids_for_track(
        &self,
        track_id: TrackId,
    ) -> Result<BTreeSet<u8>, ExpressionMapBridgeError> {
        let binding = self
            .state
            .track_bindings
            .get(&track_id)
            .ok_or(ExpressionMapBridgeError::TrackBindingNotFound { track_id })?;
        Ok(binding
            .active_direction_slots
            .keys()
            .map(|id| id.get())
            .collect())
    }

    pub fn resolve_track_slot(
        &self,
        track_id: TrackId,
        group_id: ArticulationGroupId,
        attribute_candidates: &[u32],
    ) -> Result<Option<u32>, ExpressionMapBridgeError> {
        let (binding, preset) = self.require_enabled_track_preset(track_id)?;
        let active_dir = binding.active_direction_slots.get(&group_id).copied();
        Ok(preset.resolve_effective_slot(group_id, active_dir, attribute_candidates))
    }

    pub fn build_track_blueprint(
        &self,
        track_id: TrackId,
    ) -> Result<CompiledMapBlueprint, ExpressionMapBridgeError> {
        let (_binding, preset) = self.require_enabled_track_preset(track_id)?;
        Ok(preset_to_compiled_blueprint(
            preset,
            self.state.global_lookahead_enabled,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compile_track_timeline(
        &self,
        track_id: TrackId,
        notes: Vec<TimelineNoteInput>,
        articulation_spans: Vec<ArticulationSpanInput>,
        tempo_segments: Vec<TempoSegment>,
        ppq: u32,
        sample_rate: u32,
        floor_sample: u64,
        legato_config: LegatoConfig,
    ) -> Result<CompileTimelineOutput, ExpressionMapBridgeError> {
        let (_binding, preset) = self.require_enabled_track_preset(track_id)?;
        let output = compile_preset_timeline(
            preset,
            notes,
            articulation_spans,
            tempo_segments,
            ppq,
            sample_rate,
            floor_sample,
            legato_config,
            self.state.global_lookahead_enabled,
        )?;
        Ok(output)
    }

    pub fn export_section_xml(
        &self,
        section: OrchestralSectionPreset,
    ) -> Result<String, ExpressionMapBridgeError> {
        let preset = self.section_preset(section).ok_or(
            ExpressionMapBridgeError::SectionPresetNotFound {
                section_name: section.display_name_zh(),
            },
        )?;
        let xml = export_preset_to_expressionmap_xml(preset, self.state.global_lookahead_enabled)?;
        Ok(xml)
    }

    pub fn import_blueprint_xml(
        xml: &str,
    ) -> Result<CompiledMapBlueprint, ExpressionMapBridgeError> {
        let blueprint = import_expressionmap_xml_blueprint(xml)?;
        Ok(blueprint)
    }

    pub fn export_state_json(&self) -> Result<String, ExpressionMapBridgeError> {
        let json = encode_expression_maps_json(&self.state)?;
        Ok(json)
    }

    pub fn import_state_json(json: &str) -> Result<Self, ExpressionMapBridgeError> {
        let state = decode_expression_maps_json(json)?;
        Self::from_state(state)
    }

    fn require_enabled_track_preset(
        &self,
        track_id: TrackId,
    ) -> Result<(&TrackExpressionMapBinding, &ExpressionMapPreset), ExpressionMapBridgeError> {
        let binding = self
            .state
            .track_bindings
            .get(&track_id)
            .ok_or(ExpressionMapBridgeError::TrackBindingNotFound { track_id })?;
        if !binding.enabled {
            return Err(ExpressionMapBridgeError::TrackBindingDisabled { track_id });
        }
        let preset = self.state.presets.get(&binding.preset_id).ok_or_else(|| {
            ExpressionMapBridgeError::PresetNotFound {
                preset_id: binding.preset_id.clone(),
            }
        })?;
        Ok((binding, preset))
    }

    fn refresh_checksum(&mut self) -> Result<(), ExpressionMapBridgeError> {
        self.state.checksum_fnv1a = self.state.compute_checksum()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expression_map_compiler::DEFAULT_PPQ;

    fn sample_tempo() -> Vec<TempoSegment> {
        vec![TempoSegment {
            start_tick: 0,
            start_bpm: 120.0,
            end_bpm: None,
            time_signature_num: 4,
            time_signature_den: 4,
        }]
    }

    #[test]
    fn builtin_five_sections_load_and_validate() {
        let bridge = ExpressionMapBridge::new_with_builtins();
        assert!(bridge.validate_all().is_ok());
        assert_eq!(bridge.list_presets().len(), 5);
        for section in OrchestralSectionPreset::ALL {
            assert!(bridge.section_preset(section).is_some());
        }
        let snap = bridge.snapshot().expect("snapshot should succeed");
        assert_eq!(snap.preset_count, 5);
        assert_eq!(snap.binding_count, 0);
        assert!(snap.summary_zh.contains("5 套"));
    }

    #[test]
    fn bind_resolve_attribute_overrides_direction() {
        let mut bridge = ExpressionMapBridge::new_with_builtins();
        let preset_id = OrchestralSectionPreset::StringsSoloAndEnsemble.preset_id();
        bridge
            .bind_track(TrackId::new(10), preset_id, true, Some(12.0))
            .expect("bind should succeed");

        let preset = bridge
            .preset_by_id(preset_id)
            .expect("strings preset must exist");
        let dir_slot = preset
            .slots
            .values()
            .find(|s| s.mode == ArticulationMode::Direction)
            .expect("strings must have a direction slot");
        let attr_slot = preset
            .slots
            .values()
            .find(|s| s.mode == ArticulationMode::Attribute && s.group_id == dir_slot.group_id)
            .expect("strings must have an attribute slot in same group");
        let dir_group_id = dir_slot.group_id;
        let dir_slot_id = dir_slot.id;
        let attr_slot_id = attr_slot.id;

        bridge
            .set_track_direction_slot(TrackId::new(10), dir_group_id, dir_slot_id)
            .expect("set direction slot should succeed");
        assert!(
            bridge
                .active_group_ids_for_track(TrackId::new(10))
                .expect("group ids")
                .contains(&dir_group_id.get())
        );

        let only_dir = bridge
            .resolve_track_slot(TrackId::new(10), dir_group_id, &[])
            .expect("resolve dir");
        assert_eq!(only_dir, Some(dir_slot_id));

        let with_attr = bridge
            .resolve_track_slot(TrackId::new(10), dir_group_id, &[attr_slot_id])
            .expect("resolve attr override");
        assert_eq!(with_attr, Some(attr_slot_id));

        bridge
            .clear_track_direction_slot(TrackId::new(10), dir_group_id)
            .expect("clear direction slot");
        assert!(bridge.unbind_track(TrackId::new(10)).expect("unbind"));
        assert!(
            !bridge
                .unbind_track(TrackId::new(10))
                .expect("second unbind")
        );
    }

    #[test]
    fn compile_track_timeline_and_toggle_lookahead() {
        let mut bridge = ExpressionMapBridge::new_with_builtins();
        let preset_id = OrchestralSectionPreset::Brass.preset_id();
        bridge
            .bind_track(TrackId::new(20), preset_id, true, None)
            .expect("bind");

        let first_slot = bridge
            .preset_by_id(preset_id)
            .expect("brass preset")
            .slots
            .keys()
            .next()
            .copied()
            .expect("slot");

        let notes = vec![TimelineNoteInput {
            note_id: 1,
            start_tick: 480,
            duration_ticks: 480,
            pitch: 60,
            velocity: 100,
            channel: 0,
            attribute_slot_ids: vec![],
        }];
        let spans = vec![ArticulationSpanInput {
            start_tick: 0,
            end_tick: Some(1920),
            slot_id: first_slot,
            channel: Some(0),
        }];

        let output = bridge
            .compile_track_timeline(
                TrackId::new(20),
                notes,
                spans,
                sample_tempo(),
                DEFAULT_PPQ,
                48_000,
                0,
                LegatoConfig::default(),
            )
            .expect("compile should succeed");
        assert!(!output.events.is_empty());

        bridge
            .set_global_lookahead_enabled(false)
            .expect("disable lookahead");
        assert!(!bridge.global_lookahead_enabled());
        let bp = bridge
            .build_track_blueprint(TrackId::new(20))
            .expect("blueprint");
        assert_eq!(
            bp.slots.len(),
            bridge.preset_by_id(preset_id).expect("p").slots.len()
        );
    }

    #[test]
    fn project_and_json_and_xml_roundtrip() {
        let mut bridge = ExpressionMapBridge::new_with_builtins();
        bridge
            .bind_track(
                TrackId::new(7),
                OrchestralSectionPreset::Woodwinds.preset_id(),
                true,
                None,
            )
            .expect("bind");

        let timebase = crate::timebase::Timebase::new(
            crate::timebase::BpmMilli::new(120_000).expect("bpm"),
            crate::timebase::TimeSignature::new(4, crate::timebase::BeatUnit::Quarter)
                .expect("time signature"),
        );
        let mut project = Project::new(
            crate::patch::NonEmptyString::new("表情映射桥接测试").expect("project name"),
            timebase,
        );
        bridge.save_to_project(&mut project).expect("save project");
        let health = ExpressionMapBridge::health_check(&project);
        assert!(health.present);
        assert!(health.valid_schema);
        assert!(health.checksum_valid);
        assert_eq!(health.binding_count, 1);

        let loaded = ExpressionMapBridge::from_project(&project).expect("load project");
        assert_eq!(loaded.state().track_bindings.len(), 1);

        let json = bridge.export_state_json().expect("export json");
        let restored = ExpressionMapBridge::import_state_json(&json).expect("import json");
        assert_eq!(
            restored.state().checksum_fnv1a,
            bridge.state().checksum_fnv1a
        );
        assert!(ExpressionMapBridge::import_state_json("{broken").is_err());

        let xml = bridge
            .export_section_xml(OrchestralSectionPreset::StringsSoloAndEnsemble)
            .expect("export xml");
        let bp = ExpressionMapBridge::import_blueprint_xml(&xml).expect("import xml");
        assert!(!bp.slots.is_empty());
        assert!(ExpressionMapBridge::import_blueprint_xml("<broken").is_err());
    }

    #[test]
    fn error_paths_are_chinese_and_non_panicking() {
        let mut bridge = ExpressionMapBridge::new_with_builtins();
        let err = bridge
            .bind_track(TrackId::new(1), "missing.preset", true, None)
            .expect_err("should fail");
        assert!(err.to_string().contains("未找到指定演奏法映射预设"));

        let err2 = bridge
            .build_track_blueprint(TrackId::new(999))
            .expect_err("should fail");
        assert!(err2.to_string().contains("尚未绑定演奏法映射"));

        let preset_id = OrchestralSectionPreset::StringsSoloAndEnsemble.preset_id();
        bridge
            .bind_track(TrackId::new(2), preset_id, false, None)
            .expect("bind");
        let err3 = bridge
            .build_track_blueprint(TrackId::new(2))
            .expect_err("should fail");
        assert!(err3.to_string().contains("已停用"));
    }

    #[test]
    fn source_hygiene_guard() {
        let source = include_str!("expression_map_bridge.rs");
        let prod_section = source
            .split("#[cfg(test)]")
            .next()
            .expect("prod section must exist");

        let slash_slash = concat!("/", "/");
        let slash_star = concat!("/", "*");
        let kw_u = concat!("un", "safe");
        let kw_e = concat!("ex", "tern");
        let kw_hm = concat!("Hash", "Map");
        let kw_hs = concat!("Hash", "Set");
        assert!(!source.contains(slash_slash));
        assert!(!source.contains(slash_star));
        assert!(!source.contains(kw_u));
        assert!(!source.contains(kw_e));
        assert!(!source.contains(kw_hm));
        assert!(!source.contains(kw_hs));

        let forbidden = [
            concat!("un", "wrap("),
            concat!("ex", "pect("),
            concat!("pa", "nic!("),
            concat!("to", "do!("),
            concat!("un", "implemented!("),
        ];
        for pattern in forbidden {
            assert!(
                !prod_section.contains(pattern),
                "production code contains forbidden pattern: {pattern}"
            );
        }
    }
}
