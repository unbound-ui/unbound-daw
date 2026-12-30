use std::collections::BTreeMap;

use crate::views::expression_map_matrix_ui::copy::{
    COPY_MODE_ATTRIBUTE, COPY_MODE_DIRECTION, COPY_SECTION_BRASS, COPY_SECTION_CHOIR_HARP,
    COPY_SECTION_PERCUSSION, COPY_SECTION_STRINGS, COPY_SECTION_WOODWINDS, COPY_UNIT_MS,
    COPY_UNIT_SAMPLES, COPY_UNIT_TICKS, format_midi_note_name,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const EXPMAP_MATRIX_MAX_PRIMITIVES: usize = 1050;
pub const EXPMAP_LANE_BUDGET_RESERVE: usize = 1300;
pub const EXPMAP_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2400;

pub const MAX_MUTEX_GROUPS: usize = 8;
pub const MAX_VISIBLE_PRESETS: usize = 6;
pub const MAX_VISIBLE_MATRIX_ROWS: usize = 8;
pub const MAX_VISIBLE_REMOTE_PADS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrchestralSectionKind {
    Strings,
    Woodwinds,
    Brass,
    Percussion,
    ChoirAndHarp,
}

impl OrchestralSectionKind {
    pub const ALL: [Self; 5] = [
        Self::Strings,
        Self::Woodwinds,
        Self::Brass,
        Self::Percussion,
        Self::ChoirAndHarp,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Strings => 0,
            Self::Woodwinds => 1,
            Self::Brass => 2,
            Self::Percussion => 3,
            Self::ChoirAndHarp => 4,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Strings => COPY_SECTION_STRINGS,
            Self::Woodwinds => COPY_SECTION_WOODWINDS,
            Self::Brass => COPY_SECTION_BRASS,
            Self::Percussion => COPY_SECTION_PERCUSSION,
            Self::ChoirAndHarp => COPY_SECTION_CHOIR_HARP,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArticulationModeKind {
    Direction,
    Attribute,
}

impl ArticulationModeKind {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Direction => COPY_MODE_DIRECTION,
            Self::Attribute => COPY_MODE_ATTRIBUTE,
        }
    }

    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Direction => Self::Attribute,
            Self::Attribute => Self::Direction,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookaheadUnitKind {
    Milliseconds,
    Samples,
    Ticks,
}

impl LookaheadUnitKind {
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Milliseconds => 0,
            Self::Samples => 1,
            Self::Ticks => 2,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Milliseconds => COPY_UNIT_MS,
            Self::Samples => COPY_UNIT_SAMPLES,
            Self::Ticks => COPY_UNIT_TICKS,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Milliseconds => Self::Samples,
            Self::Samples => Self::Ticks,
            Self::Ticks => Self::Milliseconds,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatrixTriggerAction {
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

impl MatrixTriggerAction {
    #[must_use]
    pub fn short_capsule_label(&self) -> String {
        match *self {
            Self::KeyswitchNote { pitch, .. } => {
                format!("{} 键切换", format_midi_note_name(pitch))
            }
            Self::ControlChange { controller, value } => {
                format!("CC{controller}={value}")
            }
            Self::ProgramChange { program, .. } => {
                format!("音色号 {}", u16::from(program) + 1)
            }
            Self::MidiChannelRoute { channel } => {
                format!("通道 {}", u16::from(channel.min(15)) + 1)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixArticulationSlot {
    pub id: u32,
    pub name: String,
    pub short_label: String,
    pub score_symbol: String,
    pub mode: ArticulationModeKind,
    pub group_id: u8,
    pub triggers: Vec<MatrixTriggerAction>,
    pub lookahead_unit: LookaheadUnitKind,
    pub lookahead_value: f64,
    pub keyswitch_lead_ms: f64,
    pub velocity_to_cc1: bool,
    pub velocity_to_cc11: bool,
    pub legato_eligible: bool,
    pub retrigger_on_same_slot: bool,
    pub priority: u16,
}

impl MatrixArticulationSlot {
    #[must_use]
    pub fn primary_keyswitch_pitch(&self) -> Option<u8> {
        self.triggers.iter().find_map(|action| match *action {
            MatrixTriggerAction::KeyswitchNote { pitch, .. } => Some(pitch),
            _ => None,
        })
    }

    #[must_use]
    pub fn routed_channel(&self) -> u8 {
        self.triggers
            .iter()
            .find_map(|action| match *action {
                MatrixTriggerAction::MidiChannelRoute { channel } => Some(channel.min(15)),
                _ => None,
            })
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MutexGroupSpec {
    pub group_id: u8,
    pub name: String,
    pub default_slot_id: Option<u32>,
    pub active_slot_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionMapPresetItem {
    pub id: String,
    pub section: OrchestralSectionKind,
    pub name: String,
    pub is_builtin: bool,
    pub slots: Vec<MatrixArticulationSlot>,
    pub groups: [MutexGroupSpec; MAX_MUTEX_GROUPS],
    pub fnv1a_hex: String,
}

impl ExpressionMapPresetItem {
    pub fn recompute_fingerprint(&mut self) {
        let canonical = self.export_expressionmap_xml();
        let hash = fnv1a_64_bytes(canonical.as_bytes());
        self.fnv1a_hex = format!("{hash:016x}");
    }

    #[must_use]
    pub fn export_expressionmap_xml(&self) -> String {
        let mut out = String::with_capacity(1024);
        out.push_str("<InstrumentMap name=\"");
        out.push_str(&escape_xml_attr(&self.name));
        out.push_str("\" section=\"");
        out.push_str(self.section.label_zh());
        out.push_str("\">\n");
        for slot in &self.slots {
            let mode_str = match slot.mode {
                ArticulationModeKind::Direction => "direction",
                ArticulationModeKind::Attribute => "attribute",
            };
            let ks_pitch = slot.primary_keyswitch_pitch().unwrap_or(24);
            let channel = slot.routed_channel();
            let cc_pair = slot.triggers.iter().find_map(|t| match *t {
                MatrixTriggerAction::ControlChange { controller, value } => {
                    Some((controller, value))
                }
                _ => None,
            });
            out.push_str(&format!(
                "  <PSoundSlot id=\"{}\" name=\"{}\" symbol=\"{}\" mode=\"{}\" group=\"{}\" ks=\"{}\" ch=\"{}\" pre=\"{:.1}\" vel_cc1=\"{}\" vel_cc11=\"{}\" legato=\"{}\"",
                slot.id,
                escape_xml_attr(&slot.name),
                escape_xml_attr(&slot.score_symbol),
                mode_str,
                slot.group_id.clamp(1, 8),
                ks_pitch,
                channel,
                slot.lookahead_value.clamp(0.0, 2000.0),
                u8::from(slot.velocity_to_cc1),
                u8::from(slot.velocity_to_cc11),
                u8::from(slot.legato_eligible),
            ));
            if let Some((cc, val)) = cc_pair {
                out.push_str(&format!(" cc=\"{cc}\" cc_val=\"{val}\""));
            }
            out.push_str(" />\n");
        }
        out.push_str("</InstrumentMap>\n");
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveRemoteTelemetry {
    pub active_slot_id: u32,
    pub active_slot_name: String,
    pub last_keyswitch_pitch: u8,
    pub active_channel: u8,
    pub cc1_value: u8,
    pub cc11_value: u8,
    pub cc21_value: u8,
    pub cc_smooth_ms: f32,
    pub legato_overlap_ticks: u32,
    pub audition_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpressionMapRenderStats {
    pub total_primitives: usize,
    pub preset_browser_primitives: usize,
    pub matrix_table_primitives: usize,
    pub mutex_inspector_primitives: usize,
    pub remote_pads_primitives: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpressionMapMatrixAction {
    SelectSectionFilter(Option<OrchestralSectionKind>),
    SetSearchQuery(String),
    SelectPreset(usize),
    CreateCustomPreset,
    DuplicateCurrentPreset,
    TriggerImportMap,
    TriggerExportMap,
    SelectSlot(usize),
    AddArticulationSlot,
    RemoveSelectedSlot,
    MoveSelectedSlotUp,
    MoveSelectedSlotDown,
    ToggleSelectedSlotMode,
    CycleSelectedSlotGroup,
    ToggleSelectedSlotVelToCc1,
    ToggleSelectedSlotVelToCc11,
    ToggleSelectedSlotLegato,
    CycleSelectedSlotLookaheadUnit,
    AdjustSelectedSlotLookahead(i32),
    SelectMutexGroup(u8),
    SetGroupDefaultToSelectedSlot(u8),
    AdjustCcSmoothMs(i32),
    AuditionPad(usize),
    SetLiveCc { controller: u8, value: u8 },
    SetTheme(DawThemeId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionMapMatrixState {
    pub theme_id: DawThemeId,
    pub section_filter: Option<OrchestralSectionKind>,
    pub search_query: String,
    pub presets: Vec<ExpressionMapPresetItem>,
    pub selected_preset_index: usize,
    pub selected_slot_index: usize,
    pub selected_group_id: u8,
    pub telemetry: LiveRemoteTelemetry,
    pub status_notice: String,
    pub last_exported_xml: String,
    pub export_count: u32,
    pub import_count: u32,
    pub slot_id_counter: u32,
    pub group_slot_history: BTreeMap<u8, u32>,
}

impl ExpressionMapMatrixState {
    #[must_use]
    pub fn default_demo(theme_id: DawThemeId) -> Self {
        let presets = build_five_section_builtin_presets();
        let initial_slot = presets.first().and_then(|p| p.slots.first()).cloned();
        let active_slot_id = initial_slot.as_ref().map_or(1, |s| s.id);
        let active_slot_name = initial_slot
            .as_ref()
            .map_or_else(|| "连奏长音".to_owned(), |s| s.name.clone());
        let last_keyswitch_pitch = initial_slot
            .as_ref()
            .and_then(MatrixArticulationSlot::primary_keyswitch_pitch)
            .unwrap_or(24);
        let active_channel = initial_slot
            .as_ref()
            .map_or(0, MatrixArticulationSlot::routed_channel);
        let last_exported_xml = presets.first().map_or_else(
            String::new,
            ExpressionMapPresetItem::export_expressionmap_xml,
        );
        let mut group_slot_history = BTreeMap::new();
        group_slot_history.insert(1, active_slot_id);

        Self {
            theme_id,
            section_filter: None,
            search_query: String::new(),
            presets,
            selected_preset_index: 0,
            selected_slot_index: 0,
            selected_group_id: 1,
            telemetry: LiveRemoteTelemetry {
                active_slot_id,
                active_slot_name,
                last_keyswitch_pitch,
                active_channel,
                cc1_value: 92,
                cc11_value: 108,
                cc21_value: 64,
                cc_smooth_ms: 14.0,
                legato_overlap_ticks: 24,
                audition_count: 1,
            },
            status_notice: "已载入五声部管弦乐映射库".to_owned(),
            last_exported_xml,
            export_count: 0,
            import_count: 0,
            slot_id_counter: 500,
            group_slot_history,
        }
    }

    #[must_use]
    pub fn filtered_preset_indices(&self) -> Vec<usize> {
        let query = self.search_query.trim().to_lowercase();
        self.presets
            .iter()
            .enumerate()
            .filter(|(_, preset)| {
                let section_ok = self.section_filter.is_none_or(|sec| preset.section == sec);
                if !section_ok {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                if preset.name.to_lowercase().contains(&query)
                    || preset.section.label_zh().to_lowercase().contains(&query)
                {
                    return true;
                }
                preset
                    .slots
                    .iter()
                    .any(|s| s.name.to_lowercase().contains(&query))
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    #[must_use]
    pub fn current_preset(&self) -> Option<&ExpressionMapPresetItem> {
        self.presets.get(self.selected_preset_index)
    }

    #[must_use]
    pub fn current_slot(&self) -> Option<&MatrixArticulationSlot> {
        self.current_preset()
            .and_then(|preset| preset.slots.get(self.selected_slot_index))
    }

    #[must_use]
    pub fn apply_action(&self, action: &ExpressionMapMatrixAction) -> Self {
        let mut next = self.clone();
        match action {
            ExpressionMapMatrixAction::SelectSectionFilter(filter) => {
                next.section_filter = *filter;
                let filtered = next.filtered_preset_indices();
                if let Some(&first_idx) = filtered.first()
                    && !filtered.contains(&next.selected_preset_index)
                {
                    next.select_preset_in_place(first_idx);
                }
            }
            ExpressionMapMatrixAction::SetSearchQuery(query) => {
                next.search_query = query.clone();
                let filtered = next.filtered_preset_indices();
                if let Some(&first_idx) = filtered.first()
                    && !filtered.contains(&next.selected_preset_index)
                {
                    next.select_preset_in_place(first_idx);
                }
            }
            ExpressionMapMatrixAction::SelectPreset(index) => {
                if *index < next.presets.len() {
                    next.select_preset_in_place(*index);
                }
            }
            ExpressionMapMatrixAction::CreateCustomPreset => {
                let section = next
                    .section_filter
                    .unwrap_or(OrchestralSectionKind::Strings);
                let num = next.presets.len() + 1;
                let mut preset = ExpressionMapPresetItem {
                    id: format!("custom_map_{num}"),
                    section,
                    name: format!("自定义{}映射 {num}", section.label_zh()),
                    is_builtin: false,
                    slots: vec![make_slot(
                        next.alloc_slot_id(),
                        "持续长音",
                        "长音",
                        "sus",
                        ArticulationModeKind::Direction,
                        1,
                        24,
                        Some((32, 1)),
                        0,
                        45.0,
                        true,
                        true,
                        true,
                    )],
                    groups: default_mutex_groups(1),
                    fnv1a_hex: String::new(),
                };
                if let Some(first_slot) = preset.slots.first() {
                    preset.groups[0].default_slot_id = Some(first_slot.id);
                    preset.groups[0].active_slot_id = Some(first_slot.id);
                }
                preset.recompute_fingerprint();
                next.presets.push(preset);
                let new_idx = next.presets.len().saturating_sub(1);
                next.select_preset_in_place(new_idx);
                next.status_notice = "已新建自定义演奏法映射".to_owned();
            }
            ExpressionMapMatrixAction::DuplicateCurrentPreset => {
                if let Some(mut cloned) = next.current_preset().cloned() {
                    let num = next.presets.len() + 1;
                    cloned.id = format!("{}_copy_{num}", cloned.id);
                    cloned.name = format!("{} 副本", cloned.name);
                    cloned.is_builtin = false;
                    cloned.recompute_fingerprint();
                    next.presets.push(cloned);
                    let new_idx = next.presets.len().saturating_sub(1);
                    next.select_preset_in_place(new_idx);
                    next.status_notice = "已复制当前声部预设".to_owned();
                }
            }
            ExpressionMapMatrixAction::TriggerExportMap => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index) {
                    preset.recompute_fingerprint();
                    let xml = preset.export_expressionmap_xml();
                    let bytes = xml.len();
                    next.last_exported_xml = xml;
                    next.export_count = next.export_count.saturating_add(1);
                    next.status_notice = format!("已导出映射文件，共 {bytes} 字节");
                }
            }
            ExpressionMapMatrixAction::TriggerImportMap => {
                let source = next.last_exported_xml.clone();
                if let Some(parsed) = parse_expressionmap_xml(&source, next.slot_id_counter) {
                    next.slot_id_counter = next
                        .slot_id_counter
                        .saturating_add(parsed.slots.len() as u32 + 1);
                    next.import_count = next.import_count.saturating_add(1);
                    let imported_len =
                        if let Some(current) = next.presets.get_mut(next.selected_preset_index) {
                            current.slots = parsed.slots;
                            current.recompute_fingerprint();
                            Some(current.slots.len())
                        } else {
                            None
                        };
                    if let Some(count) = imported_len {
                        next.selected_slot_index = 0;
                        next.sync_telemetry_from_selected_slot();
                        next.status_notice = format!("已导入映射，共 {count} 项槽位");
                    }
                } else {
                    next.status_notice = "导入内容格式无效，已保持原映射".to_owned();
                }
            }
            ExpressionMapMatrixAction::SelectSlot(index) => {
                let count = next.current_preset().map_or(0, |p| p.slots.len());
                if *index < count {
                    next.selected_slot_index = *index;
                    if let Some(slot) = next.current_slot() {
                        next.selected_group_id = slot.group_id.clamp(1, 8);
                    }
                }
            }
            ExpressionMapMatrixAction::AddArticulationSlot => {
                let new_id = next.alloc_slot_id();
                let group_id = next.selected_group_id.clamp(1, 8);
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index) {
                    let pitch = (24u8.saturating_add((preset.slots.len() as u8) % 24)).min(127);
                    let ordinal = preset.slots.len() + 1;
                    preset.slots.push(make_slot(
                        new_id,
                        &format!("自定义技法 {ordinal}"),
                        &format!("技法{ordinal}"),
                        "art",
                        ArticulationModeKind::Direction,
                        group_id,
                        pitch,
                        Some((32, ordinal.min(127) as u8)),
                        0,
                        35.0,
                        true,
                        false,
                        false,
                    ));
                    preset.recompute_fingerprint();
                    next.selected_slot_index = preset.slots.len().saturating_sub(1);
                    next.status_notice = "已新增演奏法槽位".to_owned();
                }
            }
            ExpressionMapMatrixAction::RemoveSelectedSlot => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && next.selected_slot_index < preset.slots.len()
                    && preset.slots.len() > 1
                {
                    preset.slots.remove(next.selected_slot_index);
                    if next.selected_slot_index >= preset.slots.len() {
                        next.selected_slot_index = preset.slots.len().saturating_sub(1);
                    }
                    preset.recompute_fingerprint();
                    next.sync_telemetry_from_selected_slot();
                    next.status_notice = "已移除选中槽位".to_owned();
                }
            }
            ExpressionMapMatrixAction::MoveSelectedSlotUp => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && next.selected_slot_index > 0
                    && next.selected_slot_index < preset.slots.len()
                {
                    preset
                        .slots
                        .swap(next.selected_slot_index - 1, next.selected_slot_index);
                    next.selected_slot_index -= 1;
                    preset.recompute_fingerprint();
                }
            }
            ExpressionMapMatrixAction::MoveSelectedSlotDown => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && next.selected_slot_index + 1 < preset.slots.len()
                {
                    preset
                        .slots
                        .swap(next.selected_slot_index, next.selected_slot_index + 1);
                    next.selected_slot_index += 1;
                    preset.recompute_fingerprint();
                }
            }
            ExpressionMapMatrixAction::ToggleSelectedSlotMode => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && let Some(slot) = preset.slots.get_mut(next.selected_slot_index)
                {
                    slot.mode = slot.mode.toggled();
                    preset.recompute_fingerprint();
                }
            }
            ExpressionMapMatrixAction::CycleSelectedSlotGroup => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && let Some(slot) = preset.slots.get_mut(next.selected_slot_index)
                {
                    let next_group = if slot.group_id >= 8 {
                        1
                    } else {
                        slot.group_id + 1
                    };
                    slot.group_id = next_group;
                    next.selected_group_id = next_group;
                    preset.recompute_fingerprint();
                }
            }
            ExpressionMapMatrixAction::ToggleSelectedSlotVelToCc1 => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && let Some(slot) = preset.slots.get_mut(next.selected_slot_index)
                {
                    slot.velocity_to_cc1 = !slot.velocity_to_cc1;
                    preset.recompute_fingerprint();
                }
            }
            ExpressionMapMatrixAction::ToggleSelectedSlotVelToCc11 => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && let Some(slot) = preset.slots.get_mut(next.selected_slot_index)
                {
                    slot.velocity_to_cc11 = !slot.velocity_to_cc11;
                    preset.recompute_fingerprint();
                }
            }
            ExpressionMapMatrixAction::ToggleSelectedSlotLegato => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && let Some(slot) = preset.slots.get_mut(next.selected_slot_index)
                {
                    slot.legato_eligible = !slot.legato_eligible;
                    preset.recompute_fingerprint();
                }
            }
            ExpressionMapMatrixAction::CycleSelectedSlotLookaheadUnit => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && let Some(slot) = preset.slots.get_mut(next.selected_slot_index)
                {
                    slot.lookahead_unit = slot.lookahead_unit.next();
                    preset.recompute_fingerprint();
                }
            }
            ExpressionMapMatrixAction::AdjustSelectedSlotLookahead(delta) => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && let Some(slot) = preset.slots.get_mut(next.selected_slot_index)
                {
                    slot.lookahead_value =
                        (slot.lookahead_value + f64::from(*delta)).clamp(0.0, 250.0);
                    preset.recompute_fingerprint();
                }
            }
            ExpressionMapMatrixAction::SelectMutexGroup(group_id) => {
                next.selected_group_id = (*group_id).clamp(1, 8);
            }
            ExpressionMapMatrixAction::SetGroupDefaultToSelectedSlot(group_id) => {
                let gid = (*group_id).clamp(1, 8);
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && let Some(slot) = preset.slots.get(next.selected_slot_index)
                {
                    let slot_id = slot.id;
                    let idx = usize::from(gid - 1);
                    if let Some(group) = preset.groups.get_mut(idx) {
                        group.default_slot_id = Some(slot_id);
                    }
                    next.status_notice = format!("已将当前槽位设为第 {gid} 互斥组默认技法");
                }
            }
            ExpressionMapMatrixAction::AdjustCcSmoothMs(delta) => {
                next.telemetry.cc_smooth_ms =
                    (next.telemetry.cc_smooth_ms + (*delta as f32)).clamp(2.0, 50.0);
            }
            ExpressionMapMatrixAction::AuditionPad(pad_index) => {
                if let Some(preset) = next.presets.get_mut(next.selected_preset_index)
                    && let Some(slot) = preset.slots.get(*pad_index).cloned()
                {
                    next.selected_slot_index = *pad_index;
                    let gid = slot.group_id.clamp(1, 8);
                    next.selected_group_id = gid;
                    if let Some(group) = preset.groups.get_mut(usize::from(gid - 1)) {
                        group.active_slot_id = Some(slot.id);
                    }
                    next.group_slot_history.insert(gid, slot.id);
                    next.telemetry.active_slot_id = slot.id;
                    next.telemetry.active_slot_name = slot.name.clone();
                    next.telemetry.last_keyswitch_pitch =
                        slot.primary_keyswitch_pitch().unwrap_or(24);
                    next.telemetry.active_channel = slot.routed_channel();
                    next.telemetry.audition_count = next.telemetry.audition_count.saturating_add(1);
                    if slot.velocity_to_cc1 {
                        next.telemetry.cc1_value =
                            (84u8.saturating_add((*pad_index as u8) * 5)).min(127);
                    }
                    if slot.velocity_to_cc11 {
                        next.telemetry.cc11_value =
                            (96u8.saturating_add((*pad_index as u8) * 4)).min(127);
                    }
                    next.status_notice = format!(
                        "实时试奏：{}（{}）",
                        slot.name,
                        format_midi_note_name(next.telemetry.last_keyswitch_pitch)
                    );
                }
            }
            ExpressionMapMatrixAction::SetLiveCc { controller, value } => {
                let clamped = (*value).min(127);
                match *controller {
                    1 => next.telemetry.cc1_value = clamped,
                    11 => next.telemetry.cc11_value = clamped,
                    21 => next.telemetry.cc21_value = clamped,
                    _ => {}
                }
            }
            ExpressionMapMatrixAction::SetTheme(theme) => {
                next.theme_id = *theme;
            }
        }
        next
    }

    fn alloc_slot_id(&mut self) -> u32 {
        self.slot_id_counter = self.slot_id_counter.saturating_add(1);
        self.slot_id_counter
    }

    fn select_preset_in_place(&mut self, index: usize) {
        self.selected_preset_index = index;
        self.selected_slot_index = 0;
        if let Some(preset) = self.presets.get(index) {
            self.last_exported_xml = preset.export_expressionmap_xml();
            self.status_notice = format!("已切换至{}", preset.name);
        }
        self.sync_telemetry_from_selected_slot();
    }

    fn sync_telemetry_from_selected_slot(&mut self) {
        if let Some(slot) = self.current_slot().cloned() {
            self.selected_group_id = slot.group_id.clamp(1, 8);
            self.telemetry.active_slot_id = slot.id;
            self.telemetry.active_slot_name = slot.name.clone();
            self.telemetry.last_keyswitch_pitch = slot.primary_keyswitch_pitch().unwrap_or(24);
            self.telemetry.active_channel = slot.routed_channel();
            self.group_slot_history
                .insert(self.selected_group_id, slot.id);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedExpressionMapXml {
    pub slots: Vec<MatrixArticulationSlot>,
}

#[must_use]
pub fn parse_expressionmap_xml(xml: &str, base_slot_id: u32) -> Option<ParsedExpressionMapXml> {
    if !xml.contains("<InstrumentMap") || !xml.contains("</InstrumentMap>") {
        return None;
    }
    let mut slots = Vec::new();
    let mut next_id = base_slot_id.saturating_add(1);
    for line in xml.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("<PSoundSlot") {
            continue;
        }
        let id = extract_xml_attr(trimmed, "id")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or_else(|| {
                let current = next_id;
                next_id = next_id.saturating_add(1);
                current
            });
        let name = extract_xml_attr(trimmed, "name")?;
        let symbol = extract_xml_attr(trimmed, "symbol").unwrap_or_else(|| "sus".to_owned());
        let mode = match extract_xml_attr(trimmed, "mode").as_deref() {
            Some("attribute") => ArticulationModeKind::Attribute,
            _ => ArticulationModeKind::Direction,
        };
        let group_id = extract_xml_attr(trimmed, "group")
            .and_then(|v| v.parse::<u8>().ok())
            .map_or(1, |g| g.clamp(1, 8));
        let ks = extract_xml_attr(trimmed, "ks")
            .and_then(|v| v.parse::<u8>().ok())
            .map_or(24, |p| p.min(127));
        let ch = extract_xml_attr(trimmed, "ch")
            .and_then(|v| v.parse::<u8>().ok())
            .map_or(0, |c| c.min(15));
        let pre = extract_xml_attr(trimmed, "pre")
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
            .map_or(0.0, |v| v.clamp(0.0, 2000.0));
        let vel_cc1 = extract_xml_attr(trimmed, "vel_cc1").as_deref() == Some("1");
        let vel_cc11 = extract_xml_attr(trimmed, "vel_cc11").as_deref() == Some("1");
        let legato = extract_xml_attr(trimmed, "legato").as_deref() == Some("1");
        let cc_pair = match (
            extract_xml_attr(trimmed, "cc").and_then(|v| v.parse::<u8>().ok()),
            extract_xml_attr(trimmed, "cc_val").and_then(|v| v.parse::<u8>().ok()),
        ) {
            (Some(c), Some(v)) => Some((c.min(127), v.min(127))),
            _ => None,
        };
        let short_label = name.chars().take(4).collect::<String>();
        slots.push(make_slot(
            id,
            &name,
            &short_label,
            &symbol,
            mode,
            group_id,
            ks,
            cc_pair,
            ch,
            pre,
            vel_cc1,
            vel_cc11,
            legato,
        ));
    }
    if slots.is_empty() {
        return None;
    }
    Some(ParsedExpressionMapXml { slots })
}

fn extract_xml_attr(line: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = line.find(&needle)? + needle.len();
    let rest = line.get(start..)?;
    let end = rest.find('"')?;
    Some(unescape_xml_attr(rest.get(..end)?))
}

fn escape_xml_attr(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unescape_xml_attr(raw: &str) -> String {
    raw.replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[must_use]
pub fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn default_mutex_groups(default_g1_slot: u32) -> [MutexGroupSpec; MAX_MUTEX_GROUPS] {
    [
        MutexGroupSpec {
            group_id: 1,
            name: "主奏法组".to_owned(),
            default_slot_id: Some(default_g1_slot),
            active_slot_id: Some(default_g1_slot),
        },
        MutexGroupSpec {
            group_id: 2,
            name: "连奏与滑音".to_owned(),
            default_slot_id: None,
            active_slot_id: None,
        },
        MutexGroupSpec {
            group_id: 3,
            name: "短音与跳弓".to_owned(),
            default_slot_id: None,
            active_slot_id: None,
        },
        MutexGroupSpec {
            group_id: 4,
            name: "弱音器状态".to_owned(),
            default_slot_id: None,
            active_slot_id: None,
        },
        MutexGroupSpec {
            group_id: 5,
            name: "颤音与震音".to_owned(),
            default_slot_id: None,
            active_slot_id: None,
        },
        MutexGroupSpec {
            group_id: 6,
            name: "装饰音修饰".to_owned(),
            default_slot_id: None,
            active_slot_id: None,
        },
        MutexGroupSpec {
            group_id: 7,
            name: "音色位置".to_owned(),
            default_slot_id: None,
            active_slot_id: None,
        },
        MutexGroupSpec {
            group_id: 8,
            name: "特殊效果组".to_owned(),
            default_slot_id: None,
            active_slot_id: None,
        },
    ]
}

#[allow(clippy::too_many_arguments)]
fn make_slot(
    id: u32,
    name: &str,
    short_label: &str,
    score_symbol: &str,
    mode: ArticulationModeKind,
    group_id: u8,
    ks_pitch: u8,
    cc_pair: Option<(u8, u8)>,
    channel: u8,
    lookahead_ms: f64,
    velocity_to_cc1: bool,
    velocity_to_cc11: bool,
    legato_eligible: bool,
) -> MatrixArticulationSlot {
    let mut triggers = vec![MatrixTriggerAction::KeyswitchNote {
        pitch: ks_pitch.min(127),
        velocity: 100,
        latch: mode == ArticulationModeKind::Direction,
    }];
    if let Some((cc, val)) = cc_pair {
        triggers.push(MatrixTriggerAction::ControlChange {
            controller: cc.min(127),
            value: val.min(127),
        });
    }
    if channel > 0 {
        triggers.push(MatrixTriggerAction::MidiChannelRoute {
            channel: channel.min(15),
        });
    }
    MatrixArticulationSlot {
        id,
        name: name.to_owned(),
        short_label: short_label.to_owned(),
        score_symbol: score_symbol.to_owned(),
        mode,
        group_id: group_id.clamp(1, 8),
        triggers,
        lookahead_unit: LookaheadUnitKind::Milliseconds,
        lookahead_value: lookahead_ms.clamp(0.0, 250.0),
        keyswitch_lead_ms: 4.0,
        velocity_to_cc1,
        velocity_to_cc11,
        legato_eligible,
        retrigger_on_same_slot: false,
        priority: 100,
    }
}

fn build_five_section_builtin_presets() -> Vec<ExpressionMapPresetItem> {
    let mut strings = ExpressionMapPresetItem {
        id: "builtin_strings_ensemble".to_owned(),
        section: OrchestralSectionKind::Strings,
        name: "交响弦乐群标准映射".to_owned(),
        is_builtin: true,
        slots: vec![
            make_slot(
                101,
                "连奏长音",
                "连奏",
                "leg.",
                ArticulationModeKind::Direction,
                1,
                24,
                Some((32, 1)),
                0,
                110.0,
                true,
                true,
                true,
            ),
            make_slot(
                102,
                "持续弓法",
                "持续",
                "sus",
                ArticulationModeKind::Direction,
                1,
                25,
                Some((32, 2)),
                0,
                85.0,
                true,
                true,
                false,
            ),
            make_slot(
                103,
                "短促跳弓",
                "跳弓",
                "spic.",
                ArticulationModeKind::Attribute,
                3,
                26,
                Some((32, 14)),
                0,
                18.0,
                false,
                true,
                false,
            ),
            make_slot(
                104,
                "顿音分弓",
                "顿音",
                "stac.",
                ArticulationModeKind::Attribute,
                3,
                27,
                Some((32, 15)),
                0,
                22.0,
                false,
                true,
                false,
            ),
            make_slot(
                105,
                "拨弦奏法",
                "拨弦",
                "pizz.",
                ArticulationModeKind::Direction,
                1,
                28,
                Some((32, 20)),
                1,
                12.0,
                false,
                false,
                false,
            ),
            make_slot(
                106,
                "密集震弓",
                "震弓",
                "trem.",
                ArticulationModeKind::Direction,
                5,
                29,
                Some((32, 31)),
                0,
                60.0,
                true,
                true,
                false,
            ),
            make_slot(
                107,
                "弱音器加装",
                "弱音",
                "sord.",
                ArticulationModeKind::Direction,
                4,
                30,
                Some((32, 42)),
                0,
                40.0,
                true,
                true,
                false,
            ),
            make_slot(
                108,
                "弓背敲弦",
                "弓背",
                "col l.",
                ArticulationModeKind::Attribute,
                8,
                31,
                Some((32, 55)),
                2,
                10.0,
                false,
                false,
                false,
            ),
        ],
        groups: default_mutex_groups(101),
        fnv1a_hex: String::new(),
    };
    strings.recompute_fingerprint();

    let mut woodwinds = ExpressionMapPresetItem {
        id: "builtin_woodwinds_section".to_owned(),
        section: OrchestralSectionKind::Woodwinds,
        name: "木管声部标准映射".to_owned(),
        is_builtin: true,
        slots: vec![
            make_slot(
                201,
                "抒情连奏",
                "连奏",
                "leg.",
                ArticulationModeKind::Direction,
                1,
                24,
                Some((32, 1)),
                0,
                72.0,
                true,
                true,
                true,
            ),
            make_slot(
                202,
                "柔和长音",
                "长音",
                "sus",
                ArticulationModeKind::Direction,
                1,
                25,
                Some((32, 2)),
                0,
                58.0,
                true,
                true,
                false,
            ),
            make_slot(
                203,
                "轻快断奏",
                "断奏",
                "stac.",
                ArticulationModeKind::Attribute,
                3,
                26,
                Some((32, 10)),
                0,
                16.0,
                false,
                true,
                false,
            ),
            make_slot(
                204,
                "半音颤音",
                "半颤",
                "tr b2",
                ArticulationModeKind::Direction,
                5,
                27,
                Some((32, 24)),
                0,
                38.0,
                true,
                true,
                false,
            ),
            make_slot(
                205,
                "全音颤音",
                "全颤",
                "tr 2",
                ArticulationModeKind::Direction,
                5,
                28,
                Some((32, 25)),
                0,
                38.0,
                true,
                true,
                false,
            ),
            make_slot(
                206,
                "花舌震音",
                "花舌",
                "flz.",
                ArticulationModeKind::Direction,
                8,
                29,
                Some((32, 48)),
                1,
                28.0,
                true,
                false,
                false,
            ),
        ],
        groups: default_mutex_groups(201),
        fnv1a_hex: String::new(),
    };
    woodwinds.recompute_fingerprint();

    let mut brass = ExpressionMapPresetItem {
        id: "builtin_brass_section".to_owned(),
        section: OrchestralSectionKind::Brass,
        name: "铜管重奏宏大映射".to_owned(),
        is_builtin: true,
        slots: vec![
            make_slot(
                301,
                "辉煌长音",
                "长音",
                "sus",
                ArticulationModeKind::Direction,
                1,
                24,
                Some((32, 1)),
                0,
                95.0,
                true,
                true,
                false,
            ),
            make_slot(
                302,
                "号角连奏",
                "连奏",
                "leg.",
                ArticulationModeKind::Direction,
                2,
                25,
                Some((32, 3)),
                0,
                105.0,
                true,
                true,
                true,
            ),
            make_slot(
                303,
                "强重音突强",
                "重音",
                "marc.",
                ArticulationModeKind::Attribute,
                3,
                26,
                Some((32, 11)),
                0,
                24.0,
                true,
                true,
                false,
            ),
            make_slot(
                304,
                "短促吐音",
                "短吐",
                "stac.",
                ArticulationModeKind::Attribute,
                3,
                27,
                Some((32, 12)),
                0,
                15.0,
                false,
                true,
                false,
            ),
            make_slot(
                305,
                "炸裂强奏",
                "强奏",
                "cuiv.",
                ArticulationModeKind::Direction,
                7,
                28,
                Some((32, 36)),
                1,
                48.0,
                true,
                true,
                false,
            ),
            make_slot(
                306,
                "直筒弱音器",
                "弱音",
                "mute",
                ArticulationModeKind::Direction,
                4,
                29,
                Some((32, 44)),
                0,
                35.0,
                true,
                true,
                false,
            ),
        ],
        groups: default_mutex_groups(301),
        fnv1a_hex: String::new(),
    };
    brass.recompute_fingerprint();

    let mut percussion = ExpressionMapPresetItem {
        id: "builtin_percussion_timpani".to_owned(),
        section: OrchestralSectionKind::Percussion,
        name: "定音鼓与管弦打击乐".to_owned(),
        is_builtin: true,
        slots: vec![
            make_slot(
                401,
                "标准单槌击",
                "单击",
                "hit",
                ArticulationModeKind::Attribute,
                1,
                24,
                Some((32, 1)),
                0,
                8.0,
                false,
                true,
                false,
            ),
            make_slot(
                402,
                "密集滚奏",
                "滚奏",
                "roll",
                ArticulationModeKind::Direction,
                5,
                25,
                Some((32, 18)),
                0,
                42.0,
                true,
                true,
                false,
            ),
            make_slot(
                403,
                "渐强滚奏",
                "渐强",
                "cresc",
                ArticulationModeKind::Direction,
                5,
                26,
                Some((32, 19)),
                0,
                50.0,
                true,
                true,
                false,
            ),
            make_slot(
                404,
                "闷音止振",
                "闷音",
                "damp",
                ArticulationModeKind::Attribute,
                4,
                27,
                Some((32, 30)),
                0,
                6.0,
                false,
                false,
                false,
            ),
            make_slot(
                405,
                "鼓边敲击",
                "鼓边",
                "rim",
                ArticulationModeKind::Attribute,
                8,
                28,
                Some((32, 40)),
                1,
                5.0,
                false,
                false,
                false,
            ),
        ],
        groups: default_mutex_groups(401),
        fnv1a_hex: String::new(),
    };
    percussion.recompute_fingerprint();

    let mut choir_harp = ExpressionMapPresetItem {
        id: "builtin_choir_and_harp".to_owned(),
        section: OrchestralSectionKind::ChoirAndHarp,
        name: "交响合唱与音乐会竖琴".to_owned(),
        is_builtin: true,
        slots: vec![
            make_slot(
                451,
                "圣咏长音啊",
                "长音",
                "Ah",
                ArticulationModeKind::Direction,
                1,
                24,
                Some((32, 1)),
                0,
                125.0,
                true,
                true,
                true,
            ),
            make_slot(
                452,
                "轻声闭口哼",
                "哼鸣",
                "Mm",
                ArticulationModeKind::Direction,
                1,
                25,
                Some((32, 2)),
                0,
                98.0,
                true,
                true,
                true,
            ),
            make_slot(
                453,
                "短促音节",
                "断音",
                "stac.",
                ArticulationModeKind::Attribute,
                3,
                26,
                Some((32, 16)),
                0,
                26.0,
                false,
                true,
                false,
            ),
            make_slot(
                454,
                "竖琴自然拨",
                "拨奏",
                "ord.",
                ArticulationModeKind::Direction,
                7,
                27,
                Some((32, 22)),
                1,
                10.0,
                false,
                true,
                false,
            ),
            make_slot(
                455,
                "竖琴泛音",
                "泛音",
                "harm.",
                ArticulationModeKind::Attribute,
                7,
                28,
                Some((32, 23)),
                1,
                12.0,
                false,
                true,
                false,
            ),
        ],
        groups: default_mutex_groups(451),
        fnv1a_hex: String::new(),
    };
    choir_harp.recompute_fingerprint();

    vec![strings, woodwinds, brass, percussion, choir_harp]
}
