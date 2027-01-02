use core::f64::consts::FRAC_PI_4;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_PAN: f64 = -1.0;
const MAX_PAN: f64 = 1.0;
const MAX_SEND_SLOTS: u8 = 16;
const MAX_CROSSFADE_MS: f64 = 250.0;
const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SendTapPoint {
    PreFader,
    PostFader,
    PostPan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanLaw {
    EqualPower3Db,
    Linear6Db,
    Intermediate4_5Db,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SendGainCompensationMode {
    None,
    MatchUnityPanLaw,
    NormalizeWetEnergy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendRoutingSpec {
    pub slot_index: u8,
    pub bus_id: u32,
    pub tap_point: SendTapPoint,
    pub follow_main_pan: bool,
    pub send_level_db: f64,
    pub send_pan: f64,
    pub muted: bool,
    pub compensation_mode: SendGainCompensationMode,
    pub phase_invert: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripState {
    pub channel_id: u32,
    pub main_fader_db: f64,
    pub main_pan: f64,
    pub main_muted: bool,
    pub pan_law: PanLaw,
    pub mute_overrides_pre_fader: bool,
    pub sends: BTreeMap<u8, SendRoutingSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedSendGains {
    pub left_gain: f64,
    pub right_gain: f64,
    pub compensation_db: f64,
    pub effective_pan: f64,
    pub effective_level_db: f64,
    pub silenced_by_mute: bool,
    pub tap_point: SendTapPoint,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwitchTransitionPlan {
    pub from_tap: SendTapPoint,
    pub to_tap: SendTapPoint,
    pub from_follow_main_pan: bool,
    pub to_follow_main_pan: bool,
    pub crossfade_ms: f64,
    pub trim_delta_db: f64,
    pub requires_level_match: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpecError {
    InvalidPanRange { field: &'static str, value: f64 },
    InvalidGainDb { field: &'static str, value: f64 },
    InvalidBusId,
    InvalidSlotIndex { slot: u8, max_slots: u8 },
    FollowPanRequiresPostFader,
    DuplicateBusAssignment { bus_id: u32, existing_slot: u8 },
    SendSlotNotFound { slot: u8 },
    InvalidCrossfadeMs { value: f64 },
    NonFiniteSampleInput,
    TooManySendSlots { count: usize, max_slots: u8 },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPanRange { field, value } => {
                write!(f, "声像参数 {field} 超出合法范围 [-1.0, 1.0]: {value}")
            }
            Self::InvalidGainDb { field, value } => {
                write!(
                    f,
                    "增益参数 {field} 超出合法范围 [-144.0, 24.0] dB: {value}"
                )
            }
            Self::InvalidBusId => write!(f, "辅助总线编号必须大于 0"),
            Self::InvalidSlotIndex { slot, max_slots } => {
                write!(
                    f,
                    "发送槽位编号 {slot} 超出上限 {}",
                    max_slots.saturating_sub(1)
                )
            }
            Self::FollowPanRequiresPostFader => {
                write!(f, "推子前发送模式禁止开启跟随主声像")
            }
            Self::DuplicateBusAssignment {
                bus_id,
                existing_slot,
            } => {
                write!(
                    f,
                    "辅助总线 {bus_id} 已绑定到槽位 {existing_slot}，禁止重复指派"
                )
            }
            Self::SendSlotNotFound { slot } => {
                write!(f, "未找到发送槽位 {slot}")
            }
            Self::InvalidCrossfadeMs { value } => {
                write!(f, "切换平滑淡变时长 {value} ms 非法，必须位于 [0.0, 250.0]")
            }
            Self::NonFiniteSampleInput => write!(f, "输入音频采样包含非有限数值"),
            Self::TooManySendSlots { count, max_slots } => {
                write!(f, "发送槽位数量 {count} 超过上限 {max_slots}")
            }
        }
    }
}

impl std::error::Error for SpecError {}

pub fn max_send_slots() -> u8 {
    MAX_SEND_SLOTS
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_GAIN_DB {
        return 0.0;
    }
    let clamped = db.min(MAX_GAIN_DB);
    10.0_f64.powf(clamped / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return MIN_GAIN_DB;
    }
    let db = 20.0 * linear.log10();
    db.clamp(MIN_GAIN_DB, MAX_GAIN_DB)
}

pub fn pan_law_center_attenuation_db(law: PanLaw) -> f64 {
    let (left, _) = compute_pan_gains(0.0, law);
    linear_to_db(left)
}

pub fn compute_pan_gains(pan: f64, law: PanLaw) -> (f64, f64) {
    let p = if pan.is_finite() {
        pan.clamp(MIN_PAN, MAX_PAN)
    } else {
        0.0
    };
    let angle = (p + 1.0) * FRAC_PI_4;
    let eq_left = angle.cos();
    let eq_right = angle.sin();
    let lin_left = 0.5 * (1.0 - p);
    let lin_right = 0.5 * (1.0 + p);
    match law {
        PanLaw::EqualPower3Db => (eq_left, eq_right),
        PanLaw::Linear6Db => (lin_left, lin_right),
        PanLaw::Intermediate4_5Db => ((eq_left * lin_left).sqrt(), (eq_right * lin_right).sqrt()),
    }
}

pub fn compute_compensation_db(
    law: PanLaw,
    mode: SendGainCompensationMode,
    effective_pan: f64,
) -> f64 {
    match mode {
        SendGainCompensationMode::None => 0.0,
        SendGainCompensationMode::MatchUnityPanLaw => -pan_law_center_attenuation_db(law),
        SendGainCompensationMode::NormalizeWetEnergy => {
            let (left, right) = compute_pan_gains(effective_pan, law);
            let energy = (left * left + right * right).sqrt();
            if energy <= EPSILON {
                0.0
            } else {
                -linear_to_db(energy)
            }
        }
    }
}

fn validate_pan(field: &'static str, value: f64) -> Result<(), SpecError> {
    if !value.is_finite() || !(MIN_PAN..=MAX_PAN).contains(&value) {
        return Err(SpecError::InvalidPanRange { field, value });
    }
    Ok(())
}

fn validate_gain_db(field: &'static str, value: f64) -> Result<(), SpecError> {
    if !value.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&value) {
        return Err(SpecError::InvalidGainDb { field, value });
    }
    Ok(())
}

pub fn validate_send_spec(spec: &SendRoutingSpec) -> Result<(), SpecError> {
    if spec.slot_index >= MAX_SEND_SLOTS {
        return Err(SpecError::InvalidSlotIndex {
            slot: spec.slot_index,
            max_slots: MAX_SEND_SLOTS,
        });
    }
    if spec.bus_id == 0 {
        return Err(SpecError::InvalidBusId);
    }
    if spec.tap_point == SendTapPoint::PreFader && spec.follow_main_pan {
        return Err(SpecError::FollowPanRequiresPostFader);
    }
    validate_gain_db("send_level_db", spec.send_level_db)?;
    validate_pan("send_pan", spec.send_pan)?;
    Ok(())
}

pub fn validate_channel_strip(strip: &ChannelStripState) -> Result<(), SpecError> {
    validate_gain_db("main_fader_db", strip.main_fader_db)?;
    validate_pan("main_pan", strip.main_pan)?;
    if strip.sends.len() > usize::from(MAX_SEND_SLOTS) {
        return Err(SpecError::TooManySendSlots {
            count: strip.sends.len(),
            max_slots: MAX_SEND_SLOTS,
        });
    }
    let mut seen_buses: BTreeMap<u32, u8> = BTreeMap::new();
    for (&slot_key, spec) in &strip.sends {
        if slot_key != spec.slot_index {
            return Err(SpecError::InvalidSlotIndex {
                slot: spec.slot_index,
                max_slots: MAX_SEND_SLOTS,
            });
        }
        validate_send_spec(spec)?;
        if let Some(&existing_slot) = seen_buses.get(&spec.bus_id) {
            return Err(SpecError::DuplicateBusAssignment {
                bus_id: spec.bus_id,
                existing_slot,
            });
        }
        seen_buses.insert(spec.bus_id, spec.slot_index);
    }
    Ok(())
}

pub fn resolve_send_gains(
    strip: &ChannelStripState,
    spec: &SendRoutingSpec,
) -> Result<ResolvedSendGains, SpecError> {
    validate_gain_db("main_fader_db", strip.main_fader_db)?;
    validate_pan("main_pan", strip.main_pan)?;
    validate_send_spec(spec)?;

    let effective_pan = match spec.tap_point {
        SendTapPoint::PostPan => strip.main_pan,
        SendTapPoint::PostFader if spec.follow_main_pan => strip.main_pan,
        SendTapPoint::PreFader | SendTapPoint::PostFader => spec.send_pan,
    };

    let compensation_db =
        compute_compensation_db(strip.pan_law, spec.compensation_mode, effective_pan);

    let fader_contribution_db = match spec.tap_point {
        SendTapPoint::PreFader => 0.0,
        SendTapPoint::PostFader | SendTapPoint::PostPan => strip.main_fader_db,
    };

    let raw_effective_db = spec.send_level_db + fader_contribution_db + compensation_db;
    let effective_level_db = raw_effective_db.clamp(MIN_GAIN_DB, MAX_GAIN_DB);

    let silenced_by_mute = spec.muted
        || (strip.main_muted
            && (spec.tap_point != SendTapPoint::PreFader || strip.mute_overrides_pre_fader));

    if silenced_by_mute {
        return Ok(ResolvedSendGains {
            left_gain: 0.0,
            right_gain: 0.0,
            compensation_db,
            effective_pan,
            effective_level_db: MIN_GAIN_DB,
            silenced_by_mute: true,
            tap_point: spec.tap_point,
        });
    }

    let level_linear = db_to_linear(effective_level_db);
    let (pan_left, pan_right) = compute_pan_gains(effective_pan, strip.pan_law);
    let polarity = if spec.phase_invert { -1.0 } else { 1.0 };

    Ok(ResolvedSendGains {
        left_gain: level_linear * pan_left * polarity,
        right_gain: level_linear * pan_right * polarity,
        compensation_db,
        effective_pan,
        effective_level_db,
        silenced_by_mute: false,
        tap_point: spec.tap_point,
    })
}

pub fn resolve_all_sends(
    strip: &ChannelStripState,
) -> Result<BTreeMap<u8, ResolvedSendGains>, SpecError> {
    validate_channel_strip(strip)?;
    let mut resolved = BTreeMap::new();
    for (&slot, spec) in &strip.sends {
        resolved.insert(slot, resolve_send_gains(strip, spec)?);
    }
    Ok(resolved)
}

pub fn collect_active_buses(strip: &ChannelStripState) -> BTreeSet<u32> {
    let mut buses = BTreeSet::new();
    for spec in strip.sends.values() {
        if !spec.muted && spec.bus_id > 0 {
            buses.insert(spec.bus_id);
        }
    }
    buses
}

pub fn plan_tap_switch(
    strip: &ChannelStripState,
    current: &SendRoutingSpec,
    target_tap: SendTapPoint,
    target_follow_main_pan: bool,
    crossfade_ms: f64,
) -> Result<SwitchTransitionPlan, SpecError> {
    if !crossfade_ms.is_finite() || !(0.0..=MAX_CROSSFADE_MS).contains(&crossfade_ms) {
        return Err(SpecError::InvalidCrossfadeMs {
            value: crossfade_ms,
        });
    }
    let before = resolve_send_gains(strip, current)?;
    let mut candidate = current.clone();
    candidate.tap_point = target_tap;
    candidate.follow_main_pan = target_follow_main_pan;
    let after = resolve_send_gains(strip, &candidate)?;

    let trim_delta_db = if before.silenced_by_mute || after.silenced_by_mute {
        0.0
    } else {
        before.effective_level_db - after.effective_level_db
    };
    let requires_level_match = trim_delta_db.abs() > 0.01;

    Ok(SwitchTransitionPlan {
        from_tap: current.tap_point,
        to_tap: target_tap,
        from_follow_main_pan: current.follow_main_pan,
        to_follow_main_pan: target_follow_main_pan,
        crossfade_ms,
        trim_delta_db,
        requires_level_match,
    })
}

pub fn apply_tap_switch(
    strip: &mut ChannelStripState,
    slot_index: u8,
    target_tap: SendTapPoint,
    target_follow_main_pan: bool,
    crossfade_ms: f64,
) -> Result<SwitchTransitionPlan, SpecError> {
    let current = strip
        .sends
        .get(&slot_index)
        .ok_or(SpecError::SendSlotNotFound { slot: slot_index })?
        .clone();
    let plan = plan_tap_switch(
        strip,
        &current,
        target_tap,
        target_follow_main_pan,
        crossfade_ms,
    )?;
    if let Some(entry) = strip.sends.get_mut(&slot_index) {
        entry.tap_point = target_tap;
        entry.follow_main_pan = target_follow_main_pan;
    }
    Ok(plan)
}

pub fn process_stereo_send_frame(
    gains: &ResolvedSendGains,
    input_left: f64,
    input_right: f64,
) -> Result<(f64, f64), SpecError> {
    if !input_left.is_finite() || !input_right.is_finite() {
        return Err(SpecError::NonFiniteSampleInput);
    }
    Ok((input_left * gains.left_gain, input_right * gains.right_gain))
}

#[cfg(test)]
mod tests;
