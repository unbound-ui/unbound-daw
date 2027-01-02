use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendSlotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RevisionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendRoutingKey {
    pub channel: ChannelId,
    pub slot: SendSlotId,
    pub bus: BusId,
}

impl SendRoutingKey {
    pub fn new(channel: ChannelId, slot: SendSlotId, bus: BusId) -> Self {
        Self { channel, slot, bus }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelTopology {
    Mono,
    Stereo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanLaw {
    Linear,
    ConstantPowerMinus3dB,
    ConstantPowerMinus4_5dB,
    ConstantPowerMinus6dB,
    BalanceMinus3dB,
    BalanceZeroCenter,
}

impl PanLaw {
    pub fn center_attenuation_db(self) -> f64 {
        match self {
            Self::Linear | Self::BalanceZeroCenter => 0.0,
            Self::ConstantPowerMinus3dB | Self::BalanceMinus3dB => -3.0,
            Self::ConstantPowerMinus4_5dB => -4.5,
            Self::ConstantPowerMinus6dB => -6.0,
        }
    }

    pub fn is_balance_law(self) -> bool {
        matches!(self, Self::BalanceMinus3dB | Self::BalanceZeroCenter)
    }

    pub fn convert_for_topology(self, topology: ChannelTopology) -> Self {
        match topology {
            ChannelTopology::Mono => match self {
                Self::BalanceMinus3dB => Self::ConstantPowerMinus3dB,
                Self::BalanceZeroCenter => Self::Linear,
                other => other,
            },
            ChannelTopology::Stereo => match self {
                Self::Linear => Self::BalanceZeroCenter,
                Self::ConstantPowerMinus3dB
                | Self::ConstantPowerMinus4_5dB
                | Self::ConstantPowerMinus6dB => Self::BalanceMinus3dB,
                other => other,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendPanLinkMode {
    Independent,
    FollowMainAbsolute,
    FollowMainWithOffset,
    FollowMainInverted,
}

impl SendPanLinkMode {
    pub fn is_following(self) -> bool {
        !matches!(self, Self::Independent)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OffsetOverflowPolicy {
    Clamp,
    RebaseOffset,
    RejectOutOfBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnlinkSnapshotPolicy {
    FreezeCurrentEffective,
    RestoreLastSnapshot,
    ResetToCenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelinkOffsetPolicy {
    PreserveDelta,
    ResetOffsetToZero,
    RestorePriorOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConversionDirection {
    MonoToStereo,
    StereoBalance,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoGains {
    pub left: f64,
    pub right: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoBalanceFrame {
    pub left_to_left: f64,
    pub right_to_right: f64,
    pub pan_position: f64,
    pub center_attenuation_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanSnapshot {
    pub id: SnapshotId,
    pub revision: RevisionId,
    pub independent_pan: f64,
    pub effective_pan: f64,
    pub offset: f64,
    pub source_mode: SendPanLinkMode,
    pub source_law: PanLaw,
    pub source_topology: ChannelTopology,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendPanState {
    pub key: SendRoutingKey,
    pub link_mode: SendPanLinkMode,
    pub independent_pan: f64,
    pub offset: f64,
    pub effective_pan: f64,
    pub send_law: PanLaw,
    pub overflow_policy: OffsetOverflowPolicy,
    pub unlink_policy: UnlinkSnapshotPolicy,
    pub relink_policy: RelinkOffsetPolicy,
    pub prior_offset: Option<f64>,
    pub last_snapshot: Option<PanSnapshot>,
    pub revision: RevisionId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPanState {
    pub channel: ChannelId,
    pub topology: ChannelTopology,
    pub main_pan: f64,
    pub main_law: PanLaw,
    pub revision: RevisionId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedSendPan {
    pub key: SendRoutingKey,
    pub link_mode: SendPanLinkMode,
    pub effective_pan: f64,
    pub stored_offset: f64,
    pub effective_law: PanLaw,
    pub conversion: ConversionDirection,
    pub mono_gains: Option<StereoGains>,
    pub stereo_balance: Option<StereoBalanceFrame>,
    pub clamped: bool,
    pub revision: RevisionId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendPanAuditKind {
    ChannelRegistered,
    SendRegistered,
    MainPanUpdated,
    LinkModeChanged,
    IndependentPanUpdated,
    OffsetUpdated,
    SnapshotCaptured,
    SnapshotRestored,
    PanLawChanged,
    TopologyChanged,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendPanAuditEntry {
    pub revision: RevisionId,
    pub key: Option<SendRoutingKey>,
    pub channel: ChannelId,
    pub kind: SendPanAuditKind,
    pub previous_pan: f64,
    pub new_pan: f64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PolicyError {
    InvalidLimit(&'static str),
    InvalidPanValue {
        value: f64,
        reason: &'static str,
    },
    InvalidOffsetValue {
        value: f64,
        reason: &'static str,
    },
    ChannelAlreadyExists(ChannelId),
    ChannelNotFound(ChannelId),
    SendAlreadyExists(SendRoutingKey),
    SendNotFound(SendRoutingKey),
    SnapshotNotFound {
        key: SendRoutingKey,
        snapshot_id: SnapshotId,
    },
    OffsetOutOfBounds {
        key: SendRoutingKey,
        attempted: f64,
    },
    IndependentModeRejectsOffset(SendRoutingKey),
    FollowModeRejectsDirectPan(SendRoutingKey),
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLimit(msg) => write!(f, "策略容量配置无效：{}", msg),
            Self::InvalidPanValue { value, reason } => {
                write!(f, "声像数值无效（{}）：{}", value, reason)
            }
            Self::InvalidOffsetValue { value, reason } => {
                write!(f, "偏置数值无效（{}）：{}", value, reason)
            }
            Self::ChannelAlreadyExists(id) => {
                write!(f, "主通道已存在：{}", id.0)
            }
            Self::ChannelNotFound(id) => {
                write!(f, "未找到主通道：{}", id.0)
            }
            Self::SendAlreadyExists(key) => {
                write!(
                    f,
                    "发送路由已存在：通道 {} 槽位 {} 总线 {}",
                    key.channel.0, key.slot.0, key.bus.0
                )
            }
            Self::SendNotFound(key) => {
                write!(
                    f,
                    "未找到发送路由：通道 {} 槽位 {} 总线 {}",
                    key.channel.0, key.slot.0, key.bus.0
                )
            }
            Self::SnapshotNotFound { key, snapshot_id } => {
                write!(
                    f,
                    "未找到解耦快照：通道 {} 槽位 {} 总线 {} 快照 {}",
                    key.channel.0, key.slot.0, key.bus.0, snapshot_id.0
                )
            }
            Self::OffsetOutOfBounds { key, attempted } => {
                write!(
                    f,
                    "偏置叠加后声像越界：通道 {} 槽位 {} 总线 {} 计算值 {}",
                    key.channel.0, key.slot.0, key.bus.0, attempted
                )
            }
            Self::IndependentModeRejectsOffset(key) => {
                write!(
                    f,
                    "独立声像模式不支持设置跟随偏置：通道 {} 槽位 {} 总线 {}",
                    key.channel.0, key.slot.0, key.bus.0
                )
            }
            Self::FollowModeRejectsDirectPan(key) => {
                write!(
                    f,
                    "跟随主声像模式不支持直接覆写独立声像：通道 {} 槽位 {} 总线 {}",
                    key.channel.0, key.slot.0, key.bus.0
                )
            }
        }
    }
}

impl std::error::Error for PolicyError {}

fn validate_pan(value: f64) -> Result<f64, PolicyError> {
    if !value.is_finite() {
        return Err(PolicyError::InvalidPanValue {
            value,
            reason: "必须为有限浮点数",
        });
    }
    if !(-1.0..=1.0).contains(&value) {
        return Err(PolicyError::InvalidPanValue {
            value,
            reason: "必须位于 -1.0 至 1.0 范围内",
        });
    }
    Ok(normalize_zero(value))
}

fn validate_offset(value: f64) -> Result<f64, PolicyError> {
    if !value.is_finite() {
        return Err(PolicyError::InvalidOffsetValue {
            value,
            reason: "必须为有限浮点数",
        });
    }
    if !(-2.0..=2.0).contains(&value) {
        return Err(PolicyError::InvalidOffsetValue {
            value,
            reason: "必须位于 -2.0 至 2.0 范围内",
        });
    }
    Ok(normalize_zero(value))
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn compute_mono_to_stereo_gains(pan: f64, law: PanLaw) -> Result<StereoGains, PolicyError> {
    let p = validate_pan(pan)?;
    let normalized = (p + 1.0) * 0.5;
    let effective = law.convert_for_topology(ChannelTopology::Mono);
    let gains = match effective {
        PanLaw::Linear => StereoGains {
            left: 1.0 - normalized,
            right: normalized,
        },
        PanLaw::ConstantPowerMinus3dB => {
            let angle = normalized * FRAC_PI_2;
            StereoGains {
                left: angle.cos(),
                right: angle.sin(),
            }
        }
        PanLaw::ConstantPowerMinus4_5dB => {
            let angle = normalized * FRAC_PI_2;
            let linear_l = 1.0 - normalized;
            let linear_r = normalized;
            let power_l = angle.cos();
            let power_r = angle.sin();
            StereoGains {
                left: (linear_l * power_l).sqrt(),
                right: (linear_r * power_r).sqrt(),
            }
        }
        PanLaw::ConstantPowerMinus6dB => {
            let angle = normalized * FRAC_PI_2;
            let center_scale = 0.5_f64.powf(0.5);
            let boost = (2.0_f64).sqrt() * center_scale;
            StereoGains {
                left: (1.0 - normalized) * (angle.cos().max(0.0) * 0.0 + boost),
                right: normalized * (angle.sin().max(0.0) * 0.0 + boost),
            }
        }
        PanLaw::BalanceMinus3dB | PanLaw::BalanceZeroCenter => {
            let angle = normalized * FRAC_PI_2;
            StereoGains {
                left: angle.cos(),
                right: angle.sin(),
            }
        }
    };
    Ok(StereoGains {
        left: normalize_zero(gains.left),
        right: normalize_zero(gains.right),
    })
}

pub fn compute_stereo_balance_frame(
    pan: f64,
    law: PanLaw,
) -> Result<StereoBalanceFrame, PolicyError> {
    let p = validate_pan(pan)?;
    let effective = law.convert_for_topology(ChannelTopology::Stereo);
    let (left_to_left, right_to_right) = match effective {
        PanLaw::BalanceZeroCenter | PanLaw::Linear => {
            if p <= 0.0 {
                (1.0, 1.0 + p)
            } else {
                (1.0 - p, 1.0)
            }
        }
        _ => {
            let normalized = (p + 1.0) * 0.5;
            let angle = normalized * FRAC_PI_2;
            let scale = (2.0_f64).sqrt();
            (
                (angle.cos() * scale).clamp(0.0, 1.0),
                (angle.sin() * scale).clamp(0.0, 1.0),
            )
        }
    };
    Ok(StereoBalanceFrame {
        left_to_left: normalize_zero(left_to_left),
        right_to_right: normalize_zero(right_to_right),
        pan_position: p,
        center_attenuation_db: effective.center_attenuation_db(),
    })
}

fn evaluate_effective_pan(
    key: SendRoutingKey,
    mode: SendPanLinkMode,
    main_pan: f64,
    independent_pan: f64,
    offset: f64,
    overflow_policy: OffsetOverflowPolicy,
) -> Result<(f64, f64, bool), PolicyError> {
    let raw = match mode {
        SendPanLinkMode::Independent => return Ok((independent_pan, offset, false)),
        SendPanLinkMode::FollowMainAbsolute => main_pan,
        SendPanLinkMode::FollowMainWithOffset => main_pan + offset,
        SendPanLinkMode::FollowMainInverted => (-main_pan) + offset,
    };
    let clamped = raw.clamp(-1.0, 1.0);
    let did_clamp = (raw - clamped).abs() > f64::EPSILON;
    if !did_clamp {
        return Ok((normalize_zero(raw), offset, false));
    }
    match overflow_policy {
        OffsetOverflowPolicy::Clamp => Ok((normalize_zero(clamped), offset, true)),
        OffsetOverflowPolicy::RebaseOffset => {
            let base = match mode {
                SendPanLinkMode::FollowMainInverted => -main_pan,
                _ => main_pan,
            };
            let rebased = normalize_zero(clamped - base);
            Ok((normalize_zero(clamped), rebased, true))
        }
        OffsetOverflowPolicy::RejectOutOfBounds => Err(PolicyError::OffsetOutOfBounds {
            key,
            attempted: raw,
        }),
    }
}

pub struct MixerBusSendPanPolicy {
    channels: BTreeMap<ChannelId, ChannelPanState>,
    sends: BTreeMap<SendRoutingKey, SendPanState>,
    snapshot_history: BTreeMap<SendRoutingKey, Vec<PanSnapshot>>,
    audit_log: Vec<SendPanAuditEntry>,
    next_snapshot_id: u64,
    next_revision: u64,
    max_snapshots_per_send: usize,
    max_audit_entries: usize,
}

impl MixerBusSendPanPolicy {
    pub fn new(
        max_snapshots_per_send: usize,
        max_audit_entries: usize,
    ) -> Result<Self, PolicyError> {
        if max_snapshots_per_send == 0 {
            return Err(PolicyError::InvalidLimit("单路由最大快照数必须大于 0"));
        }
        if max_audit_entries == 0 {
            return Err(PolicyError::InvalidLimit("最大审计记录数必须大于 0"));
        }
        Ok(Self {
            channels: BTreeMap::new(),
            sends: BTreeMap::new(),
            snapshot_history: BTreeMap::new(),
            audit_log: Vec::new(),
            next_snapshot_id: 1,
            next_revision: 1,
            max_snapshots_per_send,
            max_audit_entries,
        })
    }

    pub fn register_channel(
        &mut self,
        channel: ChannelId,
        topology: ChannelTopology,
        main_pan: f64,
        main_law: PanLaw,
    ) -> Result<(), PolicyError> {
        if self.channels.contains_key(&channel) {
            return Err(PolicyError::ChannelAlreadyExists(channel));
        }
        let pan = validate_pan(main_pan)?;
        let effective_law = main_law.convert_for_topology(topology);
        let rev = self.bump_revision();
        self.channels.insert(
            channel,
            ChannelPanState {
                channel,
                topology,
                main_pan: pan,
                main_law: effective_law,
                revision: rev,
            },
        );
        self.record_audit(
            rev,
            None,
            channel,
            SendPanAuditKind::ChannelRegistered,
            0.0,
            pan,
            "注册主通道声像状态".to_string(),
        );
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_send(
        &mut self,
        key: SendRoutingKey,
        link_mode: SendPanLinkMode,
        independent_pan: f64,
        offset: f64,
        send_law: PanLaw,
        overflow_policy: OffsetOverflowPolicy,
        unlink_policy: UnlinkSnapshotPolicy,
        relink_policy: RelinkOffsetPolicy,
    ) -> Result<ResolvedSendPan, PolicyError> {
        if self.sends.contains_key(&key) {
            return Err(PolicyError::SendAlreadyExists(key));
        }
        let ch = self
            .channels
            .get(&key.channel)
            .ok_or(PolicyError::ChannelNotFound(key.channel))?
            .clone();
        let ind_pan = validate_pan(independent_pan)?;
        let off = validate_offset(offset)?;
        let stored_offset = match link_mode {
            SendPanLinkMode::FollowMainAbsolute => 0.0,
            _ => off,
        };
        let (effective_pan, final_offset, clamped) = evaluate_effective_pan(
            key,
            link_mode,
            ch.main_pan,
            ind_pan,
            stored_offset,
            overflow_policy,
        )?;
        let rev = self.bump_revision();
        let state = SendPanState {
            key,
            link_mode,
            independent_pan: ind_pan,
            offset: final_offset,
            effective_pan,
            send_law,
            overflow_policy,
            unlink_policy,
            relink_policy,
            prior_offset: if link_mode.is_following() {
                Some(final_offset)
            } else {
                None
            },
            last_snapshot: None,
            revision: rev,
        };
        let resolved = Self::build_resolved(&state, &ch, clamped)?;
        self.sends.insert(key, state);
        self.record_audit(
            rev,
            Some(key),
            key.channel,
            SendPanAuditKind::SendRegistered,
            0.0,
            effective_pan,
            "注册总线发送声像路由".to_string(),
        );
        Ok(resolved)
    }

    pub fn set_main_pan(
        &mut self,
        channel: ChannelId,
        new_pan: f64,
    ) -> Result<Vec<ResolvedSendPan>, PolicyError> {
        let pan = validate_pan(new_pan)?;
        let ch_snapshot = self
            .channels
            .get(&channel)
            .ok_or(PolicyError::ChannelNotFound(channel))?
            .clone();
        let keys = self.channel_sends(channel);

        let mut planned = Vec::with_capacity(keys.len());
        for key in &keys {
            if let Some(state) = self.sends.get(key) {
                let (eff, next_off, clamped) = evaluate_effective_pan(
                    *key,
                    state.link_mode,
                    pan,
                    state.independent_pan,
                    state.offset,
                    state.overflow_policy,
                )?;
                planned.push((*key, eff, next_off, clamped));
            }
        }

        let rev = self.bump_revision();
        if let Some(ch) = self.channels.get_mut(&channel) {
            ch.main_pan = pan;
            ch.revision = rev;
        }
        let updated_ch = self
            .channels
            .get(&channel)
            .ok_or(PolicyError::ChannelNotFound(channel))?
            .clone();

        self.record_audit(
            rev,
            None,
            channel,
            SendPanAuditKind::MainPanUpdated,
            ch_snapshot.main_pan,
            pan,
            "更新主通道声像并联动跟随发送".to_string(),
        );

        let mut results = Vec::with_capacity(planned.len());
        for (key, eff, next_off, clamped) in planned {
            if let Some(state) = self.sends.get_mut(&key) {
                let prev = state.effective_pan;
                if state.link_mode.is_following() {
                    state.effective_pan = eff;
                    state.offset = next_off;
                    state.prior_offset = Some(next_off);
                    state.revision = rev;
                }
                let resolved = Self::build_resolved(state, &updated_ch, clamped)?;
                if (prev - eff).abs() > f64::EPSILON {
                    self.record_audit(
                        rev,
                        Some(key),
                        channel,
                        SendPanAuditKind::MainPanUpdated,
                        prev,
                        eff,
                        "发送声像随主通道联动更新".to_string(),
                    );
                }
                results.push(resolved);
            }
        }
        Ok(results)
    }

    pub fn set_channel_topology(
        &mut self,
        channel: ChannelId,
        new_topology: ChannelTopology,
    ) -> Result<Vec<ResolvedSendPan>, PolicyError> {
        let rev = self.bump_revision();
        let ch = self
            .channels
            .get_mut(&channel)
            .ok_or(PolicyError::ChannelNotFound(channel))?;
        let pan = ch.main_pan;
        ch.topology = new_topology;
        ch.main_law = ch.main_law.convert_for_topology(new_topology);
        ch.revision = rev;
        let updated_ch = ch.clone();

        self.record_audit(
            rev,
            None,
            channel,
            SendPanAuditKind::TopologyChanged,
            pan,
            pan,
            "切换主通道声道拓扑并转换声像法则".to_string(),
        );

        let keys = self.channel_sends(channel);
        let mut results = Vec::with_capacity(keys.len());
        for key in keys {
            if let Some(state) = self.sends.get_mut(&key) {
                state.send_law = state.send_law.convert_for_topology(new_topology);
                state.revision = rev;
                results.push(Self::build_resolved(state, &updated_ch, false)?);
            }
        }
        Ok(results)
    }

    pub fn set_channel_pan_law(
        &mut self,
        channel: ChannelId,
        new_law: PanLaw,
    ) -> Result<Vec<ResolvedSendPan>, PolicyError> {
        let rev = self.bump_revision();
        let ch = self
            .channels
            .get_mut(&channel)
            .ok_or(PolicyError::ChannelNotFound(channel))?;
        let pan = ch.main_pan;
        ch.main_law = new_law.convert_for_topology(ch.topology);
        ch.revision = rev;
        let updated_ch = ch.clone();

        self.record_audit(
            rev,
            None,
            channel,
            SendPanAuditKind::PanLawChanged,
            pan,
            pan,
            "更新主通道声像法则".to_string(),
        );

        let keys = self.channel_sends(channel);
        let mut results = Vec::with_capacity(keys.len());
        for key in keys {
            if let Some(state) = self.sends.get(&key) {
                results.push(Self::build_resolved(state, &updated_ch, false)?);
            }
        }
        Ok(results)
    }

    pub fn switch_send_link_mode(
        &mut self,
        key: SendRoutingKey,
        target_mode: SendPanLinkMode,
    ) -> Result<ResolvedSendPan, PolicyError> {
        let ch = self
            .channels
            .get(&key.channel)
            .ok_or(PolicyError::ChannelNotFound(key.channel))?
            .clone();
        let current = self
            .sends
            .get(&key)
            .ok_or(PolicyError::SendNotFound(key))?
            .clone();

        let was_following = current.link_mode.is_following();
        let will_follow = target_mode.is_following();

        if current.link_mode == target_mode {
            return Self::build_resolved(&current, &ch, false);
        }

        let rev = self.bump_revision();
        let mut captured_snapshot = None;
        let (next_ind_pan, next_offset, next_prior_offset) = if was_following && !will_follow {
            let snap = self.allocate_snapshot(&current, &ch, rev);
            let ind_pan = match current.unlink_policy {
                UnlinkSnapshotPolicy::FreezeCurrentEffective => current.effective_pan,
                UnlinkSnapshotPolicy::RestoreLastSnapshot => match current.last_snapshot.as_ref() {
                    Some(snap) => snap.independent_pan,
                    None => current.effective_pan,
                },
                UnlinkSnapshotPolicy::ResetToCenter => 0.0,
            };
            captured_snapshot = Some(snap);
            (ind_pan, current.offset, Some(current.offset))
        } else if !was_following && will_follow {
            let base_offset = match target_mode {
                SendPanLinkMode::FollowMainAbsolute => 0.0,
                SendPanLinkMode::FollowMainWithOffset => match current.relink_policy {
                    RelinkOffsetPolicy::PreserveDelta => {
                        validate_offset(current.independent_pan - ch.main_pan)?
                    }
                    RelinkOffsetPolicy::ResetOffsetToZero => 0.0,
                    RelinkOffsetPolicy::RestorePriorOffset => match current.prior_offset {
                        Some(val) => val,
                        None => current.offset,
                    },
                },
                SendPanLinkMode::FollowMainInverted => match current.relink_policy {
                    RelinkOffsetPolicy::PreserveDelta => {
                        validate_offset(current.independent_pan - (-ch.main_pan))?
                    }
                    RelinkOffsetPolicy::ResetOffsetToZero => 0.0,
                    RelinkOffsetPolicy::RestorePriorOffset => match current.prior_offset {
                        Some(val) => val,
                        None => current.offset,
                    },
                },
                SendPanLinkMode::Independent => current.offset,
            };
            (current.independent_pan, base_offset, Some(base_offset))
        } else {
            let next_off = match target_mode {
                SendPanLinkMode::FollowMainAbsolute => 0.0,
                SendPanLinkMode::FollowMainInverted => current.offset,
                SendPanLinkMode::FollowMainWithOffset => current.offset,
                SendPanLinkMode::Independent => current.offset,
            };
            (current.independent_pan, next_off, Some(next_off))
        };

        let (effective_pan, final_offset, clamped) = evaluate_effective_pan(
            key,
            target_mode,
            ch.main_pan,
            next_ind_pan,
            next_offset,
            current.overflow_policy,
        )?;

        let prev_pan = current.effective_pan;
        if let Some(snap) = captured_snapshot.clone() {
            self.push_snapshot(key, snap);
        }

        let state = self
            .sends
            .get_mut(&key)
            .ok_or(PolicyError::SendNotFound(key))?;
        state.link_mode = target_mode;
        state.independent_pan = next_ind_pan;
        state.offset = final_offset;
        state.effective_pan = effective_pan;
        state.prior_offset = next_prior_offset;
        if let Some(snap) = captured_snapshot {
            state.last_snapshot = Some(snap);
        }
        state.revision = rev;
        let resolved = Self::build_resolved(state, &ch, clamped)?;

        self.record_audit(
            rev,
            Some(key),
            key.channel,
            SendPanAuditKind::LinkModeChanged,
            prev_pan,
            effective_pan,
            "切换发送声像联动模式".to_string(),
        );
        Ok(resolved)
    }

    pub fn set_send_independent_pan(
        &mut self,
        key: SendRoutingKey,
        new_pan: f64,
    ) -> Result<ResolvedSendPan, PolicyError> {
        let pan = validate_pan(new_pan)?;
        let ch = self
            .channels
            .get(&key.channel)
            .ok_or(PolicyError::ChannelNotFound(key.channel))?
            .clone();
        let rev = self.bump_revision();
        let state = self
            .sends
            .get_mut(&key)
            .ok_or(PolicyError::SendNotFound(key))?;
        if state.link_mode.is_following() {
            return Err(PolicyError::FollowModeRejectsDirectPan(key));
        }
        let prev = state.effective_pan;
        state.independent_pan = pan;
        state.effective_pan = pan;
        state.revision = rev;
        let resolved = Self::build_resolved(state, &ch, false)?;

        self.record_audit(
            rev,
            Some(key),
            key.channel,
            SendPanAuditKind::IndependentPanUpdated,
            prev,
            pan,
            "更新独立发送声像".to_string(),
        );
        Ok(resolved)
    }

    pub fn set_send_offset(
        &mut self,
        key: SendRoutingKey,
        new_offset: f64,
    ) -> Result<ResolvedSendPan, PolicyError> {
        let off = validate_offset(new_offset)?;
        let ch = self
            .channels
            .get(&key.channel)
            .ok_or(PolicyError::ChannelNotFound(key.channel))?
            .clone();
        let current = self
            .sends
            .get(&key)
            .ok_or(PolicyError::SendNotFound(key))?
            .clone();
        if !current.link_mode.is_following() {
            return Err(PolicyError::IndependentModeRejectsOffset(key));
        }
        let target_mode = match current.link_mode {
            SendPanLinkMode::FollowMainAbsolute => SendPanLinkMode::FollowMainWithOffset,
            other => other,
        };
        let (eff, final_off, clamped) = evaluate_effective_pan(
            key,
            target_mode,
            ch.main_pan,
            current.independent_pan,
            off,
            current.overflow_policy,
        )?;
        let rev = self.bump_revision();
        let state = self
            .sends
            .get_mut(&key)
            .ok_or(PolicyError::SendNotFound(key))?;
        let prev = state.effective_pan;
        state.link_mode = target_mode;
        state.offset = final_off;
        state.prior_offset = Some(final_off);
        state.effective_pan = eff;
        state.revision = rev;
        let resolved = Self::build_resolved(state, &ch, clamped)?;

        self.record_audit(
            rev,
            Some(key),
            key.channel,
            SendPanAuditKind::OffsetUpdated,
            prev,
            eff,
            "更新跟随主声像偏置值".to_string(),
        );
        Ok(resolved)
    }

    pub fn set_send_pan_law(
        &mut self,
        key: SendRoutingKey,
        new_law: PanLaw,
    ) -> Result<ResolvedSendPan, PolicyError> {
        let ch = self
            .channels
            .get(&key.channel)
            .ok_or(PolicyError::ChannelNotFound(key.channel))?
            .clone();
        let rev = self.bump_revision();
        let state = self
            .sends
            .get_mut(&key)
            .ok_or(PolicyError::SendNotFound(key))?;
        let pan = state.effective_pan;
        state.send_law = new_law;
        state.revision = rev;
        let resolved = Self::build_resolved(state, &ch, false)?;

        self.record_audit(
            rev,
            Some(key),
            key.channel,
            SendPanAuditKind::PanLawChanged,
            pan,
            pan,
            "更新总线发送声像法则".to_string(),
        );
        Ok(resolved)
    }

    pub fn capture_decoupled_snapshot(
        &mut self,
        key: SendRoutingKey,
    ) -> Result<PanSnapshot, PolicyError> {
        let ch = self
            .channels
            .get(&key.channel)
            .ok_or(PolicyError::ChannelNotFound(key.channel))?
            .clone();
        let current = self
            .sends
            .get(&key)
            .ok_or(PolicyError::SendNotFound(key))?
            .clone();
        let rev = self.bump_revision();
        let snap = self.allocate_snapshot(&current, &ch, rev);
        self.push_snapshot(key, snap.clone());
        if let Some(state) = self.sends.get_mut(&key) {
            state.last_snapshot = Some(snap.clone());
            state.revision = rev;
        }
        self.record_audit(
            rev,
            Some(key),
            key.channel,
            SendPanAuditKind::SnapshotCaptured,
            current.effective_pan,
            snap.effective_pan,
            "捕获解耦声像快照".to_string(),
        );
        Ok(snap)
    }

    pub fn restore_decoupled_snapshot(
        &mut self,
        key: SendRoutingKey,
        snapshot_id: SnapshotId,
    ) -> Result<ResolvedSendPan, PolicyError> {
        let ch = self
            .channels
            .get(&key.channel)
            .ok_or(PolicyError::ChannelNotFound(key.channel))?
            .clone();
        let snap = self
            .snapshot_history
            .get(&key)
            .and_then(|list| list.iter().find(|s| s.id == snapshot_id))
            .cloned()
            .ok_or(PolicyError::SnapshotNotFound { key, snapshot_id })?;
        let current = self
            .sends
            .get(&key)
            .ok_or(PolicyError::SendNotFound(key))?
            .clone();
        let (eff, final_off, clamped) = evaluate_effective_pan(
            key,
            snap.source_mode,
            ch.main_pan,
            snap.independent_pan,
            snap.offset,
            current.overflow_policy,
        )?;
        let rev = self.bump_revision();
        let state = self
            .sends
            .get_mut(&key)
            .ok_or(PolicyError::SendNotFound(key))?;
        let prev = state.effective_pan;
        state.link_mode = snap.source_mode;
        state.independent_pan = snap.independent_pan;
        state.offset = final_off;
        state.effective_pan = eff;
        state.send_law = snap.source_law;
        state.prior_offset = Some(final_off);
        state.last_snapshot = Some(snap);
        state.revision = rev;
        let resolved = Self::build_resolved(state, &ch, clamped)?;

        self.record_audit(
            rev,
            Some(key),
            key.channel,
            SendPanAuditKind::SnapshotRestored,
            prev,
            eff,
            "恢复解耦声像快照".to_string(),
        );
        Ok(resolved)
    }

    pub fn batch_switch_channel_mode(
        &mut self,
        channel: ChannelId,
        target_mode: SendPanLinkMode,
    ) -> Result<Vec<ResolvedSendPan>, PolicyError> {
        if !self.channels.contains_key(&channel) {
            return Err(PolicyError::ChannelNotFound(channel));
        }
        let keys = self.channel_sends(channel);
        let mut results = Vec::with_capacity(keys.len());
        for key in keys {
            results.push(self.switch_send_link_mode(key, target_mode)?);
        }
        Ok(results)
    }

    pub fn resolve_send(&self, key: SendRoutingKey) -> Result<ResolvedSendPan, PolicyError> {
        let ch = self
            .channels
            .get(&key.channel)
            .ok_or(PolicyError::ChannelNotFound(key.channel))?;
        let state = self.sends.get(&key).ok_or(PolicyError::SendNotFound(key))?;
        let (_, _, clamped) = evaluate_effective_pan(
            key,
            state.link_mode,
            ch.main_pan,
            state.independent_pan,
            state.offset,
            OffsetOverflowPolicy::Clamp,
        )?;
        Self::build_resolved(state, ch, clamped)
    }

    pub fn channel_sends(&self, channel: ChannelId) -> BTreeSet<SendRoutingKey> {
        self.sends
            .keys()
            .copied()
            .filter(|k| k.channel == channel)
            .collect()
    }

    pub fn channel_state(&self, channel: ChannelId) -> Option<&ChannelPanState> {
        self.channels.get(&channel)
    }

    pub fn send_state(&self, key: SendRoutingKey) -> Option<&SendPanState> {
        self.sends.get(&key)
    }

    pub fn snapshots_for_send(&self, key: SendRoutingKey) -> &[PanSnapshot] {
        match self.snapshot_history.get(&key) {
            Some(list) => list.as_slice(),
            None => &[],
        }
    }

    pub fn audit_entries(&self) -> &[SendPanAuditEntry] {
        &self.audit_log
    }

    fn build_resolved(
        state: &SendPanState,
        ch: &ChannelPanState,
        clamped: bool,
    ) -> Result<ResolvedSendPan, PolicyError> {
        let effective_law = state.send_law.convert_for_topology(ch.topology);
        match ch.topology {
            ChannelTopology::Mono => {
                let gains = compute_mono_to_stereo_gains(state.effective_pan, effective_law)?;
                Ok(ResolvedSendPan {
                    key: state.key,
                    link_mode: state.link_mode,
                    effective_pan: state.effective_pan,
                    stored_offset: state.offset,
                    effective_law,
                    conversion: ConversionDirection::MonoToStereo,
                    mono_gains: Some(gains),
                    stereo_balance: None,
                    clamped,
                    revision: state.revision,
                })
            }
            ChannelTopology::Stereo => {
                let frame = compute_stereo_balance_frame(state.effective_pan, effective_law)?;
                Ok(ResolvedSendPan {
                    key: state.key,
                    link_mode: state.link_mode,
                    effective_pan: state.effective_pan,
                    stored_offset: state.offset,
                    effective_law,
                    conversion: ConversionDirection::StereoBalance,
                    mono_gains: None,
                    stereo_balance: Some(frame),
                    clamped,
                    revision: state.revision,
                })
            }
        }
    }

    fn allocate_snapshot(
        &mut self,
        state: &SendPanState,
        ch: &ChannelPanState,
        revision: RevisionId,
    ) -> PanSnapshot {
        let id = SnapshotId(self.next_snapshot_id);
        self.next_snapshot_id += 1;
        PanSnapshot {
            id,
            revision,
            independent_pan: state.independent_pan,
            effective_pan: state.effective_pan,
            offset: state.offset,
            source_mode: state.link_mode,
            source_law: state.send_law,
            source_topology: ch.topology,
        }
    }

    fn push_snapshot(&mut self, key: SendRoutingKey, snap: PanSnapshot) {
        let list = self.snapshot_history.entry(key).or_default();
        list.push(snap);
        if list.len() > self.max_snapshots_per_send {
            let drain_count = list.len() - self.max_snapshots_per_send;
            list.drain(0..drain_count);
        }
    }

    fn bump_revision(&mut self) -> RevisionId {
        let rev = RevisionId(self.next_revision);
        self.next_revision += 1;
        rev
    }

    #[allow(clippy::too_many_arguments)]
    fn record_audit(
        &mut self,
        revision: RevisionId,
        key: Option<SendRoutingKey>,
        channel: ChannelId,
        kind: SendPanAuditKind,
        previous_pan: f64,
        new_pan: f64,
        detail: String,
    ) {
        self.audit_log.push(SendPanAuditEntry {
            revision,
            key,
            channel,
            kind,
            previous_pan,
            new_pan,
            detail,
        });
        if self.audit_log.len() > self.max_audit_entries {
            let drain_count = self.audit_log.len() - self.max_audit_entries;
            self.audit_log.drain(0..drain_count);
        }
    }
}

#[cfg(test)]
mod tests;
