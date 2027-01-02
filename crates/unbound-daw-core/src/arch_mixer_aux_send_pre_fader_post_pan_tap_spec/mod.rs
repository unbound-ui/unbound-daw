use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuxSendTapPoint {
    PreInsert,
    PreFader,
    PostFader,
    PostPan,
}

impl AuxSendTapPoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreInsert => "前插入",
            Self::PreFader => "前推子",
            Self::PostFader => "后推子",
            Self::PostPan => "后声像",
        }
    }

    pub fn follows_fader(self) -> bool {
        matches!(self, Self::PostFader | Self::PostPan)
    }

    pub fn follows_pan(self) -> bool {
        matches!(self, Self::PostPan)
    }

    pub fn default_follow_mute(self) -> bool {
        matches!(self, Self::PostFader | Self::PostPan)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanLaw {
    Linear0Db,
    EqualPowerMinus3Db,
    ConstantGainMinus4p5Db,
    Minus6Db,
}

impl PanLaw {
    pub fn center_drop_db(self) -> f64 {
        match self {
            Self::Linear0Db => 0.0,
            Self::EqualPowerMinus3Db => -3.010299956639812,
            Self::ConstantGainMinus4p5Db => -4.5,
            Self::Minus6Db => -6.020599913279624,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GainCompensationPolicy {
    Disabled,
    NormalizeCenterPan,
    PreservePerceivedLoudness,
    MatchReferenceTap,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AuxSendSpecError {
    InvalidChannelId,
    InvalidSendSlotId,
    InvalidBusId,
    DuplicateSendSlot(String),
    SendSlotNotFound(String),
    NonFiniteValue(&'static str),
    InvalidGainDbRange { field: &'static str, value: f64 },
    InvalidPanRange { field: &'static str, value: f64 },
    InvalidCompensationLimitDb { max_boost_db: f64, max_cut_db: f64 },
    InvalidRampSamples(u32),
    InvalidProgress(f64),
    InvalidFrameSample(&'static str),
}

impl fmt::Display for AuxSendSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelId => write!(f, "通道标识不能为空或仅含空白字符"),
            Self::InvalidSendSlotId => write!(f, "辅助发送槽位标识不能为空或仅含空白字符"),
            Self::InvalidBusId => write!(f, "目标辅助总线标识不能为空或仅含空白字符"),
            Self::DuplicateSendSlot(id) => write!(f, "辅助发送槽位重复注册: {id}"),
            Self::SendSlotNotFound(id) => write!(f, "未找到指定的辅助发送槽位: {id}"),
            Self::NonFiniteValue(field) => write!(f, "参数 {field} 必须为有限数值"),
            Self::InvalidGainDbRange { field, value } => {
                write!(
                    f,
                    "增益参数 {field} 超出允许范围 (-144.0 至 24.0 dB): {value}"
                )
            }
            Self::InvalidPanRange { field, value } => {
                write!(f, "声像参数 {field} 超出允许范围 (-1.0 至 1.0): {value}")
            }
            Self::InvalidCompensationLimitDb {
                max_boost_db,
                max_cut_db,
            } => write!(
                f,
                "增益补偿上下限非法: 最大提升={max_boost_db} dB, 最大衰减={max_cut_db} dB"
            ),
            Self::InvalidRampSamples(samples) => {
                write!(f, "切换平滑采样点数超出允许范围 (0 至 96000): {samples}")
            }
            Self::InvalidProgress(progress) => {
                write!(f, "交叉淡化进度超出允许范围 (0.0 至 1.0): {progress}")
            }
            Self::InvalidFrameSample(field) => {
                write!(f, "立体声帧采样字段 {field} 不是有效有限数值")
            }
        }
    }
}

impl std::error::Error for AuxSendSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f64,
    pub right: f64,
}

impl StereoFrame {
    pub fn silence() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }

    pub fn validate(self, label: &'static str) -> Result<Self, AuxSendSpecError> {
        if !self.left.is_finite() || !self.right.is_finite() {
            return Err(AuxSendSpecError::InvalidFrameSample(label));
        }
        Ok(self)
    }

    pub fn energy(self) -> f64 {
        0.5 * (self.left * self.left + self.right * self.right)
    }

    pub fn peak_abs(self) -> f64 {
        self.left.abs().max(self.right.abs())
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            left: self.left * factor,
            right: self.right * factor,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelSignalSnapshot {
    pub pre_insert: StereoFrame,
    pub pre_fader: StereoFrame,
    pub post_fader: StereoFrame,
    pub post_pan: StereoFrame,
    pub fader_gain_db: f64,
    pub pan_position: f64,
    pub channel_muted: bool,
    pub insert_bypassed: bool,
}

impl ChannelSignalSnapshot {
    pub fn validate(&self) -> Result<(), AuxSendSpecError> {
        self.pre_insert.validate("pre_insert")?;
        self.pre_fader.validate("pre_fader")?;
        self.post_fader.validate("post_fader")?;
        self.post_pan.validate("post_pan")?;
        validate_gain_db("fader_gain_db", self.fader_gain_db)?;
        validate_pan("pan_position", self.pan_position)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuxSendCompensationConfig {
    pub policy: GainCompensationPolicy,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub reference_tap: AuxSendTapPoint,
}

impl AuxSendCompensationConfig {
    pub fn disabled(reference_tap: AuxSendTapPoint) -> Self {
        Self {
            policy: GainCompensationPolicy::Disabled,
            max_boost_db: 12.0,
            max_cut_db: -12.0,
            reference_tap,
        }
    }

    pub fn validate(&self) -> Result<(), AuxSendSpecError> {
        if !self.max_boost_db.is_finite() {
            return Err(AuxSendSpecError::NonFiniteValue("max_boost_db"));
        }
        if !self.max_cut_db.is_finite() {
            return Err(AuxSendSpecError::NonFiniteValue("max_cut_db"));
        }
        if self.max_boost_db < 0.0
            || self.max_boost_db > 24.0
            || self.max_cut_db > 0.0
            || self.max_cut_db < -24.0
        {
            return Err(AuxSendSpecError::InvalidCompensationLimitDb {
                max_boost_db: self.max_boost_db,
                max_cut_db: self.max_cut_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuxSendSlotSpec {
    pub slot_id: String,
    pub channel_id: String,
    pub bus_id: String,
    pub tap_point: AuxSendTapPoint,
    pub send_level_db: f64,
    pub send_pan: f64,
    pub pan_law: PanLaw,
    pub follow_channel_mute: bool,
    pub enabled: bool,
    pub compensation: AuxSendCompensationConfig,
    pub switch_ramp_samples: u32,
}

impl AuxSendSlotSpec {
    pub fn validate(&self) -> Result<(), AuxSendSpecError> {
        if self.slot_id.trim().is_empty() {
            return Err(AuxSendSpecError::InvalidSendSlotId);
        }
        if self.channel_id.trim().is_empty() {
            return Err(AuxSendSpecError::InvalidChannelId);
        }
        if self.bus_id.trim().is_empty() {
            return Err(AuxSendSpecError::InvalidBusId);
        }
        validate_gain_db("send_level_db", self.send_level_db)?;
        validate_pan("send_pan", self.send_pan)?;
        self.compensation.validate()?;
        if self.switch_ramp_samples > 96_000 {
            return Err(AuxSendSpecError::InvalidRampSamples(
                self.switch_ramp_samples,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapSwitchTransition {
    pub slot_id: String,
    pub from_tap: AuxSendTapPoint,
    pub to_tap: AuxSendTapPoint,
    pub applied_compensation_db: f64,
    pub applied_compensation_linear: f64,
    pub ramp_samples: u32,
    pub requires_crossfade: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuxSendEvaluation {
    pub slot_id: String,
    pub tap_point: AuxSendTapPoint,
    pub raw_frame: StereoFrame,
    pub send_gain_linear: f64,
    pub compensation_db: f64,
    pub compensation_linear: f64,
    pub output_frame: StereoFrame,
    pub muted_by_policy: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuxSendTapSwitchAudit {
    pub slot_id: String,
    pub channel_id: String,
    pub from_tap: AuxSendTapPoint,
    pub to_tap: AuxSendTapPoint,
    pub compensation_db: f64,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuxSendTopologySummary {
    pub total_slots: usize,
    pub enabled_slots: usize,
    pub active_channels: usize,
    pub active_buses: usize,
    pub tap_counts: BTreeMap<AuxSendTapPoint, usize>,
}

#[derive(Debug, Default, Clone)]
pub struct MixerAuxSendTapRegistry {
    slots: BTreeMap<String, AuxSendSlotSpec>,
    audit_log: Vec<AuxSendTapSwitchAudit>,
    next_sequence: u64,
}

impl MixerAuxSendTapRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_slot(&mut self, spec: AuxSendSlotSpec) -> Result<(), AuxSendSpecError> {
        spec.validate()?;
        if self.slots.contains_key(&spec.slot_id) {
            return Err(AuxSendSpecError::DuplicateSendSlot(spec.slot_id));
        }
        self.slots.insert(spec.slot_id.clone(), spec);
        Ok(())
    }

    pub fn get_slot(&self, slot_id: &str) -> Result<&AuxSendSlotSpec, AuxSendSpecError> {
        self.slots
            .get(slot_id)
            .ok_or_else(|| AuxSendSpecError::SendSlotNotFound(slot_id.to_string()))
    }

    pub fn switch_tap_point(
        &mut self,
        slot_id: &str,
        target_tap: AuxSendTapPoint,
        snapshot: &ChannelSignalSnapshot,
    ) -> Result<TapSwitchTransition, AuxSendSpecError> {
        snapshot.validate()?;
        let (channel_id, from_tap, compensation_db, ramp_samples) = {
            let slot = self
                .slots
                .get_mut(slot_id)
                .ok_or_else(|| AuxSendSpecError::SendSlotNotFound(slot_id.to_string()))?;
            let from_tap = slot.tap_point;
            slot.tap_point = target_tap;
            let comp_db = compute_compensation_db(slot, snapshot)?;
            (
                slot.channel_id.clone(),
                from_tap,
                comp_db,
                slot.switch_ramp_samples,
            )
        };
        let compensation_linear = db_to_linear(compensation_db)?;
        let requires_crossfade = from_tap != target_tap && ramp_samples > 0;
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.audit_log.push(AuxSendTapSwitchAudit {
            slot_id: slot_id.to_string(),
            channel_id,
            from_tap,
            to_tap: target_tap,
            compensation_db,
            sequence,
        });
        Ok(TapSwitchTransition {
            slot_id: slot_id.to_string(),
            from_tap,
            to_tap: target_tap,
            applied_compensation_db: compensation_db,
            applied_compensation_linear: compensation_linear,
            ramp_samples,
            requires_crossfade,
        })
    }

    pub fn evaluate_slot(
        &self,
        slot_id: &str,
        snapshot: &ChannelSignalSnapshot,
    ) -> Result<AuxSendEvaluation, AuxSendSpecError> {
        snapshot.validate()?;
        let slot = self.get_slot(slot_id)?;
        let raw_frame = select_tap_frame(slot.tap_point, snapshot)?;
        let send_gain_linear = db_to_linear(slot.send_level_db)?;
        let compensation_db = compute_compensation_db(slot, snapshot)?;
        let compensation_linear = db_to_linear(compensation_db)?;
        let muted_by_policy = !slot.enabled || (slot.follow_channel_mute && snapshot.channel_muted);
        if muted_by_policy {
            return Ok(AuxSendEvaluation {
                slot_id: slot.slot_id.clone(),
                tap_point: slot.tap_point,
                raw_frame,
                send_gain_linear,
                compensation_db,
                compensation_linear,
                output_frame: StereoFrame::silence(),
                muted_by_policy: true,
            });
        }
        let (pan_left, pan_right) = compute_pan_gains(slot.send_pan, slot.pan_law)?;
        let total_scale = send_gain_linear * compensation_linear;
        let output_frame = StereoFrame {
            left: raw_frame.left * pan_left * total_scale,
            right: raw_frame.right * pan_right * total_scale,
        }
        .validate("output_frame")?;
        Ok(AuxSendEvaluation {
            slot_id: slot.slot_id.clone(),
            tap_point: slot.tap_point,
            raw_frame,
            send_gain_linear,
            compensation_db,
            compensation_linear,
            output_frame,
            muted_by_policy: false,
        })
    }

    pub fn slots_for_channel(&self, channel_id: &str) -> Vec<&AuxSendSlotSpec> {
        self.slots
            .values()
            .filter(|slot| slot.channel_id == channel_id)
            .collect()
    }

    pub fn audit_log(&self) -> &[AuxSendTapSwitchAudit] {
        &self.audit_log
    }

    pub fn topology_summary(&self) -> AuxSendTopologySummary {
        let mut enabled_slots = 0usize;
        let mut active_channels = BTreeSet::new();
        let mut active_buses = BTreeSet::new();
        let mut tap_counts = BTreeMap::new();
        for slot in self.slots.values() {
            *tap_counts.entry(slot.tap_point).or_insert(0) += 1;
            if slot.enabled {
                enabled_slots += 1;
                active_channels.insert(slot.channel_id.clone());
                active_buses.insert(slot.bus_id.clone());
            }
        }
        AuxSendTopologySummary {
            total_slots: self.slots.len(),
            enabled_slots,
            active_channels: active_channels.len(),
            active_buses: active_buses.len(),
            tap_counts,
        }
    }
}

pub fn validate_gain_db(field: &'static str, value: f64) -> Result<(), AuxSendSpecError> {
    if !value.is_finite() {
        return Err(AuxSendSpecError::NonFiniteValue(field));
    }
    if !(-144.0..=24.0).contains(&value) {
        return Err(AuxSendSpecError::InvalidGainDbRange { field, value });
    }
    Ok(())
}

pub fn validate_pan(field: &'static str, value: f64) -> Result<(), AuxSendSpecError> {
    if !value.is_finite() {
        return Err(AuxSendSpecError::NonFiniteValue(field));
    }
    if !(-1.0..=1.0).contains(&value) {
        return Err(AuxSendSpecError::InvalidPanRange { field, value });
    }
    Ok(())
}

pub fn db_to_linear(db: f64) -> Result<f64, AuxSendSpecError> {
    validate_gain_db("db", db)?;
    if db <= -144.0 {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1e-12 {
        return -144.0;
    }
    (20.0 * linear.log10()).clamp(-144.0, 24.0)
}

pub fn compute_pan_gains(pan: f64, law: PanLaw) -> Result<(f64, f64), AuxSendSpecError> {
    validate_pan("pan", pan)?;
    let normalized = (pan + 1.0) * 0.5;
    let angle = normalized * FRAC_PI_2;
    match law {
        PanLaw::Linear0Db => {
            let left = (1.0 - normalized).max(0.0) * 2.0;
            let right = normalized.max(0.0) * 2.0;
            Ok((left.min(1.0), right.min(1.0)))
        }
        PanLaw::EqualPowerMinus3Db => Ok((angle.cos(), angle.sin())),
        PanLaw::ConstantGainMinus4p5Db => {
            let eq_l = angle.cos();
            let eq_r = angle.sin();
            let lin_l = 1.0 - normalized;
            let lin_r = normalized;
            Ok(((eq_l * lin_l).sqrt(), (eq_r * lin_r).sqrt()))
        }
        PanLaw::Minus6Db => Ok((1.0 - normalized, normalized)),
    }
}

pub fn select_tap_frame(
    tap: AuxSendTapPoint,
    snapshot: &ChannelSignalSnapshot,
) -> Result<StereoFrame, AuxSendSpecError> {
    snapshot.validate()?;
    let frame = match tap {
        AuxSendTapPoint::PreInsert => snapshot.pre_insert,
        AuxSendTapPoint::PreFader => {
            if snapshot.insert_bypassed {
                snapshot.pre_insert
            } else {
                snapshot.pre_fader
            }
        }
        AuxSendTapPoint::PostFader => snapshot.post_fader,
        AuxSendTapPoint::PostPan => snapshot.post_pan,
    };
    Ok(frame)
}

pub fn clamp_compensation_db(
    raw_db: f64,
    cfg: &AuxSendCompensationConfig,
) -> Result<f64, AuxSendSpecError> {
    cfg.validate()?;
    if !raw_db.is_finite() {
        return Err(AuxSendSpecError::NonFiniteValue("compensation_db"));
    }
    Ok(raw_db.clamp(cfg.max_cut_db, cfg.max_boost_db))
}

pub fn compute_compensation_db(
    slot: &AuxSendSlotSpec,
    snapshot: &ChannelSignalSnapshot,
) -> Result<f64, AuxSendSpecError> {
    slot.validate()?;
    snapshot.validate()?;
    let raw_db = match slot.compensation.policy {
        GainCompensationPolicy::Disabled => 0.0,
        GainCompensationPolicy::NormalizeCenterPan => {
            if slot.tap_point == AuxSendTapPoint::PostPan {
                -slot.pan_law.center_drop_db()
            } else {
                0.0
            }
        }
        GainCompensationPolicy::PreservePerceivedLoudness => {
            if slot.tap_point == AuxSendTapPoint::PostPan {
                let (pl, pr) = compute_pan_gains(slot.send_pan, slot.pan_law)?;
                let energy = 0.5 * (pl * pl + pr * pr);
                if energy <= 1e-12 {
                    0.0
                } else {
                    -10.0 * energy.log10()
                }
            } else {
                0.0
            }
        }
        GainCompensationPolicy::MatchReferenceTap => {
            let current = select_tap_frame(slot.tap_point, snapshot)?;
            let reference = select_tap_frame(slot.compensation.reference_tap, snapshot)?;
            let curr_energy = current.energy();
            let ref_energy = reference.energy();
            if curr_energy <= 1e-12 || ref_energy <= 1e-12 {
                0.0
            } else {
                10.0 * (ref_energy / curr_energy).log10()
            }
        }
    };
    clamp_compensation_db(raw_db, &slot.compensation)
}

pub fn interpolate_switch_frame(
    old_out: StereoFrame,
    new_out: StereoFrame,
    progress: f64,
) -> Result<StereoFrame, AuxSendSpecError> {
    old_out.validate("old_out")?;
    new_out.validate("new_out")?;
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(AuxSendSpecError::InvalidProgress(progress));
    }
    let angle = progress * FRAC_PI_2;
    let fade_out = angle.cos();
    let fade_in = angle.sin();
    Ok(StereoFrame {
        left: old_out.left * fade_out + new_out.left * fade_in,
        right: old_out.right * fade_out + new_out.right * fade_in,
    })
}

#[cfg(test)]
mod tests;
