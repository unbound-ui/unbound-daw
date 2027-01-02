use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum LinkToggleMode {
    #[default]
    Linked,
    Unlinked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SelectionRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl SelectionRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, LinkToggleError> {
        if end_tick < start_tick {
            return Err(LinkToggleError::InvalidRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn length(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn is_empty(&self) -> bool {
        self.end_tick == self.start_tick
    }

    pub fn contains(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlaps(&self, other: Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn intersection(&self, other: Self) -> Option<Self> {
        let start = self.start_tick.max(other.start_tick);
        let end = self.end_tick.min(other.end_tick);
        if end > start {
            Some(Self {
                start_tick: start,
                end_tick: end,
            })
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SnapUnit {
    #[default]
    Free,
    Beat {
        ticks_per_beat: u64,
    },
    Bar {
        ticks_per_bar: u64,
    },
    Subdivision {
        division_ticks: u64,
    },
    Marker,
    Transient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SnapRoundingPolicy {
    #[default]
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapBoundaryConfig {
    pub enabled: bool,
    pub unit: SnapUnit,
    pub rounding: SnapRoundingPolicy,
    pub magnet_radius_ticks: u64,
    pub relative_offset_ticks: i64,
    pub clamp_min_tick: u64,
    pub clamp_max_tick: u64,
}

impl SnapBoundaryConfig {
    pub fn disabled(project_end_tick: u64) -> Self {
        Self {
            enabled: false,
            unit: SnapUnit::Free,
            rounding: SnapRoundingPolicy::Nearest,
            magnet_radius_ticks: 0,
            relative_offset_ticks: 0,
            clamp_min_tick: 0,
            clamp_max_tick: project_end_tick,
        }
    }

    pub fn validate(&self) -> Result<(), LinkToggleError> {
        if self.clamp_max_tick < self.clamp_min_tick {
            return Err(LinkToggleError::InvalidClampBounds {
                min_tick: self.clamp_min_tick,
                max_tick: self.clamp_max_tick,
            });
        }
        match self.unit {
            SnapUnit::Beat { ticks_per_beat } if ticks_per_beat == 0 => {
                Err(LinkToggleError::InvalidSnapStep)
            }
            SnapUnit::Bar { ticks_per_bar } if ticks_per_bar == 0 => {
                Err(LinkToggleError::InvalidSnapStep)
            }
            SnapUnit::Subdivision { division_ticks } if division_ticks == 0 => {
                Err(LinkToggleError::InvalidSnapStep)
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkipPlaybackMode {
    #[default]
    Disabled,
    SkipTimeSelection,
    LoopBraceOnly,
    LoopBraceAndSkipSelection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JumpReason {
    LoopBraceWrap,
    SkipSelectionBypass,
    ManualJumpToSelectionStart,
    ManualJumpToSelectionEnd,
    ManualJumpToLoopStart,
    ManualJumpToLoopEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionJumpEvent {
    pub from_tick: u64,
    pub to_tick: u64,
    pub reason: JumpReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkToggleError {
    InvalidRange { start_tick: u64, end_tick: u64 },
    EmptyLoopRange,
    InvalidSnapStep,
    InvalidClampBounds { min_tick: u64, max_tick: u64 },
    InvalidJumpTarget { target_tick: u64 },
    HistoryLimitReached,
    NothingToUndo,
    NothingToRedo,
    LoopBraceLocked,
    TimeSelectionLocked,
    UnlinkedSyncDisallowed,
    MissingJumpBoundary,
}

impl fmt::Display for LinkToggleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "选区起止范围无效：结束刻（{}）必须大于等于起始刻（{}）",
                    end_tick, start_tick
                )
            }
            Self::EmptyLoopRange => write!(f, "循环区间不能为空：结束刻必须大于起始刻"),
            Self::InvalidSnapStep => write!(f, "吸附步长必须大于零"),
            Self::InvalidClampBounds { min_tick, max_tick } => {
                write!(
                    f,
                    "吸附钳位边界无效：上限（{}）必须大于等于下限（{}）",
                    max_tick, min_tick
                )
            }
            Self::InvalidJumpTarget { target_tick } => {
                write!(f, "播放跳转目标刻（{}）超出工程允许范围", target_tick)
            }
            Self::HistoryLimitReached => write!(f, "历史记录上限必须大于零"),
            Self::NothingToUndo => write!(f, "历史栈已空，无可撤销操作"),
            Self::NothingToRedo => write!(f, "重做栈已空，无可重做操作"),
            Self::LoopBraceLocked => write!(f, "循环区间当前已锁定，无法修改"),
            Self::TimeSelectionLocked => write!(f, "时间选区当前已锁定，无法修改"),
            Self::UnlinkedSyncDisallowed => write!(f, "当前处于解耦模式，不允许执行自动联动同步"),
            Self::MissingJumpBoundary => write!(f, "缺少对应的选区或循环区间边界，无法跳转"),
        }
    }
}

impl Error for LinkToggleError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineLinkSnapshot {
    pub link_mode: LinkToggleMode,
    pub time_selection: Option<SelectionRange>,
    pub loop_brace: Option<SelectionRange>,
    pub loop_enabled: bool,
    pub skip_mode: SkipPlaybackMode,
    pub snap_config: SnapBoundaryConfig,
    pub time_selection_locked: bool,
    pub loop_brace_locked: bool,
    pub project_end_tick: u64,
    pub revision: u64,
    pub saved_unlinked_time_selection: Option<SelectionRange>,
    pub saved_unlinked_loop_brace: Option<SelectionRange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkAuditReport {
    pub link_mode: LinkToggleMode,
    pub is_synchronized: bool,
    pub loop_overlaps_selection: bool,
    pub selection_fully_inside_loop: bool,
    pub skip_mode: SkipPlaybackMode,
    pub time_selection_locked: bool,
    pub loop_brace_locked: bool,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub revision: u64,
    pub jump_counts: BTreeMap<JumpReason, usize>,
}

#[derive(Debug, Clone)]
pub struct TimelineLinkController {
    snapshot: TimelineLinkSnapshot,
    undo_stack: Vec<TimelineLinkSnapshot>,
    redo_stack: Vec<TimelineLinkSnapshot>,
    max_history_depth: usize,
    markers: BTreeSet<u64>,
    transients: BTreeSet<u64>,
    jump_log: Vec<SelectionJumpEvent>,
}

impl TimelineLinkController {
    pub fn new(project_end_tick: u64, max_history_depth: usize) -> Result<Self, LinkToggleError> {
        if max_history_depth == 0 {
            return Err(LinkToggleError::HistoryLimitReached);
        }
        Ok(Self {
            snapshot: TimelineLinkSnapshot {
                link_mode: LinkToggleMode::Linked,
                time_selection: None,
                loop_brace: None,
                loop_enabled: false,
                skip_mode: SkipPlaybackMode::Disabled,
                snap_config: SnapBoundaryConfig::disabled(project_end_tick),
                time_selection_locked: false,
                loop_brace_locked: false,
                project_end_tick,
                revision: 0,
                saved_unlinked_time_selection: None,
                saved_unlinked_loop_brace: None,
            },
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history_depth,
            markers: BTreeSet::new(),
            transients: BTreeSet::new(),
            jump_log: Vec::new(),
        })
    }

    pub fn snapshot(&self) -> &TimelineLinkSnapshot {
        &self.snapshot
    }

    pub fn markers(&self) -> &BTreeSet<u64> {
        &self.markers
    }

    pub fn transients(&self) -> &BTreeSet<u64> {
        &self.transients
    }

    pub fn jump_log(&self) -> &[SelectionJumpEvent] {
        &self.jump_log
    }

    pub fn clear_jump_log(&mut self) {
        self.jump_log.clear();
    }

    pub fn add_marker(&mut self, tick: u64) -> Result<(), LinkToggleError> {
        if tick > self.snapshot.project_end_tick {
            return Err(LinkToggleError::InvalidJumpTarget { target_tick: tick });
        }
        self.markers.insert(tick);
        Ok(())
    }

    pub fn remove_marker(&mut self, tick: u64) -> bool {
        self.markers.remove(&tick)
    }

    pub fn add_transient(&mut self, tick: u64) -> Result<(), LinkToggleError> {
        if tick > self.snapshot.project_end_tick {
            return Err(LinkToggleError::InvalidJumpTarget { target_tick: tick });
        }
        self.transients.insert(tick);
        Ok(())
    }

    pub fn remove_transient(&mut self, tick: u64) -> bool {
        self.transients.remove(&tick)
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= self.max_history_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.snapshot.clone());
        self.redo_stack.clear();
    }

    fn bump_revision(&mut self) {
        self.snapshot.revision = self.snapshot.revision.saturating_add(1);
    }

    pub fn set_link_mode(&mut self, mode: LinkToggleMode) -> Result<(), LinkToggleError> {
        if self.snapshot.link_mode == mode {
            return Ok(());
        }
        self.push_undo();
        match mode {
            LinkToggleMode::Unlinked => {
                self.snapshot.saved_unlinked_time_selection = self.snapshot.time_selection;
                self.snapshot.saved_unlinked_loop_brace = self.snapshot.loop_brace;
                self.snapshot.link_mode = LinkToggleMode::Unlinked;
            }
            LinkToggleMode::Linked => {
                self.snapshot.link_mode = LinkToggleMode::Linked;
                if let Some(sel) = self.snapshot.time_selection {
                    if !sel.is_empty() && !self.snapshot.loop_brace_locked {
                        self.snapshot.loop_brace = Some(sel);
                    }
                } else if let Some(loop_range) = self.snapshot.loop_brace {
                    if !self.snapshot.time_selection_locked {
                        self.snapshot.time_selection = Some(loop_range);
                    }
                }
            }
        }
        self.bump_revision();
        Ok(())
    }

    pub fn toggle_link_mode(&mut self) -> Result<LinkToggleMode, LinkToggleError> {
        let next = match self.snapshot.link_mode {
            LinkToggleMode::Linked => LinkToggleMode::Unlinked,
            LinkToggleMode::Unlinked => LinkToggleMode::Linked,
        };
        self.set_link_mode(next)?;
        Ok(next)
    }

    pub fn sync_loop_from_selection(&mut self) -> Result<(), LinkToggleError> {
        if self.snapshot.link_mode != LinkToggleMode::Linked {
            return Err(LinkToggleError::UnlinkedSyncDisallowed);
        }
        if self.snapshot.loop_brace_locked {
            return Err(LinkToggleError::LoopBraceLocked);
        }
        let Some(sel) = self.snapshot.time_selection else {
            return Err(LinkToggleError::MissingJumpBoundary);
        };
        if sel.is_empty() {
            return Err(LinkToggleError::EmptyLoopRange);
        }
        self.push_undo();
        self.snapshot.loop_brace = Some(sel);
        self.bump_revision();
        Ok(())
    }

    pub fn set_locks(&mut self, time_selection_locked: bool, loop_brace_locked: bool) {
        if self.snapshot.time_selection_locked == time_selection_locked
            && self.snapshot.loop_brace_locked == loop_brace_locked
        {
            return;
        }
        self.push_undo();
        self.snapshot.time_selection_locked = time_selection_locked;
        self.snapshot.loop_brace_locked = loop_brace_locked;
        self.bump_revision();
    }

    pub fn set_snap_config(&mut self, config: SnapBoundaryConfig) -> Result<(), LinkToggleError> {
        config.validate()?;
        if config.clamp_max_tick > self.snapshot.project_end_tick {
            return Err(LinkToggleError::InvalidClampBounds {
                min_tick: config.clamp_min_tick,
                max_tick: config.clamp_max_tick,
            });
        }
        self.push_undo();
        self.snapshot.snap_config = config;
        self.bump_revision();
        Ok(())
    }

    pub fn set_loop_enabled(&mut self, enabled: bool) {
        if self.snapshot.loop_enabled == enabled {
            return;
        }
        self.push_undo();
        self.snapshot.loop_enabled = enabled;
        self.bump_revision();
    }

    pub fn set_skip_mode(&mut self, mode: SkipPlaybackMode) {
        if self.snapshot.skip_mode == mode {
            return;
        }
        self.push_undo();
        self.snapshot.skip_mode = mode;
        self.bump_revision();
    }

    pub fn snap_tick(&self, tick: u64) -> Result<u64, LinkToggleError> {
        let cfg = &self.snapshot.snap_config;
        cfg.validate()?;
        let clamped_input = tick.clamp(cfg.clamp_min_tick, cfg.clamp_max_tick);
        if !cfg.enabled {
            return Ok(clamped_input);
        }
        let candidate = match cfg.unit {
            SnapUnit::Free => clamped_input,
            SnapUnit::Beat { ticks_per_beat } => snap_to_grid(
                clamped_input,
                ticks_per_beat,
                cfg.relative_offset_ticks,
                cfg.rounding,
            ),
            SnapUnit::Bar { ticks_per_bar } => snap_to_grid(
                clamped_input,
                ticks_per_bar,
                cfg.relative_offset_ticks,
                cfg.rounding,
            ),
            SnapUnit::Subdivision { division_ticks } => snap_to_grid(
                clamped_input,
                division_ticks,
                cfg.relative_offset_ticks,
                cfg.rounding,
            ),
            SnapUnit::Marker => snap_to_points(clamped_input, &self.markers, cfg.rounding),
            SnapUnit::Transient => snap_to_points(clamped_input, &self.transients, cfg.rounding),
        };
        let bounded = candidate.clamp(cfg.clamp_min_tick, cfg.clamp_max_tick);
        if cfg.magnet_radius_ticks > 0 {
            let dist = clamped_input.abs_diff(bounded);
            if dist > cfg.magnet_radius_ticks {
                return Ok(clamped_input);
            }
        }
        Ok(bounded)
    }

    pub fn snap_range(&self, range: SelectionRange) -> Result<SelectionRange, LinkToggleError> {
        let start = self.snap_tick(range.start_tick)?;
        let end = self.snap_tick(range.end_tick)?;
        SelectionRange::new(start, end)
    }

    pub fn set_time_selection(
        &mut self,
        range: Option<SelectionRange>,
        apply_snap: bool,
    ) -> Result<(), LinkToggleError> {
        if self.snapshot.time_selection_locked {
            return Err(LinkToggleError::TimeSelectionLocked);
        }
        let resolved = match range {
            Some(r) => {
                if r.end_tick > self.snapshot.project_end_tick {
                    return Err(LinkToggleError::InvalidJumpTarget {
                        target_tick: r.end_tick,
                    });
                }
                if apply_snap {
                    Some(self.snap_range(r)?)
                } else {
                    Some(r)
                }
            }
            None => None,
        };
        self.push_undo();
        self.snapshot.time_selection = resolved;
        if self.snapshot.link_mode == LinkToggleMode::Linked && !self.snapshot.loop_brace_locked {
            match resolved {
                Some(r) if !r.is_empty() => self.snapshot.loop_brace = Some(r),
                None => self.snapshot.loop_brace = None,
                _ => {}
            }
        }
        self.bump_revision();
        Ok(())
    }

    pub fn set_loop_brace(
        &mut self,
        range: Option<SelectionRange>,
        apply_snap: bool,
    ) -> Result<(), LinkToggleError> {
        if self.snapshot.loop_brace_locked {
            return Err(LinkToggleError::LoopBraceLocked);
        }
        let resolved = match range {
            Some(r) => {
                if r.end_tick > self.snapshot.project_end_tick {
                    return Err(LinkToggleError::InvalidJumpTarget {
                        target_tick: r.end_tick,
                    });
                }
                let final_range = if apply_snap { self.snap_range(r)? } else { r };
                if final_range.is_empty() {
                    return Err(LinkToggleError::EmptyLoopRange);
                }
                Some(final_range)
            }
            None => None,
        };
        self.push_undo();
        self.snapshot.loop_brace = resolved;
        if self.snapshot.link_mode == LinkToggleMode::Linked && !self.snapshot.time_selection_locked
        {
            self.snapshot.time_selection = resolved;
        }
        self.bump_revision();
        Ok(())
    }

    pub fn resolve_playback_advance(
        &mut self,
        current_tick: u64,
        delta_ticks: u64,
    ) -> Result<(u64, Vec<SelectionJumpEvent>), LinkToggleError> {
        if current_tick > self.snapshot.project_end_tick {
            return Err(LinkToggleError::InvalidJumpTarget {
                target_tick: current_tick,
            });
        }
        let mut pos = current_tick;
        let mut remaining = delta_ticks;
        let mut events = Vec::new();
        let skip_active = matches!(
            self.snapshot.skip_mode,
            SkipPlaybackMode::SkipTimeSelection | SkipPlaybackMode::LoopBraceAndSkipSelection
        );
        let loop_active = self.snapshot.loop_enabled
            || matches!(
                self.snapshot.skip_mode,
                SkipPlaybackMode::LoopBraceOnly | SkipPlaybackMode::LoopBraceAndSkipSelection
            );
        let skip_range = if skip_active {
            self.snapshot.time_selection.filter(|r| !r.is_empty())
        } else {
            None
        };
        let loop_range = if loop_active {
            self.snapshot.loop_brace.filter(|r| !r.is_empty())
        } else {
            None
        };

        let mut guard = 0usize;
        while remaining > 0 && guard < 16 {
            guard += 1;
            if let Some(sr) = skip_range
                && sr.contains(pos)
            {
                let evt = SelectionJumpEvent {
                    from_tick: pos,
                    to_tick: sr.end_tick,
                    reason: JumpReason::SkipSelectionBypass,
                };
                events.push(evt);
                self.jump_log.push(evt);
                pos = sr.end_tick;
                continue;
            }
            if let Some(lr) = loop_range
                && pos == lr.end_tick
            {
                let evt = SelectionJumpEvent {
                    from_tick: pos,
                    to_tick: lr.start_tick,
                    reason: JumpReason::LoopBraceWrap,
                };
                events.push(evt);
                self.jump_log.push(evt);
                pos = lr.start_tick;
                continue;
            }
            let next_linear = pos
                .saturating_add(remaining)
                .min(self.snapshot.project_end_tick);
            let mut next_stop = next_linear;
            let mut stop_kind: Option<JumpReason> = None;

            if let Some(sr) = skip_range
                && pos < sr.start_tick
                && next_linear >= sr.start_tick
                && sr.start_tick <= next_stop
            {
                next_stop = sr.start_tick;
                stop_kind = Some(JumpReason::SkipSelectionBypass);
            }
            if let Some(lr) = loop_range
                && pos < lr.end_tick
                && next_linear >= lr.end_tick
                && lr.end_tick < next_stop
            {
                next_stop = lr.end_tick;
                stop_kind = Some(JumpReason::LoopBraceWrap);
            } else if let Some(lr) = loop_range
                && pos < lr.end_tick
                && next_linear >= lr.end_tick
                && lr.end_tick == next_stop
                && stop_kind.is_none()
            {
                stop_kind = Some(JumpReason::LoopBraceWrap);
            }

            let consumed = next_stop.saturating_sub(pos);
            pos = next_stop;
            remaining = remaining.saturating_sub(consumed);

            match stop_kind {
                Some(JumpReason::SkipSelectionBypass) => {
                    if let Some(sr) = skip_range {
                        let evt = SelectionJumpEvent {
                            from_tick: pos,
                            to_tick: sr.end_tick,
                            reason: JumpReason::SkipSelectionBypass,
                        };
                        events.push(evt);
                        self.jump_log.push(evt);
                        pos = sr.end_tick;
                    }
                }
                Some(JumpReason::LoopBraceWrap) => {
                    if let Some(lr) = loop_range {
                        let evt = SelectionJumpEvent {
                            from_tick: pos,
                            to_tick: lr.start_tick,
                            reason: JumpReason::LoopBraceWrap,
                        };
                        events.push(evt);
                        self.jump_log.push(evt);
                        pos = lr.start_tick;
                    }
                }
                _ => {
                    break;
                }
            }
        }
        Ok((pos, events))
    }

    pub fn manual_jump(
        &mut self,
        reason: JumpReason,
        from_tick: u64,
    ) -> Result<u64, LinkToggleError> {
        if from_tick > self.snapshot.project_end_tick {
            return Err(LinkToggleError::InvalidJumpTarget {
                target_tick: from_tick,
            });
        }
        let target = match reason {
            JumpReason::ManualJumpToSelectionStart => self
                .snapshot
                .time_selection
                .map(|r| r.start_tick)
                .ok_or(LinkToggleError::MissingJumpBoundary)?,
            JumpReason::ManualJumpToSelectionEnd => self
                .snapshot
                .time_selection
                .map(|r| r.end_tick)
                .ok_or(LinkToggleError::MissingJumpBoundary)?,
            JumpReason::ManualJumpToLoopStart => self
                .snapshot
                .loop_brace
                .map(|r| r.start_tick)
                .ok_or(LinkToggleError::MissingJumpBoundary)?,
            JumpReason::ManualJumpToLoopEnd => self
                .snapshot
                .loop_brace
                .map(|r| r.end_tick)
                .ok_or(LinkToggleError::MissingJumpBoundary)?,
            JumpReason::LoopBraceWrap => self
                .snapshot
                .loop_brace
                .map(|r| r.start_tick)
                .ok_or(LinkToggleError::MissingJumpBoundary)?,
            JumpReason::SkipSelectionBypass => self
                .snapshot
                .time_selection
                .map(|r| r.end_tick)
                .ok_or(LinkToggleError::MissingJumpBoundary)?,
        };
        if target > self.snapshot.project_end_tick {
            return Err(LinkToggleError::InvalidJumpTarget {
                target_tick: target,
            });
        }
        self.jump_log.push(SelectionJumpEvent {
            from_tick,
            to_tick: target,
            reason,
        });
        Ok(target)
    }

    pub fn undo(&mut self) -> Result<(), LinkToggleError> {
        let Some(prev) = self.undo_stack.pop() else {
            return Err(LinkToggleError::NothingToUndo);
        };
        let current = self.snapshot.clone();
        self.redo_stack.push(current);
        self.snapshot = prev;
        Ok(())
    }

    pub fn redo(&mut self) -> Result<(), LinkToggleError> {
        let Some(next) = self.redo_stack.pop() else {
            return Err(LinkToggleError::NothingToRedo);
        };
        let current = self.snapshot.clone();
        self.undo_stack.push(current);
        self.snapshot = next;
        Ok(())
    }

    pub fn is_synchronized(&self) -> bool {
        self.snapshot.time_selection == self.snapshot.loop_brace
    }

    pub fn audit_report(&self) -> LinkAuditReport {
        let (loop_overlaps_selection, selection_fully_inside_loop) =
            match (self.snapshot.time_selection, self.snapshot.loop_brace) {
                (Some(sel), Some(lr)) => (
                    sel.overlaps(lr),
                    sel.start_tick >= lr.start_tick && sel.end_tick <= lr.end_tick,
                ),
                _ => (false, false),
            };
        let mut jump_counts = BTreeMap::new();
        for evt in &self.jump_log {
            let entry = jump_counts.entry(evt.reason).or_insert(0);
            *entry += 1;
        }
        LinkAuditReport {
            link_mode: self.snapshot.link_mode,
            is_synchronized: self.is_synchronized(),
            loop_overlaps_selection,
            selection_fully_inside_loop,
            skip_mode: self.snapshot.skip_mode,
            time_selection_locked: self.snapshot.time_selection_locked,
            loop_brace_locked: self.snapshot.loop_brace_locked,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            revision: self.snapshot.revision,
            jump_counts,
        }
    }
}

fn snap_to_grid(
    tick: u64,
    step: u64,
    relative_offset_ticks: i64,
    rounding: SnapRoundingPolicy,
) -> u64 {
    let shifted = (tick as i128).saturating_sub(relative_offset_ticks as i128);
    let step_i = step as i128;
    let snapped_shifted = match rounding {
        SnapRoundingPolicy::Floor => shifted.div_euclid(step_i).saturating_mul(step_i),
        SnapRoundingPolicy::Ceil => {
            let rem = shifted.rem_euclid(step_i);
            if rem == 0 {
                shifted
            } else {
                shifted
                    .div_euclid(step_i)
                    .saturating_add(1)
                    .saturating_mul(step_i)
            }
        }
        SnapRoundingPolicy::Nearest => {
            let floor_val = shifted.div_euclid(step_i).saturating_mul(step_i);
            let ceil_val = floor_val.saturating_add(step_i);
            if shifted.saturating_sub(floor_val) <= ceil_val.saturating_sub(shifted) {
                floor_val
            } else {
                ceil_val
            }
        }
    };
    let result = snapped_shifted.saturating_add(relative_offset_ticks as i128);
    if result <= 0 {
        0
    } else if result > u64::MAX as i128 {
        u64::MAX
    } else {
        result as u64
    }
}

fn snap_to_points(tick: u64, points: &BTreeSet<u64>, rounding: SnapRoundingPolicy) -> u64 {
    if points.is_empty() {
        return tick;
    }
    let floor_pt = points.range(..=tick).next_back().copied();
    let ceil_pt = points.range(tick..).next().copied();
    match rounding {
        SnapRoundingPolicy::Floor => floor_pt.unwrap_or(tick),
        SnapRoundingPolicy::Ceil => ceil_pt.unwrap_or(tick),
        SnapRoundingPolicy::Nearest => match (floor_pt, ceil_pt) {
            (Some(lo), Some(hi)) => {
                if tick.saturating_sub(lo) <= hi.saturating_sub(tick) {
                    lo
                } else {
                    hi
                }
            }
            (Some(lo), None) => lo,
            (None, Some(hi)) => hi,
            (None, None) => tick,
        },
    }
}

pub fn mode_label_zh(mode: LinkToggleMode) -> &'static str {
    match mode {
        LinkToggleMode::Linked => "联动模式",
        LinkToggleMode::Unlinked => "解耦模式",
    }
}

pub fn skip_mode_label_zh(mode: SkipPlaybackMode) -> &'static str {
    match mode {
        SkipPlaybackMode::Disabled => "常规播放",
        SkipPlaybackMode::SkipTimeSelection => "跳过时间选区",
        SkipPlaybackMode::LoopBraceOnly => "仅循环区间",
        SkipPlaybackMode::LoopBraceAndSkipSelection => "循环并跳过选区",
    }
}

pub fn jump_reason_label_zh(reason: JumpReason) -> &'static str {
    match reason {
        JumpReason::LoopBraceWrap => "循环区间回绕",
        JumpReason::SkipSelectionBypass => "跳过时间选区",
        JumpReason::ManualJumpToSelectionStart => "跳转至选区起点",
        JumpReason::ManualJumpToSelectionEnd => "跳转至选区终点",
        JumpReason::ManualJumpToLoopStart => "跳转至循环起点",
        JumpReason::ManualJumpToLoopEnd => "跳转至循环终点",
    }
}

pub fn snap_unit_label_zh(unit: SnapUnit) -> &'static str {
    match unit {
        SnapUnit::Free => "自由无吸附",
        SnapUnit::Beat { .. } => "按拍吸附",
        SnapUnit::Bar { .. } => "按小节吸附",
        SnapUnit::Subdivision { .. } => "按细分网格吸附",
        SnapUnit::Marker => "按标记点吸附",
        SnapUnit::Transient => "按瞬态点吸附",
    }
}

#[cfg(test)]
mod tests;
