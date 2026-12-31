#[cfg(test)]
mod tests;

pub const MPE_BEND_MIN: u16 = 0;
pub const MPE_BEND_CENTER: u16 = 8192;
pub const MPE_BEND_MAX: u16 = 16383;
pub const MAX_MPE_CHANNELS: usize = 16;
pub const DEFAULT_SCALE_MASK: u16 = 0x0FFF;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const MIN_LPF_CUTOFF_HZ: f32 = 0.5;
pub const MAX_LPF_CUTOFF_HZ: f32 = 1_000.0;
pub const MAX_SNAP_TRANSITION_MS: f32 = 500.0;
pub const FNV1A_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME_64: u64 = 0x0100_0000_01b3;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MpeBendRange {
    Semitones2,
    Semitones12,
    Semitones24,
    Semitones48,
}

impl MpeBendRange {
    pub const fn as_semitones(self) -> f32 {
        match self {
            Self::Semitones2 => 2.0,
            Self::Semitones12 => 12.0,
            Self::Semitones24 => 24.0,
            Self::Semitones48 => 48.0,
        }
    }

    pub const fn from_semitones(semitones: u8) -> Result<Self, MpePitchBendQuantizeError> {
        match semitones {
            2 => Ok(Self::Semitones2),
            12 => Ok(Self::Semitones12),
            24 => Ok(Self::Semitones24),
            48 => Ok(Self::Semitones48),
            _ => Err(MpePitchBendQuantizeError::InvalidBendRange { semitones }),
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum MpePitchBendQuantizeError {
    InvalidSampleRate { sample_rate_hz: f32 },
    InvalidBendRange { semitones: u8 },
    InvalidBendValue { raw_value: u16 },
    InvalidScaleMask { mask: u16 },
    InvalidSnapStrength { strength: f32 },
    InvalidSnapTransitionMs { transition_ms: f32 },
    InvalidGlideCutoffHz { cutoff_hz: f32 },
    InvalidChannelIndex { channel: u8 },
    InvalidRootPitchClass { root_pc: u8 },
    InvalidBaseNote { note: u8 },
    InvalidBufferLength { input_len: usize, output_len: usize },
}

impl core::fmt::Display for MpePitchBendQuantizeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match *self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "无效采样率 {sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidBendRange { semitones } => {
                write!(
                    f,
                    "无效的 MPE 弯音范围 ±{semitones} 半音，仅支持 ±2、±12、±24 或 ±48 半音"
                )
            }
            Self::InvalidBendValue { raw_value } => {
                write!(
                    f,
                    "无效的 14 位弯音原始值 {raw_value}，允许范围为 {MPE_BEND_MIN}..={MPE_BEND_MAX}"
                )
            }
            Self::InvalidScaleMask { mask } => {
                write!(
                    f,
                    "无效的 12 位音阶掩码 {mask:#06x}，启用音阶吸附时掩码不可为空且不得超出 0x0FFF"
                )
            }
            Self::InvalidSnapStrength { strength } => {
                write!(f, "无效的音阶吸附强度 {strength}，允许范围为 0.0..=1.0")
            }
            Self::InvalidSnapTransitionMs { transition_ms } => {
                write!(
                    f,
                    "无效的吸附过渡时间 {transition_ms} ms，允许范围为 0.0..={MAX_SNAP_TRANSITION_MS} ms"
                )
            }
            Self::InvalidGlideCutoffHz { cutoff_hz } => {
                write!(
                    f,
                    "无效的滑音低通截止频率 {cutoff_hz} Hz，允许范围为 {MIN_LPF_CUTOFF_HZ}..={MAX_LPF_CUTOFF_HZ} Hz"
                )
            }
            Self::InvalidChannelIndex { channel } => {
                write!(f, "无效的 MPE 通道索引 {channel}，允许范围为 0..=15")
            }
            Self::InvalidRootPitchClass { root_pc } => {
                write!(f, "无效的根音音级 {root_pc}，允许范围为 0..=11")
            }
            Self::InvalidBaseNote { note } => {
                write!(f, "无效的基准 MIDI 音符 {note}，允许范围为 0..=127")
            }
            Self::InvalidBufferLength {
                input_len,
                output_len,
            } => {
                write!(
                    f,
                    "输入与输出缓冲区长度不匹配：输入 {input_len}，输出 {output_len}"
                )
            }
        }
    }
}

