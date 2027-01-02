use core::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const PAN_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum SendPanLinkError {
    InvalidPanValue { value: f64 },
    InvalidDualPanRange { left: f64, right: f64 },
    InvalidSendLevel { value: f64 },
    InvalidOffsetValue { value: f64 },
    InvalidTolerance { value: f64 },
    EmptySlotLabel,
    EmptyBatch,
    SlotNotFound { slot_id: u32 },
    DuplicateSlotId { slot_id: u32 },
    FallbackWithoutOverride { slot_id: u32 },
    SnapshotSlotMissing { slot_id: u32 },
}

impl fmt::Display for SendPanLinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPanValue { value } => {
                write!(f, "声像数值无效或超出范围 [-1.0, 1.0]: {value}")
            }
            Self::InvalidDualPanRange { left, right } => {
                write!(
                    f,
                    "双声像左右通道参数无效或超出范围 [-1.0, 1.0]: 左={left}, 右={right}"
                )
            }
            Self::InvalidSendLevel { value } => {
                write!(f, "发送电平增益无效，必须为非负有限数: {value}")
            }
            Self::InvalidOffsetValue { value } => {
                write!(f, "声像微调偏移量无效或超出范围 [-2.0, 2.0]: {value}")
            }
            Self::InvalidTolerance { value } => {
                write!(f, "审计容差阈值无效，必须为非负有限数: {value}")
            }
            Self::EmptySlotLabel => {
                write!(f, "辅助发送槽标签不能为空")
            }
            Self::EmptyBatch => {
                write!(f, "批量同步发送槽列表不能为空")
            }
            Self::SlotNotFound { slot_id } => {
                write!(f, "未找到指定的辅助发送槽: {slot_id}")
            }
            Self::DuplicateSlotId { slot_id } => {
                write!(f, "辅助发送槽编号已存在: {slot_id}")
            }
            Self::FallbackWithoutOverride { slot_id } => {
                write!(f, "发送槽 {slot_id} 当前未处于独立覆盖状态，无法执行回退")
            }
            Self::SnapshotSlotMissing { slot_id } => {
                write!(f, "审计快照对比中缺少发送槽记录: {slot_id}")
            }
        }
    }
}

