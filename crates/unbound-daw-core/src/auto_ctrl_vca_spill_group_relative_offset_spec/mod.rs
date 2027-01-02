use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VcaId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub enum VcaSpecError {
    VcaNotFound(u64),
    TrackNotFound(u64),
    DuplicateVca(u64),
    DuplicateTrack(u64),
    SelfParentCycle(u64),
    CycleDetected {
        vca_id: u64,
        ancestor_id: u64,
    },
    MaxNestingDepthExceeded {
        vca_id: u64,
        depth: usize,
        max_depth: usize,
    },
    InvalidDbValue {
        label: &'static str,
        value: f64,
    },
    NonMonotonicEnvelopeTick {
        previous_tick: u64,
        current_tick: u64,
    },
    EmptyName {
        label: &'static str,
    },
}

impl fmt::Display for VcaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VcaNotFound(id) => write!(f, "未找到编号为 {id} 的 VCA 主推子"),
            Self::TrackNotFound(id) => write!(f, "未找到编号为 {id} 的成员轨道"),
            Self::DuplicateVca(id) => write!(f, "编号为 {id} 的 VCA 主推子已存在"),
            Self::DuplicateTrack(id) => write!(f, "编号为 {id} 的成员轨道已存在"),
            Self::SelfParentCycle(id) => write!(f, "VCA 主推子 {id} 不能将自身设为父级"),
            Self::CycleDetected {
                vca_id,
                ancestor_id,
            } => write!(
                f,
                "检测到 VCA 嵌套环路：主推子 {vca_id} 与祖先主推子 {ancestor_id} 构成循环依赖"
            ),
            Self::MaxNestingDepthExceeded {
                vca_id,
                depth,
                max_depth,
            } => write!(
                f,
                "VCA 主推子 {vca_id} 的嵌套深度为 {depth}，超出上限 {max_depth}"
            ),
            Self::InvalidDbValue { label, value } => {
                write!(f, "{label} 的分贝值非法：{value}（仅允许有限值或负无穷）")
            }
            Self::NonMonotonicEnvelopeTick {
                previous_tick,
                current_tick,
            } => write!(
                f,
                "自动化包络时间点必须严格递增：前一点 {previous_tick}，当前点 {current_tick}"
            ),
            Self::EmptyName { label } => write!(f, "{label} 名称不能为空"),
        }
    }
}

impl Error for VcaSpecError {}

pub fn validate_gain_db(label: &'static str, value: f64) -> Result<f64, VcaSpecError> {
    if value.is_nan() || value == f64::INFINITY {
        return Err(VcaSpecError::InvalidDbValue { label, value });
    }
    Ok(value)
}

