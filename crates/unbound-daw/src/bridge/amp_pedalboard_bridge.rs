use std::collections::BTreeMap;
use std::fmt;

use unbound_daw_core::amp_pedalboard::{
    AmpHeadSpec, AmpRigState, AmpTopology, CabIrSource, CabModel, CabRigSpec, DualMicSpec,
    MAX_MIC_ANGLE_DEG, MAX_MIC_AXIS_OFFSET, MAX_MIC_BLEND, MAX_MIC_DELAY_MS, MAX_MIC_DISTANCE_CM,
    MAX_PEDAL_SLOTS, MIN_MIC_ANGLE_DEG, MIN_MIC_AXIS_OFFSET, MIN_MIC_BLEND, MIN_MIC_DELAY_MS,
    MIN_MIC_DISTANCE_CM, MicModel, MicPlacementSpec, OversamplingFactor, PedalKind, PedalSlotId,
    PedalSlotSpec, PedalZone, PedalboardSpec, find_factory_amp_preset, validate_amp_rig,
    validate_dual_mic, validate_mic_placement,
};

use crate::views::amp_pedalboard_studio::state::{
    AmpKnobKind, AmpPedalboardStudioState, AmpTopologyKind, CabinetModelKind, MicModelKind,
    MicPlacementState, OversamplingMode, PedalKind as UiPedalKind, PedalSlotState,
    PedalZone as UiPedalZone,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum AbChainSlot {
    #[default]
    SlotA,
    SlotB,
}

impl AbChainSlot {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SlotA => "信号链 A",
            Self::SlotB => "信号链 B",
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AmpPedalboardBridgeError {
    SlotIndexOutOfBounds { index: usize, len: usize },
    SlotLimitReached { max_slots: usize },
    PresetNotFound { preset_id: String },
    InvalidParameter { reason: String },
    CoreValidation { reason: String },
}

impl fmt::Display for AmpPedalboardBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SlotIndexOutOfBounds { index, len } => {
                write!(f, "踏板槽位索引 {index} 超出当前长度 {len}")
            }
            Self::SlotLimitReached { max_slots } => {
                write!(f, "踏板链已达到最大容量上限（{max_slots} 块）")
            }
            Self::PresetNotFound { preset_id } => {
                write!(f, "未找到编号为「{preset_id}」的原厂预设")
            }
            Self::InvalidParameter { reason } => {
                write!(f, "参数无效：{reason}")
            }
            Self::CoreValidation { reason } => {
                write!(f, "状态校验失败：{reason}")
            }
        }
    }
}

impl std::error::Error for AmpPedalboardBridgeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct AmpRigSnapshot {
    pub preset_id: Option<String>,
    pub preset_name_zh: String,
    pub enabled: bool,
    pub amp_head: AmpHeadSpec,
    pub cab_rig: CabRigSpec,
    pub pedalboard: PedalboardSpec,
    pub dry_wet_mix: f64,
    pub output_gain_db: f64,
    pub revision: u64,
}

impl AmpRigSnapshot {
    pub fn capture_from_rig(rig: &AmpRigState, preset_name_zh: String, revision: u64) -> Self {
        Self {
            preset_id: rig.active_preset_id.clone(),
            preset_name_zh,
            enabled: rig.enabled,
            amp_head: rig.amp_head.clone(),
            cab_rig: rig.cab_rig.clone(),
            pedalboard: rig.pedalboard.clone(),
            dry_wet_mix: rig.dry_wet_mix,
            output_gain_db: rig.output_gain_db,
            revision,
        }
    }

    pub fn to_rig_state(&self) -> AmpRigState {
        AmpRigState {
            enabled: self.enabled,
            active_preset_id: self.preset_id.clone(),
            amp_head: self.amp_head.clone(),
            cab_rig: self.cab_rig.clone(),
            pedalboard: self.pedalboard.clone(),
            dry_wet_mix: self.dry_wet_mix,
            output_gain_db: self.output_gain_db,
        }
    }

