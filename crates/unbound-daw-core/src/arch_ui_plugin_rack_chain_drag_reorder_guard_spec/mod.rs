use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginSlotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransactionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginKind {
    MidiEffect,
    Instrument,
    AudioEffect,
}

impl PluginKind {
    pub fn stage_rank(self) -> u8 {
        match self {
            PluginKind::MidiEffect => 0,
            PluginKind::Instrument => 1,
            PluginKind::AudioEffect => 2,
        }
    }

    pub fn requires_pre_fader(self) -> bool {
        matches!(self, PluginKind::MidiEffect | PluginKind::Instrument)
    }

    pub fn label(self) -> &'static str {
        match self {
            PluginKind::MidiEffect => "MIDI效果器",
            PluginKind::Instrument => "乐器插件",
            PluginKind::AudioEffect => "音频效果器",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderZone {
    PreFader,
    PostFader,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragMode {
    Move,
    Clone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainRef {
    pub source_track: TrackId,
    pub source_slot: PluginSlotId,
    pub channel_pair: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlot {
    pub id: PluginSlotId,
    pub plugin_code: String,
    pub display_name: String,
    pub kind: PluginKind,
    pub bypassed: bool,
    pub sidechain_input: Option<SidechainRef>,
    pub params: BTreeMap<String, i64>,
}

impl PluginSlot {
    pub fn new(
        id: PluginSlotId,
        plugin_code: impl Into<String>,
        display_name: impl Into<String>,
        kind: PluginKind,
    ) -> Self {
        Self {
            id,
            plugin_code: plugin_code.into(),
            display_name: display_name.into(),
            kind,
            bypassed: false,
            sidechain_input: None,
            params: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RackTrack {
    pub id: TrackId,
    pub name: String,
    pub slots: Vec<PluginSlot>,
    pub fader_split_index: usize,
    pub fader_divider_locked: bool,
    pub max_slots: usize,
    pub max_instruments: usize,
}

impl RackTrack {
    pub fn new(id: TrackId, name: impl Into<String>, max_slots: usize) -> Self {
        Self {
            id,
            name: name.into(),
            slots: Vec::new(),
            fader_split_index: 0,
            fader_divider_locked: false,
            max_slots,
            max_instruments: 1,
        }
    }

    pub fn zone_of_index(&self, index: usize) -> FaderZone {
        if index < self.fader_split_index {
            FaderZone::PreFader
        } else {
            FaderZone::PostFader
        }
    }

    pub fn find_slot_index(&self, slot_id: PluginSlotId) -> Option<usize> {
        self.slots.iter().position(|slot| slot.id == slot_id)
    }

    pub fn instrument_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.kind == PluginKind::Instrument)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RackState {
    pub tracks: BTreeMap<TrackId, RackTrack>,
    pub next_slot_id: u64,
    pub next_tx_id: u64,
}

impl RackState {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
            next_slot_id: 1,
            next_tx_id: 1,
        }
    }

    pub fn add_track(&mut self, track: RackTrack) -> Result<(), RackGuardError> {
        if self.tracks.contains_key(&track.id) {
            return Err(RackGuardError::DuplicateTrack { track_id: track.id });
        }
        for slot in &track.slots {
            if slot.id.0 >= self.next_slot_id {
                self.next_slot_id = slot.id.0.saturating_add(1);
            }
        }
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn allocate_slot_id(&mut self) -> PluginSlotId {
        let id = PluginSlotId(self.next_slot_id);
        self.next_slot_id = self.next_slot_id.saturating_add(1);
        id
    }

    pub fn insert_slot_direct(
        &mut self,
        track_id: TrackId,
        slot: PluginSlot,
        index: usize,
    ) -> Result<(), RackGuardError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(RackGuardError::TrackNotFound { track_id })?;
        if track.slots.len() >= track.max_slots {
            return Err(RackGuardError::TrackSlotLimitExceeded {
                track_id,
                max_slots: track.max_slots,
            });
        }
        if slot.id.0 >= self.next_slot_id {
            self.next_slot_id = slot.id.0.saturating_add(1);
        }
        let clamped = index.min(track.slots.len());
        let target_zone = if clamped < track.fader_split_index {
            FaderZone::PreFader
        } else if clamped == track.fader_split_index && slot.kind.requires_pre_fader() {
            FaderZone::PreFader
        } else {
            FaderZone::PostFader
        };
        if slot.kind == PluginKind::Instrument && track.instrument_count() >= track.max_instruments
        {
            return Err(RackGuardError::InstrumentLimitExceeded {
                track_id,
                max_instruments: track.max_instruments,
            });
        }
        if slot.kind.requires_pre_fader() && target_zone == FaderZone::PostFader {
            return Err(RackGuardError::PreFaderPluginCrossedDivider {
                track_id,
                slot_id: slot.id,
                kind: slot.kind,
                target_index: clamped,
                split_index: track.fader_split_index,
            });
        }
        track.slots.insert(clamped, slot);
        if clamped <= track.fader_split_index && target_zone == FaderZone::PreFader {
            track.fader_split_index = track.fader_split_index.saturating_add(1);
        }
        validate_track_order(track)?;
        Ok(())
    }
}

impl Default for RackState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragTarget {
    SameTrackReorder {
        track_id: TrackId,
        slot_id: PluginSlotId,
        target_index: usize,
        target_zone: FaderZone,
    },
    CrossTrackTransfer {
        source_track: TrackId,
        slot_id: PluginSlotId,
        target_track: TrackId,
        target_index: usize,
        target_zone: FaderZone,
        mode: DragMode,
    },
    MoveFaderDivider {
        track_id: TrackId,
        new_split_index: usize,
    },
    SetSidechain {
        track_id: TrackId,
        slot_id: PluginSlotId,
        reference: Option<SidechainRef>,
    },
    RemoveSlot {
        track_id: TrackId,
        slot_id: PluginSlotId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidechainRepairKind {
    RemappedSourceTrack {
        old_track: TrackId,
        new_track: TrackId,
    },
    ClearedBrokenOrder,
    ClearedMissingSource,
    ClearedSelfLoop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainRepairRecord {
    pub consumer_track: TrackId,
    pub consumer_slot: PluginSlotId,
    pub kind: SidechainRepairKind,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationKind {
    SameTrackReorder,
    CrossTrackMove,
    CrossTrackClone,
    MoveFaderDivider,
    SetSidechain,
    RemoveSlot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationOutcome {
    pub tx_id: TransactionId,
    pub operation: OperationKind,
    pub affected_slot_id: Option<PluginSlotId>,
    pub final_index: Option<usize>,
    pub fader_split_after: Option<usize>,
    pub repairs: Vec<SidechainRepairRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoTransaction {
    pub id: TransactionId,
    pub operation: OperationKind,
    pub description: String,
    pub before: RackState,
    pub after: RackState,
    pub repairs: Vec<SidechainRepairRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RackGuardError {
    DuplicateTrack {
        track_id: TrackId,
    },
    TrackNotFound {
        track_id: TrackId,
    },
    SlotNotFound {
        track_id: TrackId,
        slot_id: PluginSlotId,
    },
    DuplicateSlotId {
        slot_id: PluginSlotId,
    },
    TrackSlotLimitExceeded {
        track_id: TrackId,
        max_slots: usize,
    },
    InstrumentLimitExceeded {
        track_id: TrackId,
        max_instruments: usize,
    },
    InstrumentAfterAudioEffect {
        track_id: TrackId,
        instrument_slot: PluginSlotId,
        effect_slot: PluginSlotId,
    },
    StageOrderViolation {
        track_id: TrackId,
        earlier_slot: PluginSlotId,
        earlier_kind: PluginKind,
        later_slot: PluginSlotId,
        later_kind: PluginKind,
    },
    PreFaderPluginCrossedDivider {
        track_id: TrackId,
        slot_id: PluginSlotId,
        kind: PluginKind,
        target_index: usize,
        split_index: usize,
    },
    FaderDividerLocked {
        track_id: TrackId,
    },
    InvalidFaderSplitIndex {
        track_id: TrackId,
        split_index: usize,
        slot_count: usize,
    },
    SidechainSelfReference {
        track_id: TrackId,
        slot_id: PluginSlotId,
    },
    SidechainCycleDetected {
        path: Vec<PluginSlotId>,
    },
    SidechainSourceNotFound {
        source_track: TrackId,
        source_slot: PluginSlotId,
    },
    SidechainCausalOrderViolation {
        track_id: TrackId,
        source_slot: PluginSlotId,
        consumer_slot: PluginSlotId,
    },
    NothingToUndo,
    NothingToRedo,
}

impl RackGuardError {
    pub fn message(&self) -> String {
        match self {
            RackGuardError::DuplicateTrack { track_id } => {
                format!("轨道 {} 已存在，无法重复添加", track_id.0)
            }
            RackGuardError::TrackNotFound { track_id } => {
                format!("未找到目标轨道 {}", track_id.0)
            }
            RackGuardError::SlotNotFound { track_id, slot_id } => {
                format!("在轨道 {} 中未找到插件槽位 {}", track_id.0, slot_id.0)
            }
            RackGuardError::DuplicateSlotId { slot_id } => {
                format!("插件槽位编号 {} 重复，已拒绝操作", slot_id.0)
            }
            RackGuardError::TrackSlotLimitExceeded {
                track_id,
                max_slots,
            } => {
                format!("轨道 {} 的插件槽位已达到上限 {}", track_id.0, max_slots)
            }
            RackGuardError::InstrumentLimitExceeded {
                track_id,
                max_instruments,
            } => {
                format!(
                    "轨道 {} 的乐器插件数量已达到上限 {}",
                    track_id.0, max_instruments
                )
            }
            RackGuardError::InstrumentAfterAudioEffect {
                track_id,
                instrument_slot,
                effect_slot,
            } => {
                format!(
                    "轨道 {} 违反顺序约束：乐器插件 {} 必须位于音频效果器 {} 之前",
                    track_id.0, instrument_slot.0, effect_slot.0
                )
            }
            RackGuardError::StageOrderViolation {
                track_id,
                earlier_slot,
                earlier_kind,
                later_slot,
                later_kind,
            } => {
                format!(
                    "轨道 {} 违反效果链阶段顺序：{}({}) 不能排在 {}({}) 之前",
                    track_id.0,
                    earlier_kind.label(),
                    earlier_slot.0,
                    later_kind.label(),
                    later_slot.0
                )
            }
            RackGuardError::PreFaderPluginCrossedDivider {
                track_id,
                slot_id,
                kind,
                target_index,
                split_index,
            } => {
                format!(
                    "轨道 {} 的{}({}) 必须保留在推子前区域，目标位置 {} 越过分界线 {}",
                    track_id.0,
                    kind.label(),
                    slot_id.0,
                    target_index,
                    split_index
                )
            }
            RackGuardError::FaderDividerLocked { track_id } => {
                format!("轨道 {} 的推子前后分界线已锁定，无法移动", track_id.0)
            }
            RackGuardError::InvalidFaderSplitIndex {
                track_id,
                split_index,
                slot_count,
            } => {
                format!(
                    "轨道 {} 的推子分界线索引 {} 超出合法范围 0..={}",
                    track_id.0, split_index, slot_count
                )
            }
            RackGuardError::SidechainSelfReference { track_id, slot_id } => {
                format!(
                    "轨道 {} 的插件槽位 {} 不能将自身设为侧链来源",
                    track_id.0, slot_id.0
                )
            }
            RackGuardError::SidechainCycleDetected { path } => {
                let nodes: Vec<String> = path.iter().map(|id| id.0.to_string()).collect();
                format!("检测到侧链反馈环路：{}，已拒绝操作", nodes.join(" -> "))
            }
            RackGuardError::SidechainSourceNotFound {
                source_track,
                source_slot,
            } => {
                format!(
                    "未找到侧链来源：轨道 {} 的插件槽位 {}",
                    source_track.0, source_slot.0
                )
            }
            RackGuardError::SidechainCausalOrderViolation {
                track_id,
                source_slot,
                consumer_slot,
            } => {
                format!(
                    "轨道 {} 存在同轨侧链逆序：来源槽位 {} 必须位于消费槽位 {} 之前",
                    track_id.0, source_slot.0, consumer_slot.0
                )
            }
            RackGuardError::NothingToUndo => "没有可撤销的机架操作记录".to_string(),
            RackGuardError::NothingToRedo => "没有可重做的机架操作记录".to_string(),
        }
    }
}

pub fn validate_track_order(track: &RackTrack) -> Result<(), RackGuardError> {
    if track.fader_split_index > track.slots.len() {
        return Err(RackGuardError::InvalidFaderSplitIndex {
            track_id: track.id,
            split_index: track.fader_split_index,
            slot_count: track.slots.len(),
        });
    }
    let mut instrument_seen = 0usize;
    let mut max_rank = 0u8;
    let mut prev_slot: Option<&PluginSlot> = None;
    for (idx, slot) in track.slots.iter().enumerate() {
        let rank = slot.kind.stage_rank();
        if let Some(prev) = prev_slot {
            if rank < max_rank {
                if slot.kind == PluginKind::Instrument && prev.kind == PluginKind::AudioEffect {
                    return Err(RackGuardError::InstrumentAfterAudioEffect {
                        track_id: track.id,
                        instrument_slot: slot.id,
                        effect_slot: prev.id,
                    });
                }
                return Err(RackGuardError::StageOrderViolation {
                    track_id: track.id,
                    earlier_slot: prev.id,
                    earlier_kind: prev.kind,
                    later_slot: slot.id,
                    later_kind: slot.kind,
                });
            }
        }
        if slot.kind == PluginKind::Instrument {
            instrument_seen = instrument_seen.saturating_add(1);
            if instrument_seen > track.max_instruments {
                return Err(RackGuardError::InstrumentLimitExceeded {
                    track_id: track.id,
                    max_instruments: track.max_instruments,
                });
            }
        }
        if slot.kind.requires_pre_fader() && idx >= track.fader_split_index {
            return Err(RackGuardError::PreFaderPluginCrossedDivider {
                track_id: track.id,
                slot_id: slot.id,
                kind: slot.kind,
                target_index: idx,
                split_index: track.fader_split_index,
            });
        }
        max_rank = rank;
        prev_slot = Some(slot);
    }
    Ok(())
}

pub fn validate_no_duplicate_slots(state: &RackState) -> Result<(), RackGuardError> {
    let mut seen = BTreeSet::new();
    for track in state.tracks.values() {
        for slot in &track.slots {
            if !seen.insert(slot.id) {
                return Err(RackGuardError::DuplicateSlotId { slot_id: slot.id });
            }
        }
    }
    Ok(())
}

fn build_sidechain_edges(state: &RackState) -> BTreeMap<PluginSlotId, PluginSlotId> {
    let mut edges = BTreeMap::new();
    for track in state.tracks.values() {
        for slot in &track.slots {
            if let Some(ref sc) = slot.sidechain_input {
                edges.insert(slot.id, sc.source_slot);
            }
        }
    }
    edges
}

pub fn detect_sidechain_cycle(state: &RackState) -> Option<Vec<PluginSlotId>> {
    let edges = build_sidechain_edges(state);
    let mut visited = BTreeSet::new();
    for start in edges.keys() {
        if visited.contains(start) {
            continue;
        }
        let mut path = Vec::new();
        let mut on_path = BTreeMap::new();
        let mut cursor = *start;
        loop {
            if let Some(&loop_pos) = on_path.get(&cursor) {
                let mut cycle = path[loop_pos..].to_vec();
                cycle.push(cursor);
                return Some(cycle);
            }
            if visited.contains(&cursor) {
                break;
            }
            on_path.insert(cursor, path.len());
            path.push(cursor);
            visited.insert(cursor);
            if let Some(&next) = edges.get(&cursor) {
                cursor = next;
            } else {
                break;
            }
        }
    }
    None
}

fn slot_location_map(state: &RackState) -> BTreeMap<PluginSlotId, (TrackId, usize)> {
    let mut map = BTreeMap::new();
    for track in state.tracks.values() {
        for (idx, slot) in track.slots.iter().enumerate() {
            map.insert(slot.id, (track.id, idx));
        }
    }
    map
}

pub fn repair_sidechain_references(
    state: &mut RackState,
    remapped_tracks: &BTreeMap<PluginSlotId, (TrackId, TrackId)>,
) -> Vec<SidechainRepairRecord> {
    let locations = slot_location_map(state);
    let mut repairs = Vec::new();
    let track_ids: Vec<TrackId> = state.tracks.keys().copied().collect();
    for track_id in track_ids {
        let slot_count = match state.tracks.get(&track_id) {
            Some(track) => track.slots.len(),
            None => continue,
        };
        for idx in 0..slot_count {
            let (consumer_id, current_ref) = match state.tracks.get(&track_id) {
                Some(track) => (
                    track.slots[idx].id,
                    track.slots[idx].sidechain_input.clone(),
                ),
                None => continue,
            };
            let Some(mut sc_ref) = current_ref else {
                continue;
            };
            if sc_ref.source_slot == consumer_id {
                if let Some(track) = state.tracks.get_mut(&track_id) {
                    track.slots[idx].sidechain_input = None;
                }
                repairs.push(SidechainRepairRecord {
                    consumer_track: track_id,
                    consumer_slot: consumer_id,
                    kind: SidechainRepairKind::ClearedSelfLoop,
                    reason: format!("已清除槽位 {} 的自引用侧链", consumer_id.0),
                });
                continue;
            }
            if let Some(&(old_track, new_track)) = remapped_tracks.get(&sc_ref.source_slot) {
                if sc_ref.source_track == old_track {
                    sc_ref.source_track = new_track;
                    if let Some(track) = state.tracks.get_mut(&track_id) {
                        track.slots[idx].sidechain_input = Some(sc_ref.clone());
                    }
                    repairs.push(SidechainRepairRecord {
                        consumer_track: track_id,
                        consumer_slot: consumer_id,
                        kind: SidechainRepairKind::RemappedSourceTrack {
                            old_track,
                            new_track,
                        },
                        reason: format!(
                            "侧链来源槽位 {} 已从轨道 {} 迁移至轨道 {}，引用已自动更新",
                            sc_ref.source_slot.0, old_track.0, new_track.0
                        ),
                    });
                }
            }
            let Some(&(actual_track, src_idx)) = locations.get(&sc_ref.source_slot) else {
                if let Some(track) = state.tracks.get_mut(&track_id) {
                    track.slots[idx].sidechain_input = None;
                }
                repairs.push(SidechainRepairRecord {
                    consumer_track: track_id,
                    consumer_slot: consumer_id,
                    kind: SidechainRepairKind::ClearedMissingSource,
                    reason: format!(
                        "侧链来源槽位 {} 已移除或不存在，已清除失效引用",
                        sc_ref.source_slot.0
                    ),
                });
                continue;
            };
            if sc_ref.source_track != actual_track {
                let old_track = sc_ref.source_track;
                sc_ref.source_track = actual_track;
                if let Some(track) = state.tracks.get_mut(&track_id) {
                    track.slots[idx].sidechain_input = Some(sc_ref.clone());
                }
                repairs.push(SidechainRepairRecord {
                    consumer_track: track_id,
                    consumer_slot: consumer_id,
                    kind: SidechainRepairKind::RemappedSourceTrack {
                        old_track,
                        new_track: actual_track,
                    },
                    reason: format!(
                        "已将侧链来源槽位 {} 的所属轨道从 {} 修正为 {}",
                        sc_ref.source_slot.0, old_track.0, actual_track.0
                    ),
                });
            }
            if actual_track == track_id && src_idx >= idx {
                if let Some(track) = state.tracks.get_mut(&track_id) {
                    track.slots[idx].sidechain_input = None;
                }
                repairs.push(SidechainRepairRecord {
                    consumer_track: track_id,
                    consumer_slot: consumer_id,
                    kind: SidechainRepairKind::ClearedBrokenOrder,
                    reason: format!(
                        "同轨侧链来源槽位 {} 位于消费槽位 {} 之后，已自动断开以防止逆序反馈",
                        sc_ref.source_slot.0, consumer_id.0
                    ),
                });
            }
        }
    }
    repairs
}

pub struct PluginRackGuard {
    state: RackState,
    undo_stack: Vec<UndoTransaction>,
    redo_stack: Vec<UndoTransaction>,
    max_history: usize,
}

impl PluginRackGuard {
    pub fn new(state: RackState, max_history: usize) -> Result<Self, RackGuardError> {
        validate_no_duplicate_slots(&state)?;
        for track in state.tracks.values() {
            validate_track_order(track)?;
        }
        if let Some(cycle) = detect_sidechain_cycle(&state) {
            return Err(RackGuardError::SidechainCycleDetected { path: cycle });
        }
        Ok(Self {
            state,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: max_history.max(1),
        })
    }

    pub fn state(&self) -> &RackState {
        &self.state
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn history(&self) -> &[UndoTransaction] {
        &self.undo_stack
    }

    pub fn apply(&mut self, target: DragTarget) -> Result<OperationOutcome, RackGuardError> {
        let before = self.state.clone();
        let mut candidate = before.clone();
        let mut remapped_tracks = BTreeMap::new();
        let (operation, affected_slot_id, final_index, fader_split_after, description) =
            match target {
                DragTarget::SameTrackReorder {
                    track_id,
                    slot_id,
                    target_index,
                    target_zone,
                } => {
                    let (idx, split) = apply_same_track_reorder(
                        &mut candidate,
                        track_id,
                        slot_id,
                        target_index,
                        target_zone,
                    )?;
                    (
                        OperationKind::SameTrackReorder,
                        Some(slot_id),
                        Some(idx),
                        Some(split),
                        format!(
                            "在轨道 {} 内拖拽重排插件槽位 {} 至位置 {}",
                            track_id.0, slot_id.0, idx
                        ),
                    )
                }
                DragTarget::CrossTrackTransfer {
                    source_track,
                    slot_id,
                    target_track,
                    target_index,
                    target_zone,
                    mode,
                } => {
                    if source_track == target_track && mode == DragMode::Move {
                        let (idx, split) = apply_same_track_reorder(
                            &mut candidate,
                            source_track,
                            slot_id,
                            target_index,
                            target_zone,
                        )?;
                        (
                            OperationKind::SameTrackReorder,
                            Some(slot_id),
                            Some(idx),
                            Some(split),
                            format!(
                                "在轨道 {} 内拖拽重排插件槽位 {} 至位置 {}",
                                source_track.0, slot_id.0, idx
                            ),
                        )
                    } else {
                        let (new_slot_id, idx, split) = apply_cross_track_transfer(
                            &mut candidate,
                            source_track,
                            slot_id,
                            target_track,
                            target_index,
                            target_zone,
                            mode,
                        )?;
                        if mode == DragMode::Move {
                            remapped_tracks.insert(slot_id, (source_track, target_track));
                        }
                        let op = match mode {
                            DragMode::Move => OperationKind::CrossTrackMove,
                            DragMode::Clone => OperationKind::CrossTrackClone,
                        };
                        let action = match mode {
                            DragMode::Move => "移动",
                            DragMode::Clone => "克隆",
                        };
                        (
                            op,
                            Some(new_slot_id),
                            Some(idx),
                            Some(split),
                            format!(
                                "跨轨{}插件槽位 {} 从轨道 {} 至轨道 {} 位置 {}",
                                action, slot_id.0, source_track.0, target_track.0, idx
                            ),
                        )
                    }
                }
                DragTarget::MoveFaderDivider {
                    track_id,
                    new_split_index,
                } => {
                    let split =
                        apply_move_fader_divider(&mut candidate, track_id, new_split_index)?;
                    (
                        OperationKind::MoveFaderDivider,
                        None,
                        None,
                        Some(split),
                        format!("移动轨道 {} 的推子前后分界线至 {}", track_id.0, split),
                    )
                }
                DragTarget::SetSidechain {
                    track_id,
                    slot_id,
                    reference,
                } => {
                    apply_set_sidechain(&mut candidate, track_id, slot_id, reference.clone())?;
                    let desc = match reference {
                        Some(ref r) => format!(
                            "设置轨道 {} 槽位 {} 的侧链输入为轨道 {} 槽位 {}",
                            track_id.0, slot_id.0, r.source_track.0, r.source_slot.0
                        ),
                        None => format!("清除轨道 {} 槽位 {} 的侧链输入", track_id.0, slot_id.0),
                    };
                    (OperationKind::SetSidechain, Some(slot_id), None, None, desc)
                }
                DragTarget::RemoveSlot { track_id, slot_id } => {
                    let split = apply_remove_slot(&mut candidate, track_id, slot_id)?;
                    (
                        OperationKind::RemoveSlot,
                        Some(slot_id),
                        None,
                        Some(split),
                        format!("移除轨道 {} 的插件槽位 {}", track_id.0, slot_id.0),
                    )
                }
            };

        let repairs = repair_sidechain_references(&mut candidate, &remapped_tracks);
        if let Some(cycle) = detect_sidechain_cycle(&candidate) {
            return Err(RackGuardError::SidechainCycleDetected { path: cycle });
        }
        validate_no_duplicate_slots(&candidate)?;

        let tx_id = TransactionId(candidate.next_tx_id);
        candidate.next_tx_id = candidate.next_tx_id.saturating_add(1);

        let tx = UndoTransaction {
            id: tx_id,
            operation: operation.clone(),
            description,
            before,
            after: candidate.clone(),
            repairs: repairs.clone(),
        };
        self.state = candidate;
        self.redo_stack.clear();
        self.undo_stack.push(tx);
        if self.undo_stack.len() > self.max_history {
            let overflow = self.undo_stack.len() - self.max_history;
            self.undo_stack.drain(0..overflow);
        }

        Ok(OperationOutcome {
            tx_id,
            operation,
            affected_slot_id,
            final_index,
            fader_split_after,
            repairs,
        })
    }

    pub fn undo(&mut self) -> Result<TransactionId, RackGuardError> {
        let tx = self.undo_stack.pop().ok_or(RackGuardError::NothingToUndo)?;
        let tx_id = tx.id;
        self.state = tx.before.clone();
        self.redo_stack.push(tx);
        Ok(tx_id)
    }

    pub fn redo(&mut self) -> Result<TransactionId, RackGuardError> {
        let tx = self.redo_stack.pop().ok_or(RackGuardError::NothingToRedo)?;
        let tx_id = tx.id;
        self.state = tx.after.clone();
        self.undo_stack.push(tx);
        Ok(tx_id)
    }
}

fn apply_same_track_reorder(
    state: &mut RackState,
    track_id: TrackId,
    slot_id: PluginSlotId,
    target_index: usize,
    target_zone: FaderZone,
) -> Result<(usize, usize), RackGuardError> {
    let track = state
        .tracks
        .get_mut(&track_id)
        .ok_or(RackGuardError::TrackNotFound { track_id })?;
    let from_index = track
        .find_slot_index(slot_id)
        .ok_or(RackGuardError::SlotNotFound { track_id, slot_id })?;
    let slot = track.slots.remove(from_index);
    let was_pre_fader = from_index < track.fader_split_index;
    if was_pre_fader {
        track.fader_split_index = track.fader_split_index.saturating_sub(1);
    }
    let insert_at = target_index.min(track.slots.len());
    if slot.kind.requires_pre_fader() && target_zone == FaderZone::PostFader {
        return Err(RackGuardError::PreFaderPluginCrossedDivider {
            track_id,
            slot_id: slot.id,
            kind: slot.kind,
            target_index: insert_at,
            split_index: track.fader_split_index,
        });
    }
    let valid_zone_index = match target_zone {
        FaderZone::PreFader => insert_at <= track.fader_split_index,
        FaderZone::PostFader => insert_at >= track.fader_split_index,
    };
    let final_insert = if valid_zone_index {
        insert_at
    } else {
        track.fader_split_index
    };
    track.slots.insert(final_insert, slot);
    if target_zone == FaderZone::PreFader {
        track.fader_split_index = track.fader_split_index.saturating_add(1);
    }
    validate_track_order(track)?;
    Ok((final_insert, track.fader_split_index))
}

fn apply_cross_track_transfer(
    state: &mut RackState,
    source_track_id: TrackId,
    slot_id: PluginSlotId,
    target_track_id: TrackId,
    target_index: usize,
    target_zone: FaderZone,
    mode: DragMode,
) -> Result<(PluginSlotId, usize, usize), RackGuardError> {
    if !state.tracks.contains_key(&target_track_id) {
        return Err(RackGuardError::TrackNotFound {
            track_id: target_track_id,
        });
    }
    let moved_slot =
        match mode {
            DragMode::Move => {
                let src_track = state.tracks.get_mut(&source_track_id).ok_or(
                    RackGuardError::TrackNotFound {
                        track_id: source_track_id,
                    },
                )?;
                let from_index =
                    src_track
                        .find_slot_index(slot_id)
                        .ok_or(RackGuardError::SlotNotFound {
                            track_id: source_track_id,
                            slot_id,
                        })?;
                let removed = src_track.slots.remove(from_index);
                if from_index < src_track.fader_split_index {
                    src_track.fader_split_index = src_track.fader_split_index.saturating_sub(1);
                }
                validate_track_order(src_track)?;
                removed
            }
            DragMode::Clone => {
                let src_slot = {
                    let src_track = state.tracks.get(&source_track_id).ok_or(
                        RackGuardError::TrackNotFound {
                            track_id: source_track_id,
                        },
                    )?;
                    let from_index =
                        src_track
                            .find_slot_index(slot_id)
                            .ok_or(RackGuardError::SlotNotFound {
                                track_id: source_track_id,
                                slot_id,
                            })?;
                    src_track.slots[from_index].clone()
                };
                let new_id = state.allocate_slot_id();
                let mut cloned = src_slot;
                cloned.id = new_id;
                cloned
            }
        };

    let result_slot_id = moved_slot.id;
    let dst_track =
        state
            .tracks
            .get_mut(&target_track_id)
            .ok_or(RackGuardError::TrackNotFound {
                track_id: target_track_id,
            })?;
    if dst_track.slots.len() >= dst_track.max_slots {
        return Err(RackGuardError::TrackSlotLimitExceeded {
            track_id: target_track_id,
            max_slots: dst_track.max_slots,
        });
    }
    if moved_slot.kind == PluginKind::Instrument
        && dst_track.instrument_count() >= dst_track.max_instruments
    {
        return Err(RackGuardError::InstrumentLimitExceeded {
            track_id: target_track_id,
            max_instruments: dst_track.max_instruments,
        });
    }
    let insert_at = target_index.min(dst_track.slots.len());
    if moved_slot.kind.requires_pre_fader() && target_zone == FaderZone::PostFader {
        return Err(RackGuardError::PreFaderPluginCrossedDivider {
            track_id: target_track_id,
            slot_id: moved_slot.id,
            kind: moved_slot.kind,
            target_index: insert_at,
            split_index: dst_track.fader_split_index,
        });
    }
    let final_insert = match target_zone {
        FaderZone::PreFader => insert_at.min(dst_track.fader_split_index),
        FaderZone::PostFader => insert_at.max(dst_track.fader_split_index),
    };
    dst_track.slots.insert(final_insert, moved_slot);
    if target_zone == FaderZone::PreFader {
        dst_track.fader_split_index = dst_track.fader_split_index.saturating_add(1);
    }
    validate_track_order(dst_track)?;
    Ok((result_slot_id, final_insert, dst_track.fader_split_index))
}

fn apply_move_fader_divider(
    state: &mut RackState,
    track_id: TrackId,
    new_split_index: usize,
) -> Result<usize, RackGuardError> {
    let track = state
        .tracks
        .get_mut(&track_id)
        .ok_or(RackGuardError::TrackNotFound { track_id })?;
    if track.fader_divider_locked {
        return Err(RackGuardError::FaderDividerLocked { track_id });
    }
    if new_split_index > track.slots.len() {
        return Err(RackGuardError::InvalidFaderSplitIndex {
            track_id,
            split_index: new_split_index,
            slot_count: track.slots.len(),
        });
    }
    track.fader_split_index = new_split_index;
    validate_track_order(track)?;
    Ok(track.fader_split_index)
}

fn apply_set_sidechain(
    state: &mut RackState,
    track_id: TrackId,
    slot_id: PluginSlotId,
    reference: Option<SidechainRef>,
) -> Result<(), RackGuardError> {
    if let Some(ref sc) = reference {
        if sc.source_slot == slot_id {
            return Err(RackGuardError::SidechainSelfReference { track_id, slot_id });
        }
        let src_track =
            state
                .tracks
                .get(&sc.source_track)
                .ok_or(RackGuardError::SidechainSourceNotFound {
                    source_track: sc.source_track,
                    source_slot: sc.source_slot,
                })?;
        let src_idx = src_track.find_slot_index(sc.source_slot).ok_or(
            RackGuardError::SidechainSourceNotFound {
                source_track: sc.source_track,
                source_slot: sc.source_slot,
            },
        )?;
        if sc.source_track == track_id {
            let consumer_idx = src_track
                .find_slot_index(slot_id)
                .ok_or(RackGuardError::SlotNotFound { track_id, slot_id })?;
            if src_idx >= consumer_idx {
                return Err(RackGuardError::SidechainCausalOrderViolation {
                    track_id,
                    source_slot: sc.source_slot,
                    consumer_slot: slot_id,
                });
            }
        }
    }
    let track = state
        .tracks
        .get_mut(&track_id)
        .ok_or(RackGuardError::TrackNotFound { track_id })?;
    let idx = track
        .find_slot_index(slot_id)
        .ok_or(RackGuardError::SlotNotFound { track_id, slot_id })?;
    track.slots[idx].sidechain_input = reference;
    if let Some(cycle) = detect_sidechain_cycle(state) {
        return Err(RackGuardError::SidechainCycleDetected { path: cycle });
    }
    Ok(())
}

fn apply_remove_slot(
    state: &mut RackState,
    track_id: TrackId,
    slot_id: PluginSlotId,
) -> Result<usize, RackGuardError> {
    let track = state
        .tracks
        .get_mut(&track_id)
        .ok_or(RackGuardError::TrackNotFound { track_id })?;
    let idx = track
        .find_slot_index(slot_id)
        .ok_or(RackGuardError::SlotNotFound { track_id, slot_id })?;
    track.slots.remove(idx);
    if idx < track.fader_split_index {
        track.fader_split_index = track.fader_split_index.saturating_sub(1);
    }
    validate_track_order(track)?;
    Ok(track.fader_split_index)
}

#[cfg(test)]
mod tests;
