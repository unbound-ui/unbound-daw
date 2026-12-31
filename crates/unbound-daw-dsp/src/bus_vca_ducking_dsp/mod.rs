use core::fmt;

pub const MAX_CHANNELS: usize = 32;
pub const MAX_VCA_GROUPS: usize = 8;
pub const MAX_LOOKAHEAD_SAMPLES: usize = 1024;
pub const MAX_RMS_WINDOW_SAMPLES: usize = 1024;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_DB: f32 = -120.0;
pub const MAX_GAIN_DB: f32 = 24.0;
pub const DENORMAL_FLOOR: f32 = 1.0e-30;
pub const MIN_LINEAR_GAIN: f32 = 1.0e-6;
pub const GR_EPSILON_DB: f32 = 1.0e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusVcaDuckingError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidChannelIndex,
    InvalidVcaGroupIndex,
    InvalidGainDb,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidTimeMs,
    InvalidMaxReductionDb,
    InvalidLookaheadSamples,
    InvalidWindowSamples,
    InvalidBufferLength,
    InvalidMix,
}

impl fmt::Display for BusVcaDuckingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 8000 至 384000 Hz 范围内",
            Self::InvalidChannelCount => "通道数量超出允许范围（1 至 32）",
            Self::InvalidChannelIndex => "通道索引越界",
            Self::InvalidVcaGroupIndex => "VCA 编组索引越界",
            Self::InvalidGainDb => "增益分贝值必须为有限数值",
            Self::InvalidThresholdDb => "侧链阈值分贝值必须为有限数值",
            Self::InvalidRatio => "压缩比必须为不小于 1.0 的有限数值",
            Self::InvalidKneeDb => "软拐点宽度必须为不小于 0.0 的有限数值",
            Self::InvalidTimeMs => "时间参数（毫秒）必须为非负有限数值",
            Self::InvalidMaxReductionDb => "最大压限量分贝值必须为非负有限数值",
            Self::InvalidLookaheadSamples => "前瞻采样点数超出定长缓冲区上限（1024）",
            Self::InvalidWindowSamples => "均方根检波窗口采样点数超出有效范围（1 至 1024）",
            Self::InvalidBufferLength => "音频缓冲区长度为空或各通道长度不一致",
            Self::InvalidMix => "干湿混合比例必须在 0.0 至 1.0 之间",
        };
        f.write_str(message)
    }
}

impl core::error::Error for BusVcaDuckingError {}

#[inline]
pub fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x.is_subnormal() || x.abs() < DENORMAL_FLOOR {
        return 0.0;
    }
    x
}

#[inline]
pub fn sanitize_gain_linear(gain: f32, max_linear: f32) -> f32 {
    let upper = if max_linear.is_finite() && max_linear > 0.0 {
        max_linear
    } else {
        1.0
    };
    if !gain.is_finite() {
        return 1.0;
    }
    if gain <= 0.0 || gain.is_subnormal() || gain < DENORMAL_FLOOR {
        return 0.0;
    }
    gain.min(upper)
}

#[inline]
pub fn sanitize_db(db: f32, fallback: f32) -> f32 {
    if !db.is_finite() {
        return fallback.clamp(MIN_DB, MAX_GAIN_DB);
    }
    db.clamp(MIN_DB, MAX_GAIN_DB)
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= MIN_DB {
        return 0.0;
    }
    let clamped = db.clamp(MIN_DB, MAX_GAIN_DB);
    let value = 10.0_f32.powf(clamped * 0.05);
    if !value.is_finite() || value.is_subnormal() || value < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    let mag = sanitize_sample(linear).abs();
    if mag <= MIN_LINEAR_GAIN {
        return MIN_DB;
    }
    let db = 20.0 * mag.log10();
    if !db.is_finite() {
        MIN_DB
    } else {
        db.clamp(MIN_DB, MAX_GAIN_DB)
    }
}

