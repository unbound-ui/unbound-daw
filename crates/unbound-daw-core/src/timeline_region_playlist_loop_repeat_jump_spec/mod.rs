use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlaylistEntryId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, PlaylistSpecError> {
        if numerator == 0 || numerator > 64 {
            return Err(PlaylistSpecError::InvalidTimeSignature {
                reason: "拍号分子必须在 1 到 64 之间".to_string(),
            });
        }
        if denominator == 0 || denominator > 64 || !denominator.is_power_of_two() {
            return Err(PlaylistSpecError::InvalidTimeSignature {
                reason: "拍号分母必须是 1 到 64 之间的 2 的幂次".to_string(),
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn beat_ticks(&self, ppq: u32) -> Result<u64, PlaylistSpecError> {
        if ppq == 0 {
            return Err(PlaylistSpecError::InvalidPpq { ppq });
        }
        let whole_note_ticks =
            (ppq as u64)
                .checked_mul(4)
                .ok_or(PlaylistSpecError::ArithmeticOverflow {
                    context: "计算全音符 tick 数时发生溢出".to_string(),
                })?;
        let denom = self.denominator as u64;
        if denom == 0 {
            return Err(PlaylistSpecError::InvalidTimeSignature {
                reason: "拍号分母不能为 0".to_string(),
            });
        }
        let ticks = whole_note_ticks / denom;
        if ticks == 0 {
            return Err(PlaylistSpecError::InvalidTimeSignature {
                reason: "当前 PPQ 精度不足以表示指定拍号的单个节拍".to_string(),
            });
        }
        Ok(ticks)
    }

    pub fn bar_ticks(&self, ppq: u32) -> Result<u64, PlaylistSpecError> {
        let beat = self.beat_ticks(ppq)?;
        beat.checked_mul(self.numerator as u64)
            .ok_or(PlaylistSpecError::ArithmeticOverflow {
                context: "计算小节 tick 数时发生溢出".to_string(),
            })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegionSpec {
    pub id: RegionId,
    pub name: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub time_signature: TimeSignature,
    pub tempo_bpm: Option<f64>,
    pub color_tag: Option<String>,
    pub locked: bool,
}

impl RegionSpec {
    pub fn new(
        id: RegionId,
        name: impl Into<String>,
        start_tick: u64,
        end_tick: u64,
        time_signature: TimeSignature,
    ) -> Result<Self, PlaylistSpecError> {
        let clean_name = name.into().trim().to_string();
        if clean_name.is_empty() {
            return Err(PlaylistSpecError::EmptyRegionName { region_id: id });
        }
        if end_tick <= start_tick {
            return Err(PlaylistSpecError::InvalidRegionRange {
                region_id: id,
                start_tick,
                end_tick,
            });
        }
        TimeSignature::new(time_signature.numerator, time_signature.denominator)?;
        Ok(Self {
            id,
            name: clean_name,
            start_tick,
            end_tick,
            time_signature,
            tempo_bpm: None,
            color_tag: None,
            locked: false,
        })
    }

    pub fn with_tempo_bpm(mut self, bpm: f64) -> Result<Self, PlaylistSpecError> {
        if !bpm.is_finite() || !(10.0..=999.0).contains(&bpm) {
            return Err(PlaylistSpecError::InvalidTempo { bpm });
        }
        self.tempo_bpm = Some(bpm);
        Ok(self)
    }

    pub fn with_color_tag(mut self, tag: impl Into<String>) -> Self {
        let clean = tag.into().trim().to_string();
        self.color_tag = if clean.is_empty() { None } else { Some(clean) };
        self
    }

    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn validate(&self) -> Result<(), PlaylistSpecError> {
        if self.name.trim().is_empty() {
            return Err(PlaylistSpecError::EmptyRegionName { region_id: self.id });
        }
        if self.end_tick <= self.start_tick {
            return Err(PlaylistSpecError::InvalidRegionRange {
                region_id: self.id,
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        if let Some(bpm) = self.tempo_bpm
            && (!bpm.is_finite() || !(10.0..=999.0).contains(&bpm))
        {
            return Err(PlaylistSpecError::InvalidTempo { bpm });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Count(u32),
    Infinite,
}

impl RepeatMode {
    pub fn validate(&self, entry_id: PlaylistEntryId) -> Result<(), PlaylistSpecError> {
        match self {
            Self::Count(0) => Err(PlaylistSpecError::InvalidRepeatCount { entry_id, count: 0 }),
            Self::Count(_) | Self::Infinite => Ok(()),
        }
    }

    pub fn is_infinite(&self) -> bool {
        matches!(self, Self::Infinite)
    }

    pub fn finite_count(&self) -> Option<u32> {
        match self {
            Self::Count(n) => Some(*n),
            Self::Infinite => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistLoopMode {
    Once,
    RepeatAll(u32),
    InfiniteLoop,
}

impl PlaylistLoopMode {
    pub fn validate(&self) -> Result<(), PlaylistSpecError> {
        match self {
            Self::RepeatAll(0) => Err(PlaylistSpecError::InvalidPlaylistLoopCount { count: 0 }),
            Self::Once | Self::RepeatAll(_) | Self::InfiniteLoop => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeBoundary {
    Immediate,
    Beat,
    Bar,
    RegionEnd,
    Subdivision { divisor: u32 },
}

impl QuantizeBoundary {
    pub fn validate(&self) -> Result<(), PlaylistSpecError> {
        match self {
            Self::Subdivision { divisor: 0 } => {
                Err(PlaylistSpecError::InvalidQuantizeSubdivision { divisor: 0 })
            }
            _ => Ok(()),
        }
    }

    pub fn compute_trigger_tick(
        &self,
        offset_in_region: u64,
        region_duration: u64,
        ppq: u32,
        time_signature: TimeSignature,
    ) -> Result<u64, PlaylistSpecError> {
        self.validate()?;
        if region_duration == 0 {
            return Err(PlaylistSpecError::ArithmeticOverflow {
                context: "区段时长必须大于 0 才能计算量化跳转边界".to_string(),
            });
        }
        let clamped_offset = offset_in_region.min(region_duration);
        let raw_target = match self {
            Self::Immediate => clamped_offset,
            Self::RegionEnd => region_duration,
            Self::Beat => {
                let grid = time_signature.beat_ticks(ppq)?;
                align_up_next_or_exact(clamped_offset, grid)
            }
            Self::Bar => {
                let grid = time_signature.bar_ticks(ppq)?;
                align_up_next_or_exact(clamped_offset, grid)
            }
            Self::Subdivision { divisor } => {
                let beat = time_signature.beat_ticks(ppq)?;
                let step = (beat / (*divisor as u64)).max(1);
                align_up_next_or_exact(clamped_offset, step)
            }
        };
        Ok(raw_target.min(region_duration))
    }
}

fn align_up_next_or_exact(value: u64, grid: u64) -> u64 {
    if grid == 0 {
        return value;
    }
    let rem = value % grid;
    if rem == 0 {
        value
    } else {
        value.saturating_add(grid - rem)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpTarget {
    EntryIndex(usize),
    EntryId(PlaylistEntryId),
    NextEntry,
    PrevEntry,
    RegionStart,
    PlaylistStart,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpRule {
    Advance,
    JumpTo(JumpTarget),
    LoopCurrentEntry,
    StopAfter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpKind {
    NaturalAdvance,
    RepeatIteration,
    AutoRule,
    ManualQuantized,
    PlaylistLoopWrap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub id: PlaylistEntryId,
    pub region_id: RegionId,
    pub label: String,
    pub repeat_mode: RepeatMode,
    pub enabled: bool,
    pub jump_rule: JumpRule,
    pub exit_quantize: QuantizeBoundary,
}

impl PlaylistEntry {
    pub fn new(
        id: PlaylistEntryId,
        region_id: RegionId,
        label: impl Into<String>,
        repeat_mode: RepeatMode,
    ) -> Result<Self, PlaylistSpecError> {
        repeat_mode.validate(id)?;
        let clean_label = label.into().trim().to_string();
        Ok(Self {
            id,
            region_id,
            label: clean_label,
            repeat_mode,
            enabled: true,
            jump_rule: JumpRule::Advance,
            exit_quantize: QuantizeBoundary::RegionEnd,
        })
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_jump_rule(mut self, jump_rule: JumpRule) -> Self {
        self.jump_rule = jump_rule;
        self
    }

    pub fn with_exit_quantize(
        mut self,
        exit_quantize: QuantizeBoundary,
    ) -> Result<Self, PlaylistSpecError> {
        exit_quantize.validate()?;
        self.exit_quantize = exit_quantize;
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), PlaylistSpecError> {
        self.repeat_mode.validate(self.id)?;
        self.exit_quantize.validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegionPlaylist {
    ppq: u32,
    default_tempo_bpm: f64,
    loop_mode: PlaylistLoopMode,
    regions: BTreeMap<RegionId, RegionSpec>,
    entries: Vec<PlaylistEntry>,
    entry_index_by_id: BTreeMap<PlaylistEntryId, usize>,
    locked_regions: BTreeSet<RegionId>,
}

impl RegionPlaylist {
    pub fn new(ppq: u32, default_tempo_bpm: f64) -> Result<Self, PlaylistSpecError> {
        if ppq == 0 || ppq > 192_000 {
            return Err(PlaylistSpecError::InvalidPpq { ppq });
        }
        if !default_tempo_bpm.is_finite() || !(10.0..=999.0).contains(&default_tempo_bpm) {
            return Err(PlaylistSpecError::InvalidTempo {
                bpm: default_tempo_bpm,
            });
        }
        Ok(Self {
            ppq,
            default_tempo_bpm,
            loop_mode: PlaylistLoopMode::Once,
            regions: BTreeMap::new(),
            entries: Vec::new(),
            entry_index_by_id: BTreeMap::new(),
            locked_regions: BTreeSet::new(),
        })
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn default_tempo_bpm(&self) -> f64 {
        self.default_tempo_bpm
    }

    pub fn loop_mode(&self) -> PlaylistLoopMode {
        self.loop_mode
    }

    pub fn set_loop_mode(&mut self, mode: PlaylistLoopMode) -> Result<(), PlaylistSpecError> {
        mode.validate()?;
        self.loop_mode = mode;
        Ok(())
    }

    pub fn regions(&self) -> &BTreeMap<RegionId, RegionSpec> {
        &self.regions
    }

    pub fn entries(&self) -> &[PlaylistEntry] {
        &self.entries
    }

    pub fn region(&self, id: RegionId) -> Option<&RegionSpec> {
        self.regions.get(&id)
    }

    pub fn entry_by_id(&self, id: PlaylistEntryId) -> Option<(usize, &PlaylistEntry)> {
        let index = *self.entry_index_by_id.get(&id)?;
        let entry = self.entries.get(index)?;
        Some((index, entry))
    }

    pub fn register_region(&mut self, region: RegionSpec) -> Result<(), PlaylistSpecError> {
        region.validate()?;
        if self.regions.contains_key(&region.id) {
            return Err(PlaylistSpecError::DuplicateRegionId {
                region_id: region.id,
            });
        }
        if region.locked {
            self.locked_regions.insert(region.id);
        }
        self.regions.insert(region.id, region);
        Ok(())
    }

    pub fn update_region(&mut self, region: RegionSpec) -> Result<(), PlaylistSpecError> {
        region.validate()?;
        let Some(existing) = self.regions.get(&region.id) else {
            return Err(PlaylistSpecError::RegionNotFound {
                region_id: region.id,
            });
        };
        if existing.locked && !region.locked {
            self.locked_regions.remove(&region.id);
        } else if existing.locked {
            return Err(PlaylistSpecError::RegionLocked {
                region_id: region.id,
            });
        } else if region.locked {
            self.locked_regions.insert(region.id);
        }
        self.regions.insert(region.id, region);
        Ok(())
    }

    pub fn remove_region(&mut self, region_id: RegionId) -> Result<RegionSpec, PlaylistSpecError> {
        if self.locked_regions.contains(&region_id) {
            return Err(PlaylistSpecError::RegionLocked { region_id });
        }
        let referenced_by = self
            .entries
            .iter()
            .filter(|entry| entry.region_id == region_id)
            .count();
        if referenced_by > 0 {
            return Err(PlaylistSpecError::RegionInUse {
                region_id,
                reference_count: referenced_by,
            });
        }
        self.regions
            .remove(&region_id)
            .ok_or(PlaylistSpecError::RegionNotFound { region_id })
    }

    pub fn push_entry(&mut self, entry: PlaylistEntry) -> Result<usize, PlaylistSpecError> {
        let index = self.entries.len();
        self.insert_entry(index, entry)?;
        Ok(index)
    }

    pub fn insert_entry(
        &mut self,
        index: usize,
        entry: PlaylistEntry,
    ) -> Result<(), PlaylistSpecError> {
        entry.validate()?;
        if !self.regions.contains_key(&entry.region_id) {
            return Err(PlaylistSpecError::RegionNotFound {
                region_id: entry.region_id,
            });
        }
        if self.entry_index_by_id.contains_key(&entry.id) {
            return Err(PlaylistSpecError::DuplicateEntryId { entry_id: entry.id });
        }
        if index > self.entries.len() {
            return Err(PlaylistSpecError::EntryIndexOutOfBounds {
                index,
                len: self.entries.len(),
            });
        }
        self.entries.insert(index, entry);
        self.rebuild_entry_index();
        Ok(())
    }

    pub fn remove_entry(
        &mut self,
        entry_id: PlaylistEntryId,
    ) -> Result<PlaylistEntry, PlaylistSpecError> {
        let Some(&index) = self.entry_index_by_id.get(&entry_id) else {
            return Err(PlaylistSpecError::EntryNotFound { entry_id });
        };
        let removed = self.entries.remove(index);
        self.rebuild_entry_index();
        Ok(removed)
    }

    pub fn move_entry(
        &mut self,
        entry_id: PlaylistEntryId,
        new_index: usize,
    ) -> Result<(), PlaylistSpecError> {
        let Some(&current_index) = self.entry_index_by_id.get(&entry_id) else {
            return Err(PlaylistSpecError::EntryNotFound { entry_id });
        };
        if new_index >= self.entries.len() {
            return Err(PlaylistSpecError::EntryIndexOutOfBounds {
                index: new_index,
                len: self.entries.len(),
            });
        }
        if current_index == new_index {
            return Ok(());
        }
        let item = self.entries.remove(current_index);
        self.entries.insert(new_index, item);
        self.rebuild_entry_index();
        Ok(())
    }

    pub fn duplicate_entry(
        &mut self,
        source_entry_id: PlaylistEntryId,
        new_entry_id: PlaylistEntryId,
        new_label: Option<String>,
    ) -> Result<usize, PlaylistSpecError> {
        if self.entry_index_by_id.contains_key(&new_entry_id) {
            return Err(PlaylistSpecError::DuplicateEntryId {
                entry_id: new_entry_id,
            });
        }
        let Some(&source_index) = self.entry_index_by_id.get(&source_entry_id) else {
            return Err(PlaylistSpecError::EntryNotFound {
                entry_id: source_entry_id,
            });
        };
        let mut cloned = self.entries[source_index].clone();
        cloned.id = new_entry_id;
        if let Some(label) = new_label {
            cloned.label = label.trim().to_string();
        }
        let insert_at = source_index + 1;
        self.entries.insert(insert_at, cloned);
        self.rebuild_entry_index();
        Ok(insert_at)
    }

    pub fn set_entry_enabled(
        &mut self,
        entry_id: PlaylistEntryId,
        enabled: bool,
    ) -> Result<(), PlaylistSpecError> {
        let entry = self.entry_mut(entry_id)?;
        entry.enabled = enabled;
        Ok(())
    }

    pub fn set_entry_repeat_mode(
        &mut self,
        entry_id: PlaylistEntryId,
        repeat_mode: RepeatMode,
    ) -> Result<(), PlaylistSpecError> {
        repeat_mode.validate(entry_id)?;
        let entry = self.entry_mut(entry_id)?;
        entry.repeat_mode = repeat_mode;
        Ok(())
    }

    pub fn set_entry_jump_rule(
        &mut self,
        entry_id: PlaylistEntryId,
        jump_rule: JumpRule,
    ) -> Result<(), PlaylistSpecError> {
        let entry = self.entry_mut(entry_id)?;
        entry.jump_rule = jump_rule;
        Ok(())
    }

    pub fn set_entry_exit_quantize(
        &mut self,
        entry_id: PlaylistEntryId,
        exit_quantize: QuantizeBoundary,
    ) -> Result<(), PlaylistSpecError> {
        exit_quantize.validate()?;
        let entry = self.entry_mut(entry_id)?;
        entry.exit_quantize = exit_quantize;
        Ok(())
    }

    pub fn clear_entries(&mut self) {
        self.entries.clear();
        self.entry_index_by_id.clear();
    }

    pub fn referenced_region_ids(&self) -> BTreeSet<RegionId> {
        self.entries.iter().map(|e| e.region_id).collect()
    }

    pub fn unreferenced_region_ids(&self) -> BTreeSet<RegionId> {
        let used = self.referenced_region_ids();
        self.regions
            .keys()
            .copied()
            .filter(|id| !used.contains(id))
            .collect()
    }

    pub fn validate(&self) -> Result<(), PlaylistSpecError> {
        if self.ppq == 0 || self.ppq > 192_000 {
            return Err(PlaylistSpecError::InvalidPpq { ppq: self.ppq });
        }
        if !self.default_tempo_bpm.is_finite() || !(10.0..=999.0).contains(&self.default_tempo_bpm)
        {
            return Err(PlaylistSpecError::InvalidTempo {
                bpm: self.default_tempo_bpm,
            });
        }
        self.loop_mode.validate()?;
        for region in self.regions.values() {
            region.validate()?;
        }
        let mut seen_entries = BTreeSet::new();
        for entry in &self.entries {
            entry.validate()?;
            if !seen_entries.insert(entry.id) {
                return Err(PlaylistSpecError::DuplicateEntryId { entry_id: entry.id });
            }
            if !self.regions.contains_key(&entry.region_id) {
                return Err(PlaylistSpecError::RegionNotFound {
                    region_id: entry.region_id,
                });
            }
            if let JumpRule::JumpTo(target) = entry.jump_rule {
                match target {
                    JumpTarget::EntryIndex(idx) if idx >= self.entries.len() => {
                        return Err(PlaylistSpecError::EntryIndexOutOfBounds {
                            index: idx,
                            len: self.entries.len(),
                        });
                    }
                    JumpTarget::EntryId(target_id)
                        if !self.entry_index_by_id.contains_key(&target_id) =>
                    {
                        return Err(PlaylistSpecError::EntryNotFound {
                            entry_id: target_id,
                        });
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn entry_mut(
        &mut self,
        entry_id: PlaylistEntryId,
    ) -> Result<&mut PlaylistEntry, PlaylistSpecError> {
        let Some(&index) = self.entry_index_by_id.get(&entry_id) else {
            return Err(PlaylistSpecError::EntryNotFound { entry_id });
        };
        Ok(&mut self.entries[index])
    }

    fn rebuild_entry_index(&mut self) {
        self.entry_index_by_id.clear();
        for (idx, entry) in self.entries.iter().enumerate() {
            self.entry_index_by_id.insert(entry.id, idx);
        }
    }

    pub fn resolve_target_index(
        &self,
        current_index: usize,
        target: JumpTarget,
        include_disabled: bool,
    ) -> Result<Option<usize>, PlaylistSpecError> {
        let len = self.entries.len();
        if len == 0 {
            return Ok(None);
        }
        match target {
            JumpTarget::EntryIndex(idx) => {
                if idx >= len {
                    return Err(PlaylistSpecError::EntryIndexOutOfBounds { index: idx, len });
                }
                if include_disabled || self.entries[idx].enabled {
                    Ok(Some(idx))
                } else {
                    Ok(self.find_next_enabled(idx))
                }
            }
            JumpTarget::EntryId(entry_id) => {
                let Some(&idx) = self.entry_index_by_id.get(&entry_id) else {
                    return Err(PlaylistSpecError::EntryNotFound { entry_id });
                };
                if include_disabled || self.entries[idx].enabled {
                    Ok(Some(idx))
                } else {
                    Ok(self.find_next_enabled(idx))
                }
            }
            JumpTarget::NextEntry => {
                if include_disabled {
                    Ok((current_index + 1 < len).then_some(current_index + 1))
                } else {
                    Ok(self.find_next_enabled(current_index + 1))
                }
            }
            JumpTarget::PrevEntry => {
                if include_disabled {
                    Ok(current_index.checked_sub(1))
                } else {
                    Ok(self.find_prev_enabled(current_index))
                }
            }
            JumpTarget::RegionStart => Ok(Some(current_index)),
            JumpTarget::PlaylistStart => {
                if include_disabled {
                    Ok(Some(0))
                } else {
                    Ok(self.find_next_enabled(0))
                }
            }
            JumpTarget::Stop => Ok(None),
        }
    }

    fn find_next_enabled(&self, start: usize) -> Option<usize> {
        if start >= self.entries.len() {
            return None;
        }
        self.entries[start..]
            .iter()
            .position(|e| e.enabled)
            .map(|offset| start + offset)
    }

    fn find_prev_enabled(&self, before: usize) -> Option<usize> {
        let end = before.min(self.entries.len());
        self.entries[..end].iter().rposition(|e| e.enabled)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingJump {
    pub target: JumpTarget,
    pub quantize: QuantizeBoundary,
    pub trigger_offset_in_region: u64,
    pub pre_roll_ticks: u64,
    pub crossfade_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamlessTransitionPlan {
    pub source_entry_id: PlaylistEntryId,
    pub source_region_id: RegionId,
    pub target_entry_id: Option<PlaylistEntryId>,
    pub target_region_id: Option<RegionId>,
    pub trigger_offset_in_region: u64,
    pub target_start_offset: u64,
    pub pre_roll_ticks: u64,
    pub crossfade_ticks: u64,
    pub quantize: QuantizeBoundary,
    pub jump_kind: JumpKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackSpan {
    pub entry_id: PlaylistEntryId,
    pub region_id: RegionId,
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub duration_ticks: u64,
    pub repeat_iteration: u32,
    pub playlist_pass: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpEvent {
    pub at_elapsed_ticks: u64,
    pub from_entry_id: PlaylistEntryId,
    pub to_entry_id: Option<PlaylistEntryId>,
    pub kind: JumpKind,
    pub crossfade_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvanceReport {
    pub spans: Vec<PlaybackSpan>,
    pub jumps: Vec<JumpEvent>,
    pub advanced_ticks: u64,
    pub stopped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistTransportState {
    pub current_entry_index: Option<usize>,
    pub offset_in_region: u64,
    pub repeat_iteration: u32,
    pub playlist_pass: u32,
    pub elapsed_ticks: u64,
    pub pending_jump: Option<PendingJump>,
    pub stopped: bool,
}

impl PlaylistTransportState {
    pub fn new(playlist: &RegionPlaylist) -> Result<Self, PlaylistSpecError> {
        playlist.validate()?;
        let first_enabled = playlist.find_next_enabled(0);
        let stopped = first_enabled.is_none();
        Ok(Self {
            current_entry_index: first_enabled,
            offset_in_region: 0,
            repeat_iteration: 1,
            playlist_pass: 1,
            elapsed_ticks: 0,
            pending_jump: None,
            stopped,
        })
    }

    pub fn schedule_jump(
        &mut self,
        playlist: &RegionPlaylist,
        target: JumpTarget,
        quantize: QuantizeBoundary,
        pre_roll_ticks: u64,
        crossfade_ticks: u64,
    ) -> Result<SeamlessTransitionPlan, PlaylistSpecError> {
        quantize.validate()?;
        let Some(current_idx) = self.current_entry_index else {
            return Err(PlaylistSpecError::TransportStopped);
        };
        let entry = &playlist.entries[current_idx];
        let region =
            playlist
                .regions
                .get(&entry.region_id)
                .ok_or(PlaylistSpecError::RegionNotFound {
                    region_id: entry.region_id,
                })?;
        let target_idx = playlist.resolve_target_index(current_idx, target, false)?;
        let trigger_offset = quantize.compute_trigger_tick(
            self.offset_in_region,
            region.duration_ticks(),
            playlist.ppq,
            region.time_signature,
        )?;
        let (target_entry_id, target_region_id) = match target_idx {
            Some(idx) => {
                let target_entry = &playlist.entries[idx];
                (Some(target_entry.id), Some(target_entry.region_id))
            }
            None => (None, None),
        };
        let plan = SeamlessTransitionPlan {
            source_entry_id: entry.id,
            source_region_id: entry.region_id,
            target_entry_id,
            target_region_id,
            trigger_offset_in_region: trigger_offset,
            target_start_offset: 0,
            pre_roll_ticks: pre_roll_ticks.min(trigger_offset),
            crossfade_ticks,
            quantize,
            jump_kind: JumpKind::ManualQuantized,
        };
        self.pending_jump = Some(PendingJump {
            target,
            quantize,
            trigger_offset_in_region: trigger_offset,
            pre_roll_ticks: plan.pre_roll_ticks,
            crossfade_ticks,
        });
        Ok(plan)
    }

    pub fn cancel_pending_jump(&mut self) -> Option<PendingJump> {
        self.pending_jump.take()
    }

    pub fn advance(
        &mut self,
        playlist: &RegionPlaylist,
        delta_ticks: u64,
        max_consecutive_jumps: usize,
    ) -> Result<AdvanceReport, PlaylistSpecError> {
        playlist.validate()?;
        if max_consecutive_jumps == 0 {
            return Err(PlaylistSpecError::InvalidJumpGuard {
                max_consecutive_jumps,
            });
        }
        let mut remaining = delta_ticks;
        let mut spans = Vec::new();
        let mut jumps = Vec::new();
        let mut total_advanced: u64 = 0;
        let mut consecutive_jumps: usize = 0;

        while !self.stopped {
            let Some(current_idx) = self.current_entry_index else {
                self.stopped = true;
                break;
            };
            let entry = &playlist.entries[current_idx];
            let region = playlist.regions.get(&entry.region_id).ok_or(
                PlaylistSpecError::RegionNotFound {
                    region_id: entry.region_id,
                },
            )?;
            let duration = region.duration_ticks();

            if let Some(pending) = self.pending_jump.clone()
                && pending.trigger_offset_in_region <= self.offset_in_region
            {
                consecutive_jumps += 1;
                if consecutive_jumps > max_consecutive_jumps {
                    return Err(PlaylistSpecError::JumpCycleLimitExceeded {
                        limit: max_consecutive_jumps,
                    });
                }
                self.pending_jump = None;
                let target_idx =
                    playlist.resolve_target_index(current_idx, pending.target, false)?;
                let to_entry_id = target_idx.map(|i| playlist.entries[i].id);
                jumps.push(JumpEvent {
                    at_elapsed_ticks: self.elapsed_ticks,
                    from_entry_id: entry.id,
                    to_entry_id,
                    kind: JumpKind::ManualQuantized,
                    crossfade_ticks: pending.crossfade_ticks,
                });
                match target_idx {
                    Some(next_idx) => {
                        self.current_entry_index = Some(next_idx);
                        self.offset_in_region = 0;
                        self.repeat_iteration = 1;
                    }
                    None => {
                        self.current_entry_index = None;
                        self.offset_in_region = 0;
                        self.stopped = true;
                    }
                }
                continue;
            }

            if remaining == 0 {
                break;
            }

            let pending_limit = self
                .pending_jump
                .as_ref()
                .map(|p| p.trigger_offset_in_region.min(duration));
            let boundary = pending_limit.unwrap_or(duration);
            let available = boundary.saturating_sub(self.offset_in_region);
            let step = remaining.min(available);

            if step > 0 {
                let source_start = region.start_tick.saturating_add(self.offset_in_region);
                let source_end = source_start.saturating_add(step);
                spans.push(PlaybackSpan {
                    entry_id: entry.id,
                    region_id: entry.region_id,
                    source_start_tick: source_start,
                    source_end_tick: source_end,
                    duration_ticks: step,
                    repeat_iteration: self.repeat_iteration,
                    playlist_pass: self.playlist_pass,
                });
                self.offset_in_region = self.offset_in_region.saturating_add(step);
                self.elapsed_ticks = self.elapsed_ticks.saturating_add(step);
                total_advanced = total_advanced.saturating_add(step);
                remaining = remaining.saturating_sub(step);
                consecutive_jumps = 0;
            }

            if let Some(pending) = self.pending_jump.clone()
                && self.offset_in_region >= pending.trigger_offset_in_region
            {
                consecutive_jumps += 1;
                if consecutive_jumps > max_consecutive_jumps {
                    return Err(PlaylistSpecError::JumpCycleLimitExceeded {
                        limit: max_consecutive_jumps,
                    });
                }
                self.pending_jump = None;
                let target_idx =
                    playlist.resolve_target_index(current_idx, pending.target, false)?;
                let to_entry_id = target_idx.map(|i| playlist.entries[i].id);
                jumps.push(JumpEvent {
                    at_elapsed_ticks: self.elapsed_ticks,
                    from_entry_id: entry.id,
                    to_entry_id,
                    kind: JumpKind::ManualQuantized,
                    crossfade_ticks: pending.crossfade_ticks,
                });
                match target_idx {
                    Some(next_idx) => {
                        self.current_entry_index = Some(next_idx);
                        self.offset_in_region = 0;
                        self.repeat_iteration = 1;
                    }
                    None => {
                        self.current_entry_index = None;
                        self.offset_in_region = 0;
                        self.stopped = true;
                    }
                }
                continue;
            }

            if self.offset_in_region >= duration {
                consecutive_jumps += 1;
                if consecutive_jumps > max_consecutive_jumps {
                    return Err(PlaylistSpecError::JumpCycleLimitExceeded {
                        limit: max_consecutive_jumps,
                    });
                }
                let can_repeat = match entry.repeat_mode {
                    RepeatMode::Count(n) => self.repeat_iteration < n,
                    RepeatMode::Infinite => true,
                };
                if can_repeat {
                    self.repeat_iteration = self.repeat_iteration.saturating_add(1);
                    self.offset_in_region = 0;
                    jumps.push(JumpEvent {
                        at_elapsed_ticks: self.elapsed_ticks,
                        from_entry_id: entry.id,
                        to_entry_id: Some(entry.id),
                        kind: JumpKind::RepeatIteration,
                        crossfade_ticks: 0,
                    });
                    continue;
                }

                let (next_idx_opt, jump_kind) = match entry.jump_rule {
                    JumpRule::LoopCurrentEntry => (Some(current_idx), JumpKind::AutoRule),
                    JumpRule::StopAfter => (None, JumpKind::AutoRule),
                    JumpRule::JumpTo(target) => (
                        playlist.resolve_target_index(current_idx, target, false)?,
                        JumpKind::AutoRule,
                    ),
                    JumpRule::Advance => {
                        if let Some(next_idx) = playlist.find_next_enabled(current_idx + 1) {
                            (Some(next_idx), JumpKind::NaturalAdvance)
                        } else {
                            let can_wrap = match playlist.loop_mode {
                                PlaylistLoopMode::Once => false,
                                PlaylistLoopMode::RepeatAll(n) => self.playlist_pass < n,
                                PlaylistLoopMode::InfiniteLoop => true,
                            };
                            if can_wrap {
                                self.playlist_pass = self.playlist_pass.saturating_add(1);
                                (playlist.find_next_enabled(0), JumpKind::PlaylistLoopWrap)
                            } else {
                                (None, JumpKind::NaturalAdvance)
                            }
                        }
                    }
                };
                jumps.push(JumpEvent {
                    at_elapsed_ticks: self.elapsed_ticks,
                    from_entry_id: entry.id,
                    to_entry_id: next_idx_opt.map(|i| playlist.entries[i].id),
                    kind: jump_kind,
                    crossfade_ticks: 0,
                });
                match next_idx_opt {
                    Some(next_idx) => {
                        self.current_entry_index = Some(next_idx);
                        self.offset_in_region = 0;
                        self.repeat_iteration = 1;
                    }
                    None => {
                        self.current_entry_index = None;
                        self.offset_in_region = 0;
                        self.stopped = true;
                    }
                }
            } else if step == 0 {
                break;
            }
        }

        Ok(AdvanceReport {
            spans,
            jumps,
            advanced_ticks: total_advanced,
            stopped: self.stopped,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfiniteHandling {
    Error,
    ExpandTimes(u32),
    Skip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenPolicy {
    pub infinite_handling: InfiniteHandling,
    pub max_segments: usize,
    pub max_total_ticks: u64,
    pub include_disabled: bool,
    pub follow_auto_jumps: bool,
    pub playlist_loop_mode_override: Option<PlaylistLoopMode>,
    pub crossfade_ticks: u64,
}

impl Default for FlattenPolicy {
    fn default() -> Self {
        Self {
            infinite_handling: InfiniteHandling::Error,
            max_segments: 4096,
            max_total_ticks: 100_000_000,
            include_disabled: false,
            follow_auto_jumps: true,
            playlist_loop_mode_override: None,
            crossfade_ticks: 0,
        }
    }
}

impl FlattenPolicy {
    pub fn validate(&self) -> Result<(), PlaylistSpecError> {
        if self.max_segments == 0 {
            return Err(PlaylistSpecError::InvalidFlattenLimit {
                reason: "展平最大片段数必须大于 0".to_string(),
            });
        }
        if self.max_total_ticks == 0 {
            return Err(PlaylistSpecError::InvalidFlattenLimit {
                reason: "展平最大总 tick 数必须大于 0".to_string(),
            });
        }
        if let InfiniteHandling::ExpandTimes(0) = self.infinite_handling {
            return Err(PlaylistSpecError::InvalidFlattenLimit {
                reason: "无限循环展开次数必须大于 0".to_string(),
            });
        }
        if let Some(loop_mode) = self.playlist_loop_mode_override {
            loop_mode.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinearTimelineSegment {
    pub segment_index: usize,
    pub entry_id: PlaylistEntryId,
    pub region_id: RegionId,
    pub label: String,
    pub repeat_iteration: u32,
    pub repeat_total: Option<u32>,
    pub playlist_pass: u32,
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub linear_start_tick: u64,
    pub linear_end_tick: u64,
    pub duration_ticks: u64,
    pub jump_from_prev: Option<JumpKind>,
    pub crossfade_in_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePosition {
    pub segment_index: usize,
    pub entry_id: PlaylistEntryId,
    pub region_id: RegionId,
    pub source_tick: u64,
    pub repeat_iteration: u32,
    pub playlist_pass: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinearTimeline {
    pub ppq: u32,
    pub default_tempo_bpm: f64,
    pub segments: Vec<LinearTimelineSegment>,
    pub total_duration_ticks: u64,
    pub truncated_by_cap: bool,
    pub region_usage_counts: BTreeMap<RegionId, usize>,
    pub entry_usage_counts: BTreeMap<PlaylistEntryId, usize>,
}

impl LinearTimeline {
    pub fn locate_tick(&self, linear_tick: u64) -> Option<&LinearTimelineSegment> {
        let idx = self
            .segments
            .partition_point(|seg| seg.linear_end_tick <= linear_tick);
        let seg = self.segments.get(idx)?;
        if linear_tick >= seg.linear_start_tick && linear_tick < seg.linear_end_tick {
            Some(seg)
        } else {
            None
        }
    }

    pub fn map_linear_to_source(&self, linear_tick: u64) -> Option<SourcePosition> {
        let seg = self.locate_tick(linear_tick)?;
        let offset = linear_tick.saturating_sub(seg.linear_start_tick);
        Some(SourcePosition {
            segment_index: seg.segment_index,
            entry_id: seg.entry_id,
            region_id: seg.region_id,
            source_tick: seg.source_start_tick.saturating_add(offset),
            repeat_iteration: seg.repeat_iteration,
            playlist_pass: seg.playlist_pass,
        })
    }

    pub fn map_source_to_linear(&self, region_id: RegionId, source_tick: u64) -> Vec<u64> {
        let mut results = Vec::new();
        for seg in &self.segments {
            if seg.region_id == region_id
                && source_tick >= seg.source_start_tick
                && source_tick < seg.source_end_tick
            {
                let offset = source_tick.saturating_sub(seg.source_start_tick);
                results.push(seg.linear_start_tick.saturating_add(offset));
            }
        }
        results
    }

    pub fn total_duration_seconds(&self) -> f64 {
        if self.ppq == 0 || !self.default_tempo_bpm.is_finite() || self.default_tempo_bpm <= 0.0 {
            return 0.0;
        }
        let beats = (self.total_duration_ticks as f64) / (self.ppq as f64);
        beats * 60.0 / self.default_tempo_bpm
    }

    pub fn checksum_fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0000_0100_0000_01b3;
        let feed_u64 = |h: &mut u64, value: u64| {
            for b in value.to_le_bytes() {
                *h ^= b as u64;
                *h = h.wrapping_mul(prime);
            }
        };
        feed_u64(&mut hash, self.ppq as u64);
        feed_u64(&mut hash, self.total_duration_ticks);
        feed_u64(&mut hash, self.segments.len() as u64);
        feed_u64(&mut hash, u64::from(self.truncated_by_cap));
        for seg in &self.segments {
            feed_u64(&mut hash, seg.segment_index as u64);
            feed_u64(&mut hash, seg.entry_id.0);
            feed_u64(&mut hash, seg.region_id.0);
            feed_u64(&mut hash, seg.repeat_iteration as u64);
            feed_u64(&mut hash, seg.playlist_pass as u64);
            feed_u64(&mut hash, seg.source_start_tick);
            feed_u64(&mut hash, seg.source_end_tick);
            feed_u64(&mut hash, seg.linear_start_tick);
            feed_u64(&mut hash, seg.linear_end_tick);
        }
        format!("rpl-v1:{hash:016x}")
    }
}

pub fn flatten_playlist(
    playlist: &RegionPlaylist,
    policy: &FlattenPolicy,
) -> Result<LinearTimeline, PlaylistSpecError> {
    playlist.validate()?;
    policy.validate()?;

    let loop_mode = policy
        .playlist_loop_mode_override
        .unwrap_or(playlist.loop_mode);
    let mut segments = Vec::new();
    let mut region_usage_counts = BTreeMap::new();
    let mut entry_usage_counts = BTreeMap::new();
    let mut cursor: u64 = 0;
    let mut truncated_by_cap = false;

    let first_index = if policy.include_disabled {
        (!playlist.entries.is_empty()).then_some(0)
    } else {
        playlist.find_next_enabled(0)
    };
    let Some(mut current_idx) = first_index else {
        return Ok(LinearTimeline {
            ppq: playlist.ppq,
            default_tempo_bpm: playlist.default_tempo_bpm,
            segments,
            total_duration_ticks: 0,
            truncated_by_cap: false,
            region_usage_counts,
            entry_usage_counts,
        });
    };

    let mut playlist_pass: u32 = 1;
    let mut pending_jump_kind: Option<JumpKind> = None;

    'outer: loop {
        let entry = &playlist.entries[current_idx];
        let region =
            playlist
                .regions
                .get(&entry.region_id)
                .ok_or(PlaylistSpecError::RegionNotFound {
                    region_id: entry.region_id,
                })?;

        let repeat_count = match entry.repeat_mode {
            RepeatMode::Count(n) => Some(n),
            RepeatMode::Infinite => match policy.infinite_handling {
                InfiniteHandling::Error => {
                    return Err(PlaylistSpecError::InfiniteLoopCannotFlatten {
                        entry_id: entry.id,
                    });
                }
                InfiniteHandling::ExpandTimes(n) => Some(n),
                InfiniteHandling::Skip => None,
            },
        };

        if let Some(count) = repeat_count {
            let duration = region.duration_ticks();
            for iter_idx in 1..=count {
                if segments.len() >= policy.max_segments {
                    truncated_by_cap = true;
                    break 'outer;
                }
                let next_cursor =
                    cursor
                        .checked_add(duration)
                        .ok_or(PlaylistSpecError::ArithmeticOverflow {
                            context: "展平时间轴累加 tick 时发生溢出".to_string(),
                        })?;
                if next_cursor > policy.max_total_ticks {
                    truncated_by_cap = true;
                    break 'outer;
                }
                let jump_kind = if iter_idx == 1 {
                    pending_jump_kind
                } else {
                    Some(JumpKind::RepeatIteration)
                };
                let label = if entry.label.is_empty() {
                    region.name.clone()
                } else {
                    entry.label.clone()
                };
                let seg_index = segments.len();
                let crossfade_in_ticks = if seg_index > 0 {
                    policy.crossfade_ticks.min(duration)
                } else {
                    0
                };
                segments.push(LinearTimelineSegment {
                    segment_index: seg_index,
                    entry_id: entry.id,
                    region_id: entry.region_id,
                    label,
                    repeat_iteration: iter_idx,
                    repeat_total: entry.repeat_mode.finite_count(),
                    playlist_pass,
                    source_start_tick: region.start_tick,
                    source_end_tick: region.end_tick,
                    linear_start_tick: cursor,
                    linear_end_tick: next_cursor,
                    duration_ticks: duration,
                    jump_from_prev: jump_kind,
                    crossfade_in_ticks,
                });
                *region_usage_counts.entry(entry.region_id).or_insert(0) += 1;
                *entry_usage_counts.entry(entry.id).or_insert(0) += 1;
                cursor = next_cursor;
            }
        }

        let (next_idx_opt, next_jump_kind) = if policy.follow_auto_jumps {
            match entry.jump_rule {
                JumpRule::StopAfter => (None, JumpKind::AutoRule),
                JumpRule::LoopCurrentEntry => (Some(current_idx), JumpKind::AutoRule),
                JumpRule::JumpTo(target) => (
                    playlist.resolve_target_index(current_idx, target, policy.include_disabled)?,
                    JumpKind::AutoRule,
                ),
                JumpRule::Advance => {
                    let next_candidate = if policy.include_disabled {
                        (current_idx + 1 < playlist.entries.len()).then_some(current_idx + 1)
                    } else {
                        playlist.find_next_enabled(current_idx + 1)
                    };
                    if let Some(next_idx) = next_candidate {
                        (Some(next_idx), JumpKind::NaturalAdvance)
                    } else {
                        let should_wrap = match loop_mode {
                            PlaylistLoopMode::Once => false,
                            PlaylistLoopMode::RepeatAll(total) => playlist_pass < total,
                            PlaylistLoopMode::InfiniteLoop => true,
                        };
                        if should_wrap {
                            playlist_pass = playlist_pass.saturating_add(1);
                            let start_candidate = if policy.include_disabled {
                                (!playlist.entries.is_empty()).then_some(0)
                            } else {
                                playlist.find_next_enabled(0)
                            };
                            (start_candidate, JumpKind::PlaylistLoopWrap)
                        } else {
                            (None, JumpKind::NaturalAdvance)
                        }
                    }
                }
            }
        } else {
            let next_candidate = if policy.include_disabled {
                (current_idx + 1 < playlist.entries.len()).then_some(current_idx + 1)
            } else {
                playlist.find_next_enabled(current_idx + 1)
            };
            if let Some(next_idx) = next_candidate {
                (Some(next_idx), JumpKind::NaturalAdvance)
            } else {
                let should_wrap = match loop_mode {
                    PlaylistLoopMode::Once => false,
                    PlaylistLoopMode::RepeatAll(total) => playlist_pass < total,
                    PlaylistLoopMode::InfiniteLoop => true,
                };
                if should_wrap {
                    playlist_pass = playlist_pass.saturating_add(1);
                    let start_candidate = if policy.include_disabled {
                        (!playlist.entries.is_empty()).then_some(0)
                    } else {
                        playlist.find_next_enabled(0)
                    };
                    (start_candidate, JumpKind::PlaylistLoopWrap)
                } else {
                    (None, JumpKind::NaturalAdvance)
                }
            }
        };

        match next_idx_opt {
            Some(next_idx) => {
                if segments.len() >= policy.max_segments {
                    truncated_by_cap = true;
                    break;
                }
                current_idx = next_idx;
                pending_jump_kind = Some(next_jump_kind);
            }
            None => break,
        }
    }

    Ok(LinearTimeline {
        ppq: playlist.ppq,
        default_tempo_bpm: playlist.default_tempo_bpm,
        segments,
        total_duration_ticks: cursor,
        truncated_by_cap,
        region_usage_counts,
        entry_usage_counts,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlaylistSpecError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidTempo {
        bpm: f64,
    },
    InvalidTimeSignature {
        reason: String,
    },
    EmptyRegionName {
        region_id: RegionId,
    },
    InvalidRegionRange {
        region_id: RegionId,
        start_tick: u64,
        end_tick: u64,
    },
    DuplicateRegionId {
        region_id: RegionId,
    },
    RegionNotFound {
        region_id: RegionId,
    },
    RegionLocked {
        region_id: RegionId,
    },
    RegionInUse {
        region_id: RegionId,
        reference_count: usize,
    },
    DuplicateEntryId {
        entry_id: PlaylistEntryId,
    },
    EntryNotFound {
        entry_id: PlaylistEntryId,
    },
    EntryIndexOutOfBounds {
        index: usize,
        len: usize,
    },
    InvalidRepeatCount {
        entry_id: PlaylistEntryId,
        count: u32,
    },
    InvalidPlaylistLoopCount {
        count: u32,
    },
    InvalidQuantizeSubdivision {
        divisor: u32,
    },
    InvalidFlattenLimit {
        reason: String,
    },
    InfiniteLoopCannotFlatten {
        entry_id: PlaylistEntryId,
    },
    TransportStopped,
    InvalidJumpGuard {
        max_consecutive_jumps: usize,
    },
    JumpCycleLimitExceeded {
        limit: usize,
    },
    ArithmeticOverflow {
        context: String,
    },
}

impl fmt::Display for PlaylistSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "无效的 PPQ 分辨率：{ppq}，必须位于 1 到 192000 之间")
            }
            Self::InvalidTempo { bpm } => {
                write!(f, "无效的速度值：{bpm} BPM，必须位于 10.0 到 999.0 之间")
            }
            Self::InvalidTimeSignature { reason } => {
                write!(f, "无效的拍号配置：{reason}")
            }
            Self::EmptyRegionName { region_id } => {
                write!(f, "区段 {} 的名称不能为空", region_id.0)
            }
            Self::InvalidRegionRange {
                region_id,
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "区段 {} 的起止范围无效：起始 {start_tick} 必须小于结束 {end_tick}",
                    region_id.0
                )
            }
            Self::DuplicateRegionId { region_id } => {
                write!(f, "区段标识 {} 已存在，不能重复注册", region_id.0)
            }
            Self::RegionNotFound { region_id } => {
                write!(f, "未找到标识为 {} 的区段定义", region_id.0)
            }
            Self::RegionLocked { region_id } => {
                write!(f, "区段 {} 已锁定，禁止修改或删除", region_id.0)
            }
            Self::RegionInUse {
                region_id,
                reference_count,
            } => {
                write!(
                    f,
                    "区段 {} 仍被 {reference_count} 个播放列表条目引用，无法删除",
                    region_id.0
                )
            }
            Self::DuplicateEntryId { entry_id } => {
                write!(f, "播放列表条目 {} 已存在，不能重复插入", entry_id.0)
            }
            Self::EntryNotFound { entry_id } => {
                write!(f, "未找到标识为 {} 的播放列表条目", entry_id.0)
            }
            Self::EntryIndexOutOfBounds { index, len } => {
                write!(f, "播放列表索引 {index} 越界，当前条目总数为 {len}")
            }
            Self::InvalidRepeatCount { entry_id, count } => {
                write!(
                    f,
                    "条目 {} 的重复次数无效：{count}，必须大于等于 1",
                    entry_id.0
                )
            }
            Self::InvalidPlaylistLoopCount { count } => {
                write!(f, "播放列表整体循环次数无效：{count}，必须大于等于 1")
            }
            Self::InvalidQuantizeSubdivision { divisor } => {
                write!(f, "量化细分除数无效：{divisor}，必须大于等于 1")
            }
            Self::InvalidFlattenLimit { reason } => {
                write!(f, "展平导出参数无效：{reason}")
            }
            Self::InfiniteLoopCannotFlatten { entry_id } => {
                write!(
                    f,
                    "条目 {} 配置为无限循环，当前展平策略禁止导出无限循环",
                    entry_id.0
                )
            }
            Self::TransportStopped => write!(f, "当前传输状态已停止，无法预约量化跳转"),
            Self::InvalidJumpGuard {
                max_consecutive_jumps,
            } => {
                write!(
                    f,
                    "最大连续跳转保护阈值无效：{max_consecutive_jumps}，必须大于等于 1"
                )
            }
            Self::JumpCycleLimitExceeded { limit } => {
                write!(f, "连续跳转次数超过安全阈值 {limit}，已中断以防止死循环")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "时间轴算术溢出：{context}")
            }
        }
    }
}

impl std::error::Error for PlaylistSpecError {}

#[cfg(test)]
mod tests;
