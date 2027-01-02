use core::f64::consts::FRAC_PI_4;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_GAIN_DB: f64 = -120.0;
const MAX_GAIN_DB: f64 = 12.0;
const MIN_PAN: f64 = -1.0;
const MAX_PAN: f64 = 1.0;
const MIN_DRY_WET: f64 = 0.0;
const MAX_DRY_WET: f64 = 1.0;
const MAX_CEILING_DB: f64 = 0.0;
const MIN_CEILING_DB: f64 = -36.0;
const MAX_DUCK_DB: f64 = 0.0;
const MIN_DUCK_DB: f64 = -60.0;
const MAX_CUE_BUSES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CueBusId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldbackTapPoint {
    PreFaderPreEq,
    PreFaderPostEq,
    PostFader,
    PostPan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaderFollowMode {
    Independent,
    FollowLevel,
    FollowPan,
    FollowLevelAndPan,
    FollowMute,
    FullFollow,
}

impl FaderFollowMode {
    pub fn follows_level(self) -> bool {
        matches!(
            self,
            Self::FollowLevel | Self::FollowLevelAndPan | Self::FullFollow
        )
    }

    pub fn follows_pan(self) -> bool {
        matches!(
            self,
            Self::FollowPan | Self::FollowLevelAndPan | Self::FullFollow
        )
    }

    pub fn follows_mute(self) -> bool {
        matches!(self, Self::FollowMute | Self::FullFollow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadphoneChannelMode {
    Stereo,
    MonoSum,
    LeftOnly,
    RightOnly,
    SwapStereo,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CueSendError {
    InvalidGainDb {
        field: &'static str,
        value: f64,
    },
    InvalidPan {
        value: f64,
    },
    InvalidDryWetMix {
        value: f64,
    },
    InvalidLimiterCeiling {
        value: f64,
    },
    InvalidTalkbackDuck {
        value: f64,
    },
    EmptyBusName,
    BusLimitExceeded {
        max_buses: usize,
    },
    BusNotFound {
        bus_id: CueBusId,
    },
    SendNotFound {
        bus_id: CueBusId,
        channel_id: ChannelId,
    },
    DuplicateBus {
        bus_id: CueBusId,
    },
}

impl fmt::Display for CueSendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGainDb { field, value } => {
                write!(
                    f,
                    "{field} 超出合法增益范围（{MIN_GAIN_DB} dB 至 {MAX_GAIN_DB} dB）或为非有限值：{value}"
                )
            }
            Self::InvalidPan { value } => {
                write!(
                    f,
                    "声像位置超出合法范围（{MIN_PAN} 至 {MAX_PAN}）或为非有限值：{value}"
                )
            }
            Self::InvalidDryWetMix { value } => {
                write!(
                    f,
                    "干湿比例超出合法范围（{MIN_DRY_WET} 至 {MAX_DRY_WET}）或为非有限值：{value}"
                )
            }
            Self::InvalidLimiterCeiling { value } => {
                write!(
                    f,
                    "耳机限幅器阈值超出合法范围（{MIN_CEILING_DB} dB 至 {MAX_CEILING_DB} dB）或为非有限值：{value}"
                )
            }
            Self::InvalidTalkbackDuck { value } => {
                write!(
                    f,
                    "对讲闪避衰减量超出合法范围（{MIN_DUCK_DB} dB 至 {MAX_DUCK_DB} dB）或为非有限值：{value}"
                )
            }
            Self::EmptyBusName => write!(f, "返听母线名称不能为空或仅包含空白字符"),
            Self::BusLimitExceeded { max_buses } => {
                write!(f, "耳机返听母线数量已达上限：{max_buses}")
            }
            Self::BusNotFound { bus_id } => {
                write!(f, "未找到指定的耳机返听母线：{}", bus_id.0)
            }
            Self::SendNotFound { bus_id, channel_id } => {
                write!(
                    f,
                    "未找到返听母线 {} 上通道 {} 的发送配置",
                    bus_id.0, channel_id.0
                )
            }
            Self::DuplicateBus { bus_id } => {
                write!(f, "耳机返听母线已存在，禁止重复注册：{}", bus_id.0)
            }
        }
    }
}

impl std::error::Error for CueSendError {}

#[derive(Debug, Clone, PartialEq)]
pub struct CueSendSpec {
    pub send_gain_db: f64,
    pub independent_pan: f64,
    pub dry_wet_mix: f64,
    pub tap_point: FoldbackTapPoint,
    pub follow_mode: FaderFollowMode,
    pub muted: bool,
    pub soloed: bool,
}

impl CueSendSpec {
    pub fn new(
        send_gain_db: f64,
        independent_pan: f64,
        dry_wet_mix: f64,
    ) -> Result<Self, CueSendError> {
        let spec = Self {
            send_gain_db,
            independent_pan,
            dry_wet_mix,
            tap_point: FoldbackTapPoint::PreFaderPostEq,
            follow_mode: FaderFollowMode::Independent,
            muted: false,
            soloed: false,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), CueSendError> {
        validate_gain_db("发送增益", self.send_gain_db)?;
        validate_pan(self.independent_pan)?;
        validate_dry_wet(self.dry_wet_mix)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MainChannelState {
    pub channel_id: ChannelId,
    pub fader_db: f64,
    pub pan: f64,
    pub muted: bool,
    pub soloed: bool,
    pub dry_sample_l: f64,
    pub dry_sample_r: f64,
    pub wet_sample_l: f64,
    pub wet_sample_r: f64,
}

impl MainChannelState {
    pub fn validate(&self) -> Result<(), CueSendError> {
        validate_gain_db("主推子电平", self.fader_db)?;
        validate_pan(self.pan)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueBusSpec {
    pub bus_id: CueBusId,
    pub name: String,
    pub master_gain_db: f64,
    pub limiter_ceiling_db: f64,
    pub output_mode: HeadphoneChannelMode,
    pub talkback_active: bool,
    pub talkback_duck_db: f64,
    pub muted: bool,
    pub mono_check: bool,
}

impl CueBusSpec {
    pub fn new(bus_id: CueBusId, name: String) -> Result<Self, CueSendError> {
        let spec = Self {
            bus_id,
            name,
            master_gain_db: 0.0,
            limiter_ceiling_db: -0.3,
            output_mode: HeadphoneChannelMode::Stereo,
            talkback_active: false,
            talkback_duck_db: -12.0,
            muted: false,
            mono_check: false,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), CueSendError> {
        if self.name.trim().is_empty() {
            return Err(CueSendError::EmptyBusName);
        }
        validate_gain_db("返听母线主增益", self.master_gain_db)?;
        validate_limiter_ceiling(self.limiter_ceiling_db)?;
        validate_talkback_duck(self.talkback_duck_db)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCueSend {
    pub effective_gain_db: f64,
    pub effective_linear_gain: f64,
    pub effective_pan: f64,
    pub effective_dry_wet: f64,
    pub left_gain: f64,
    pub right_gain: f64,
    pub is_audible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CueMixFrameOutput {
    pub bus_id: CueBusId,
    pub left: f64,
    pub right: f64,
    pub peak_linear: f64,
    pub limiter_engaged: bool,
    pub active_send_count: usize,
}

#[derive(Debug, Clone, Default)]
pub struct CueMixMatrix {
    buses: BTreeMap<CueBusId, CueBusSpec>,
    sends: BTreeMap<(CueBusId, ChannelId), CueSendSpec>,
    registered_channels: BTreeSet<ChannelId>,
}

impl CueMixMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_bus(&mut self, spec: CueBusSpec) -> Result<(), CueSendError> {
        spec.validate()?;
        if self.buses.contains_key(&spec.bus_id) {
            return Err(CueSendError::DuplicateBus {
                bus_id: spec.bus_id,
            });
        }
        if self.buses.len() >= MAX_CUE_BUSES {
            return Err(CueSendError::BusLimitExceeded {
                max_buses: MAX_CUE_BUSES,
            });
        }
        self.buses.insert(spec.bus_id, spec);
        Ok(())
    }

    pub fn remove_bus(&mut self, bus_id: CueBusId) -> Result<CueBusSpec, CueSendError> {
        let removed = self
            .buses
            .remove(&bus_id)
            .ok_or(CueSendError::BusNotFound { bus_id })?;
        self.sends.retain(|(bid, _), _| *bid != bus_id);
        Ok(removed)
    }

    pub fn bus(&self, bus_id: CueBusId) -> Option<&CueBusSpec> {
        self.buses.get(&bus_id)
    }

    pub fn bus_mut(&mut self, bus_id: CueBusId) -> Result<&mut CueBusSpec, CueSendError> {
        self.buses
            .get_mut(&bus_id)
            .ok_or(CueSendError::BusNotFound { bus_id })
    }

    pub fn bus_ids(&self) -> Vec<CueBusId> {
        self.buses.keys().copied().collect()
    }

    pub fn upsert_send(
        &mut self,
        bus_id: CueBusId,
        channel_id: ChannelId,
        spec: CueSendSpec,
    ) -> Result<(), CueSendError> {
        if !self.buses.contains_key(&bus_id) {
            return Err(CueSendError::BusNotFound { bus_id });
        }
        spec.validate()?;
        self.registered_channels.insert(channel_id);
        self.sends.insert((bus_id, channel_id), spec);
        Ok(())
    }

    pub fn remove_send(
        &mut self,
        bus_id: CueBusId,
        channel_id: ChannelId,
    ) -> Result<CueSendSpec, CueSendError> {
        self.sends
            .remove(&(bus_id, channel_id))
            .ok_or(CueSendError::SendNotFound { bus_id, channel_id })
    }

    pub fn send(&self, bus_id: CueBusId, channel_id: ChannelId) -> Option<&CueSendSpec> {
        self.sends.get(&(bus_id, channel_id))
    }

    pub fn sends_for_bus(&self, bus_id: CueBusId) -> BTreeMap<ChannelId, &CueSendSpec> {
        self.sends
            .iter()
            .filter_map(|((bid, cid), spec)| {
                if *bid == bus_id {
                    Some((*cid, spec))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn channel_ids(&self) -> BTreeSet<ChannelId> {
        self.registered_channels.clone()
    }

    pub fn reset_bus_sends(&mut self, bus_id: CueBusId) -> Result<(), CueSendError> {
        if !self.buses.contains_key(&bus_id) {
            return Err(CueSendError::BusNotFound { bus_id });
        }
        self.sends.retain(|(bid, _), _| *bid != bus_id);
        Ok(())
    }

    pub fn copy_main_to_cue(
        &mut self,
        bus_id: CueBusId,
        channels: &[MainChannelState],
        dry_wet_mix: f64,
        follow_mode: FaderFollowMode,
    ) -> Result<usize, CueSendError> {
        if !self.buses.contains_key(&bus_id) {
            return Err(CueSendError::BusNotFound { bus_id });
        }
        validate_dry_wet(dry_wet_mix)?;
        let mut count = 0usize;
        for ch in channels {
            ch.validate()?;
            let spec = CueSendSpec {
                send_gain_db: ch.fader_db,
                independent_pan: ch.pan,
                dry_wet_mix,
                tap_point: FoldbackTapPoint::PreFaderPostEq,
                follow_mode,
                muted: ch.muted,
                soloed: ch.soloed,
            };
            self.registered_channels.insert(ch.channel_id);
            self.sends.insert((bus_id, ch.channel_id), spec);
            count += 1;
        }
        Ok(count)
    }

    pub fn resolve_send(
        &self,
        bus_id: CueBusId,
        main_state: &MainChannelState,
        any_send_soloed: bool,
    ) -> Result<ResolvedCueSend, CueSendError> {
        let bus = self
            .buses
            .get(&bus_id)
            .ok_or(CueSendError::BusNotFound { bus_id })?;
        let send =
            self.sends
                .get(&(bus_id, main_state.channel_id))
                .ok_or(CueSendError::SendNotFound {
                    bus_id,
                    channel_id: main_state.channel_id,
                })?;
        send.validate()?;
        main_state.validate()?;
        resolve_cue_send(bus, send, main_state, any_send_soloed)
    }

    pub fn mix_bus_frame(
        &self,
        bus_id: CueBusId,
        channels: &[MainChannelState],
    ) -> Result<CueMixFrameOutput, CueSendError> {
        let bus = self
            .buses
            .get(&bus_id)
            .ok_or(CueSendError::BusNotFound { bus_id })?;
        bus.validate()?;

        let mut any_send_soloed = false;
        for ch in channels {
            if let Some(send) = self.sends.get(&(bus_id, ch.channel_id))
                && send.soloed
            {
                any_send_soloed = true;
                break;
            }
        }

        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let mut active_send_count = 0usize;

        for ch in channels {
            let Some(send) = self.sends.get(&(bus_id, ch.channel_id)) else {
                continue;
            };
            let resolved = resolve_cue_send(bus, send, ch, any_send_soloed)?;
            if !resolved.is_audible {
                continue;
            }
            let mixed_l =
                blend_dry_wet(ch.dry_sample_l, ch.wet_sample_l, resolved.effective_dry_wet)?;
            let mixed_r =
                blend_dry_wet(ch.dry_sample_r, ch.wet_sample_r, resolved.effective_dry_wet)?;
            sum_l += mixed_l * resolved.left_gain;
            sum_r += mixed_r * resolved.right_gain;
            active_send_count += 1;
        }

        let bus_gain = if bus.muted {
            0.0
        } else {
            let duck = if bus.talkback_active {
                db_to_linear(bus.talkback_duck_db)
            } else {
                1.0
            };
            db_to_linear(bus.master_gain_db) * duck
        };

        let mut out_l = sum_l * bus_gain;
        let mut out_r = sum_r * bus_gain;

        if bus.mono_check {
            let mono = (out_l + out_r) * 0.5;
            out_l = mono;
            out_r = mono;
        }

        let (mode_l, mode_r) = apply_output_mode(out_l, out_r, bus.output_mode);
        let ceiling_linear = db_to_linear(bus.limiter_ceiling_db);
        let (final_l, final_r, limiter_engaged) =
            apply_safety_limiter(mode_l, mode_r, ceiling_linear);
        let peak_linear = final_l.abs().max(final_r.abs());

        Ok(CueMixFrameOutput {
            bus_id,
            left: final_l,
            right: final_r,
            peak_linear,
            limiter_engaged,
            active_send_count,
        })
    }

    pub fn validate_all(&self) -> Result<(), CueSendError> {
        for bus in self.buses.values() {
            bus.validate()?;
        }
        for ((bus_id, _), send) in &self.sends {
            if !self.buses.contains_key(bus_id) {
                return Err(CueSendError::BusNotFound { bus_id: *bus_id });
            }
            send.validate()?;
        }
        Ok(())
    }
}

pub fn resolve_cue_send(
    bus: &CueBusSpec,
    send: &CueSendSpec,
    main_state: &MainChannelState,
    any_send_soloed: bool,
) -> Result<ResolvedCueSend, CueSendError> {
    bus.validate()?;
    send.validate()?;
    main_state.validate()?;

    let muted_by_send = send.muted;
    let muted_by_solo = any_send_soloed && !send.soloed;
    let muted_by_follow = send.follow_mode.follows_mute() && main_state.muted;
    let tap_follows_fader = matches!(
        send.tap_point,
        FoldbackTapPoint::PostFader | FoldbackTapPoint::PostPan
    );
    let tap_follows_pan = matches!(send.tap_point, FoldbackTapPoint::PostPan);

    let effective_gain_db = if send.follow_mode.follows_level() || tap_follows_fader {
        (send.send_gain_db + main_state.fader_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
    } else {
        send.send_gain_db
    };

    let effective_pan = if send.follow_mode.follows_pan() || tap_follows_pan {
        main_state.pan
    } else {
        send.independent_pan
    };

    let is_audible = !(bus.muted || muted_by_send || muted_by_solo || muted_by_follow)
        && effective_gain_db > MIN_GAIN_DB;

    let effective_linear_gain = if is_audible {
        db_to_linear(effective_gain_db)
    } else {
        0.0
    };

    let (pan_l, pan_r) = equal_power_pan_gains(effective_pan)?;

    Ok(ResolvedCueSend {
        effective_gain_db,
        effective_linear_gain,
        effective_pan,
        effective_dry_wet: send.dry_wet_mix,
        left_gain: effective_linear_gain * pan_l,
        right_gain: effective_linear_gain * pan_r,
        is_audible,
    })
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= MIN_GAIN_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn equal_power_pan_gains(pan: f64) -> Result<(f64, f64), CueSendError> {
    validate_pan(pan)?;
    let angle = (pan + 1.0) * FRAC_PI_4;
    Ok((angle.cos(), angle.sin()))
}

pub fn blend_dry_wet(dry: f64, wet: f64, mix: f64) -> Result<f64, CueSendError> {
    validate_dry_wet(mix)?;
    Ok(dry * (1.0 - mix) + wet * mix)
}

pub fn apply_output_mode(left: f64, right: f64, mode: HeadphoneChannelMode) -> (f64, f64) {
    match mode {
        HeadphoneChannelMode::Stereo => (left, right),
        HeadphoneChannelMode::MonoSum => {
            let mono = (left + right) * 0.5;
            (mono, mono)
        }
        HeadphoneChannelMode::LeftOnly => (left, left),
        HeadphoneChannelMode::RightOnly => (right, right),
        HeadphoneChannelMode::SwapStereo => (right, left),
    }
}

pub fn apply_safety_limiter(left: f64, right: f64, ceiling_linear: f64) -> (f64, f64, bool) {
    let peak = left.abs().max(right.abs());
    if ceiling_linear <= 0.0 || peak <= ceiling_linear {
        (left, right, false)
    } else {
        let ratio = ceiling_linear / peak;
        (left * ratio, right * ratio, true)
    }
}

fn validate_gain_db(field: &'static str, value: f64) -> Result<(), CueSendError> {
    if !value.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&value) {
        return Err(CueSendError::InvalidGainDb { field, value });
    }
    Ok(())
}

fn validate_pan(value: f64) -> Result<(), CueSendError> {
    if !value.is_finite() || !(MIN_PAN..=MAX_PAN).contains(&value) {
        return Err(CueSendError::InvalidPan { value });
    }
    Ok(())
}

fn validate_dry_wet(value: f64) -> Result<(), CueSendError> {
    if !value.is_finite() || !(MIN_DRY_WET..=MAX_DRY_WET).contains(&value) {
        return Err(CueSendError::InvalidDryWetMix { value });
    }
    Ok(())
}

fn validate_limiter_ceiling(value: f64) -> Result<(), CueSendError> {
    if !value.is_finite() || !(MIN_CEILING_DB..=MAX_CEILING_DB).contains(&value) {
        return Err(CueSendError::InvalidLimiterCeiling { value });
    }
    Ok(())
}

fn validate_talkback_duck(value: f64) -> Result<(), CueSendError> {
    if !value.is_finite() || !(MIN_DUCK_DB..=MAX_DUCK_DB).contains(&value) {
        return Err(CueSendError::InvalidTalkbackDuck { value });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