#[inline]
fn smoothing_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if !time_ms.is_finite()
        || time_ms <= 0.0
        || !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
    {
        return 0.0;
    }
    let samples = time_ms * 0.001 * sample_rate_hz;
    if !samples.is_finite() || samples <= 0.0 {
        return 0.0;
    }
    let c = (-1.0 / samples).exp();
    if !c.is_finite() || c.is_subnormal() || c < DENORMAL_FLOOR {
        0.0
    } else {
        c.clamp(0.0, 0.999_999_9)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SoloMutePriority {
    #[default]
    MuteOverridesSolo,
    SoloOverridesMute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteReason {
    Audible,
    ExplicitMute,
    VcaGroupMute,
    MutedByOtherSolo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VcaGroupState {
    pub fader_db: f32,
    pub trim_offset_db: f32,
    pub mute: bool,
    pub solo: bool,
    pub linked: bool,
}

impl Default for VcaGroupState {
    fn default() -> Self {
        Self {
            fader_db: 0.0,
            trim_offset_db: 0.0,
            mute: false,
            solo: false,
            linked: true,
        }
    }
}

impl VcaGroupState {
    #[inline]
    pub fn effective_db(&self) -> f32 {
        if !self.linked {
            return 0.0;
        }
        if self.fader_db <= MIN_DB {
            return MIN_DB;
        }
        sanitize_db(self.fader_db + self.trim_offset_db, 0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelStripState {
    pub fader_db: f32,
    pub relative_offset_db: f32,
    pub vca_group: Option<usize>,
    pub mute: bool,
    pub solo: bool,
    pub solo_safe: bool,
}

impl Default for ChannelStripState {
    fn default() -> Self {
        Self {
            fader_db: 0.0,
            relative_offset_db: 0.0,
            vca_group: None,
            mute: false,
            solo: false,
            solo_safe: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelControlSnapshot {
    pub channel: usize,
    pub audible: bool,
    pub muted_by_solo: bool,
    pub reason: MuteReason,
    pub effective_gain_db: f32,
    pub effective_gain_linear: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct VcaGroupMatrix {
    channel_count: usize,
    priority: SoloMutePriority,
    groups: [VcaGroupState; MAX_VCA_GROUPS],
    channels: [ChannelStripState; MAX_CHANNELS],
    snapshots: [ChannelControlSnapshot; MAX_CHANNELS],
    any_solo_active: bool,
}

impl VcaGroupMatrix {
    pub fn new(channel_count: usize) -> Result<Self, BusVcaDuckingError> {
        if channel_count == 0 || channel_count > MAX_CHANNELS {
            return Err(BusVcaDuckingError::InvalidChannelCount);
        }
        let mut matrix = Self {
            channel_count,
            priority: SoloMutePriority::default(),
            groups: [VcaGroupState::default(); MAX_VCA_GROUPS],
            channels: [ChannelStripState::default(); MAX_CHANNELS],
            snapshots: [ChannelControlSnapshot {
                channel: 0,
                audible: true,
                muted_by_solo: false,
                reason: MuteReason::Audible,
                effective_gain_db: 0.0,
                effective_gain_linear: 1.0,
            }; MAX_CHANNELS],
            any_solo_active: false,
        };
        let mut ch = 0;
        while ch < MAX_CHANNELS {
            matrix.snapshots[ch].channel = ch;
            ch += 1;
        }
        matrix.recompute();
        Ok(matrix)
    }

    #[inline]
    pub fn channel_count(&self) -> usize {
        self.channel_count
    }

    #[inline]
    pub fn priority(&self) -> SoloMutePriority {
        self.priority
    }

    pub fn set_priority(&mut self, priority: SoloMutePriority) {
        self.priority = priority;
        self.recompute();
    }

    #[inline]
    pub fn any_solo_active(&self) -> bool {
        self.any_solo_active
    }

    fn check_channel(&self, channel: usize) -> Result<(), BusVcaDuckingError> {
        if channel >= self.channel_count {
            Err(BusVcaDuckingError::InvalidChannelIndex)
        } else {
            Ok(())
        }
    }

    fn check_group(group: usize) -> Result<(), BusVcaDuckingError> {
        if group >= MAX_VCA_GROUPS {
            Err(BusVcaDuckingError::InvalidVcaGroupIndex)
        } else {
            Ok(())
        }
    }

    fn check_gain_db(db: f32) -> Result<f32, BusVcaDuckingError> {
        if !db.is_finite() {
            return Err(BusVcaDuckingError::InvalidGainDb);
        }
        Ok(db.clamp(MIN_DB, MAX_GAIN_DB))
    }

    pub fn set_vca_fader_db(&mut self, group: usize, db: f32) -> Result<(), BusVcaDuckingError> {
        Self::check_group(group)?;
        let clamped = Self::check_gain_db(db)?;
        self.groups[group].fader_db = clamped;
        self.recompute();
        Ok(())
    }

    pub fn apply_vca_delta_db(
        &mut self,
        group: usize,
        delta_db: f32,
    ) -> Result<(), BusVcaDuckingError> {
        Self::check_group(group)?;
        if !delta_db.is_finite() {
            return Err(BusVcaDuckingError::InvalidGainDb);
        }
        let next = (self.groups[group].fader_db + delta_db).clamp(MIN_DB, MAX_GAIN_DB);
        self.groups[group].fader_db = next;
        self.recompute();
        Ok(())
    }

    pub fn set_vca_trim_offset_db(
        &mut self,
        group: usize,
        offset_db: f32,
    ) -> Result<(), BusVcaDuckingError> {
        Self::check_group(group)?;
        let clamped = Self::check_gain_db(offset_db)?;
        self.groups[group].trim_offset_db = clamped;
        self.recompute();
        Ok(())
    }

    pub fn set_vca_linked(&mut self, group: usize, linked: bool) -> Result<(), BusVcaDuckingError> {
        Self::check_group(group)?;
        self.groups[group].linked = linked;
        self.recompute();
        Ok(())
    }

    pub fn set_vca_mute(&mut self, group: usize, mute: bool) -> Result<(), BusVcaDuckingError> {
        Self::check_group(group)?;
        self.groups[group].mute = mute;
        self.recompute();
        Ok(())
    }

    pub fn set_vca_solo(&mut self, group: usize, solo: bool) -> Result<(), BusVcaDuckingError> {
        Self::check_group(group)?;
        self.groups[group].solo = solo;
        self.recompute();
        Ok(())
    }

    pub fn vca_group(&self, group: usize) -> Result<VcaGroupState, BusVcaDuckingError> {
        Self::check_group(group)?;
        Ok(self.groups[group])
    }

    pub fn set_channel_fader_db(
        &mut self,
        channel: usize,
        db: f32,
    ) -> Result<(), BusVcaDuckingError> {
        self.check_channel(channel)?;
        let clamped = Self::check_gain_db(db)?;
        self.channels[channel].fader_db = clamped;
        self.recompute();
        Ok(())
    }

    pub fn set_channel_relative_offset_db(
        &mut self,
        channel: usize,
        offset_db: f32,
    ) -> Result<(), BusVcaDuckingError> {
        self.check_channel(channel)?;
        let clamped = Self::check_gain_db(offset_db)?;
        self.channels[channel].relative_offset_db = clamped;
        self.recompute();
        Ok(())
    }

    pub fn assign_channel_to_vca(
        &mut self,
        channel: usize,
        group: Option<usize>,
    ) -> Result<(), BusVcaDuckingError> {
        self.check_channel(channel)?;
        if let Some(g) = group {
            Self::check_group(g)?;
        }
        self.channels[channel].vca_group = group;
        self.channels[channel].relative_offset_db = 0.0;
        self.recompute();
        Ok(())
    }

    pub fn bind_channel_preserving_level(
        &mut self,
        channel: usize,
        group: usize,
    ) -> Result<(), BusVcaDuckingError> {
        self.check_channel(channel)?;
        Self::check_group(group)?;
        let ch = self.channels[channel];
        let vca_db = self.groups[group].effective_db();
        let current_level_db = if ch.fader_db <= MIN_DB {
            MIN_DB
        } else {
            sanitize_db(ch.fader_db + ch.relative_offset_db, 0.0)
        };
        let preserved_offset = if current_level_db <= MIN_DB || vca_db <= MIN_DB {
            0.0
        } else {
            sanitize_db(-vca_db, 0.0)
        };
        self.channels[channel].vca_group = Some(group);
        self.channels[channel].relative_offset_db = preserved_offset;
        self.recompute();
        Ok(())
    }

    pub fn coalesce_vca_to_channel(&mut self, channel: usize) -> Result<(), BusVcaDuckingError> {
        self.check_channel(channel)?;
        let ch = self.channels[channel];
        let combined_db = self.compute_channel_gain_db(ch);
        self.channels[channel].fader_db = combined_db;
        self.channels[channel].relative_offset_db = 0.0;
        self.channels[channel].vca_group = None;
        self.recompute();
        Ok(())
    }

    pub fn set_channel_mute(
        &mut self,
        channel: usize,
        mute: bool,
    ) -> Result<(), BusVcaDuckingError> {
        self.check_channel(channel)?;
        self.channels[channel].mute = mute;
        self.recompute();
        Ok(())
    }

    pub fn set_channel_solo(
        &mut self,
        channel: usize,
        solo: bool,
    ) -> Result<(), BusVcaDuckingError> {
        self.check_channel(channel)?;
        self.channels[channel].solo = solo;
        self.recompute();
        Ok(())
    }

    pub fn set_channel_solo_safe(
        &mut self,
        channel: usize,
        solo_safe: bool,
    ) -> Result<(), BusVcaDuckingError> {
        self.check_channel(channel)?;
        self.channels[channel].solo_safe = solo_safe;
        self.recompute();
        Ok(())
    }

    pub fn channel_state(&self, channel: usize) -> Result<ChannelStripState, BusVcaDuckingError> {
        self.check_channel(channel)?;
        Ok(self.channels[channel])
    }

    pub fn snapshot(&self, channel: usize) -> Result<ChannelControlSnapshot, BusVcaDuckingError> {
        self.check_channel(channel)?;
        Ok(self.snapshots[channel])
    }

    pub fn snapshots(&self) -> &[ChannelControlSnapshot] {
        &self.snapshots[..self.channel_count]
    }

    pub fn clear_all_solos(&mut self) {
        let mut ch = 0;
        while ch < self.channel_count {
            self.channels[ch].solo = false;
            ch += 1;
        }
        let mut g = 0;
        while g < MAX_VCA_GROUPS {
            self.groups[g].solo = false;
            g += 1;
        }
        self.recompute();
    }

    pub fn clear_all_mutes(&mut self) {
        let mut ch = 0;
        while ch < self.channel_count {
            self.channels[ch].mute = false;
            ch += 1;
        }
        let mut g = 0;
        while g < MAX_VCA_GROUPS {
            self.groups[g].mute = false;
            g += 1;
        }
        self.recompute();
    }

    #[inline]
    fn compute_channel_gain_db(&self, ch: ChannelStripState) -> f32 {
        if ch.fader_db <= MIN_DB {
            return MIN_DB;
        }
        let base_db = ch.fader_db + ch.relative_offset_db;
        match ch.vca_group {
            Some(g) => {
                let grp = self.groups[g];
                if !grp.linked {
                    return sanitize_db(base_db, 0.0);
                }
                if grp.fader_db <= MIN_DB {
                    return MIN_DB;
                }
                sanitize_db(base_db + grp.fader_db + grp.trim_offset_db, 0.0)
            }
            None => sanitize_db(base_db, 0.0),
        }
    }

    fn evaluate_reason(
        &self,
        ch: ChannelStripState,
        group_muted: bool,
        effective_solo: bool,
        any_solo: bool,
    ) -> (bool, bool, MuteReason) {
        let direct_muted = ch.mute || group_muted;
        let explicit_reason = if ch.mute {
            MuteReason::ExplicitMute
        } else {
            MuteReason::VcaGroupMute
        };
        match self.priority {
            SoloMutePriority::MuteOverridesSolo => {
                if direct_muted {
                    return (false, false, explicit_reason);
                }
                if any_solo && !effective_solo && !ch.solo_safe {
                    return (false, true, MuteReason::MutedByOtherSolo);
                }
                (true, false, MuteReason::Audible)
            }
            SoloMutePriority::SoloOverridesMute => {
                if effective_solo {
                    return (true, false, MuteReason::Audible);
                }
                if direct_muted {
                    return (false, false, explicit_reason);
                }
                if any_solo && !ch.solo_safe {
                    return (false, true, MuteReason::MutedByOtherSolo);
                }
                (true, false, MuteReason::Audible)
            }
        }
    }

    pub fn recompute(&mut self) {
        let mut any_solo = false;
        let mut i = 0;
        while i < self.channel_count {
            let ch = self.channels[i];
            let group_solo = match ch.vca_group {
                Some(g) => self.groups[g].solo,
                None => false,
            };
            if ch.solo || group_solo {
                any_solo = true;
                break;
            }
            i += 1;
        }
        self.any_solo_active = any_solo;

        let mut ch_idx = 0;
        while ch_idx < self.channel_count {
            let ch = self.channels[ch_idx];
            let (group_muted, group_solo) = match ch.vca_group {
                Some(g) => (self.groups[g].mute, self.groups[g].solo),
                None => (false, false),
            };
            let effective_solo = ch.solo || group_solo;
            let (audible, muted_by_solo, reason) =
                self.evaluate_reason(ch, group_muted, effective_solo, any_solo);
            let gain_db = if audible {
                self.compute_channel_gain_db(ch)
            } else {
                MIN_DB
            };
            let gain_linear = if audible { db_to_linear(gain_db) } else { 0.0 };
            self.snapshots[ch_idx] = ChannelControlSnapshot {
                channel: ch_idx,
                audible,
                muted_by_solo,
                reason,
                effective_gain_db: gain_db,
                effective_gain_linear: gain_linear,
            };
            ch_idx += 1;
        }
    }

    pub fn apply_channel_stereo(
        &self,
        channel: usize,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<ChannelControlSnapshot, BusVcaDuckingError> {
        self.check_channel(channel)?;
        if left.is_empty() || left.len() != right.len() {
            return Err(BusVcaDuckingError::InvalidBufferLength);
        }
        let snap = self.snapshots[channel];
        let g = snap.effective_gain_linear;
        let mut i = 0;
        while i < left.len() {
            left[i] = sanitize_sample(sanitize_sample(left[i]) * g);
            right[i] = sanitize_sample(sanitize_sample(right[i]) * g);
            i += 1;
        }
        Ok(snap)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DetectorMode {
    Peak,
    #[default]
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuckingConfig {
    pub sample_rate_hz: f32,
    pub detector_mode: DetectorMode,
    pub threshold_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub max_reduction_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub hold_ms: f32,
    pub lookahead_samples: usize,
    pub rms_window_samples: usize,
    pub mix: f32,
}

impl Default for DuckingConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            detector_mode: DetectorMode::Rms,
            threshold_db: -24.0,
            ratio: 4.0,
            knee_db: 6.0,
            max_reduction_db: 18.0,
            attack_ms: 5.0,
            release_ms: 120.0,
            hold_ms: 0.0,
            lookahead_samples: 64,
            rms_window_samples: 64,
            mix: 1.0,
        }
    }
}

impl DuckingConfig {
    pub fn validate(&self) -> Result<(), BusVcaDuckingError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BusVcaDuckingError::InvalidSampleRate);
        }
        if !self.threshold_db.is_finite() {
            return Err(BusVcaDuckingError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < 1.0 {
            return Err(BusVcaDuckingError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < 0.0 {
            return Err(BusVcaDuckingError::InvalidKneeDb);
        }
        if !self.max_reduction_db.is_finite() || self.max_reduction_db < 0.0 {
            return Err(BusVcaDuckingError::InvalidMaxReductionDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < 0.0
            || !self.release_ms.is_finite()
            || self.release_ms < 0.0
            || !self.hold_ms.is_finite()
            || self.hold_ms < 0.0
        {
            return Err(BusVcaDuckingError::InvalidTimeMs);
        }
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(BusVcaDuckingError::InvalidLookaheadSamples);
        }
        if self.rms_window_samples == 0 || self.rms_window_samples > MAX_RMS_WINDOW_SAMPLES {
            return Err(BusVcaDuckingError::InvalidWindowSamples);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BusVcaDuckingError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuckingTelemetry {
    pub detector_db: f32,
    pub gain_reduction_db: f32,
    pub gain_linear: f32,
    pub max_gain_reduction_db: f32,
    pub latency_samples: usize,
}

#[inline]
pub fn compute_gain_reduction_db(
    detector_db: f32,
    threshold_db: f32,
    ratio: f32,
    knee_db: f32,
    max_reduction_db: f32,
) -> f32 {
    if !detector_db.is_finite()
        || !threshold_db.is_finite()
        || !ratio.is_finite()
        || ratio <= 1.0
        || !max_reduction_db.is_finite()
        || max_reduction_db <= 0.0
    {
        return 0.0;
    }
    let knee = if knee_db.is_finite() && knee_db > 0.0 {
        knee_db
    } else {
        0.0
    };
    let slope = 1.0 - (1.0 / ratio);
    let raw_gr = if knee <= 0.0 {
        let over = detector_db - threshold_db;
        if over > 0.0 { over * slope } else { 0.0 }
    } else {
        let half = 0.5 * knee;
        let diff = detector_db - threshold_db;
        if diff <= -half {
            0.0
        } else if diff >= half {
            diff * slope
        } else {
            let x = diff + half;
            slope * (x * x) / (2.0 * knee)
        }
    };
    if !raw_gr.is_finite() || raw_gr.is_subnormal() || raw_gr < GR_EPSILON_DB {
        0.0
    } else {
        raw_gr.min(max_reduction_db)
    }
}

#[derive(Debug, Clone)]
pub struct SidechainDucker {
    config: DuckingConfig,
    attack_coeff: f32,
    release_coeff: f32,
    hold_samples: usize,
    hold_remaining: usize,
    env_gr_db: f32,
    delay_left: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_right: [f32; MAX_LOOKAHEAD_SAMPLES],
    delay_write: usize,
    rms_ring: [f32; MAX_RMS_WINDOW_SAMPLES],
    rms_write: usize,
    rms_sum_sq: f64,
    last_detector_db: f32,
    last_gr_db: f32,
    last_gain_linear: f32,
    max_gr_db: f32,
}

impl SidechainDucker {
    pub fn new(config: DuckingConfig) -> Result<Self, BusVcaDuckingError> {
        config.validate()?;
        let attack_coeff = smoothing_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = smoothing_coeff(config.release_ms, config.sample_rate_hz);
        let hold_f = (config.hold_ms * 0.001 * config.sample_rate_hz).round();
        let hold_samples = if hold_f.is_finite() && hold_f > 0.0 {
            hold_f as usize
        } else {
            0
        };
        Ok(Self {
            config,
            attack_coeff,
            release_coeff,
            hold_samples,
            hold_remaining: 0,
            env_gr_db: 0.0,
            delay_left: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_right: [0.0; MAX_LOOKAHEAD_SAMPLES],
            delay_write: 0,
            rms_ring: [0.0; MAX_RMS_WINDOW_SAMPLES],
            rms_write: 0,
            rms_sum_sq: 0.0,
            last_detector_db: MIN_DB,
            last_gr_db: 0.0,
            last_gain_linear: 1.0,
            max_gr_db: 0.0,
        })
    }

    pub fn update_config(&mut self, config: DuckingConfig) -> Result<(), BusVcaDuckingError> {
        config.validate()?;
        let lookahead_changed = config.lookahead_samples != self.config.lookahead_samples;
        let window_changed = config.rms_window_samples != self.config.rms_window_samples;
        self.config = config;
        self.attack_coeff = smoothing_coeff(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = smoothing_coeff(config.release_ms, config.sample_rate_hz);
        let hold_f = (config.hold_ms * 0.001 * config.sample_rate_hz).round();
        self.hold_samples = if hold_f.is_finite() && hold_f > 0.0 {
            hold_f as usize
        } else {
            0
        };
        if lookahead_changed {
            self.delay_left = [0.0; MAX_LOOKAHEAD_SAMPLES];
            self.delay_right = [0.0; MAX_LOOKAHEAD_SAMPLES];
            self.delay_write = 0;
        }
        if window_changed {
            self.rms_ring = [0.0; MAX_RMS_WINDOW_SAMPLES];
            self.rms_write = 0;
            self.rms_sum_sq = 0.0;
        }
        Ok(())
    }

    #[inline]
    pub fn config(&self) -> DuckingConfig {
        self.config
    }

    #[inline]
    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    #[inline]
    pub fn telemetry(&self) -> DuckingTelemetry {
        DuckingTelemetry {
            detector_db: self.last_detector_db,
            gain_reduction_db: self.last_gr_db,
            gain_linear: self.last_gain_linear,
            max_gain_reduction_db: self.max_gr_db,
            latency_samples: self.config.lookahead_samples,
        }
    }

    pub fn reset(&mut self) {
        self.hold_remaining = 0;
        self.env_gr_db = 0.0;
        self.delay_left = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.delay_right = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.delay_write = 0;
        self.rms_ring = [0.0; MAX_RMS_WINDOW_SAMPLES];
        self.rms_write = 0;
        self.rms_sum_sq = 0.0;
        self.last_detector_db = MIN_DB;
        self.last_gr_db = 0.0;
        self.last_gain_linear = 1.0;
        self.max_gr_db = 0.0;
    }

    pub fn reset_max_reduction(&mut self) {
        self.max_gr_db = self.last_gr_db;
    }

    #[inline]
    fn detect_level(&mut self, sidechain_sample: f32) -> f32 {
        let sc = sanitize_sample(sidechain_sample);
        match self.config.detector_mode {
            DetectorMode::Peak => sc.abs(),
            DetectorMode::Rms => {
                let win = self.config.rms_window_samples;
                let sq = (sc as f64) * (sc as f64);
                let prev = self.rms_ring[self.rms_write] as f64;
                self.rms_ring[self.rms_write] = if sq.is_finite() { sq as f32 } else { 0.0 };
                let next_write = self.rms_write + 1;
                if next_write >= win {
                    self.rms_write = 0;
                    let mut exact_sum = 0.0_f64;
                    let mut k = 0;
                    while k < win {
                        let v = self.rms_ring[k] as f64;
                        if v.is_finite() && v > 0.0 {
                            exact_sum += v;
                        }
                        k += 1;
                    }
                    self.rms_sum_sq = exact_sum;
                } else {
                    self.rms_write = next_write;
                    let updated = self.rms_sum_sq - prev + sq;
                    self.rms_sum_sq = if updated.is_finite() && updated > 0.0 {
                        updated
                    } else {
                        0.0
                    };
                }
                let mean_sq = self.rms_sum_sq / (win as f64);
                if mean_sq.is_finite() && mean_sq > 0.0 {
                    sanitize_sample(mean_sq.sqrt() as f32)
                } else {
                    0.0
                }
            }
        }
    }

    #[inline]
    pub fn process_sample(&mut self, left: f32, right: f32, sidechain: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let det_level = self.detect_level(sidechain);
        let det_db = linear_to_db(det_level);
        let target_gr_db = compute_gain_reduction_db(
            det_db,
            self.config.threshold_db,
            self.config.ratio,
            self.config.knee_db,
            self.config.max_reduction_db,
        );

        let next_env = if target_gr_db > self.env_gr_db {
            self.hold_remaining = self.hold_samples;
            self.attack_coeff * self.env_gr_db + (1.0 - self.attack_coeff) * target_gr_db
        } else if self.hold_remaining > 0 {
            self.hold_remaining -= 1;
            self.env_gr_db
        } else {
            self.release_coeff * self.env_gr_db + (1.0 - self.release_coeff) * target_gr_db
        };

        self.env_gr_db =
            if !next_env.is_finite() || next_env.is_subnormal() || next_env < GR_EPSILON_DB {
                0.0
            } else {
                next_env.min(self.config.max_reduction_db)
            };

        let (delayed_l, delayed_r) = if self.config.lookahead_samples == 0 {
            (in_l, in_r)
        } else {
            let idx = self.delay_write;
            let out_l = sanitize_sample(self.delay_left[idx]);
            let out_r = sanitize_sample(self.delay_right[idx]);
            self.delay_left[idx] = in_l;
            self.delay_right[idx] = in_r;
            let next_idx = idx + 1;
            self.delay_write = if next_idx >= self.config.lookahead_samples {
                0
            } else {
                next_idx
            };
            (out_l, out_r)
        };

        let wet_gain = db_to_linear(-self.env_gr_db);
        let gain = sanitize_gain_linear(1.0 + self.config.mix * (wet_gain - 1.0), 1.0);

        self.last_detector_db = det_db;
        self.last_gr_db = self.env_gr_db;
        self.last_gain_linear = gain;
        if self.env_gr_db > self.max_gr_db {
            self.max_gr_db = self.env_gr_db;
        }

        (
            sanitize_sample(delayed_l * gain),
            sanitize_sample(delayed_r * gain),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sidechain: &[f32],
        mut gr_db_out: Option<&mut [f32]>,
    ) -> Result<(), BusVcaDuckingError> {
        let len = left.len();
        if len == 0 || right.len() != len || sidechain.len() != len {
            return Err(BusVcaDuckingError::InvalidBufferLength);
        }
        if let Some(ref gr_buf) = gr_db_out
            && gr_buf.len() != len
        {
            return Err(BusVcaDuckingError::InvalidBufferLength);
        }
        let mut i = 0;
        while i < len {
            let (out_l, out_r) = self.process_sample(left[i], right[i], sidechain[i]);
            left[i] = out_l;
            right[i] = out_r;
            if let Some(ref mut gr_buf) = gr_db_out {
                gr_buf[i] = self.last_gr_db;
            }
            i += 1;
        }
        Ok(())
    }

    pub fn process_mono_block(
        &mut self,
        audio: &mut [f32],
        sidechain: &[f32],
        mut gr_db_out: Option<&mut [f32]>,
    ) -> Result<(), BusVcaDuckingError> {
        let len = audio.len();
        if len == 0 || sidechain.len() != len {
            return Err(BusVcaDuckingError::InvalidBufferLength);
        }
        if let Some(ref gr_buf) = gr_db_out
            && gr_buf.len() != len
        {
            return Err(BusVcaDuckingError::InvalidBufferLength);
        }
        let mut i = 0;
        while i < len {
            let (out_l, _) = self.process_sample(audio[i], audio[i], sidechain[i]);
            audio[i] = out_l;
            if let Some(ref mut gr_buf) = gr_db_out {
                gr_buf[i] = self.last_gr_db;
            }
            i += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct BusVcaDuckingKernel {
    pub vca_matrix: VcaGroupMatrix,
    pub ducker: SidechainDucker,
}

impl BusVcaDuckingKernel {
    pub fn new(
        channel_count: usize,
        ducking_config: DuckingConfig,
    ) -> Result<Self, BusVcaDuckingError> {
        let vca_matrix = VcaGroupMatrix::new(channel_count)?;
        let ducker = SidechainDucker::new(ducking_config)?;
        Ok(Self { vca_matrix, ducker })
    }

    pub fn apply_channel_gain_block(
        &self,
        channel: usize,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<ChannelControlSnapshot, BusVcaDuckingError> {
        self.vca_matrix.apply_channel_stereo(channel, left, right)
    }

    pub fn process_ducked_bus_block(
        &mut self,
        bus_left: &mut [f32],
        bus_right: &mut [f32],
        sidechain: &[f32],
        gr_db_out: Option<&mut [f32]>,
    ) -> Result<DuckingTelemetry, BusVcaDuckingError> {
        self.ducker
            .process_stereo_block(bus_left, bus_right, sidechain, gr_db_out)?;
        Ok(self.ducker.telemetry())
    }
}

#[cfg(test)]
mod tests;