pub fn combine_gain_db(lhs_db: f64, rhs_db: f64) -> f64 {
    if lhs_db == f64::NEG_INFINITY || rhs_db == f64::NEG_INFINITY {
        f64::NEG_INFINITY
    } else {
        lhs_db + rhs_db
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub db: f64,
}

impl AutomationPoint {
    pub fn new(tick: u64, db: f64) -> Result<Self, VcaSpecError> {
        let valid_db = validate_gain_db("自动化包络点", db)?;
        Ok(Self { tick, db: valid_db })
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutomationEnvelope {
    points: Vec<AutomationPoint>,
}

impl AutomationEnvelope {
    pub fn new() -> Self {
        Self { points: Vec::new() }
    }

    pub fn from_points(points: Vec<AutomationPoint>) -> Result<Self, VcaSpecError> {
        let mut previous: Option<u64> = None;
        for point in &points {
            validate_gain_db("自动化包络点", point.db)?;
            if let Some(prev) = previous
                && point.tick <= prev
            {
                return Err(VcaSpecError::NonMonotonicEnvelopeTick {
                    previous_tick: prev,
                    current_tick: point.tick,
                });
            }
            previous = Some(point.tick);
        }
        Ok(Self { points })
    }

    pub fn upsert_point(&mut self, point: AutomationPoint) -> Result<(), VcaSpecError> {
        validate_gain_db("自动化包络点", point.db)?;
        match self.points.binary_search_by_key(&point.tick, |p| p.tick) {
            Ok(idx) => {
                self.points[idx] = point;
            }
            Err(idx) => {
                self.points.insert(idx, point);
            }
        }
        Ok(())
    }

    pub fn points(&self) -> &[AutomationPoint] {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn sample_db(&self, tick: u64) -> f64 {
        let Some(first) = self.points.first() else {
            return 0.0;
        };
        if tick <= first.tick {
            return first.db;
        }
        let Some(last) = self.points.last() else {
            return 0.0;
        };
        if tick >= last.tick {
            return last.db;
        }
        match self.points.binary_search_by_key(&tick, |p| p.tick) {
            Ok(idx) => self.points[idx].db,
            Err(idx) => {
                let left = self.points[idx - 1];
                let right = self.points[idx];
                if left.db == f64::NEG_INFINITY || right.db == f64::NEG_INFINITY {
                    return f64::NEG_INFINITY;
                }
                let span = (right.tick - left.tick) as f64;
                let ratio = (tick - left.tick) as f64 / span;
                left.db + (right.db - left.db) * ratio
            }
        }
    }

    pub fn collect_ticks(&self, out: &mut BTreeSet<u64>) {
        for point in &self.points {
            out.insert(point.tick);
        }
    }

    pub fn reset_to_unity(&mut self) {
        self.points.clear();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemberTrack {
    pub id: TrackId,
    pub name: String,
    pub base_gain_db: f64,
    pub muted: bool,
    pub envelope: AutomationEnvelope,
}

impl MemberTrack {
    pub fn new(id: TrackId, name: String, base_gain_db: f64) -> Result<Self, VcaSpecError> {
        if name.trim().is_empty() {
            return Err(VcaSpecError::EmptyName {
                label: "成员轨道"
            });
        }
        let valid_db = validate_gain_db("成员轨道基础增益", base_gain_db)?;
        Ok(Self {
            id,
            name,
            base_gain_db: valid_db,
            muted: false,
            envelope: AutomationEnvelope::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaMaster {
    pub id: VcaId,
    pub name: String,
    pub master_offset_db: f64,
    pub muted: bool,
    pub parent_vca: Option<VcaId>,
    pub member_tracks: BTreeSet<TrackId>,
    pub envelope: AutomationEnvelope,
}

impl VcaMaster {
    pub fn new(id: VcaId, name: String, master_offset_db: f64) -> Result<Self, VcaSpecError> {
        if name.trim().is_empty() {
            return Err(VcaSpecError::EmptyName {
                label: "VCA 主推子",
            });
        }
        let valid_db = validate_gain_db("VCA 主推子偏移", master_offset_db)?;
        Ok(Self {
            id,
            name,
            master_offset_db: valid_db,
            muted: false,
            parent_vca: None,
            member_tracks: BTreeSet::new(),
            envelope: AutomationEnvelope::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillViewResult {
    pub root_vca: VcaId,
    pub recursive: bool,
    pub included_vcas: Vec<VcaId>,
    pub included_tracks: Vec<TrackId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveGainReport {
    pub track_id: TrackId,
    pub base_gain_db: f64,
    pub vca_chain: Vec<VcaId>,
    pub combined_vca_offset_db: f64,
    pub effective_gain_db: f64,
    pub muted_by_track: bool,
    pub muted_by_vca: Option<VcaId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalesceReport {
    pub vca_id: VcaId,
    pub affected_tracks: Vec<TrackId>,
    pub affected_child_vcas: Vec<VcaId>,
    pub merged_point_count: usize,
    pub master_reset_to_zero: bool,
}

#[derive(Debug, Clone)]
pub struct VcaTopology {
    vcas: BTreeMap<VcaId, VcaMaster>,
    tracks: BTreeMap<TrackId, MemberTrack>,
    track_owners: BTreeMap<TrackId, BTreeSet<VcaId>>,
    max_nesting_depth: usize,
}

impl Default for VcaTopology {
    fn default() -> Self {
        Self::new()
    }
}

impl VcaTopology {
    pub fn new() -> Self {
        Self::with_max_depth(16)
    }

    pub fn with_max_depth(max_nesting_depth: usize) -> Self {
        Self {
            vcas: BTreeMap::new(),
            tracks: BTreeMap::new(),
            track_owners: BTreeMap::new(),
            max_nesting_depth: max_nesting_depth.max(1),
        }
    }

    pub fn vca_count(&self) -> usize {
        self.vcas.len()
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn vca(&self, id: VcaId) -> Option<&VcaMaster> {
        self.vcas.get(&id)
    }

    pub fn track(&self, id: TrackId) -> Option<&MemberTrack> {
        self.tracks.get(&id)
    }

    pub fn vca_mut(&mut self, id: VcaId) -> Option<&mut VcaMaster> {
        self.vcas.get_mut(&id)
    }

    pub fn track_mut(&mut self, id: TrackId) -> Option<&mut MemberTrack> {
        self.tracks.get_mut(&id)
    }

    pub fn add_track(&mut self, track: MemberTrack) -> Result<(), VcaSpecError> {
        if self.tracks.contains_key(&track.id) {
            return Err(VcaSpecError::DuplicateTrack(track.id.0));
        }
        validate_gain_db("成员轨道基础增益", track.base_gain_db)?;
        self.track_owners.entry(track.id).or_default();
        self.tracks.insert(track.id, track);
        Ok(())
    }

    pub fn add_vca(&mut self, vca: VcaMaster) -> Result<(), VcaSpecError> {
        if self.vcas.contains_key(&vca.id) {
            return Err(VcaSpecError::DuplicateVca(vca.id.0));
        }
        validate_gain_db("VCA 主推子偏移", vca.master_offset_db)?;
        let vca_id = vca.id;
        let parent_id = vca.parent_vca;
        let members = vca.member_tracks.clone();
        if let Some(pid) = parent_id {
            if pid == vca_id {
                return Err(VcaSpecError::SelfParentCycle(vca_id.0));
            }
            if !self.vcas.contains_key(&pid) {
                return Err(VcaSpecError::VcaNotFound(pid.0));
            }
        }
        for tid in &members {
            if !self.tracks.contains_key(tid) {
                return Err(VcaSpecError::TrackNotFound(tid.0));
            }
        }
        self.vcas.insert(vca_id, vca);
        if let Err(err) = self.validate_dag() {
            self.vcas.remove(&vca_id);
            return Err(err);
        }
        for tid in members {
            self.track_owners.entry(tid).or_default().insert(vca_id);
        }
        Ok(())
    }

    pub fn assign_track_to_vca(
        &mut self,
        vca_id: VcaId,
        track_id: TrackId,
    ) -> Result<(), VcaSpecError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(VcaSpecError::TrackNotFound(track_id.0));
        }
        let vca = self
            .vcas
            .get_mut(&vca_id)
            .ok_or(VcaSpecError::VcaNotFound(vca_id.0))?;
        vca.member_tracks.insert(track_id);
        self.track_owners
            .entry(track_id)
            .or_default()
            .insert(vca_id);
        Ok(())
    }

    pub fn set_vca_parent(
        &mut self,
        child_id: VcaId,
        parent_id: Option<VcaId>,
    ) -> Result<(), VcaSpecError> {
        if !self.vcas.contains_key(&child_id) {
            return Err(VcaSpecError::VcaNotFound(child_id.0));
        }
        if let Some(pid) = parent_id {
            if pid == child_id {
                return Err(VcaSpecError::SelfParentCycle(child_id.0));
            }
            if !self.vcas.contains_key(&pid) {
                return Err(VcaSpecError::VcaNotFound(pid.0));
            }
        }
        let previous = self.vcas.get(&child_id).and_then(|v| v.parent_vca);
        if let Some(vca) = self.vcas.get_mut(&child_id) {
            vca.parent_vca = parent_id;
        }
        if let Err(err) = self.validate_dag() {
            if let Some(vca) = self.vcas.get_mut(&child_id) {
                vca.parent_vca = previous;
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn validate_dag(&self) -> Result<(), VcaSpecError> {
        let ids: Vec<VcaId> = self.vcas.keys().copied().collect();
        for id in ids {
            self.ancestor_chain(id)?;
        }
        Ok(())
    }

    pub fn ancestor_chain(&self, vca_id: VcaId) -> Result<Vec<VcaId>, VcaSpecError> {
        if !self.vcas.contains_key(&vca_id) {
            return Err(VcaSpecError::VcaNotFound(vca_id.0));
        }
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = Some(vca_id);
        while let Some(id) = current {
            if !visited.insert(id) {
                return Err(VcaSpecError::CycleDetected {
                    vca_id: vca_id.0,
                    ancestor_id: id.0,
                });
            }
            chain.push(id);
            let depth = chain.len();
            if depth > self.max_nesting_depth {
                return Err(VcaSpecError::MaxNestingDepthExceeded {
                    vca_id: vca_id.0,
                    depth,
                    max_depth: self.max_nesting_depth,
                });
            }
            let vca = self.vcas.get(&id).ok_or(VcaSpecError::VcaNotFound(id.0))?;
            current = vca.parent_vca;
        }
        Ok(chain)
    }

    fn governing_vcas_for_track(&self, track_id: TrackId) -> Result<Vec<VcaId>, VcaSpecError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(VcaSpecError::TrackNotFound(track_id.0));
        }
        let mut unique = BTreeSet::new();
        let mut ordered = Vec::new();
        if let Some(owners) = self.track_owners.get(&track_id) {
            for owner in owners {
                let chain = self.ancestor_chain(*owner)?;
                for vca_id in chain {
                    if unique.insert(vca_id) {
                        ordered.push(vca_id);
                    }
                }
            }
        }
        Ok(ordered)
    }

    pub fn effective_track_gain(
        &self,
        track_id: TrackId,
    ) -> Result<EffectiveGainReport, VcaSpecError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(VcaSpecError::TrackNotFound(track_id.0))?;
        let vca_chain = self.governing_vcas_for_track(track_id)?;
        let mut combined_vca_offset_db = 0.0;
        let mut muted_by_vca = None;
        for vca_id in &vca_chain {
            let vca = self
                .vcas
                .get(vca_id)
                .ok_or(VcaSpecError::VcaNotFound(vca_id.0))?;
            if vca.muted && muted_by_vca.is_none() {
                muted_by_vca = Some(*vca_id);
            }
            combined_vca_offset_db = combine_gain_db(combined_vca_offset_db, vca.master_offset_db);
        }
        let muted_by_track = track.muted;
        let effective_gain_db = if muted_by_track || muted_by_vca.is_some() {
            f64::NEG_INFINITY
        } else {
            combine_gain_db(track.base_gain_db, combined_vca_offset_db)
        };
        Ok(EffectiveGainReport {
            track_id,
            base_gain_db: track.base_gain_db,
            vca_chain,
            combined_vca_offset_db,
            effective_gain_db,
            muted_by_track,
            muted_by_vca,
        })
    }

    pub fn effective_track_gain_at_tick(
        &self,
        track_id: TrackId,
        tick: u64,
    ) -> Result<f64, VcaSpecError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(VcaSpecError::TrackNotFound(track_id.0))?;
        if track.muted {
            return Ok(f64::NEG_INFINITY);
        }
        let vca_chain = self.governing_vcas_for_track(track_id)?;
        let mut total = if track.envelope.is_empty() {
            track.base_gain_db
        } else {
            combine_gain_db(track.base_gain_db, track.envelope.sample_db(tick))
        };
        for vca_id in vca_chain {
            let vca = self
                .vcas
                .get(&vca_id)
                .ok_or(VcaSpecError::VcaNotFound(vca_id.0))?;
            if vca.muted {
                return Ok(f64::NEG_INFINITY);
            }
            let vca_gain = if vca.envelope.is_empty() {
                vca.master_offset_db
            } else {
                combine_gain_db(vca.master_offset_db, vca.envelope.sample_db(tick))
            };
            total = combine_gain_db(total, vca_gain);
        }
        Ok(total)
    }

    pub fn spill_view(
        &self,
        root_vca: VcaId,
        recursive: bool,
    ) -> Result<SpillViewResult, VcaSpecError> {
        if !self.vcas.contains_key(&root_vca) {
            return Err(VcaSpecError::VcaNotFound(root_vca.0));
        }
        let mut visited_vcas = BTreeSet::new();
        let mut included_vcas = Vec::new();
        let mut included_tracks_set = BTreeSet::new();
        let mut stack = vec![root_vca];
        while let Some(current_id) = stack.pop() {
            if !visited_vcas.insert(current_id) {
                continue;
            }
            let vca = self
                .vcas
                .get(&current_id)
                .ok_or(VcaSpecError::VcaNotFound(current_id.0))?;
            included_vcas.push(current_id);
            for tid in &vca.member_tracks {
                included_tracks_set.insert(*tid);
            }
            if recursive {
                let mut children: Vec<VcaId> = self
                    .vcas
                    .values()
                    .filter(|candidate| candidate.parent_vca == Some(current_id))
                    .map(|candidate| candidate.id)
                    .collect();
                children.reverse();
                for child_id in children {
                    stack.push(child_id);
                }
            }
        }
        Ok(SpillViewResult {
            root_vca,
            recursive,
            included_vcas,
            included_tracks: included_tracks_set.into_iter().collect(),
        })
    }

    pub fn coalesce_vca(&mut self, vca_id: VcaId) -> Result<CoalesceReport, VcaSpecError> {
        let vca_snapshot = self
            .vcas
            .get(&vca_id)
            .cloned()
            .ok_or(VcaSpecError::VcaNotFound(vca_id.0))?;
        let child_vca_ids: Vec<VcaId> = self
            .vcas
            .values()
            .filter(|candidate| candidate.parent_vca == Some(vca_id))
            .map(|candidate| candidate.id)
            .collect();
        let member_track_ids: Vec<TrackId> = vca_snapshot.member_tracks.iter().copied().collect();
        let mut merged_point_count = 0usize;

        for tid in &member_track_ids {
            let track = self
                .tracks
                .get_mut(tid)
                .ok_or(VcaSpecError::TrackNotFound(tid.0))?;
            if vca_snapshot.muted {
                track.muted = true;
            }
            track.base_gain_db = combine_gain_db(track.base_gain_db, vca_snapshot.master_offset_db);
            if !vca_snapshot.envelope.is_empty() {
                let mut ticks = BTreeSet::new();
                track.envelope.collect_ticks(&mut ticks);
                vca_snapshot.envelope.collect_ticks(&mut ticks);
                let mut merged = Vec::with_capacity(ticks.len());
                for tick in ticks {
                    let member_val = track.envelope.sample_db(tick);
                    let vca_val = vca_snapshot.envelope.sample_db(tick);
                    merged.push(AutomationPoint::new(
                        tick,
                        combine_gain_db(member_val, vca_val),
                    )?);
                }
                merged_point_count += merged.len();
                track.envelope = AutomationEnvelope::from_points(merged)?;
            }
        }

        for cid in &child_vca_ids {
            let child = self
                .vcas
                .get_mut(cid)
                .ok_or(VcaSpecError::VcaNotFound(cid.0))?;
            if vca_snapshot.muted {
                child.muted = true;
            }
            child.master_offset_db =
                combine_gain_db(child.master_offset_db, vca_snapshot.master_offset_db);
            if !vca_snapshot.envelope.is_empty() {
                let mut ticks = BTreeSet::new();
                child.envelope.collect_ticks(&mut ticks);
                vca_snapshot.envelope.collect_ticks(&mut ticks);
                let mut merged = Vec::with_capacity(ticks.len());
                for tick in ticks {
                    let child_val = child.envelope.sample_db(tick);
                    let parent_val = vca_snapshot.envelope.sample_db(tick);
                    merged.push(AutomationPoint::new(
                        tick,
                        combine_gain_db(child_val, parent_val),
                    )?);
                }
                merged_point_count += merged.len();
                child.envelope = AutomationEnvelope::from_points(merged)?;
            }
        }

        let master = self
            .vcas
            .get_mut(&vca_id)
            .ok_or(VcaSpecError::VcaNotFound(vca_id.0))?;
        master.master_offset_db = 0.0;
        master.muted = false;
        master.envelope.reset_to_unity();

        Ok(CoalesceReport {
            vca_id,
            affected_tracks: member_track_ids,
            affected_child_vcas: child_vca_ids,
            merged_point_count,
            master_reset_to_zero: true,
        })
    }
}

#[cfg(test)]
mod tests;