impl core::error::Error for MpePitchBendQuantizeError {}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MpePitchBendQuantizeConfig {
    pub sample_rate_hz: f32,
    pub bend_range: MpeBendRange,
    pub scale_mask: u16,
    pub scale_quantize_enabled: bool,
    pub snap_strength: f32,
    pub snap_transition_ms: f32,
    pub glide_lpf_cutoff_hz: f32,
    pub glide_lpf_enabled: bool,
    pub root_pc: u8,
    pub base_midi_note: u8,
}

impl Default for MpePitchBendQuantizeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bend_range: MpeBendRange::Semitones48,
            scale_mask: DEFAULT_SCALE_MASK,
            scale_quantize_enabled: false,
            snap_strength: 1.0,
            snap_transition_ms: 15.0,
            glide_lpf_cutoff_hz: 35.0,
            glide_lpf_enabled: true,
            root_pc: 0,
            base_midi_note: 60,
        }
    }
}

impl MpePitchBendQuantizeConfig {
    pub fn validate(&self) -> Result<(), MpePitchBendQuantizeError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MpePitchBendQuantizeError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if (self.scale_mask & !DEFAULT_SCALE_MASK) != 0
            || (self.scale_quantize_enabled && self.scale_mask == 0)
        {
            return Err(MpePitchBendQuantizeError::InvalidScaleMask {
                mask: self.scale_mask,
            });
        }
        if !self.snap_strength.is_finite() || self.snap_strength < 0.0 || self.snap_strength > 1.0 {
            return Err(MpePitchBendQuantizeError::InvalidSnapStrength {
                strength: self.snap_strength,
            });
        }
        if !self.snap_transition_ms.is_finite()
            || self.snap_transition_ms < 0.0
            || self.snap_transition_ms > MAX_SNAP_TRANSITION_MS
        {
            return Err(MpePitchBendQuantizeError::InvalidSnapTransitionMs {
                transition_ms: self.snap_transition_ms,
            });
        }
        if !self.glide_lpf_cutoff_hz.is_finite()
            || self.glide_lpf_cutoff_hz < MIN_LPF_CUTOFF_HZ
            || self.glide_lpf_cutoff_hz > MAX_LPF_CUTOFF_HZ
        {
            return Err(MpePitchBendQuantizeError::InvalidGlideCutoffHz {
                cutoff_hz: self.glide_lpf_cutoff_hz,
            });
        }
        if self.root_pc >= 12 {
            return Err(MpePitchBendQuantizeError::InvalidRootPitchClass {
                root_pc: self.root_pc,
            });
        }
        if self.base_midi_note > 127 {
            return Err(MpePitchBendQuantizeError::InvalidBaseNote {
                note: self.base_midi_note,
            });
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug)]
struct ChannelState {
    last_raw_bend: u16,
    filtered_semitones: f32,
    current_snap_strength: f32,
    target_snap_strength: f32,
    initialized: bool,
}

impl ChannelState {
    const fn new(initial_snap_strength: f32) -> Self {
        Self {
            last_raw_bend: MPE_BEND_CENTER,
            filtered_semitones: 0.0,
            current_snap_strength: initial_snap_strength,
            target_snap_strength: initial_snap_strength,
            initialized: false,
        }
    }

    fn reset(&mut self, initial_snap_strength: f32) {
        self.last_raw_bend = MPE_BEND_CENTER;
        self.filtered_semitones = 0.0;
        self.current_snap_strength = initial_snap_strength;
        self.target_snap_strength = initial_snap_strength;
        self.initialized = false;
    }
}

#[derive(Copy, Clone, Debug)]
pub struct MpePitchBendQuantizeProcessor {
    config: MpePitchBendQuantizeConfig,
    lpf_alpha: f32,
    snap_alpha: f32,
    channels: [ChannelState; MAX_MPE_CHANNELS],
}

impl MpePitchBendQuantizeProcessor {
    pub fn new(config: MpePitchBendQuantizeConfig) -> Result<Self, MpePitchBendQuantizeError> {
        config.validate()?;
        let lpf_alpha = compute_lpf_alpha(config.glide_lpf_cutoff_hz, config.sample_rate_hz);
        let snap_alpha = compute_time_alpha(config.snap_transition_ms, config.sample_rate_hz);
        let init_snap = sanitize_f32(config.snap_strength);
        Ok(Self {
            config,
            lpf_alpha,
            snap_alpha,
            channels: [ChannelState::new(init_snap); MAX_MPE_CHANNELS],
        })
    }

