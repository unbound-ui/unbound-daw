use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TempoPointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SignaturePointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AutomationPointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EditGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorDomain {
    Marker,
    TempoPoint,
    TimeSignature,
    AutomationPoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleScope {
    SingleTrack(TrackId),
    LockedGroup(EditGroupId),
    AllUnlockedTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RippleDirection {
    Insert,
    Delete,
    Move,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LockMode {
    #[default]
    FollowRipple,
    PinnedAbsolute,
    PinnedBarBeat,
    BlockRipple,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossBoundaryPolicy {
    #[default]
    Reject,
    SkipLocked,
    SnapToAnchor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureValue {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignatureValue {
    pub fn validate(&self) -> Result<(), RippleLockError> {
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > 32 || !valid_denom {
            return Err(RippleLockError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> Result<u64, RippleLockError> {
        validate_ppq(ppq)?;
        self.validate()?;
        let whole_note_ticks = u64::from(ppq) * 4;
        let beat_ticks = whole_note_ticks / u64::from(self.denominator);
        if beat_ticks == 0 {
            return Err(RippleLockError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(beat_ticks * u64::from(self.numerator))
    }

    pub fn label_zh(&self) -> String {
        format!("{}/{} 拍", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerAnchor {
    pub id: MarkerId,
    pub tick: u64,
    pub name_zh: String,
    pub lock_mode: LockMode,
    pub is_region_end: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoAnchor {
    pub id: TempoPointId,
    pub tick: u64,
    pub bpm_milli: u32,
    pub lock_mode: LockMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignatureAnchor {
    pub id: SignaturePointId,
    pub tick: u64,
    pub signature: TimeSignatureValue,
    pub lock_mode: LockMode,
    pub bar_aligned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationAnchor {
    pub id: AutomationPointId,
    pub track_id: TrackId,
    pub lane_id: u32,
    pub tick: u64,
    pub value_bp: i32,
    pub lock_mode: LockMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleCouplingPolicy {
    pub ppq: u32,
    pub scope: RippleScope,
    pub boundary_policy: CrossBoundaryPolicy,
    pub couple_markers: bool,
    pub couple_tempo: bool,
    pub couple_signatures: bool,
    pub couple_automation: bool,
    pub enforce_bar_aligned_signature: bool,
    pub locked_tracks: BTreeSet<TrackId>,
    pub track_groups: BTreeMap<TrackId, EditGroupId>,
}

impl RippleCouplingPolicy {
    pub fn default_all_coupled(ppq: u32) -> Self {
        Self {
            ppq,
            scope: RippleScope::AllUnlockedTracks,
            boundary_policy: CrossBoundaryPolicy::Reject,
            couple_markers: true,
            couple_tempo: true,
            couple_signatures: true,
            couple_automation: true,
            enforce_bar_aligned_signature: true,
            locked_tracks: BTreeSet::new(),
            track_groups: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), RippleLockError> {
        validate_ppq(self.ppq)?;
        if let RippleScope::LockedGroup(group_id) = self.scope {
            let has_member = self.track_groups.values().any(|g| *g == group_id);
            if !has_member {
                return Err(RippleLockError::EmptyTrackGroup(group_id));
            }
        }
        Ok(())
    }

    fn track_in_scope(&self, track_id: TrackId) -> bool {
        if self.locked_tracks.contains(&track_id) {
            return false;
        }
        match self.scope {
            RippleScope::SingleTrack(target) => target == track_id,
            RippleScope::LockedGroup(group_id) => {
                self.track_groups.get(&track_id).copied() == Some(group_id)
            }
            RippleScope::AllUnlockedTracks => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleEditCommand {
    pub anchor_tick: u64,
    pub delta_ticks: i64,
    pub direction: RippleDirection,
    pub delete_window_end: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RippleLockSnapshot {
    pub revision: u64,
    pub markers: BTreeMap<MarkerId, MarkerAnchor>,
    pub tempos: BTreeMap<TempoPointId, TempoAnchor>,
    pub signatures: BTreeMap<SignaturePointId, SignatureAnchor>,
    pub automations: BTreeMap<AutomationPointId, AutomationAnchor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorDisplacement {
    pub domain: AnchorDomain,
    pub entity_id: u64,
    pub before_tick: u64,
    pub after_tick: u64,
    pub lock_mode: LockMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedAnchor {
    pub domain: AnchorDomain,
    pub entity_id: u64,
    pub tick: u64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleImpactPlan {
    pub base_revision: u64,
    pub next_revision: u64,
    pub displacements: Vec<AnchorDisplacement>,
    pub skipped: Vec<SkippedAnchor>,
    pub bar_alignment_warnings: Vec<String>,
    pub has_collision: bool,
}

impl RippleImpactPlan {
    pub fn moved_count(&self) -> usize {
        self.displacements.len()
    }

    pub fn skipped_count(&self) -> usize {
        self.skipped.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RippleUndoEntry {
    pub tx_id: u64,
    pub label_zh: String,
    pub base_revision: u64,
    pub next_revision: u64,
    pub displacements: Vec<AnchorDisplacement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleLockError {
    InvalidPpq(u32),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidTempoBpmMilli(u32),
    InvalidAutomationValueBp(i32),
    ZeroDeltaNotAllowed,
    DirectionDeltaMismatch,
    InvalidDeleteWindow {
        start: u64,
        end: u64,
    },
    TickUnderflow {
        domain: AnchorDomain,
        entity_id: u64,
        tick: u64,
        delta: i64,
    },
    TickOverflow {
        domain: AnchorDomain,
        entity_id: u64,
        tick: u64,
        delta: i64,
    },
    BlockedByLockedAnchor {
        domain: AnchorDomain,
        entity_id: u64,
        tick: u64,
    },
    DeleteWindowHitsLockedAnchor {
        domain: AnchorDomain,
        entity_id: u64,
        tick: u64,
    },
    SignatureBarAlignmentBroken {
        signature_id: SignaturePointId,
        tick: u64,
    },
    DuplicateTickCollision {
        domain: AnchorDomain,
        tick: u64,
    },
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    NothingToUndo,
    NothingToRedo,
    UnknownEntity {
        domain: AnchorDomain,
        entity_id: u64,
    },
    EmptyTrackGroup(EditGroupId),
}

impl fmt::Display for RippleLockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => {
                write!(f, "无效的每四分音符刻度数：{ppq}（允许范围 24 至 15360）")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "无效的拍号：{numerator}/{denominator}（分子须为 1 至 32，分母须为 1 至 32 的 2 次幂）"
            ),
            Self::InvalidTempoBpmMilli(bpm) => write!(
                f,
                "无效的速度值：{bpm} 毫拍每分（允许范围 20000 至 999000）"
            ),
            Self::InvalidAutomationValueBp(bp) => write!(
                f,
                "无效的自动化节点数值：{bp} 基点（允许范围 -10000 至 10000）"
            ),
            Self::ZeroDeltaNotAllowed => write!(f, "波纹编辑位移量不能为零"),
            Self::DirectionDeltaMismatch => write!(f, "波纹编辑方向与位移正负号不匹配"),
            Self::InvalidDeleteWindow { start, end } => {
                write!(f, "无效的波纹删除区间：起点 {start} 必须小于终点 {end}")
            }
            Self::TickUnderflow {
                domain,
                entity_id,
                tick,
                delta,
            } => write!(
                f,
                "{}（编号 {entity_id}）在刻度 {tick} 应用位移 {delta} 时发生负向溢出",
                domain_label_zh(*domain)
            ),
            Self::TickOverflow {
                domain,
                entity_id,
                tick,
                delta,
            } => write!(
                f,
                "{}（编号 {entity_id}）在刻度 {tick} 应用位移 {delta} 时发生正向溢出",
                domain_label_zh(*domain)
            ),
            Self::BlockedByLockedAnchor {
                domain,
                entity_id,
                tick,
            } => write!(
                f,
                "波纹编辑被锁定的{}（编号 {entity_id}，刻度 {tick}）阻断",
                domain_label_zh(*domain)
            ),
            Self::DeleteWindowHitsLockedAnchor {
                domain,
                entity_id,
                tick,
            } => write!(
                f,
                "删除区间命中锁定的{}（编号 {entity_id}，刻度 {tick}）",
                domain_label_zh(*domain)
            ),
            Self::SignatureBarAlignmentBroken { signature_id, tick } => write!(
                f,
                "拍号锚点（编号 {}）移动至刻度 {tick} 后破坏小节对齐",
                signature_id.0
            ),
            Self::DuplicateTickCollision { domain, tick } => write!(
                f,
                "{}在刻度 {tick} 发生重复位置碰撞",
                domain_label_zh(*domain)
            ),
            Self::RevisionConflict { expected, actual } => {
                write!(f, "时间线快照修订号冲突：期望 {expected}，当前为 {actual}")
            }
            Self::NothingToUndo => write!(f, "撤销栈已空，无可撤销的波纹锚点操作"),
            Self::NothingToRedo => write!(f, "重做栈已空，无可重做的波纹锚点操作"),
            Self::UnknownEntity { domain, entity_id } => write!(
                f,
                "找不到指定的{}（编号 {entity_id}）",
                domain_label_zh(*domain)
            ),
            Self::EmptyTrackGroup(group_id) => {
                write!(f, "指定的编辑组（编号 {}）不包含任何轨道", group_id.0)
            }
        }
    }
}

impl Error for RippleLockError {}

pub fn domain_label_zh(domain: AnchorDomain) -> &'static str {
    match domain {
        AnchorDomain::Marker => "标记锚点",
        AnchorDomain::TempoPoint => "速度锚点",
        AnchorDomain::TimeSignature => "拍号锚点",
        AnchorDomain::AutomationPoint => "自动化锚点",
    }
}

pub fn lock_mode_label_zh(mode: LockMode) -> &'static str {
    match mode {
        LockMode::FollowRipple => "跟随波纹",
        LockMode::PinnedAbsolute => "绝对时间锁定",
        LockMode::PinnedBarBeat => "小节拍位锁定",
        LockMode::BlockRipple => "阻断波纹",
    }
}

pub fn scope_label_zh(scope: RippleScope) -> &'static str {
    match scope {
        RippleScope::SingleTrack(_) => "单轨波纹",
        RippleScope::LockedGroup(_) => "锁定编辑组波纹",
        RippleScope::AllUnlockedTracks => "全部未锁定轨道波纹",
    }
}

fn validate_ppq(ppq: u32) -> Result<(), RippleLockError> {
    if !(24..=15_360).contains(&ppq) {
        return Err(RippleLockError::InvalidPpq(ppq));
    }
    Ok(())
}

fn validate_command(cmd: &RippleEditCommand) -> Result<(), RippleLockError> {
    if cmd.delta_ticks == 0 {
        return Err(RippleLockError::ZeroDeltaNotAllowed);
    }
    match cmd.direction {
        RippleDirection::Insert if cmd.delta_ticks < 0 => {
            return Err(RippleLockError::DirectionDeltaMismatch);
        }
        RippleDirection::Delete if cmd.delta_ticks > 0 => {
            return Err(RippleLockError::DirectionDeltaMismatch);
        }
        RippleDirection::Delete => {
            if let Some(end) = cmd.delete_window_end
                && end <= cmd.anchor_tick
            {
                return Err(RippleLockError::InvalidDeleteWindow {
                    start: cmd.anchor_tick,
                    end,
                });
            }
        }
        RippleDirection::Insert | RippleDirection::Move => {}
    }
    Ok(())
}

fn checked_shift(
    domain: AnchorDomain,
    entity_id: u64,
    tick: u64,
    delta: i64,
) -> Result<u64, RippleLockError> {
    if delta >= 0 {
        tick.checked_add(delta as u64)
            .ok_or(RippleLockError::TickOverflow {
                domain,
                entity_id,
                tick,
                delta,
            })
    } else {
        let mag = delta.unsigned_abs();
        tick.checked_sub(mag).ok_or(RippleLockError::TickUnderflow {
            domain,
            entity_id,
            tick,
            delta,
        })
    }
}

fn hit_delete_window(tick: u64, cmd: &RippleEditCommand) -> bool {
    if cmd.direction != RippleDirection::Delete {
        return false;
    }
    match cmd.delete_window_end {
        Some(end) => tick >= cmd.anchor_tick && tick < end,
        None => false,
    }
}

pub fn validate_snapshot(
    snapshot: &RippleLockSnapshot,
    policy: &RippleCouplingPolicy,
) -> Result<(), RippleLockError> {
    policy.validate()?;

    let mut tempo_ticks = BTreeSet::new();
    for tempo in snapshot.tempos.values() {
        if !(20_000..=999_000).contains(&tempo.bpm_milli) {
            return Err(RippleLockError::InvalidTempoBpmMilli(tempo.bpm_milli));
        }
        if !tempo_ticks.insert(tempo.tick) {
            return Err(RippleLockError::DuplicateTickCollision {
                domain: AnchorDomain::TempoPoint,
                tick: tempo.tick,
            });
        }
    }

    let mut sig_ticks = BTreeSet::new();
    for sig in snapshot.signatures.values() {
        sig.signature.validate()?;
        if !sig_ticks.insert(sig.tick) {
            return Err(RippleLockError::DuplicateTickCollision {
                domain: AnchorDomain::TimeSignature,
                tick: sig.tick,
            });
        }
    }

    let mut auto_keys = BTreeSet::new();
    for pt in snapshot.automations.values() {
        if !(-10_000..=10_000).contains(&pt.value_bp) {
            return Err(RippleLockError::InvalidAutomationValueBp(pt.value_bp));
        }
        if !auto_keys.insert((pt.track_id, pt.lane_id, pt.tick)) {
            return Err(RippleLockError::DuplicateTickCollision {
                domain: AnchorDomain::AutomationPoint,
                tick: pt.tick,
            });
        }
    }

    Ok(())
}

fn resolve_locked_behavior(
    domain: AnchorDomain,
    entity_id: u64,
    tick: u64,
    mode: LockMode,
    cmd: &RippleEditCommand,
    policy: &RippleCouplingPolicy,
    skipped: &mut Vec<SkippedAnchor>,
) -> Result<Option<u64>, RippleLockError> {
    if hit_delete_window(tick, cmd) && mode != LockMode::FollowRipple {
        match policy.boundary_policy {
            CrossBoundaryPolicy::Reject => {
                return Err(RippleLockError::DeleteWindowHitsLockedAnchor {
                    domain,
                    entity_id,
                    tick,
                });
            }
            CrossBoundaryPolicy::SkipLocked => {
                skipped.push(SkippedAnchor {
                    domain,
                    entity_id,
                    tick,
                    reason_zh: "删除区间命中锁定锚点，已按策略跳过".to_string(),
                });
                return Ok(None);
            }
            CrossBoundaryPolicy::SnapToAnchor => {
                return Ok(Some(cmd.anchor_tick));
            }
        }
    }

    match mode {
        LockMode::FollowRipple => {
            let shifted = checked_shift(domain, entity_id, tick, cmd.delta_ticks)?;
            Ok(Some(shifted))
        }
        LockMode::PinnedAbsolute => {
            skipped.push(SkippedAnchor {
                domain,
                entity_id,
                tick,
                reason_zh: "绝对时间锁定锚点保持原位".to_string(),
            });
            Ok(None)
        }
        LockMode::PinnedBarBeat => {
            skipped.push(SkippedAnchor {
                domain,
                entity_id,
                tick,
                reason_zh: "小节拍位锁定锚点保持节拍语义位置".to_string(),
            });
            Ok(None)
        }
        LockMode::BlockRipple => match policy.boundary_policy {
            CrossBoundaryPolicy::Reject => Err(RippleLockError::BlockedByLockedAnchor {
                domain,
                entity_id,
                tick,
            }),
            CrossBoundaryPolicy::SkipLocked => {
                skipped.push(SkippedAnchor {
                    domain,
                    entity_id,
                    tick,
                    reason_zh: "阻断策略锚点已按跨边界策略跳过".to_string(),
                });
                Ok(None)
            }
            CrossBoundaryPolicy::SnapToAnchor => Ok(Some(cmd.anchor_tick)),
        },
    }
}

fn check_bar_aligned_tick(
    sig: &SignatureAnchor,
    new_tick: u64,
    ppq: u32,
) -> Result<bool, RippleLockError> {
    if !sig.bar_aligned {
        return Ok(true);
    }
    let bar_ticks = sig.signature.ticks_per_bar(ppq)?;
    Ok(new_tick.is_multiple_of(bar_ticks))
}

pub fn compute_ripple_plan(
    snapshot: &RippleLockSnapshot,
    policy: &RippleCouplingPolicy,
    cmd: &RippleEditCommand,
) -> Result<RippleImpactPlan, RippleLockError> {
    validate_snapshot(snapshot, policy)?;
    validate_command(cmd)?;

    let mut displacements = Vec::new();
    let mut skipped = Vec::new();
    let mut bar_alignment_warnings = Vec::new();

    if policy.couple_markers {
        for marker in snapshot.markers.values() {
            if marker.tick < cmd.anchor_tick {
                continue;
            }
            if let Some(after_tick) = resolve_locked_behavior(
                AnchorDomain::Marker,
                marker.id.0,
                marker.tick,
                marker.lock_mode,
                cmd,
                policy,
                &mut skipped,
            )? && after_tick != marker.tick
            {
                displacements.push(AnchorDisplacement {
                    domain: AnchorDomain::Marker,
                    entity_id: marker.id.0,
                    before_tick: marker.tick,
                    after_tick,
                    lock_mode: marker.lock_mode,
                });
            }
        }
    }

    if policy.couple_tempo {
        let mut final_tempo_ticks = BTreeSet::new();
        for tempo in snapshot.tempos.values() {
            let new_tick = if tempo.tick < cmd.anchor_tick {
                tempo.tick
            } else {
                match resolve_locked_behavior(
                    AnchorDomain::TempoPoint,
                    tempo.id.0,
                    tempo.tick,
                    tempo.lock_mode,
                    cmd,
                    policy,
                    &mut skipped,
                )? {
                    Some(after_tick) => {
                        if after_tick != tempo.tick {
                            displacements.push(AnchorDisplacement {
                                domain: AnchorDomain::TempoPoint,
                                entity_id: tempo.id.0,
                                before_tick: tempo.tick,
                                after_tick,
                                lock_mode: tempo.lock_mode,
                            });
                        }
                        after_tick
                    }
                    None => tempo.tick,
                }
            };
            if !final_tempo_ticks.insert(new_tick) {
                return Err(RippleLockError::DuplicateTickCollision {
                    domain: AnchorDomain::TempoPoint,
                    tick: new_tick,
                });
            }
        }
    }

    if policy.couple_signatures {
        let mut final_sig_ticks = BTreeSet::new();
        for sig in snapshot.signatures.values() {
            let new_tick = if sig.tick < cmd.anchor_tick {
                sig.tick
            } else {
                match resolve_locked_behavior(
                    AnchorDomain::TimeSignature,
                    sig.id.0,
                    sig.tick,
                    sig.lock_mode,
                    cmd,
                    policy,
                    &mut skipped,
                )? {
                    Some(after_tick) => {
                        let aligned = check_bar_aligned_tick(sig, after_tick, policy.ppq)?;
                        if !aligned {
                            if policy.enforce_bar_aligned_signature {
                                return Err(RippleLockError::SignatureBarAlignmentBroken {
                                    signature_id: sig.id,
                                    tick: after_tick,
                                });
                            }
                            bar_alignment_warnings.push(format!(
                                "拍号锚点 {}（{}）在刻度 {after_tick} 未对齐小节线",
                                sig.id.0,
                                sig.signature.label_zh()
                            ));
                        }
                        if after_tick != sig.tick {
                            displacements.push(AnchorDisplacement {
                                domain: AnchorDomain::TimeSignature,
                                entity_id: sig.id.0,
                                before_tick: sig.tick,
                                after_tick,
                                lock_mode: sig.lock_mode,
                            });
                        }
                        after_tick
                    }
                    None => sig.tick,
                }
            };
            if !final_sig_ticks.insert(new_tick) {
                return Err(RippleLockError::DuplicateTickCollision {
                    domain: AnchorDomain::TimeSignature,
                    tick: new_tick,
                });
            }
        }
    }

    if policy.couple_automation {
        let mut final_auto_keys = BTreeSet::new();
        for pt in snapshot.automations.values() {
            let in_scope = policy.track_in_scope(pt.track_id);
            let new_tick = if pt.tick < cmd.anchor_tick || !in_scope {
                if pt.tick >= cmd.anchor_tick && !in_scope {
                    skipped.push(SkippedAnchor {
                        domain: AnchorDomain::AutomationPoint,
                        entity_id: pt.id.0,
                        tick: pt.tick,
                        reason_zh: "所属轨道未纳入当前波纹范围或已锁定".to_string(),
                    });
                }
                pt.tick
            } else {
                match resolve_locked_behavior(
                    AnchorDomain::AutomationPoint,
                    pt.id.0,
                    pt.tick,
                    pt.lock_mode,
                    cmd,
                    policy,
                    &mut skipped,
                )? {
                    Some(after_tick) => {
                        if after_tick != pt.tick {
                            displacements.push(AnchorDisplacement {
                                domain: AnchorDomain::AutomationPoint,
                                entity_id: pt.id.0,
                                before_tick: pt.tick,
                                after_tick,
                                lock_mode: pt.lock_mode,
                            });
                        }
                        after_tick
                    }
                    None => pt.tick,
                }
            };
            if !final_auto_keys.insert((pt.track_id, pt.lane_id, new_tick)) {
                return Err(RippleLockError::DuplicateTickCollision {
                    domain: AnchorDomain::AutomationPoint,
                    tick: new_tick,
                });
            }
        }
    }

    Ok(RippleImpactPlan {
        base_revision: snapshot.revision,
        next_revision: snapshot.revision.saturating_add(1),
        displacements,
        skipped,
        bar_alignment_warnings,
        has_collision: false,
    })
}

fn write_entity_tick(
    snapshot: &mut RippleLockSnapshot,
    domain: AnchorDomain,
    entity_id: u64,
    tick: u64,
) -> Result<(), RippleLockError> {
    match domain {
        AnchorDomain::Marker => {
            let item = snapshot
                .markers
                .get_mut(&MarkerId(entity_id))
                .ok_or(RippleLockError::UnknownEntity { domain, entity_id })?;
            item.tick = tick;
        }
        AnchorDomain::TempoPoint => {
            let item = snapshot
                .tempos
                .get_mut(&TempoPointId(entity_id))
                .ok_or(RippleLockError::UnknownEntity { domain, entity_id })?;
            item.tick = tick;
        }
        AnchorDomain::TimeSignature => {
            let item = snapshot
                .signatures
                .get_mut(&SignaturePointId(entity_id))
                .ok_or(RippleLockError::UnknownEntity { domain, entity_id })?;
            item.tick = tick;
        }
        AnchorDomain::AutomationPoint => {
            let item = snapshot
                .automations
                .get_mut(&AutomationPointId(entity_id))
                .ok_or(RippleLockError::UnknownEntity { domain, entity_id })?;
            item.tick = tick;
        }
    }
    Ok(())
}

pub fn apply_ripple_plan(
    snapshot: &mut RippleLockSnapshot,
    plan: &RippleImpactPlan,
    tx_id: u64,
    label_zh: String,
) -> Result<RippleUndoEntry, RippleLockError> {
    if snapshot.revision != plan.base_revision {
        return Err(RippleLockError::RevisionConflict {
            expected: plan.base_revision,
            actual: snapshot.revision,
        });
    }
    for disp in &plan.displacements {
        write_entity_tick(snapshot, disp.domain, disp.entity_id, disp.after_tick)?;
    }
    snapshot.revision = plan.next_revision;
    Ok(RippleUndoEntry {
        tx_id,
        label_zh,
        base_revision: plan.base_revision,
        next_revision: plan.next_revision,
        displacements: plan.displacements.clone(),
    })
}

pub fn undo_ripple_entry(
    snapshot: &mut RippleLockSnapshot,
    entry: &RippleUndoEntry,
) -> Result<(), RippleLockError> {
    if snapshot.revision != entry.next_revision {
        return Err(RippleLockError::RevisionConflict {
            expected: entry.next_revision,
            actual: snapshot.revision,
        });
    }
    for disp in entry.displacements.iter().rev() {
        write_entity_tick(snapshot, disp.domain, disp.entity_id, disp.before_tick)?;
    }
    snapshot.revision = entry.base_revision;
    Ok(())
}

pub fn redo_ripple_entry(
    snapshot: &mut RippleLockSnapshot,
    entry: &RippleUndoEntry,
) -> Result<(), RippleLockError> {
    if snapshot.revision != entry.base_revision {
        return Err(RippleLockError::RevisionConflict {
            expected: entry.base_revision,
            actual: snapshot.revision,
        });
    }
    for disp in &entry.displacements {
        write_entity_tick(snapshot, disp.domain, disp.entity_id, disp.after_tick)?;
    }
    snapshot.revision = entry.next_revision;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct RippleLockLedger {
    snapshot: RippleLockSnapshot,
    undo_stack: Vec<RippleUndoEntry>,
    redo_stack: Vec<RippleUndoEntry>,
    next_tx_id: u64,
    max_undo_depth: usize,
}

impl RippleLockLedger {
    pub fn new(snapshot: RippleLockSnapshot, max_undo_depth: usize) -> Self {
        Self {
            snapshot,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            next_tx_id: 1,
            max_undo_depth: max_undo_depth.max(1),
        }
    }

    pub fn snapshot(&self) -> &RippleLockSnapshot {
        &self.snapshot
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn apply_edit(
        &mut self,
        policy: &RippleCouplingPolicy,
        cmd: &RippleEditCommand,
        label_zh: String,
    ) -> Result<RippleImpactPlan, RippleLockError> {
        let plan = compute_ripple_plan(&self.snapshot, policy, cmd)?;
        let tx_id = self.next_tx_id;
        let entry = apply_ripple_plan(&mut self.snapshot, &plan, tx_id, label_zh)?;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        if self.undo_stack.len() >= self.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(entry);
        self.redo_stack.clear();
        Ok(plan)
    }

    pub fn undo(&mut self) -> Result<RippleUndoEntry, RippleLockError> {
        let entry = self
            .undo_stack
            .pop()
            .ok_or(RippleLockError::NothingToUndo)?;
        if let Err(err) = undo_ripple_entry(&mut self.snapshot, &entry) {
            self.undo_stack.push(entry);
            return Err(err);
        }
        self.redo_stack.push(entry.clone());
        Ok(entry)
    }

    pub fn redo(&mut self) -> Result<RippleUndoEntry, RippleLockError> {
        let entry = self
            .redo_stack
            .pop()
            .ok_or(RippleLockError::NothingToRedo)?;
        if let Err(err) = redo_ripple_entry(&mut self.snapshot, &entry) {
            self.redo_stack.push(entry);
            return Err(err);
        }
        self.undo_stack.push(entry.clone());
        Ok(entry)
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    hash
}

pub fn snapshot_digest_fnv1a64(snapshot: &RippleLockSnapshot) -> u64 {
    let mut hash = 14_695_981_039_346_656_037_u64;
    hash = fnv1a_update(hash, &snapshot.revision.to_le_bytes());

    for m in snapshot.markers.values() {
        hash = fnv1a_update(hash, &[1]);
        hash = fnv1a_update(hash, &m.id.0.to_le_bytes());
        hash = fnv1a_update(hash, &m.tick.to_le_bytes());
        hash = fnv1a_update(hash, &[m.lock_mode as u8, m.is_region_end as u8]);
        hash = fnv1a_update(hash, m.name_zh.as_bytes());
    }
    for t in snapshot.tempos.values() {
        hash = fnv1a_update(hash, &[2]);
        hash = fnv1a_update(hash, &t.id.0.to_le_bytes());
        hash = fnv1a_update(hash, &t.tick.to_le_bytes());
        hash = fnv1a_update(hash, &t.bpm_milli.to_le_bytes());
        hash = fnv1a_update(hash, &[t.lock_mode as u8]);
    }
    for s in snapshot.signatures.values() {
        hash = fnv1a_update(hash, &[3]);
        hash = fnv1a_update(hash, &s.id.0.to_le_bytes());
        hash = fnv1a_update(hash, &s.tick.to_le_bytes());
        hash = fnv1a_update(
            hash,
            &[
                s.signature.numerator,
                s.signature.denominator,
                s.lock_mode as u8,
                s.bar_aligned as u8,
            ],
        );
    }
    for a in snapshot.automations.values() {
        hash = fnv1a_update(hash, &[4]);
        hash = fnv1a_update(hash, &a.id.0.to_le_bytes());
        hash = fnv1a_update(hash, &a.track_id.0.to_le_bytes());
        hash = fnv1a_update(hash, &a.lane_id.to_le_bytes());
        hash = fnv1a_update(hash, &a.tick.to_le_bytes());
        hash = fnv1a_update(hash, &a.value_bp.to_le_bytes());
        hash = fnv1a_update(hash, &[a.lock_mode as u8]);
    }
    hash
}