impl Error for SendPanLinkError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SendChannelFormat {
    Mono,
    Stereo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SendPanLinkMode {
    FollowMain,
    Independent,
    InvertedMirror,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanLaw {
    Minus3Db,
    Minus4Point5Db,
    Minus6Db,
    Linear,
}

impl PanLaw {
    pub fn center_attenuation_db(self) -> f64 {
        match self {
            Self::Minus3Db => -3.0,
            Self::Minus4Point5Db => -4.5,
            Self::Minus6Db => -6.0,
            Self::Linear => 0.0,
        }
    }

    pub fn compute_gains(self, pan: f64) -> Result<ChannelGains, SendPanLinkError> {
        validate_pan(pan)?;
        let normalized = (pan + 1.0) * 0.5;
        let (left, right) = match self {
            Self::Minus3Db => {
                let angle = normalized * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::Minus4Point5Db => {
                let angle = normalized * FRAC_PI_2;
                let left = ((1.0 - normalized) * angle.cos()).max(0.0).sqrt();
                let right = (normalized * angle.sin()).max(0.0).sqrt();
                (left, right)
            }
            Self::Minus6Db => (1.0 - normalized, normalized),
            Self::Linear => ((1.0 - pan).min(1.0), (1.0 + pan).min(1.0)),
        };
        Ok(ChannelGains { left, right })
    }

    pub fn compute_mono_to_stereo_gains(
        self,
        pan: f64,
        send_level: f64,
    ) -> Result<ChannelGains, SendPanLinkError> {
        validate_send_level(send_level)?;
        let base = self.compute_gains(pan)?;
        Ok(base.with_send_level(send_level))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelGains {
    pub left: f64,
    pub right: f64,
}

impl ChannelGains {
    pub fn is_finite(self) -> bool {
        self.left.is_finite() && self.right.is_finite()
    }

    pub fn power_sum(self) -> f64 {
        self.left * self.left + self.right * self.right
    }

    pub fn voltage_sum(self) -> f64 {
        self.left + self.right
    }

    pub fn with_send_level(self, send_level: f64) -> Self {
        Self {
            left: self.left * send_level,
            right: self.right * send_level,
        }
    }

    pub fn apply_to_mono(self, sample: f64) -> (f64, f64) {
        (sample * self.left, sample * self.right)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoSendMatrix {
    pub l_to_l: f64,
    pub l_to_r: f64,
    pub r_to_l: f64,
    pub r_to_r: f64,
}

impl StereoSendMatrix {
    pub fn apply_stereo_frame(self, left_in: f64, right_in: f64) -> (f64, f64) {
        let out_l = left_in * self.l_to_l + right_in * self.r_to_l;
        let out_r = left_in * self.l_to_r + right_in * self.r_to_r;
        (out_l, out_r)
    }

    pub fn equal_power_mono_fold(self, left_in: f64, right_in: f64) -> f64 {
        let (out_l, out_r) = self.apply_stereo_frame(left_in, right_in);
        (out_l + out_r) * FRAC_1_SQRT_2
    }

    pub fn with_send_level(self, send_level: f64) -> Self {
        Self {
            l_to_l: self.l_to_l * send_level,
            l_to_r: self.l_to_r * send_level,
            r_to_l: self.r_to_l * send_level,
            r_to_r: self.r_to_r * send_level,
        }
    }

    pub fn total_power_factor(self) -> f64 {
        0.5 * (self.l_to_l * self.l_to_l
            + self.l_to_r * self.l_to_r
            + self.r_to_l * self.r_to_l
            + self.r_to_r * self.r_to_r)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StereoPanTopology {
    Balance { balance: f64 },
    DualPan { left_pan: f64, right_pan: f64 },
}

impl StereoPanTopology {
    pub fn validate(self) -> Result<(), SendPanLinkError> {
        match self {
            Self::Balance { balance } => validate_pan(balance),
            Self::DualPan {
                left_pan,
                right_pan,
            } => {
                if !left_pan.is_finite()
                    || !right_pan.is_finite()
                    || !(-1.0..=1.0).contains(&left_pan)
                    || !(-1.0..=1.0).contains(&right_pan)
                {
                    return Err(SendPanLinkError::InvalidDualPanRange {
                        left: left_pan,
                        right: right_pan,
                    });
                }
                Ok(())
            }
        }
    }

    pub fn resolve_effective_pan(self) -> Result<f64, SendPanLinkError> {
        self.validate()?;
        match self {
            Self::Balance { balance } => Ok(balance),
            Self::DualPan {
                left_pan,
                right_pan,
            } => Ok(((left_pan + right_pan) * 0.5).clamp(-1.0, 1.0)),
        }
    }

    pub fn inverted(self) -> Result<Self, SendPanLinkError> {
        self.validate()?;
        match self {
            Self::Balance { balance } => Ok(Self::Balance { balance: -balance }),
            Self::DualPan {
                left_pan,
                right_pan,
            } => Ok(Self::DualPan {
                left_pan: -right_pan,
                right_pan: -left_pan,
            }),
        }
    }

    pub fn apply_offset(self, offset: f64) -> Result<Self, SendPanLinkError> {
        self.validate()?;
        validate_offset(offset)?;
        match self {
            Self::Balance { balance } => Ok(Self::Balance {
                balance: (balance + offset).clamp(-1.0, 1.0),
            }),
            Self::DualPan {
                left_pan,
                right_pan,
            } => Ok(Self::DualPan {
                left_pan: (left_pan + offset).clamp(-1.0, 1.0),
                right_pan: (right_pan + offset).clamp(-1.0, 1.0),
            }),
        }
    }

    pub fn compute_stereo_matrix(
        self,
        pan_law: PanLaw,
    ) -> Result<StereoSendMatrix, SendPanLinkError> {
        self.validate()?;
        match self {
            Self::Balance { balance } => {
                let gains = pan_law.compute_gains(balance)?;
                Ok(StereoSendMatrix {
                    l_to_l: gains.left,
                    l_to_r: 0.0,
                    r_to_l: 0.0,
                    r_to_r: gains.right,
                })
            }
            Self::DualPan {
                left_pan,
                right_pan,
            } => {
                let left_route = pan_law.compute_gains(left_pan)?;
                let right_route = pan_law.compute_gains(right_pan)?;
                Ok(StereoSendMatrix {
                    l_to_l: left_route.left,
                    l_to_r: left_route.right,
                    r_to_l: right_route.left,
                    r_to_r: right_route.right,
                })
            }
        }
    }

    pub fn compute_equal_power_send_matrix(self) -> Result<StereoSendMatrix, SendPanLinkError> {
        self.validate()?;
        match self {
            Self::Balance { balance } => {
                let angle = (balance + 1.0) * 0.5 * FRAC_PI_2;
                let norm = FRAC_1_SQRT_2.recip();
                Ok(StereoSendMatrix {
                    l_to_l: angle.cos() * norm,
                    l_to_r: 0.0,
                    r_to_l: 0.0,
                    r_to_r: angle.sin() * norm,
                })
            }
            Self::DualPan { .. } => self.compute_stereo_matrix(PanLaw::Minus3Db),
        }
    }

    pub fn approx_eq(self, other: Self, eps: f64) -> bool {
        match (self, other) {
            (Self::Balance { balance: a }, Self::Balance { balance: b }) => (a - b).abs() <= eps,
            (
                Self::DualPan {
                    left_pan: la,
                    right_pan: ra,
                },
                Self::DualPan {
                    left_pan: lb,
                    right_pan: rb,
                },
            ) => (la - lb).abs() <= eps && (ra - rb).abs() <= eps,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MainChannelPanState {
    pub topology: StereoPanTopology,
    pub pan_law: PanLaw,
}

impl MainChannelPanState {
    pub fn new(topology: StereoPanTopology, pan_law: PanLaw) -> Result<Self, SendPanLinkError> {
        topology.validate()?;
        Ok(Self { topology, pan_law })
    }

    pub fn with_balance(balance: f64, pan_law: PanLaw) -> Result<Self, SendPanLinkError> {
        Self::new(StereoPanTopology::Balance { balance }, pan_law)
    }

    pub fn with_dual_pan(
        left_pan: f64,
        right_pan: f64,
        pan_law: PanLaw,
    ) -> Result<Self, SendPanLinkError> {
        Self::new(
            StereoPanTopology::DualPan {
                left_pan,
                right_pan,
            },
            pan_law,
        )
    }

    pub fn set_pan_law(&mut self, pan_law: PanLaw) {
        self.pan_law = pan_law;
    }

    pub fn set_topology(&mut self, topology: StereoPanTopology) -> Result<(), SendPanLinkError> {
        topology.validate()?;
        self.topology = topology;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SendPanOverrideState {
    pub active: bool,
    pub custom_topology: Option<StereoPanTopology>,
    pub custom_pan_law: Option<PanLaw>,
    pub previous_mode: Option<SendPanLinkMode>,
    pub previous_pan_law: Option<PanLaw>,
}

impl Default for SendPanOverrideState {
    fn default() -> Self {
        Self {
            active: false,
            custom_topology: None,
            custom_pan_law: None,
            previous_mode: None,
            previous_pan_law: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendPanSlot {
    pub slot_id: u32,
    pub label: String,
    pub format: SendChannelFormat,
    pub mode: SendPanLinkMode,
    pub effective_topology: StereoPanTopology,
    pub effective_pan_law: PanLaw,
    pub trim_offset: f64,
    pub send_level: f64,
    pub override_state: SendPanOverrideState,
    pub revision: u64,
}

impl SendPanSlot {
    pub fn new(
        slot_id: u32,
        label: impl Into<String>,
        format: SendChannelFormat,
        mode: SendPanLinkMode,
        send_level: f64,
        main_state: &MainChannelPanState,
    ) -> Result<Self, SendPanLinkError> {
        let label_text = label.into();
        if label_text.trim().is_empty() {
            return Err(SendPanLinkError::EmptySlotLabel);
        }
        validate_send_level(send_level)?;
        main_state.topology.validate()?;
        let effective_topology = compute_target_topology(mode, main_state.topology, 0.0)?;
        Ok(Self {
            slot_id,
            label: label_text,
            format,
            mode,
            effective_topology,
            effective_pan_law: main_state.pan_law,
            trim_offset: 0.0,
            send_level,
            override_state: SendPanOverrideState::default(),
            revision: 0,
        })
    }

    pub fn sync_from_main(
        &mut self,
        main_state: &MainChannelPanState,
    ) -> Result<bool, SendPanLinkError> {
        main_state.topology.validate()?;
        if self.mode == SendPanLinkMode::Independent || self.override_state.active {
            return Ok(false);
        }
        let target_topology =
            compute_target_topology(self.mode, main_state.topology, self.trim_offset)?;
        let target_law = main_state.pan_law;
        let topology_changed = !self
            .effective_topology
            .approx_eq(target_topology, PAN_EPSILON);
        let law_changed = self.effective_pan_law != target_law;
        if topology_changed || law_changed {
            self.effective_topology = target_topology;
            self.effective_pan_law = target_law;
            self.revision = self.revision.saturating_add(1);
            return Ok(true);
        }
        Ok(false)
    }

    pub fn apply_independent_override(
        &mut self,
        topology: StereoPanTopology,
        custom_pan_law: Option<PanLaw>,
    ) -> Result<(), SendPanLinkError> {
        topology.validate()?;
        if !self.override_state.active {
            self.override_state.previous_mode = Some(self.mode);
            self.override_state.previous_pan_law = Some(self.effective_pan_law);
        }
        self.override_state.active = true;
        self.override_state.custom_topology = Some(topology);
        self.override_state.custom_pan_law = custom_pan_law;
        self.mode = SendPanLinkMode::Independent;
        self.effective_topology = topology;
        if let Some(law) = custom_pan_law {
            self.effective_pan_law = law;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn fallback_from_override(
        &mut self,
        main_state: &MainChannelPanState,
    ) -> Result<(), SendPanLinkError> {
        if !self.override_state.active {
            return Err(SendPanLinkError::FallbackWithoutOverride {
                slot_id: self.slot_id,
            });
        }
        let restored_mode = match self.override_state.previous_mode {
            Some(SendPanLinkMode::Independent) | None => SendPanLinkMode::FollowMain,
            Some(other) => other,
        };
        let _restored_law = self.override_state.previous_pan_law;
        self.override_state = SendPanOverrideState::default();
        self.mode = restored_mode;
        self.effective_topology =
            compute_target_topology(self.mode, main_state.topology, self.trim_offset)?;
        self.effective_pan_law = main_state.pan_law;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_mode(
        &mut self,
        mode: SendPanLinkMode,
        main_state: &MainChannelPanState,
    ) -> Result<(), SendPanLinkError> {
        if mode == SendPanLinkMode::Independent {
            self.apply_independent_override(self.effective_topology, Some(self.effective_pan_law))
        } else {
            self.override_state = SendPanOverrideState::default();
            self.mode = mode;
            self.effective_topology =
                compute_target_topology(mode, main_state.topology, self.trim_offset)?;
            self.effective_pan_law = main_state.pan_law;
            self.revision = self.revision.saturating_add(1);
            Ok(())
        }
    }

    pub fn set_trim_offset(
        &mut self,
        offset: f64,
        main_state: &MainChannelPanState,
    ) -> Result<(), SendPanLinkError> {
        validate_offset(offset)?;
        self.trim_offset = offset;
        if self.mode != SendPanLinkMode::Independent && !self.override_state.active {
            self.effective_topology =
                compute_target_topology(self.mode, main_state.topology, offset)?;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_send_level(&mut self, send_level: f64) -> Result<(), SendPanLinkError> {
        validate_send_level(send_level)?;
        self.send_level = send_level;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn resolve_send_matrix(&self) -> Result<StereoSendMatrix, SendPanLinkError> {
        let matrix = self
            .effective_topology
            .compute_stereo_matrix(self.effective_pan_law)?;
        Ok(matrix.with_send_level(self.send_level))
    }

    pub fn resolve_mono_gains(&self) -> Result<ChannelGains, SendPanLinkError> {
        let pan = self.effective_topology.resolve_effective_pan()?;
        self.effective_pan_law
            .compute_mono_to_stereo_gains(pan, self.send_level)
    }

    pub fn render_frame(
        &self,
        left_in: f64,
        right_in: f64,
    ) -> Result<(f64, f64), SendPanLinkError> {
        match self.format {
            SendChannelFormat::Mono => {
                let mono_sum = (left_in + right_in) * FRAC_1_SQRT_2;
                let gains = self.resolve_mono_gains()?;
                Ok(gains.apply_to_mono(mono_sum))
            }
            SendChannelFormat::Stereo => {
                let matrix = self.resolve_send_matrix()?;
                Ok(matrix.apply_stereo_frame(left_in, right_in))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SendPanDriftStatus {
    Synced,
    Mirrored,
    Overridden,
    OffsetWithinTolerance,
    Drifted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendPanSlotAuditEntry {
    pub slot_id: u32,
    pub label: String,
    pub format: SendChannelFormat,
    pub mode: SendPanLinkMode,
    pub main_effective_pan: f64,
    pub send_effective_pan: f64,
    pub pan_delta: f64,
    pub expected_pan_law: PanLaw,
    pub actual_pan_law: PanLaw,
    pub law_matches_main: bool,
    pub power_factor: f64,
    pub status: SendPanDriftStatus,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendPanAuditSnapshot {
    pub snapshot_revision: u64,
    pub main_state: MainChannelPanState,
    pub tolerance: f64,
    pub entries: BTreeMap<u32, SendPanSlotAuditEntry>,
    pub synced_count: usize,
    pub mirrored_count: usize,
    pub overridden_count: usize,
    pub drifted_count: usize,
    pub max_abs_delta: f64,
}

impl SendPanAuditSnapshot {
    pub fn entry(&self, slot_id: u32) -> Result<&SendPanSlotAuditEntry, SendPanLinkError> {
        self.entries
            .get(&slot_id)
            .ok_or(SendPanLinkError::SlotNotFound { slot_id })
    }

    pub fn drifted_slot_ids(&self) -> BTreeSet<u32> {
        let mut ids = BTreeSet::new();
        for (slot_id, item) in &self.entries {
            if item.status == SendPanDriftStatus::Drifted {
                ids.insert(*slot_id);
            }
        }
        ids
    }

    pub fn overridden_slot_ids(&self) -> BTreeSet<u32> {
        let mut ids = BTreeSet::new();
        for (slot_id, item) in &self.entries {
            if item.status == SendPanDriftStatus::Overridden {
                ids.insert(*slot_id);
            }
        }
        ids
    }

    pub fn all_clean(&self) -> bool {
        self.drifted_count == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendPanBatchSyncReport {
    pub total_slots: usize,
    pub updated_slot_ids: BTreeSet<u32>,
    pub skipped_override_slot_ids: BTreeSet<u32>,
    pub snapshot_revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MixerSendPanLinkController {
    main_state: MainChannelPanState,
    slots: BTreeMap<u32, SendPanSlot>,
    snapshot_revision: u64,
}

impl MixerSendPanLinkController {
    pub fn new(main_state: MainChannelPanState) -> Self {
        Self {
            main_state,
            slots: BTreeMap::new(),
            snapshot_revision: 0,
        }
    }

    pub fn main_state(&self) -> &MainChannelPanState {
        &self.main_state
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn snapshot_revision(&self) -> u64 {
        self.snapshot_revision
    }

    pub fn register_slot(&mut self, slot: SendPanSlot) -> Result<(), SendPanLinkError> {
        if self.slots.contains_key(&slot.slot_id) {
            return Err(SendPanLinkError::DuplicateSlotId {
                slot_id: slot.slot_id,
            });
        }
        self.slots.insert(slot.slot_id, slot);
        self.snapshot_revision = self.snapshot_revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_slot(&mut self, slot_id: u32) -> Result<SendPanSlot, SendPanLinkError> {
        let removed = self
            .slots
            .remove(&slot_id)
            .ok_or(SendPanLinkError::SlotNotFound { slot_id })?;
        self.snapshot_revision = self.snapshot_revision.saturating_add(1);
        Ok(removed)
    }

    pub fn slot(&self, slot_id: u32) -> Result<&SendPanSlot, SendPanLinkError> {
        self.slots
            .get(&slot_id)
            .ok_or(SendPanLinkError::SlotNotFound { slot_id })
    }

    pub fn slot_mut(&mut self, slot_id: u32) -> Result<&mut SendPanSlot, SendPanLinkError> {
        self.slots
            .get_mut(&slot_id)
            .ok_or(SendPanLinkError::SlotNotFound { slot_id })
    }

    pub fn update_main_state(
        &mut self,
        new_main: MainChannelPanState,
    ) -> Result<SendPanBatchSyncReport, SendPanLinkError> {
        new_main.topology.validate()?;
        self.main_state = new_main;
        self.sync_all()
    }

    pub fn propagate_pan_law(
        &mut self,
        new_law: PanLaw,
    ) -> Result<SendPanBatchSyncReport, SendPanLinkError> {
        self.main_state.set_pan_law(new_law);
        self.sync_all()
    }

    pub fn sync_batch(
        &mut self,
        slot_ids: &BTreeSet<u32>,
    ) -> Result<SendPanBatchSyncReport, SendPanLinkError> {
        if slot_ids.is_empty() {
            return Err(SendPanLinkError::EmptyBatch);
        }
        for slot_id in slot_ids {
            if !self.slots.contains_key(slot_id) {
                return Err(SendPanLinkError::SlotNotFound { slot_id: *slot_id });
            }
        }
        let mut updated_slot_ids = BTreeSet::new();
        let mut skipped_override_slot_ids = BTreeSet::new();
        for slot_id in slot_ids {
            if let Some(slot) = self.slots.get_mut(slot_id) {
                if slot.mode == SendPanLinkMode::Independent || slot.override_state.active {
                    skipped_override_slot_ids.insert(*slot_id);
                    continue;
                }
                if slot.sync_from_main(&self.main_state)? {
                    updated_slot_ids.insert(*slot_id);
                }
            }
        }
        self.snapshot_revision = self.snapshot_revision.saturating_add(1);
        Ok(SendPanBatchSyncReport {
            total_slots: slot_ids.len(),
            updated_slot_ids,
            skipped_override_slot_ids,
            snapshot_revision: self.snapshot_revision,
        })
    }

    pub fn sync_all(&mut self) -> Result<SendPanBatchSyncReport, SendPanLinkError> {
        let mut updated_slot_ids = BTreeSet::new();
        let mut skipped_override_slot_ids = BTreeSet::new();
        for (slot_id, slot) in &mut self.slots {
            if slot.mode == SendPanLinkMode::Independent || slot.override_state.active {
                skipped_override_slot_ids.insert(*slot_id);
                continue;
            }
            if slot.sync_from_main(&self.main_state)? {
                updated_slot_ids.insert(*slot_id);
            }
        }
        self.snapshot_revision = self.snapshot_revision.saturating_add(1);
        Ok(SendPanBatchSyncReport {
            total_slots: self.slots.len(),
            updated_slot_ids,
            skipped_override_slot_ids,
            snapshot_revision: self.snapshot_revision,
        })
    }

    pub fn override_slot(
        &mut self,
        slot_id: u32,
        topology: StereoPanTopology,
        custom_pan_law: Option<PanLaw>,
    ) -> Result<(), SendPanLinkError> {
        let slot = self
            .slots
            .get_mut(&slot_id)
            .ok_or(SendPanLinkError::SlotNotFound { slot_id })?;
        slot.apply_independent_override(topology, custom_pan_law)?;
        self.snapshot_revision = self.snapshot_revision.saturating_add(1);
        Ok(())
    }

    pub fn fallback_slot(&mut self, slot_id: u32) -> Result<(), SendPanLinkError> {
        let main_state = self.main_state;
        let slot = self
            .slots
            .get_mut(&slot_id)
            .ok_or(SendPanLinkError::SlotNotFound { slot_id })?;
        slot.fallback_from_override(&main_state)?;
        self.snapshot_revision = self.snapshot_revision.saturating_add(1);
        Ok(())
    }

    pub fn fallback_all_overrides(&mut self) -> Result<BTreeSet<u32>, SendPanLinkError> {
        let mut restored = BTreeSet::new();
        for (slot_id, slot) in &mut self.slots {
            if slot.override_state.active {
                slot.fallback_from_override(&self.main_state)?;
                restored.insert(*slot_id);
            }
        }
        if !restored.is_empty() {
            self.snapshot_revision = self.snapshot_revision.saturating_add(1);
        }
        Ok(restored)
    }

    pub fn capture_audit_snapshot(
        &self,
        tolerance: f64,
    ) -> Result<SendPanAuditSnapshot, SendPanLinkError> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(SendPanLinkError::InvalidTolerance { value: tolerance });
        }
        let main_effective_pan = self.main_state.topology.resolve_effective_pan()?;
        let mut entries = BTreeMap::new();
        let mut synced_count = 0usize;
        let mut mirrored_count = 0usize;
        let mut overridden_count = 0usize;
        let mut drifted_count = 0usize;
        let mut max_abs_delta = 0.0f64;

        for (slot_id, slot) in &self.slots {
            let send_effective_pan = slot.effective_topology.resolve_effective_pan()?;
            let expected_topology =
                compute_target_topology(slot.mode, self.main_state.topology, slot.trim_offset)?;
            let expected_pan = expected_topology.resolve_effective_pan()?;
            let pan_delta = send_effective_pan - expected_pan;
            let abs_delta = pan_delta.abs();
            if abs_delta > max_abs_delta {
                max_abs_delta = abs_delta;
            }
            let law_matches_main = slot.effective_pan_law == self.main_state.pan_law;
            let matrix = slot.resolve_send_matrix()?;
            let power_factor = matrix.total_power_factor();

            let status = if slot.mode == SendPanLinkMode::Independent || slot.override_state.active
            {
                overridden_count = overridden_count.saturating_add(1);
                SendPanDriftStatus::Overridden
            } else if !law_matches_main || abs_delta > tolerance {
                drifted_count = drifted_count.saturating_add(1);
                SendPanDriftStatus::Drifted
            } else if abs_delta > PAN_EPSILON {
                SendPanDriftStatus::OffsetWithinTolerance
            } else if slot.mode == SendPanLinkMode::InvertedMirror {
                mirrored_count = mirrored_count.saturating_add(1);
                SendPanDriftStatus::Mirrored
            } else {
                synced_count = synced_count.saturating_add(1);
                SendPanDriftStatus::Synced
            };

            entries.insert(
                *slot_id,
                SendPanSlotAuditEntry {
                    slot_id: *slot_id,
                    label: slot.label.clone(),
                    format: slot.format,
                    mode: slot.mode,
                    main_effective_pan,
                    send_effective_pan,
                    pan_delta,
                    expected_pan_law: self.main_state.pan_law,
                    actual_pan_law: slot.effective_pan_law,
                    law_matches_main,
                    power_factor,
                    status,
                    revision: slot.revision,
                },
            );
        }

        Ok(SendPanAuditSnapshot {
            snapshot_revision: self.snapshot_revision,
            main_state: self.main_state,
            tolerance,
            entries,
            synced_count,
            mirrored_count,
            overridden_count,
            drifted_count,
            max_abs_delta,
        })
    }

    pub fn diff_snapshots(
        previous: &SendPanAuditSnapshot,
        current: &SendPanAuditSnapshot,
    ) -> Result<BTreeMap<u32, f64>, SendPanLinkError> {
        let mut diffs = BTreeMap::new();
        for (slot_id, cur_entry) in &current.entries {
            let prev_entry = previous
                .entries
                .get(slot_id)
                .ok_or(SendPanLinkError::SnapshotSlotMissing { slot_id: *slot_id })?;
            diffs.insert(
                *slot_id,
                cur_entry.send_effective_pan - prev_entry.send_effective_pan,
            );
        }
        Ok(diffs)
    }
}

fn validate_pan(pan: f64) -> Result<(), SendPanLinkError> {
    if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
        return Err(SendPanLinkError::InvalidPanValue { value: pan });
    }
    Ok(())
}

fn validate_send_level(send_level: f64) -> Result<(), SendPanLinkError> {
    if !send_level.is_finite() || send_level < 0.0 {
        return Err(SendPanLinkError::InvalidSendLevel { value: send_level });
    }
    Ok(())
}

fn validate_offset(offset: f64) -> Result<(), SendPanLinkError> {
    if !offset.is_finite() || !(-2.0..=2.0).contains(&offset) {
        return Err(SendPanLinkError::InvalidOffsetValue { value: offset });
    }
    Ok(())
}

fn compute_target_topology(
    mode: SendPanLinkMode,
    main_topology: StereoPanTopology,
    trim_offset: f64,
) -> Result<StereoPanTopology, SendPanLinkError> {
    match mode {
        SendPanLinkMode::FollowMain => main_topology.apply_offset(trim_offset),
        SendPanLinkMode::InvertedMirror => main_topology.inverted()?.apply_offset(trim_offset),
        SendPanLinkMode::Independent => Ok(main_topology),
    }
}

#[cfg(test)]
mod tests;