    pub const fn config(&self) -> MpePitchBendQuantizeConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: MpePitchBendQuantizeConfig,
    ) -> Result<(), MpePitchBendQuantizeError> {
        config.validate()?;
        self.lpf_alpha = compute_lpf_alpha(config.glide_lpf_cutoff_hz, config.sample_rate_hz);
        self.snap_alpha = compute_time_alpha(config.snap_transition_ms, config.sample_rate_hz);
        let target = sanitize_f32(config.snap_strength);
        self.config = config;
        let mut idx = 0usize;
        while idx < MAX_MPE_CHANNELS {
            self.channels[idx].target_snap_strength = target;
            idx += 1;
        }
        Ok(())
    }

    pub fn set_bend_range(&mut self, bend_range: MpeBendRange) {
        self.config.bend_range = bend_range;
    }

    pub fn set_snap_strength(&mut self, strength: f32) -> Result<(), MpePitchBendQuantizeError> {
        if !strength.is_finite() || strength < 0.0 || strength > 1.0 {
            return Err(MpePitchBendQuantizeError::InvalidSnapStrength { strength });
        }
        let clean = sanitize_f32(strength);
        self.config.snap_strength = clean;
        let mut idx = 0usize;
        while idx < MAX_MPE_CHANNELS {
            self.channels[idx].target_snap_strength = clean;
            idx += 1;
        }
        Ok(())
    }

    pub fn set_channel_snap_strength(
        &mut self,
        channel: u8,
        strength: f32,
    ) -> Result<(), MpePitchBendQuantizeError> {
        let ch = validate_channel(channel)?;
        if !strength.is_finite() || strength < 0.0 || strength > 1.0 {
            return Err(MpePitchBendQuantizeError::InvalidSnapStrength { strength });
        }
        self.channels[ch].target_snap_strength = sanitize_f32(strength);
        Ok(())
    }

    pub fn channel_snap_strength(&self, channel: u8) -> Result<f32, MpePitchBendQuantizeError> {
        let ch = validate_channel(channel)?;
        Ok(self.channels[ch].current_snap_strength)
    }

    pub fn channel_last_raw_bend(&self, channel: u8) -> Result<u16, MpePitchBendQuantizeError> {
        let ch = validate_channel(channel)?;
        Ok(self.channels[ch].last_raw_bend)
    }

    pub fn reset(&mut self) {
        let init_snap = sanitize_f32(self.config.snap_strength);
        let mut idx = 0usize;
        while idx < MAX_MPE_CHANNELS {
            self.channels[idx].reset(init_snap);
            idx += 1;
        }
    }

    pub fn reset_channel(&mut self, channel: u8) -> Result<(), MpePitchBendQuantizeError> {
        let ch = validate_channel(channel)?;
        let init_snap = sanitize_f32(self.config.snap_strength);
        self.channels[ch].reset(init_snap);
        Ok(())
    }

    pub fn process_raw_sample(
        &mut self,
        channel: u8,
        raw_bend: u16,
    ) -> Result<f32, MpePitchBendQuantizeError> {
        let ch = validate_channel(channel)?;
        let semitones = bend_14bit_to_semitones(raw_bend, self.config.bend_range)?;
        self.channels[ch].last_raw_bend = raw_bend;
        Ok(self.apply_channel_dsp(ch, semitones))
    }

    pub fn process_normalized_sample(
        &mut self,
        channel: u8,
        normalized_bend: f32,
    ) -> Result<f32, MpePitchBendQuantizeError> {
        let ch = validate_channel(channel)?;
        let clean = sanitize_f32(normalized_bend).clamp(-1.0, 1.0);
        let semitones = clean * self.config.bend_range.as_semitones();
        self.channels[ch].last_raw_bend =
            semitones_to_bend_14bit(semitones, self.config.bend_range);
        Ok(self.apply_channel_dsp(ch, semitones))
    }

    pub fn process_semitone_sample(
        &mut self,
        channel: u8,
        semitones: f32,
    ) -> Result<f32, MpePitchBendQuantizeError> {
        let ch = validate_channel(channel)?;
        let range_limit = self.config.bend_range.as_semitones();
        let clamped = sanitize_f32(semitones).clamp(-range_limit, range_limit);
        self.channels[ch].last_raw_bend = semitones_to_bend_14bit(clamped, self.config.bend_range);
        Ok(self.apply_channel_dsp(ch, clamped))
    }

    pub fn process_raw_block(
        &mut self,
        channel: u8,
        input: &[u16],
        output: &mut [f32],
    ) -> Result<u64, MpePitchBendQuantizeError> {
        let ch = validate_channel(channel)?;
        if input.len() != output.len() {
            return Err(MpePitchBendQuantizeError::InvalidBufferLength {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        let mut hash = FNV1A_OFFSET_BASIS_64;
        let mut idx = 0usize;
        while idx < input.len() {
            let raw = input[idx];
            let semitones = bend_14bit_to_semitones(raw, self.config.bend_range)?;
            self.channels[ch].last_raw_bend = raw;
            let processed = self.apply_channel_dsp(ch, semitones);
            output[idx] = processed;
            hash = fnv1a_update_f32(hash, processed);
            idx += 1;
        }
        Ok(hash)
    }

    pub fn process_semitone_block(
        &mut self,
        channel: u8,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<u64, MpePitchBendQuantizeError> {
        let ch = validate_channel(channel)?;
        if input.len() != output.len() {
            return Err(MpePitchBendQuantizeError::InvalidBufferLength {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        let range_limit = self.config.bend_range.as_semitones();
        let mut hash = FNV1A_OFFSET_BASIS_64;
        let mut idx = 0usize;
        while idx < input.len() {
            let clamped = sanitize_f32(input[idx]).clamp(-range_limit, range_limit);
            self.channels[ch].last_raw_bend =
                semitones_to_bend_14bit(clamped, self.config.bend_range);
            let processed = self.apply_channel_dsp(ch, clamped);
            output[idx] = processed;
            hash = fnv1a_update_f32(hash, processed);
            idx += 1;
        }
        Ok(hash)
    }

    pub fn process_normalized_block(
        &mut self,
        channel: u8,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<u64, MpePitchBendQuantizeError> {
        let ch = validate_channel(channel)?;
        if input.len() != output.len() {
            return Err(MpePitchBendQuantizeError::InvalidBufferLength {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        let range_limit = self.config.bend_range.as_semitones();
        let mut hash = FNV1A_OFFSET_BASIS_64;
        let mut idx = 0usize;
        while idx < input.len() {
            let clean = sanitize_f32(input[idx]).clamp(-1.0, 1.0);
            let semitones = clean * range_limit;
            self.channels[ch].last_raw_bend =
                semitones_to_bend_14bit(semitones, self.config.bend_range);
            let processed = self.apply_channel_dsp(ch, semitones);
            output[idx] = processed;
            hash = fnv1a_update_f32(hash, processed);
            idx += 1;
        }
        Ok(hash)
    }

    fn apply_channel_dsp(&mut self, ch: usize, raw_semitones: f32) -> f32 {
        let clean_input = sanitize_f32(raw_semitones);
        let lpf_alpha = self.lpf_alpha;
        let snap_alpha = self.snap_alpha;
        let quantize_enabled = self.config.scale_quantize_enabled;
        let scale_mask = self.config.scale_mask;
        let root_pc = self.config.root_pc;
        let base_note = self.config.base_midi_note;
        let lpf_enabled = self.config.glide_lpf_enabled;

        let state = &mut self.channels[ch];
        let snap_delta = state.target_snap_strength - state.current_snap_strength;
        state.current_snap_strength =
            sanitize_f32(state.current_snap_strength + snap_alpha * snap_delta).clamp(0.0, 1.0);

        let target_semitones = if quantize_enabled && scale_mask != 0 {
            let snapped =
                scale_nearest_semitone_offset(base_note, clean_input, scale_mask, root_pc);
            let blend = state.current_snap_strength;
            sanitize_f32(clean_input + (snapped - clean_input) * blend)
        } else {
            clean_input
        };

        let smoothed = if !lpf_enabled || !state.initialized {
            state.initialized = true;
            state.filtered_semitones = target_semitones;
            target_semitones
        } else {
            let next = state.filtered_semitones
                + lpf_alpha * (target_semitones - state.filtered_semitones);
            let clean_next = sanitize_f32(next);
            state.filtered_semitones = clean_next;
            clean_next
        };

        if smoothed == 0.0 { 0.0 } else { smoothed }
    }
}

pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() {
        return 0.0;
    }
    if value == 0.0 { 0.0 } else { value }
}

pub fn normalize_mpe_bend_14bit(raw_value: u16) -> Result<f32, MpePitchBendQuantizeError> {
    if raw_value > MPE_BEND_MAX {
        return Err(MpePitchBendQuantizeError::InvalidBendValue { raw_value });
    }
    if raw_value == MPE_BEND_CENTER {
        return Ok(0.0);
    }
    if raw_value < MPE_BEND_CENTER {
        let delta = f32::from(MPE_BEND_CENTER - raw_value);
        return Ok(sanitize_f32(-delta / 8192.0));
    }
    let delta = f32::from(raw_value - MPE_BEND_CENTER);
    Ok(sanitize_f32(delta / 8191.0))
}

pub fn bend_14bit_to_semitones(
    raw_value: u16,
    range: MpeBendRange,
) -> Result<f32, MpePitchBendQuantizeError> {
    let norm = normalize_mpe_bend_14bit(raw_value)?;
    Ok(sanitize_f32(norm * range.as_semitones()))
}

pub fn semitones_to_bend_14bit(semitones: f32, range: MpeBendRange) -> u16 {
    let clean = sanitize_f32(semitones);
    let max_semi = range.as_semitones();
    let clamped = clean.clamp(-max_semi, max_semi);
    let norm = clamped / max_semi;
    if norm == 0.0 {
        return MPE_BEND_CENTER;
    }
    let raw = if norm < 0.0 {
        (f32::from(MPE_BEND_CENTER) + norm * 8192.0).round()
    } else {
        (f32::from(MPE_BEND_CENTER) + norm * 8191.0).round()
    };
    raw.clamp(f32::from(MPE_BEND_MIN), f32::from(MPE_BEND_MAX)) as u16
}

pub fn scale_nearest_semitone_offset(
    base_note: u8,
    bend_semitones: f32,
    scale_mask: u16,
    root_pc: u8,
) -> f32 {
    let mask = scale_mask & DEFAULT_SCALE_MASK;
    let clean_bend = sanitize_f32(bend_semitones);
    if mask == 0 || mask == DEFAULT_SCALE_MASK {
        return clean_bend;
    }
    let root = i32::from(root_pc % 12);
    let abs_pitch = f32::from(base_note) + clean_bend;
    let rounded = abs_pitch.round() as i32;
    let mut best_note = rounded;
    let mut best_dist = f32::INFINITY;
    let mut delta = -12_i32;
    while delta <= 12 {
        let candidate = rounded + delta;
        let pc = (candidate - root).rem_euclid(12) as u16;
        if (mask & (1_u16 << pc)) != 0 {
            let dist = (abs_pitch - candidate as f32).abs();
            if dist < best_dist {
                best_dist = dist;
                best_note = candidate;
            }
        }
        delta += 1;
    }
    sanitize_f32(best_note as f32 - f32::from(base_note))
}

pub fn fnv1a_update_f32(mut hash: u64, sample: f32) -> u64 {
    let clean = sanitize_f32(sample);
    let bits = clean.to_bits();
    let bytes = bits.to_le_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() {
        hash ^= u64::from(bytes[idx]);
        hash = hash.wrapping_mul(FNV1A_PRIME_64);
        idx += 1;
    }
    hash
}

pub fn fnv1a_digest_f32(samples: &[f32]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS_64;
    let mut idx = 0usize;
    while idx < samples.len() {
        hash = fnv1a_update_f32(hash, samples[idx]);
        idx += 1;
    }
    hash
}

fn validate_channel(channel: u8) -> Result<usize, MpePitchBendQuantizeError> {
    if usize::from(channel) >= MAX_MPE_CHANNELS {
        return Err(MpePitchBendQuantizeError::InvalidChannelIndex { channel });
    }
    Ok(usize::from(channel))
}

fn compute_lpf_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let clean_cutoff = sanitize_f32(cutoff_hz).clamp(MIN_LPF_CUTOFF_HZ, MAX_LPF_CUTOFF_HZ);
    let clean_sr = sanitize_f32(sample_rate_hz).clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let omega = core::f32::consts::TAU * clean_cutoff / clean_sr;
    let alpha = 1.0 - (-omega).exp();
    sanitize_f32(alpha).clamp(0.0, 1.0)
}

fn compute_time_alpha(transition_ms: f32, sample_rate_hz: f32) -> f32 {
    let clean_ms = sanitize_f32(transition_ms).clamp(0.0, MAX_SNAP_TRANSITION_MS);
    if clean_ms <= 0.0 {
        return 1.0;
    }
    let clean_sr = sanitize_f32(sample_rate_hz).clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let samples = clean_ms * 0.001 * clean_sr;
    let alpha = 1.0 - (-1.0 / samples).exp();
    sanitize_f32(alpha).clamp(0.0, 1.0)
}