    pub fn summary_zh(&self) -> String {
        format!(
            "{} · {} · {} · {} · {} 块单块",
            self.preset_name_zh,
            self.amp_head.topology.display_name_zh(),
            oversampling_label_zh(self.amp_head.oversampling),
            self.cab_rig.cab_model.display_name_zh(),
            self.pedalboard.len()
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmpPedalboardBridge {
    active_slot: AbChainSlot,
    slot_a: AmpRigState,
    slot_b: AmpRigState,
    slot_a_name_zh: String,
    slot_b_name_zh: String,
    revision: u64,
    param_generation: u64,
    sync_dirty: bool,
    last_status_zh: String,
}

impl Default for AmpPedalboardBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl AmpPedalboardBridge {
    pub fn new() -> Self {
        let slot_a = AmpRigState {
            amp_head: AmpHeadSpec::for_topology(AmpTopology::AmericanClean),
            cab_rig: CabRigSpec {
                cab_model: CabModel::OpenBack1x12,
                ..CabRigSpec::default()
            },
            ..AmpRigState::default()
        };
        let slot_b = AmpRigState {
            amp_head: AmpHeadSpec::for_topology(AmpTopology::BritishCrunch),
            cab_rig: CabRigSpec {
                cab_model: CabModel::Vintage4x12,
                ..CabRigSpec::default()
            },
            ..AmpRigState::default()
        };
        Self {
            active_slot: AbChainSlot::SlotA,
            slot_a,
            slot_b,
            slot_a_name_zh: "默认清音链".to_string(),
            slot_b_name_zh: "默认过载链".to_string(),
            revision: 0,
            param_generation: 0,
            sync_dirty: false,
            last_status_zh: "音箱与踏板链桥接已就绪".to_string(),
        }
    }

    pub fn from_rigs(
        slot_a: AmpRigState,
        slot_b: AmpRigState,
    ) -> Result<Self, AmpPedalboardBridgeError> {
        validate_amp_rig(&slot_a).map_err(|err| AmpPedalboardBridgeError::CoreValidation {
            reason: err.to_string(),
        })?;
        validate_amp_rig(&slot_b).map_err(|err| AmpPedalboardBridgeError::CoreValidation {
            reason: err.to_string(),
        })?;
        Ok(Self {
            active_slot: AbChainSlot::SlotA,
            slot_a,
            slot_b,
            slot_a_name_zh: "信号链 A 预设".to_string(),
            slot_b_name_zh: "信号链 B 预设".to_string(),
            revision: 0,
            param_generation: 0,
            sync_dirty: false,
            last_status_zh: "已从配置载入双通道信号链".to_string(),
        })
    }

    pub const fn active_slot(&self) -> AbChainSlot {
        self.active_slot
    }

    pub const fn active_rig(&self) -> &AmpRigState {
        match self.active_slot {
            AbChainSlot::SlotA => &self.slot_a,
            AbChainSlot::SlotB => &self.slot_b,
        }
    }

    pub const fn inactive_rig(&self) -> &AmpRigState {
        match self.active_slot {
            AbChainSlot::SlotA => &self.slot_b,
            AbChainSlot::SlotB => &self.slot_a,
        }
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub const fn param_generation(&self) -> u64 {
        self.param_generation
    }

    pub const fn is_sync_dirty(&self) -> bool {
        self.sync_dirty
    }

    pub fn mark_synced(&mut self) {
        self.sync_dirty = false;
    }

    pub fn last_status_zh(&self) -> &str {
        &self.last_status_zh
    }

    pub fn active_slot_name_zh(&self) -> &str {
        match self.active_slot {
            AbChainSlot::SlotA => &self.slot_a_name_zh,
            AbChainSlot::SlotB => &self.slot_b_name_zh,
        }
    }

    pub fn switch_ab_slot(&mut self, slot: AbChainSlot) -> bool {
        if self.active_slot == slot {
            return false;
        }
        self.active_slot = slot;
        self.bump_generation(format!("已切换至{}", slot.label_zh()));
        true
    }

    pub fn toggle_ab_slot(&mut self) -> AbChainSlot {
        let next = self.active_slot.toggled();
        let _ = self.switch_ab_slot(next);
        next
    }

    pub fn copy_active_to_inactive(&mut self) -> u64 {
        let source_rig = self.active_rig().clone();
        let source_name = self.active_slot_name_zh().to_string();
        let target_label = self.active_slot.toggled().label_zh();
        match self.active_slot {
            AbChainSlot::SlotA => {
                self.slot_b = source_rig;
                self.slot_b_name_zh = source_name;
            }
            AbChainSlot::SlotB => {
                self.slot_a = source_rig;
                self.slot_a_name_zh = source_name;
            }
        }
        self.bump_generation(format!("已将当前设置复制至{target_label}"))
    }

    pub fn swap_ab_slots(&mut self) -> u64 {
        std::mem::swap(&mut self.slot_a, &mut self.slot_b);
        std::mem::swap(&mut self.slot_a_name_zh, &mut self.slot_b_name_zh);
        self.bump_generation("已交换信号链 A 与信号链 B 状态".to_string())
    }

    pub fn capture_snapshot(&self) -> AmpRigSnapshot {
        self.capture_slot_snapshot(self.active_slot)
    }

    pub fn capture_slot_snapshot(&self, slot: AbChainSlot) -> AmpRigSnapshot {
        match slot {
            AbChainSlot::SlotA => AmpRigSnapshot::capture_from_rig(
                &self.slot_a,
                self.slot_a_name_zh.clone(),
                self.revision,
            ),
            AbChainSlot::SlotB => AmpRigSnapshot::capture_from_rig(
                &self.slot_b,
                self.slot_b_name_zh.clone(),
                self.revision,
            ),
        }
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &AmpRigSnapshot,
    ) -> Result<u64, AmpPedalboardBridgeError> {
        let rig = snapshot.to_rig_state();
        validate_amp_rig(&rig).map_err(|err| AmpPedalboardBridgeError::CoreValidation {
            reason: err.to_string(),
        })?;
        let name = if snapshot.preset_name_zh.trim().is_empty() {
            "自定义快照".to_string()
        } else {
            snapshot.preset_name_zh.trim().to_string()
        };
        let label = name.clone();
        match self.active_slot {
            AbChainSlot::SlotA => {
                self.slot_a = rig;
                self.slot_a_name_zh = name;
            }
            AbChainSlot::SlotB => {
                self.slot_b = rig;
                self.slot_b_name_zh = name;
            }
        }
        Ok(self.bump_generation(format!("已恢复快照：{label}")))
    }

    pub fn apply_factory_preset(
        &mut self,
        preset_id: &str,
    ) -> Result<u64, AmpPedalboardBridgeError> {
        let Some(preset) = find_factory_amp_preset(preset_id) else {
            return Err(AmpPedalboardBridgeError::PresetNotFound {
                preset_id: preset_id.to_string(),
            });
        };
        validate_amp_rig(&preset.rig).map_err(|err| AmpPedalboardBridgeError::CoreValidation {
            reason: err.to_string(),
        })?;
        let name = preset.name.clone();
        match self.active_slot {
            AbChainSlot::SlotA => {
                self.slot_a = preset.rig;
                self.slot_a_name_zh = name.clone();
            }
            AbChainSlot::SlotB => {
                self.slot_b = preset.rig;
                self.slot_b_name_zh = name.clone();
            }
        }
        Ok(self.bump_generation(format!("已载入原厂预设：{name}")))
    }

    pub fn set_amp_topology(&mut self, topology: AmpTopology) -> u64 {
        let current_os = self.active_rig().amp_head.oversampling;
        let current_bypass = self.active_rig().amp_head.bypassed;
        let mut head = AmpHeadSpec::for_topology(topology);
        head.oversampling = current_os;
        head.bypassed = current_bypass;
        self.active_rig_mut().amp_head = head;
        self.bump_generation(format!("已切换箱头模型：{}", topology.display_name_zh()))
    }

    pub fn set_oversampling(&mut self, factor: OversamplingFactor) -> u64 {
        self.active_rig_mut().amp_head.oversampling = factor;
        self.bump_generation(format!(
            "已切换过采样档位：{}",
            oversampling_label_zh(factor)
        ))
    }

    pub fn cycle_oversampling(&mut self) -> OversamplingFactor {
        let next = next_oversampling_factor(self.active_rig().amp_head.oversampling);
        let _ = self.set_oversampling(next);
        next
    }

    pub fn set_cabinet_model(&mut self, model: CabModel) -> u64 {
        let rig = self.active_rig_mut();
        rig.cab_rig.cab_model = model;
        rig.cab_rig.ir_source = CabIrSource::Procedural;
        self.bump_generation(format!("已切换箱体模型：{}", model.display_name_zh()))
    }

    pub fn set_mic_placement(
        &mut self,
        is_primary: bool,
        placement: MicPlacementSpec,
    ) -> Result<u64, AmpPedalboardBridgeError> {
        let prefix = if is_primary {
            "dual_mic.mic_a"
        } else {
            "dual_mic.mic_b"
        };
        validate_mic_placement(prefix, &placement).map_err(|err| {
            AmpPedalboardBridgeError::CoreValidation {
                reason: err.to_string(),
            }
        })?;
        let model_name = placement.model.display_name_zh();
        let role_name = if is_primary { "主话筒" } else { "副话筒" };
        let dual_mic = &mut self.active_rig_mut().cab_rig.dual_mic;
        if is_primary {
            dual_mic.mic_a = placement;
        } else {
            dual_mic.mic_b = placement;
        }
        Ok(self.bump_generation(format!("已更新{role_name}摆位：{model_name}")))
    }

    pub fn set_dual_mic_blend(
        &mut self,
        blend: f64,
        delay_ms: f64,
        invert_phase: bool,
    ) -> Result<u64, AmpPedalboardBridgeError> {
        let mut candidate = self.active_rig().cab_rig.dual_mic.clone();
        candidate.blend = blend;
        candidate.mic_b_delay_ms = delay_ms;
        candidate.mic_b_invert_phase = invert_phase;
        validate_dual_mic(&candidate).map_err(|err| AmpPedalboardBridgeError::CoreValidation {
            reason: err.to_string(),
        })?;
        self.active_rig_mut().cab_rig.dual_mic = candidate;
        let phase_zh = if invert_phase { "反相" } else { "同相" };
        Ok(self.bump_generation(format!("已更新双麦混合与相位：{phase_zh}")))
    }

    pub fn add_pedal(
        &mut self,
        kind: PedalKind,
        zone: PedalZone,
    ) -> Result<PedalSlotId, AmpPedalboardBridgeError> {
        let board = &mut self.active_rig_mut().pedalboard;
        if board.len() >= MAX_PEDAL_SLOTS {
            return Err(AmpPedalboardBridgeError::SlotLimitReached {
                max_slots: MAX_PEDAL_SLOTS,
            });
        }
        let slot_id =
            board
                .allocate_slot_id()
                .map_err(|err| AmpPedalboardBridgeError::CoreValidation {
                    reason: err.to_string(),
                })?;
        let slot = PedalSlotSpec::with_defaults(slot_id, kind, zone);
        let insert_idx = match zone {
            PedalZone::PreAmp => board
                .slots
                .iter()
                .filter(|item| item.zone == PedalZone::PreAmp)
                .count(),
            PedalZone::PostAmpLoop => board.slots.len(),
        };
        board.slots.insert(insert_idx, slot);
        let _ = self.bump_generation(format!("已添加单块：{}", kind.display_name_zh()));
        Ok(slot_id)
    }

    pub fn remove_pedal_at(
        &mut self,
        index: usize,
    ) -> Result<PedalSlotSpec, AmpPedalboardBridgeError> {
        let len = self.active_rig().pedalboard.len();
        if index >= len {
            return Err(AmpPedalboardBridgeError::SlotIndexOutOfBounds { index, len });
        }
        let removed = self.active_rig_mut().pedalboard.slots.remove(index);
        let _ = self.bump_generation(format!("已移除单块：{}", removed.kind.display_name_zh()));
        Ok(removed)
    }

    pub fn reorder_pedal(
        &mut self,
        from: usize,
        to: usize,
    ) -> Result<u64, AmpPedalboardBridgeError> {
        let len = self.active_rig().pedalboard.len();
        if from >= len {
            return Err(AmpPedalboardBridgeError::SlotIndexOutOfBounds { index: from, len });
        }
        if to >= len {
            return Err(AmpPedalboardBridgeError::SlotIndexOutOfBounds { index: to, len });
        }
        if from == to {
            return Ok(self.revision);
        }
        let board = &mut self.active_rig_mut().pedalboard;
        let target_zone = board.slots[to].zone;
        let mut moved = board.slots.remove(from);
        moved.zone = target_zone;
        let label = moved.kind.display_name_zh();
        board.slots.insert(to, moved);
        Ok(self.bump_generation(format!("已将单块「{label}」重排至第 {} 槽", to + 1)))
    }

    pub fn toggle_pedal_bypass(&mut self, index: usize) -> Result<bool, AmpPedalboardBridgeError> {
        let len = self.active_rig().pedalboard.len();
        let Some(slot) = self.active_rig_mut().pedalboard.slots.get_mut(index) else {
            return Err(AmpPedalboardBridgeError::SlotIndexOutOfBounds { index, len });
        };
        slot.bypassed = !slot.bypassed;
        let bypassed = slot.bypassed;
        let label = slot.kind.display_name_zh();
        let state_zh = if bypassed { "已旁通" } else { "已启用" };
        let _ = self.bump_generation(format!("单块「{label}」{state_zh}"));
        Ok(bypassed)
    }

    pub fn set_pedal_zone(
        &mut self,
        index: usize,
        zone: PedalZone,
    ) -> Result<u64, AmpPedalboardBridgeError> {
        let len = self.active_rig().pedalboard.len();
        if index >= len {
            return Err(AmpPedalboardBridgeError::SlotIndexOutOfBounds { index, len });
        }
        let board = &mut self.active_rig_mut().pedalboard;
        let label = board.slots[index].kind.display_name_zh();
        board.slots[index].zone = zone;
        let mut pre = Vec::with_capacity(board.slots.len());
        let mut post = Vec::with_capacity(board.slots.len());
        for slot in board.slots.drain(..) {
            match slot.zone {
                PedalZone::PreAmp => pre.push(slot),
                PedalZone::PostAmpLoop => post.push(slot),
            }
        }
        pre.extend(post);
        board.slots = pre;
        let zone_zh = match zone {
            PedalZone::PreAmp => "前级回路",
            PedalZone::PostAmpLoop => "后级回路",
        };
        Ok(self.bump_generation(format!("已将单块「{label}」移至{zone_zh}")))
    }

    pub fn pedal_order_kinds(&self) -> Vec<PedalKind> {
        self.active_rig()
            .pedalboard
            .slots
            .iter()
            .map(|slot| slot.kind)
            .collect()
    }

    pub fn sync_to_studio_state(&self, view: &mut AmpPedalboardStudioState) {
        let rig = self.active_rig();
        view.amp_topology = core_topology_to_ui(rig.amp_head.topology);
        view.oversampling = core_oversampling_to_ui(rig.amp_head.oversampling);
        view.amp_bypassed = rig.amp_head.bypassed;
        view.bright_switch = rig.amp_head.bright_cap;
        view.noise_gate_enabled = rig.amp_head.noise_gate.enabled;
        view.amp_knobs
            .insert(AmpKnobKind::Gain, rig.amp_head.input_gain as f32);
        view.amp_knobs
            .insert(AmpKnobKind::Bass, rig.amp_head.bass as f32);
        view.amp_knobs
            .insert(AmpKnobKind::Middle, rig.amp_head.mid as f32);
        view.amp_knobs
            .insert(AmpKnobKind::Treble, rig.amp_head.treble as f32);
        view.amp_knobs
            .insert(AmpKnobKind::Presence, rig.amp_head.presence as f32);
        view.amp_knobs
            .insert(AmpKnobKind::Sag, rig.amp_head.sag as f32);
        let master_norm = ((rig.amp_head.master_volume_db + 48.0) / 60.0).clamp(0.0, 1.0);
        view.amp_knobs
            .insert(AmpKnobKind::Master, master_norm as f32);
        view.cabinet_model = core_cab_to_ui(rig.cab_rig.cab_model);
        view.mic_primary = core_mic_to_ui(&rig.cab_rig.dual_mic.mic_a);
        view.mic_secondary = core_mic_to_ui(&rig.cab_rig.dual_mic.mic_b);
        view.secondary_invert_phase = rig.cab_rig.dual_mic.mic_b_invert_phase;
        view.secondary_delay_ms = rig.cab_rig.dual_mic.mic_b_delay_ms as f32;
        view.mic_blend = rig.cab_rig.dual_mic.blend as f32;
        view.custom_impulse_name = match &rig.cab_rig.ir_source {
            CabIrSource::Procedural => None,
            CabIrSource::CustomWav(meta) => Some(meta.display_name.clone()),
        };
        view.pedals = rig
            .pedalboard
            .slots
            .iter()
            .map(core_pedal_slot_to_ui)
            .collect();
        view.next_slot_id = rig.pedalboard.next_slot_id.min(u32::MAX as u64) as u32;
        view.selected_pedal_index = if view.pedals.is_empty() {
            None
        } else {
            view.selected_pedal_index
                .map(|idx| idx.min(view.pedals.len() - 1))
                .or(Some(0))
        };
        view.status_notice = format!("{} · {}", self.active_slot.label_zh(), self.last_status_zh);
        view.recompute_tube_indicators();
    }

    pub fn pull_from_studio_state(
        &mut self,
        view: &AmpPedalboardStudioState,
    ) -> Result<u64, AmpPedalboardBridgeError> {
        let mut rig = self.active_rig().clone();
        rig.amp_head.topology = ui_topology_to_core(view.amp_topology);
        rig.amp_head.oversampling = ui_oversampling_to_core(view.oversampling);
        rig.amp_head.bypassed = view.amp_bypassed;
        rig.amp_head.bright_cap = view.bright_switch;
        rig.amp_head.noise_gate.enabled = view.noise_gate_enabled;
        rig.amp_head.input_gain =
            clamp_f64(f64::from(view.knob_value(AmpKnobKind::Gain)), 0.0, 1.0);
        rig.amp_head.bass = clamp_f64(f64::from(view.knob_value(AmpKnobKind::Bass)), 0.0, 1.0);
        rig.amp_head.mid = clamp_f64(f64::from(view.knob_value(AmpKnobKind::Middle)), 0.0, 1.0);
        rig.amp_head.treble = clamp_f64(f64::from(view.knob_value(AmpKnobKind::Treble)), 0.0, 1.0);
        rig.amp_head.presence =
            clamp_f64(f64::from(view.knob_value(AmpKnobKind::Presence)), 0.0, 1.0);
        rig.amp_head.sag = clamp_f64(f64::from(view.knob_value(AmpKnobKind::Sag)), 0.0, 1.0);
        let master_norm = clamp_f64(f64::from(view.knob_value(AmpKnobKind::Master)), 0.0, 1.0);
        rig.amp_head.master_volume_db = master_norm * 60.0 - 48.0;
        rig.cab_rig.cab_model = ui_cab_to_core(view.cabinet_model);
        rig.cab_rig.dual_mic = DualMicSpec {
            mic_a: ui_mic_to_core(view.mic_primary),
            mic_b: ui_mic_to_core(view.mic_secondary),
            mic_b_invert_phase: view.secondary_invert_phase,
            mic_b_delay_ms: clamp_f64(
                f64::from(view.secondary_delay_ms),
                MIN_MIC_DELAY_MS,
                MAX_MIC_DELAY_MS,
            ),
            blend: clamp_f64(f64::from(view.mic_blend), MIN_MIC_BLEND, MAX_MIC_BLEND),
        };
        let mut slots = Vec::with_capacity(view.pedals.len().min(MAX_PEDAL_SLOTS));
        let mut max_id = 0u64;
        for (idx, ui_slot) in view.pedals.iter().take(MAX_PEDAL_SLOTS).enumerate() {
            let raw_id = u64::from(ui_slot.slot_id).max((idx + 1) as u64);
            let slot_id = if raw_id <= max_id { max_id + 1 } else { raw_id };
            max_id = max_id.max(slot_id);
            slots.push(ui_pedal_slot_to_core(ui_slot, PedalSlotId::new(slot_id)));
        }
        rig.pedalboard = PedalboardSpec {
            slots,
            next_slot_id: max_id.saturating_add(1).max(1),
        };
        validate_amp_rig(&rig).map_err(|err| AmpPedalboardBridgeError::CoreValidation {
            reason: err.to_string(),
        })?;
        match self.active_slot {
            AbChainSlot::SlotA => self.slot_a = rig,
            AbChainSlot::SlotB => self.slot_b = rig,
        }
        Ok(self.bump_generation("已从工作台界面同步最新状态".to_string()))
    }

    fn active_rig_mut(&mut self) -> &mut AmpRigState {
        match self.active_slot {
            AbChainSlot::SlotA => &mut self.slot_a,
            AbChainSlot::SlotB => &mut self.slot_b,
        }
    }

    fn bump_generation(&mut self, status_zh: String) -> u64 {
        self.revision = self.revision.saturating_add(1);
        self.param_generation = self.param_generation.saturating_add(1);
        self.sync_dirty = true;
        self.last_status_zh = status_zh;
        self.revision
    }
}

pub const fn oversampling_label_zh(factor: OversamplingFactor) -> &'static str {
    match factor {
        OversamplingFactor::X1 => "标准单倍",
        OversamplingFactor::X4 => "四倍过采样",
        OversamplingFactor::X8 => "八倍过采样",
    }
}

pub const fn next_oversampling_factor(factor: OversamplingFactor) -> OversamplingFactor {
    match factor {
        OversamplingFactor::X1 => OversamplingFactor::X4,
        OversamplingFactor::X4 => OversamplingFactor::X8,
        OversamplingFactor::X8 => OversamplingFactor::X1,
    }
}

fn clamp_f64(value: f64, min: f64, max: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        min
    }
}

const fn core_topology_to_ui(value: AmpTopology) -> AmpTopologyKind {
    match value {
        AmpTopology::AmericanClean => AmpTopologyKind::AmericanClean,
        AmpTopology::BritishCrunch => AmpTopologyKind::BritishCrunch,
        AmpTopology::ModernLead => AmpTopologyKind::ModernLead,
        AmpTopology::ClassicBassDi => AmpTopologyKind::ClassicBassDi,
    }
}

const fn ui_topology_to_core(value: AmpTopologyKind) -> AmpTopology {
    match value {
        AmpTopologyKind::AmericanClean => AmpTopology::AmericanClean,
        AmpTopologyKind::BritishCrunch => AmpTopology::BritishCrunch,
        AmpTopologyKind::ModernLead => AmpTopology::ModernLead,
        AmpTopologyKind::ClassicBassDi => AmpTopology::ClassicBassDi,
    }
}

const fn core_oversampling_to_ui(value: OversamplingFactor) -> OversamplingMode {
    match value {
        OversamplingFactor::X1 => OversamplingMode::Standard,
        OversamplingFactor::X4 => OversamplingMode::FourX,
        OversamplingFactor::X8 => OversamplingMode::EightX,
    }
}

const fn ui_oversampling_to_core(value: OversamplingMode) -> OversamplingFactor {
    match value {
        OversamplingMode::Standard => OversamplingFactor::X1,
        OversamplingMode::FourX => OversamplingFactor::X4,
        OversamplingMode::EightX => OversamplingFactor::X8,
    }
}

const fn core_cab_to_ui(value: CabModel) -> CabinetModelKind {
    match value {
        CabModel::OpenBack1x12 => CabinetModelKind::OpenBack1x12,
        CabModel::ClosedBack2x12 => CabinetModelKind::ClosedBack2x12,
        CabModel::Vintage4x12 => CabinetModelKind::Vintage4x12,
        CabModel::Bass8x10 => CabinetModelKind::Bass8x10,
    }
}

const fn ui_cab_to_core(value: CabinetModelKind) -> CabModel {
    match value {
        CabinetModelKind::OpenBack1x12 => CabModel::OpenBack1x12,
        CabinetModelKind::ClosedBack2x12 => CabModel::ClosedBack2x12,
        CabinetModelKind::Vintage4x12 => CabModel::Vintage4x12,
        CabinetModelKind::Bass8x10 => CabModel::Bass8x10,
    }
}

const fn core_mic_model_to_ui(value: MicModel) -> MicModelKind {
    match value {
        MicModel::Dynamic57 => MicModelKind::Dynamic57,
        MicModel::Condenser414 => MicModelKind::Condenser414,
        MicModel::Ribbon121 => MicModelKind::Ribbon121,
        MicModel::BassDynamic52 => MicModelKind::BassDynamic52,
    }
}

const fn ui_mic_model_to_core(value: MicModelKind) -> MicModel {
    match value {
        MicModelKind::Dynamic57 => MicModel::Dynamic57,
        MicModelKind::Condenser414 => MicModel::Condenser414,
        MicModelKind::Ribbon121 => MicModel::Ribbon121,
        MicModelKind::BassDynamic52 => MicModel::BassDynamic52,
    }
}

fn core_mic_to_ui(value: &MicPlacementSpec) -> MicPlacementState {
    MicPlacementState {
        model: core_mic_model_to_ui(value.model),
        axis_offset: value.axis_offset as f32,
        distance_cm: value.distance_cm as f32,
        angle_deg: value.angle_deg as f32,
    }
}

fn ui_mic_to_core(value: MicPlacementState) -> MicPlacementSpec {
    let clamped = value.clamped();
    MicPlacementSpec {
        model: ui_mic_model_to_core(clamped.model),
        axis_offset: clamp_f64(
            f64::from(clamped.axis_offset),
            MIN_MIC_AXIS_OFFSET,
            MAX_MIC_AXIS_OFFSET,
        ),
        distance_cm: clamp_f64(
            f64::from(clamped.distance_cm),
            MIN_MIC_DISTANCE_CM,
            MAX_MIC_DISTANCE_CM,
        ),
        angle_deg: clamp_f64(
            f64::from(clamped.angle_deg),
            MIN_MIC_ANGLE_DEG,
            MAX_MIC_ANGLE_DEG,
        ),
    }
}

const fn core_pedal_kind_to_ui(value: PedalKind) -> UiPedalKind {
    match value {
        PedalKind::Overdrive => UiPedalKind::Overdrive,
        PedalKind::Fuzz => UiPedalKind::Fuzz,
        PedalKind::Chorus => UiPedalKind::Chorus,
        PedalKind::Phaser => UiPedalKind::Phaser,
        PedalKind::Flanger => UiPedalKind::Flanger,
        PedalKind::SpringReverb => UiPedalKind::SpringReverb,
        PedalKind::Tremolo => UiPedalKind::Tremolo,
        PedalKind::AutoWah => UiPedalKind::AutoWah,
    }
}

const fn ui_pedal_kind_to_core(value: UiPedalKind) -> PedalKind {
    match value {
        UiPedalKind::Overdrive => PedalKind::Overdrive,
        UiPedalKind::Fuzz => PedalKind::Fuzz,
        UiPedalKind::Chorus => PedalKind::Chorus,
        UiPedalKind::Phaser => PedalKind::Phaser,
        UiPedalKind::Flanger => PedalKind::Flanger,
        UiPedalKind::SpringReverb => PedalKind::SpringReverb,
        UiPedalKind::Tremolo => PedalKind::Tremolo,
        UiPedalKind::AutoWah => PedalKind::AutoWah,
    }
}

const fn core_zone_to_ui(value: PedalZone) -> UiPedalZone {
    match value {
        PedalZone::PreAmp => UiPedalZone::PreAmp,
        PedalZone::PostAmpLoop => UiPedalZone::PostAmpLoop,
    }
}

const fn ui_zone_to_core(value: UiPedalZone) -> PedalZone {
    match value {
        UiPedalZone::PreAmp => PedalZone::PreAmp,
        UiPedalZone::PostAmpLoop => PedalZone::PostAmpLoop,
    }
}

fn core_pedal_slot_to_ui(slot: &PedalSlotSpec) -> PedalSlotState {
    let keys = slot.kind.allowed_param_keys();
    let mut params = [0.5_f32; 4];
    for (idx, dst) in params.iter_mut().enumerate() {
        if let Some(key) = keys.get(idx)
            && let Some(val) = slot.params.get(*key)
        {
            *dst = (*val as f32).clamp(0.0, 1.0);
        }
    }
    let mut ui_slot = PedalSlotState::new(
        slot.slot_id.get().min(u32::MAX as u64) as u32,
        core_pedal_kind_to_ui(slot.kind),
        core_zone_to_ui(slot.zone),
        params,
    );
    ui_slot.bypassed = slot.bypassed;
    ui_slot
}

fn ui_pedal_slot_to_core(slot: &PedalSlotState, slot_id: PedalSlotId) -> PedalSlotSpec {
    let kind = ui_pedal_kind_to_core(slot.kind);
    let keys = kind.allowed_param_keys();
    let mut params = BTreeMap::new();
    for (idx, key) in keys.iter().enumerate() {
        let value = if idx < slot.params.len() {
            clamp_f64(f64::from(slot.params[idx]), 0.0, 1.0)
        } else {
            0.5
        };
        params.insert((*key).to_string(), value);
    }
    PedalSlotSpec {
        slot_id,
        kind,
        zone: ui_zone_to_core(slot.zone),
        bypassed: slot.bypassed,
        params,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_initial_state_and_default_chinese_labels() {
        let bridge = AmpPedalboardBridge::new();
        assert_eq!(bridge.active_slot(), AbChainSlot::SlotA);
        assert_eq!(bridge.active_slot().label_zh(), "信号链 A");
        assert_eq!(bridge.active_slot().toggled().label_zh(), "信号链 B");
        assert_eq!(
            bridge.active_rig().amp_head.topology,
            AmpTopology::AmericanClean
        );
        assert_eq!(
            bridge.inactive_rig().amp_head.topology,
            AmpTopology::BritishCrunch
        );
        assert_eq!(oversampling_label_zh(OversamplingFactor::X1), "标准单倍");
        assert_eq!(oversampling_label_zh(OversamplingFactor::X4), "四倍过采样");
        assert_eq!(oversampling_label_zh(OversamplingFactor::X8), "八倍过采样");
        assert!(!bridge.last_status_zh().is_empty());
        assert_eq!(bridge.revision(), 0);
        assert!(!bridge.is_sync_dirty());
    }

    #[test]
    fn test_ab_slot_switch_copy_and_swap() {
        let mut bridge = AmpPedalboardBridge::new();
        assert!(!bridge.switch_ab_slot(AbChainSlot::SlotA));
        assert!(bridge.switch_ab_slot(AbChainSlot::SlotB));
        assert_eq!(bridge.active_slot(), AbChainSlot::SlotB);
        assert_eq!(
            bridge.active_rig().amp_head.topology,
            AmpTopology::BritishCrunch
        );

        let rev_after_copy = bridge.copy_active_to_inactive();
        assert!(rev_after_copy > 0);
        assert_eq!(
            bridge.inactive_rig().amp_head.topology,
            AmpTopology::BritishCrunch
        );

        bridge.set_amp_topology(AmpTopology::ModernLead);
        bridge.swap_ab_slots();
        assert_eq!(
            bridge.active_rig().amp_head.topology,
            AmpTopology::BritishCrunch
        );
        assert_eq!(
            bridge.inactive_rig().amp_head.topology,
            AmpTopology::ModernLead
        );
        assert_eq!(bridge.toggle_ab_slot(), AbChainSlot::SlotA);
    }

    #[test]
    fn test_snapshot_capture_and_restore_roundtrip() {
        let mut bridge = AmpPedalboardBridge::new();
        let added = bridge.add_pedal(PedalKind::Overdrive, PedalZone::PreAmp);
        assert!(added.is_ok());
        bridge.set_oversampling(OversamplingFactor::X8);
        bridge.set_cabinet_model(CabModel::ClosedBack2x12);

        let snap = bridge.capture_snapshot();
        assert!(snap.summary_zh().contains("八倍过采样"));
        assert!(snap.summary_zh().contains("封闭式双十二箱体"));
        assert!(snap.summary_zh().contains("1 块单块"));

        bridge.set_amp_topology(AmpTopology::ClassicBassDi);
        bridge.set_oversampling(OversamplingFactor::X1);
        let restored = bridge.restore_snapshot(&snap);
        assert!(restored.is_ok());
        assert_eq!(
            bridge.active_rig().amp_head.topology,
            AmpTopology::AmericanClean
        );
        assert_eq!(
            bridge.active_rig().amp_head.oversampling,
            OversamplingFactor::X8
        );
        assert_eq!(
            bridge.active_rig().cab_rig.cab_model,
            CabModel::ClosedBack2x12
        );
        assert_eq!(bridge.active_rig().pedalboard.len(), 1);
    }

    #[test]
    fn test_oversampling_tier_set_and_cycle() {
        let mut bridge = AmpPedalboardBridge::new();
        assert_eq!(
            bridge.active_rig().amp_head.oversampling,
            OversamplingFactor::X4
        );
        assert_eq!(bridge.cycle_oversampling(), OversamplingFactor::X8);
        assert_eq!(bridge.cycle_oversampling(), OversamplingFactor::X1);
        assert_eq!(bridge.cycle_oversampling(), OversamplingFactor::X4);
        bridge.set_oversampling(OversamplingFactor::X8);
        assert_eq!(
            bridge.active_rig().amp_head.oversampling,
            OversamplingFactor::X8
        );
        assert!(bridge.is_sync_dirty());
        bridge.mark_synced();
        assert!(!bridge.is_sync_dirty());
    }

    #[test]
    fn test_amp_topology_and_cabinet_preset_update() {
        let mut bridge = AmpPedalboardBridge::new();
        bridge.set_oversampling(OversamplingFactor::X8);
        bridge.set_amp_topology(AmpTopology::ModernLead);
        assert_eq!(
            bridge.active_rig().amp_head.topology,
            AmpTopology::ModernLead
        );
        assert_eq!(
            bridge.active_rig().amp_head.oversampling,
            OversamplingFactor::X8
        );
        bridge.set_cabinet_model(CabModel::Bass8x10);
        assert_eq!(bridge.active_rig().cab_rig.cab_model, CabModel::Bass8x10);
        assert_eq!(
            bridge.active_rig().cab_rig.ir_source,
            CabIrSource::Procedural
        );
    }

    #[test]
    fn test_dual_mic_placement_validation_and_blend() {
        let mut bridge = AmpPedalboardBridge::new();
        let valid_mic = MicPlacementSpec {
            model: MicModel::Condenser414,
            axis_offset: 0.4,
            distance_cm: 12.0,
            angle_deg: 18.0,
        };
        assert!(bridge.set_mic_placement(true, valid_mic.clone()).is_ok());
        assert_eq!(bridge.active_rig().cab_rig.dual_mic.mic_a, valid_mic);

        let invalid_mic = MicPlacementSpec {
            model: MicModel::Dynamic57,
            axis_offset: 2.5,
            distance_cm: 5.0,
            angle_deg: 0.0,
        };
        assert!(bridge.set_mic_placement(false, invalid_mic).is_err());

        assert!(bridge.set_dual_mic_blend(0.55, 0.75, true).is_ok());
        assert!(bridge.active_rig().cab_rig.dual_mic.mic_b_invert_phase);
        assert!(bridge.set_dual_mic_blend(f64::NAN, 0.5, false).is_err());
    }

    #[test]
    fn test_pedal_add_remove_and_series_reorder() {
        let mut bridge = AmpPedalboardBridge::new();
        assert!(
            bridge
                .add_pedal(PedalKind::Overdrive, PedalZone::PreAmp)
                .is_ok()
        );
        assert!(bridge.add_pedal(PedalKind::Fuzz, PedalZone::PreAmp).is_ok());
        assert!(
            bridge
                .add_pedal(PedalKind::Chorus, PedalZone::PostAmpLoop)
                .is_ok()
        );
        assert_eq!(
            bridge.pedal_order_kinds(),
            vec![PedalKind::Overdrive, PedalKind::Fuzz, PedalKind::Chorus]
        );

        assert!(bridge.reorder_pedal(0, 1).is_ok());
        assert_eq!(
            bridge.pedal_order_kinds(),
            vec![PedalKind::Fuzz, PedalKind::Overdrive, PedalKind::Chorus]
        );

        let toggled = bridge.toggle_pedal_bypass(0);
        assert_eq!(toggled, Ok(true));

        assert!(bridge.set_pedal_zone(0, PedalZone::PostAmpLoop).is_ok());
        assert_eq!(
            bridge.pedal_order_kinds(),
            vec![PedalKind::Overdrive, PedalKind::Chorus, PedalKind::Fuzz]
        );

        let removed = bridge.remove_pedal_at(1);
        assert!(matches!(removed, Ok(slot) if slot.kind == PedalKind::Chorus));
    }

    #[test]
    fn test_pedal_reorder_out_of_bounds_and_limit_error() {
        let mut bridge = AmpPedalboardBridge::new();
        for idx in 0..MAX_PEDAL_SLOTS {
            let zone = if idx < 4 {
                PedalZone::PreAmp
            } else {
                PedalZone::PostAmpLoop
            };
            assert!(bridge.add_pedal(PedalKind::Overdrive, zone).is_ok());
        }
        assert!(matches!(
            bridge.add_pedal(PedalKind::SpringReverb, PedalZone::PostAmpLoop),
            Err(AmpPedalboardBridgeError::SlotLimitReached {
                max_slots: MAX_PEDAL_SLOTS
            })
        ));
        assert!(matches!(
            bridge.reorder_pedal(0, 99),
            Err(AmpPedalboardBridgeError::SlotIndexOutOfBounds { index: 99, len: 8 })
        ));
        assert!(matches!(
            bridge.remove_pedal_at(12),
            Err(AmpPedalboardBridgeError::SlotIndexOutOfBounds { index: 12, len: 8 })
        ));
    }

    #[test]
    fn test_factory_preset_apply_and_not_found() {
        let mut bridge = AmpPedalboardBridge::new();
        assert!(bridge.apply_factory_preset("modern_tight_lead").is_ok());
        assert_eq!(
            bridge.active_rig().amp_head.topology,
            AmpTopology::ModernLead
        );
        assert_eq!(
            bridge.active_rig().amp_head.oversampling,
            OversamplingFactor::X8
        );
        assert_eq!(bridge.active_rig().cab_rig.cab_model, CabModel::Vintage4x12);
        assert_eq!(bridge.active_slot_name_zh(), "现代紧致主音");

        let missing = bridge.apply_factory_preset("nonexistent_preset");
        assert!(matches!(
            missing,
            Err(AmpPedalboardBridgeError::PresetNotFound { .. })
        ));
    }

    #[test]
    fn test_studio_state_bidirectional_sync() {
        let mut bridge = AmpPedalboardBridge::new();
        assert!(bridge.apply_factory_preset("classic_brit_crunch").is_ok());
        let mut studio = AmpPedalboardStudioState::default();
        bridge.sync_to_studio_state(&mut studio);
        assert_eq!(studio.amp_topology, AmpTopologyKind::BritishCrunch);
        assert_eq!(studio.cabinet_model, CabinetModelKind::ClosedBack2x12);
        assert_eq!(studio.pedals.len(), 2);

        studio.amp_topology = AmpTopologyKind::ClassicBassDi;
        studio.oversampling = OversamplingMode::EightX;
        studio.cabinet_model = CabinetModelKind::Bass8x10;
        let pulled = bridge.pull_from_studio_state(&studio);
        assert!(pulled.is_ok());
        assert_eq!(
            bridge.active_rig().amp_head.topology,
            AmpTopology::ClassicBassDi
        );
        assert_eq!(
            bridge.active_rig().amp_head.oversampling,
            OversamplingFactor::X8
        );
        assert_eq!(bridge.active_rig().cab_rig.cab_model, CabModel::Bass8x10);
    }
}
