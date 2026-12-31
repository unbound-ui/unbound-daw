pub const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;
pub const MIN_SAMPLE_RATE: f32 = 1_000.0;
pub const MAX_SAMPLE_RATE: f32 = 384_000.0;
pub const DEFAULT_SMOOTHING_MS: f32 = 10.0;
pub const MIN_SMOOTHING_MS: f32 = 0.0;
pub const MAX_SMOOTHING_MS: f32 = 2_000.0;
pub const DEFAULT_SAFETY_CEILING: f32 = 4.0;
pub const MIN_SAFETY_CEILING: f32 = 0.1;
pub const MAX_SAFETY_CEILING: f32 = 16.0;
pub const MIN_GAIN_LINEAR: f32 = 0.0;
pub const MAX_GAIN_LINEAR: f32 = 8.0;
pub const DENORMAL_THRESHOLD: f32 = 1.0e-30;
pub const CONVERGENCE_EPSILON: f32 = 1.0e-6;
pub const DEFAULT_CHANNELS: usize = 8;
pub const DEFAULT_SENDS: usize = 4;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MatrixError {
    InvalidSampleRate(f32),
    InvalidSmoothingMs(f32),
    InvalidSafetyCeiling(f32),
    InvalidGain(f32),
    ChannelOutOfBounds { index: usize, max: usize },
    SendOutOfBounds { index: usize, max: usize },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SendTapMode {
    PreFader,
    #[default]
    PostFader,
}

impl SendTapMode {
    #[inline]
    pub const fn target_blend(self) -> f32 {
        match self {
            Self::PreFader => 0.0,
            Self::PostFader => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SanitizeStats {
    pub nan_count: u64,
    pub inf_count: u64,
    pub subnormal_count: u64,
    pub clamp_count: u64,
}

impl SanitizeStats {
    pub const fn new() -> Self {
        Self {
            nan_count: 0,
            inf_count: 0,
            subnormal_count: 0,
            clamp_count: 0,
        }
    }

    pub const fn total_sanitized(self) -> u64 {
        self.nan_count + self.inf_count + self.subnormal_count
    }

    pub fn merge_from(&mut self, other: Self) {
        self.nan_count = self.nan_count.saturating_add(other.nan_count);
        self.inf_count = self.inf_count.saturating_add(other.inf_count);
        self.subnormal_count = self.subnormal_count.saturating_add(other.subnormal_count);
        self.clamp_count = self.clamp_count.saturating_add(other.clamp_count);
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DeterminismReport {
    pub checksum: u64,
    pub frames_processed: u64,
    pub non_finite_outputs: u64,
    pub subnormal_outputs: u64,
    pub peak_abs: f32,
}

impl DeterminismReport {
    pub fn is_clean(&self) -> bool {
        self.non_finite_outputs == 0 && self.subnormal_outputs == 0 && self.peak_abs.is_finite()
    }
}

#[inline]
pub fn exp_neg_deterministic(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return if x.is_infinite() && x > 0.0 {
            0.0
        } else {
            1.0
        };
    }
    let clamped = x.min(20.0);
    let t = clamped / 256.0;
    let t2 = t * t;
    let t3 = t2 * t;
    let t4 = t2 * t2;
    let mut base = 1.0 - t + (t2 * 0.5) - (t3 / 6.0) + (t4 / 24.0);
    if base < 0.0 {
        base = 0.0;
    }
    let mut acc = base;
    let mut i = 0u32;
    while i < 8 {
        acc *= acc;
        i += 1;
    }
    acc
}

#[inline]
pub fn smoothing_coeff(sample_rate: f32, smoothing_ms: f32) -> f32 {
    if !sample_rate.is_finite() || sample_rate <= 0.0 {
        return 0.0;
    }
    if !smoothing_ms.is_finite() || smoothing_ms <= 0.0 {
        return 0.0;
    }
    let samples = (sample_rate * smoothing_ms) * 0.001;
    if samples <= 0.0 {
        return 0.0;
    }
    exp_neg_deterministic(1.0 / samples)
}

#[inline]
pub fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    if sample == 0.0 || sample.is_subnormal() || sample.abs() < DENORMAL_THRESHOLD {
        return 0.0;
    }
    sample
}

#[inline]
pub fn sanitize_sample_tracked(sample: f32, stats: &mut SanitizeStats) -> f32 {
    if sample.is_nan() {
        stats.nan_count = stats.nan_count.saturating_add(1);
        return 0.0;
    }
    if sample.is_infinite() {
        stats.inf_count = stats.inf_count.saturating_add(1);
        return 0.0;
    }
    if sample == 0.0 {
        return 0.0;
    }
    if sample.is_subnormal() || sample.abs() < DENORMAL_THRESHOLD {
        stats.subnormal_count = stats.subnormal_count.saturating_add(1);
        return 0.0;
    }
    sample
}

#[inline]
pub fn sanitize_and_clamp(sample: f32, ceiling: f32, stats: &mut SanitizeStats) -> f32 {
    let clean = sanitize_sample_tracked(sample, stats);
    let safe_ceiling = if ceiling.is_finite() && ceiling > 0.0 {
        ceiling
    } else {
        DEFAULT_SAFETY_CEILING
    };
    if clean > safe_ceiling {
        stats.clamp_count = stats.clamp_count.saturating_add(1);
        safe_ceiling
    } else if clean < -safe_ceiling {
        stats.clamp_count = stats.clamp_count.saturating_add(1);
        -safe_ceiling
    } else {
        clean
    }
}

#[inline]
pub fn canonical_f32_bits(value: f32) -> u32 {
    if value == 0.0 {
        0.0f32.to_bits()
    } else {
        value.to_bits()
    }
}

#[inline]
pub const fn fnv1a_update_u32(mut hash: u64, value: u32) -> u64 {
    let bytes = value.to_le_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    hash
}

pub fn compute_frame_checksum<const SENDS: usize>(frames: &[[f32; SENDS]]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for frame in frames {
        for sample in frame {
            hash = fnv1a_update_u32(hash, canonical_f32_bits(*sample));
        }
    }
    hash
}

pub fn audit_output_block<const SENDS: usize>(frames: &[[f32; SENDS]]) -> DeterminismReport {
    let mut hash = FNV_OFFSET_BASIS;
    let mut non_finite_outputs = 0u64;
    let mut subnormal_outputs = 0u64;
    let mut peak_abs = 0.0f32;

    for frame in frames {
        for sample in frame {
            let value = *sample;
            hash = fnv1a_update_u32(hash, canonical_f32_bits(value));
            if !value.is_finite() {
                non_finite_outputs = non_finite_outputs.saturating_add(1);
                continue;
            }
            if value != 0.0 && (value.is_subnormal() || value.abs() < DENORMAL_THRESHOLD) {
                subnormal_outputs = subnormal_outputs.saturating_add(1);
            }
            let mag = value.abs();
            if mag > peak_abs {
                peak_abs = mag;
            }
        }
    }

    DeterminismReport {
        checksum: hash,
        frames_processed: frames.len() as u64,
        non_finite_outputs,
        subnormal_outputs,
        peak_abs,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnePoleSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    pub fn new(initial: f32, sample_rate: f32, smoothing_ms: f32) -> Self {
        let clean = sanitize_sample(initial);
        Self {
            current: clean,
            target: clean,
            coeff: smoothing_coeff(sample_rate, smoothing_ms),
        }
    }

    pub const fn with_coeff(initial: f32, coeff: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    pub fn set_time_ms(&mut self, sample_rate: f32, smoothing_ms: f32) {
        self.coeff = smoothing_coeff(sample_rate, smoothing_ms);
    }

    #[inline]
    pub fn set_target(&mut self, target: f32) {
        if target.is_finite() {
            self.target = sanitize_sample(target);
        }
    }

    #[inline]
    pub fn snap_to(&mut self, value: f32) {
        if value.is_finite() {
            let clean = sanitize_sample(value);
            self.current = clean;
            self.target = clean;
        }
    }

    #[inline]
    pub fn snap_to_target(&mut self) {
        self.current = self.target;
    }

    #[inline]
    pub fn current(&self) -> f32 {
        self.current
    }

    #[inline]
    pub fn target(&self) -> f32 {
        self.target
    }

    #[inline]
    pub fn is_settled(&self) -> bool {
        (self.target - self.current).abs() <= CONVERGENCE_EPSILON
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        if self.coeff <= 0.0 {
            self.current = self.target;
            return self.current;
        }
        let next = self.target + (self.current - self.target) * self.coeff;
        if !next.is_finite() {
            self.current = self.target;
            return self.current;
        }
        if (self.target - next).abs() <= CONVERGENCE_EPSILON {
            self.current = self.target;
        } else {
            self.current = sanitize_sample(next);
        }
        self.current
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelStripConfig {
    pub fader_gain: f32,
    pub muted: bool,
}

impl Default for ChannelStripConfig {
    fn default() -> Self {
        Self {
            fader_gain: 1.0,
            muted: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ChannelStripState {
    fader_smoother: OnePoleSmoother,
    fader_gain: f32,
    muted: bool,
}

impl ChannelStripState {
    fn new(sample_rate: f32, smoothing_ms: f32) -> Self {
        Self {
            fader_smoother: OnePoleSmoother::new(1.0, sample_rate, smoothing_ms),
            fader_gain: 1.0,
            muted: false,
        }
    }

    #[inline]
    fn effective_target(&self) -> f32 {
        if self.muted { 0.0 } else { self.fader_gain }
    }

    #[inline]
    fn update_target(&mut self) {
        self.fader_smoother.set_target(self.effective_target());
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SendRouteConfig {
    pub gain: f32,
    pub muted: bool,
    pub tap_mode: SendTapMode,
}

impl Default for SendRouteConfig {
    fn default() -> Self {
        Self {
            gain: 0.0,
            muted: false,
            tap_mode: SendTapMode::PostFader,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SendRouteState {
    gain_smoother: OnePoleSmoother,
    mode_smoother: OnePoleSmoother,
    gain: f32,
    muted: bool,
    tap_mode: SendTapMode,
}

impl SendRouteState {
    fn new(sample_rate: f32, smoothing_ms: f32) -> Self {
        let mode = SendTapMode::PostFader;
        Self {
            gain_smoother: OnePoleSmoother::new(0.0, sample_rate, smoothing_ms),
            mode_smoother: OnePoleSmoother::new(mode.target_blend(), sample_rate, smoothing_ms),
            gain: 0.0,
            muted: false,
            tap_mode: mode,
        }
    }

    #[inline]
    fn effective_gain_target(&self) -> f32 {
        if self.muted { 0.0 } else { self.gain }
    }

    #[inline]
    fn update_targets(&mut self) {
        self.gain_smoother.set_target(self.effective_gain_target());
        self.mode_smoother.set_target(self.tap_mode.target_blend());
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AuxSendMatrixConfig {
    pub sample_rate: f32,
    pub smoothing_ms: f32,
    pub safety_ceiling: f32,
    pub bypass: bool,
}

impl Default for AuxSendMatrixConfig {
    fn default() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            safety_ceiling: DEFAULT_SAFETY_CEILING,
            bypass: false,
        }
    }
}

impl AuxSendMatrixConfig {
    pub fn validated(self) -> Result<Self, MatrixError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(MatrixError::InvalidSampleRate(self.sample_rate));
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(MatrixError::InvalidSmoothingMs(self.smoothing_ms));
        }
        if !self.safety_ceiling.is_finite()
            || self.safety_ceiling < MIN_SAFETY_CEILING
            || self.safety_ceiling > MAX_SAFETY_CEILING
        {
            return Err(MatrixError::InvalidSafetyCeiling(self.safety_ceiling));
        }
        Ok(self)
    }
}

#[inline]
fn validate_gain(gain: f32) -> Result<f32, MatrixError> {
    if !gain.is_finite() || gain < MIN_GAIN_LINEAR || gain > MAX_GAIN_LINEAR {
        return Err(MatrixError::InvalidGain(gain));
    }
    Ok(sanitize_sample(gain))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AuxSendMatrix<const CHANNELS: usize, const SENDS: usize> {
    config: AuxSendMatrixConfig,
    channels: [ChannelStripState; CHANNELS],
    send_masters: [ChannelStripState; SENDS],
    routes: [[SendRouteState; SENDS]; CHANNELS],
    stats: SanitizeStats,
}

impl<const CHANNELS: usize, const SENDS: usize> AuxSendMatrix<CHANNELS, SENDS> {
    pub fn new(config: AuxSendMatrixConfig) -> Result<Self, MatrixError> {
        let valid = config.validated()?;
        let channel = ChannelStripState::new(valid.sample_rate, valid.smoothing_ms);
        let route = SendRouteState::new(valid.sample_rate, valid.smoothing_ms);
        Ok(Self {
            config: valid,
            channels: [channel; CHANNELS],
            send_masters: [channel; SENDS],
            routes: [[route; SENDS]; CHANNELS],
            stats: SanitizeStats::new(),
        })
    }

    pub const fn config(&self) -> AuxSendMatrixConfig {
        self.config
    }

    pub const fn stats(&self) -> SanitizeStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats.reset();
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f32) -> Result<(), MatrixError> {
        if !smoothing_ms.is_finite()
            || smoothing_ms < MIN_SMOOTHING_MS
            || smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(MatrixError::InvalidSmoothingMs(smoothing_ms));
        }
        self.config.smoothing_ms = smoothing_ms;
        let sr = self.config.sample_rate;
        let mut ch = 0usize;
        while ch < CHANNELS {
            if let Some(strip) = self.channels.get_mut(ch) {
                strip.fader_smoother.set_time_ms(sr, smoothing_ms);
            }
            if let Some(row) = self.routes.get_mut(ch) {
                let mut s = 0usize;
                while s < SENDS {
                    if let Some(route) = row.get_mut(s) {
                        route.gain_smoother.set_time_ms(sr, smoothing_ms);
                        route.mode_smoother.set_time_ms(sr, smoothing_ms);
                    }
                    s += 1;
                }
            }
            ch += 1;
        }
        let mut s = 0usize;
        while s < SENDS {
            if let Some(master) = self.send_masters.get_mut(s) {
                master.fader_smoother.set_time_ms(sr, smoothing_ms);
            }
            s += 1;
        }
        Ok(())
    }

    pub fn set_channel_fader(&mut self, channel: usize, gain: f32) -> Result<(), MatrixError> {
        let clean = validate_gain(gain)?;
        let Some(strip) = self.channels.get_mut(channel) else {
            return Err(MatrixError::ChannelOutOfBounds {
                index: channel,
                max: CHANNELS,
            });
        };
        strip.fader_gain = clean;
        strip.update_target();
        Ok(())
    }

    pub fn set_channel_mute(&mut self, channel: usize, muted: bool) -> Result<(), MatrixError> {
        let Some(strip) = self.channels.get_mut(channel) else {
            return Err(MatrixError::ChannelOutOfBounds {
                index: channel,
                max: CHANNELS,
            });
        };
        strip.muted = muted;
        strip.update_target();
        Ok(())
    }

    pub fn set_channel_config(
        &mut self,
        channel: usize,
        cfg: ChannelStripConfig,
    ) -> Result<(), MatrixError> {
        let clean = validate_gain(cfg.fader_gain)?;
        let Some(strip) = self.channels.get_mut(channel) else {
            return Err(MatrixError::ChannelOutOfBounds {
                index: channel,
                max: CHANNELS,
            });
        };
        strip.fader_gain = clean;
        strip.muted = cfg.muted;
        strip.update_target();
        Ok(())
    }

    pub fn set_send_master_gain(&mut self, send: usize, gain: f32) -> Result<(), MatrixError> {
        let clean = validate_gain(gain)?;
        let Some(master) = self.send_masters.get_mut(send) else {
            return Err(MatrixError::SendOutOfBounds {
                index: send,
                max: SENDS,
            });
        };
        master.fader_gain = clean;
        master.update_target();
        Ok(())
    }

    pub fn set_send_master_mute(&mut self, send: usize, muted: bool) -> Result<(), MatrixError> {
        let Some(master) = self.send_masters.get_mut(send) else {
            return Err(MatrixError::SendOutOfBounds {
                index: send,
                max: SENDS,
            });
        };
        master.muted = muted;
        master.update_target();
        Ok(())
    }

    pub fn set_send_gain(
        &mut self,
        channel: usize,
        send: usize,
        gain: f32,
    ) -> Result<(), MatrixError> {
        let clean = validate_gain(gain)?;
        let Some(row) = self.routes.get_mut(channel) else {
            return Err(MatrixError::ChannelOutOfBounds {
                index: channel,
                max: CHANNELS,
            });
        };
        let Some(route) = row.get_mut(send) else {
            return Err(MatrixError::SendOutOfBounds {
                index: send,
                max: SENDS,
            });
        };
        route.gain = clean;
        route.update_targets();
        Ok(())
    }

    pub fn set_send_mute(
        &mut self,
        channel: usize,
        send: usize,
        muted: bool,
    ) -> Result<(), MatrixError> {
        let Some(row) = self.routes.get_mut(channel) else {
            return Err(MatrixError::ChannelOutOfBounds {
                index: channel,
                max: CHANNELS,
            });
        };
        let Some(route) = row.get_mut(send) else {
            return Err(MatrixError::SendOutOfBounds {
                index: send,
                max: SENDS,
            });
        };
        route.muted = muted;
        route.update_targets();
        Ok(())
    }

    pub fn set_send_tap_mode(
        &mut self,
        channel: usize,
        send: usize,
        mode: SendTapMode,
    ) -> Result<(), MatrixError> {
        let Some(row) = self.routes.get_mut(channel) else {
            return Err(MatrixError::ChannelOutOfBounds {
                index: channel,
                max: CHANNELS,
            });
        };
        let Some(route) = row.get_mut(send) else {
            return Err(MatrixError::SendOutOfBounds {
                index: send,
                max: SENDS,
            });
        };
        route.tap_mode = mode;
        route.update_targets();
        Ok(())
    }

    pub fn configure_route(
        &mut self,
        channel: usize,
        send: usize,
        cfg: SendRouteConfig,
    ) -> Result<(), MatrixError> {
        let clean = validate_gain(cfg.gain)?;
        let Some(row) = self.routes.get_mut(channel) else {
            return Err(MatrixError::ChannelOutOfBounds {
                index: channel,
                max: CHANNELS,
            });
        };
        let Some(route) = row.get_mut(send) else {
            return Err(MatrixError::SendOutOfBounds {
                index: send,
                max: SENDS,
            });
        };
        route.gain = clean;
        route.muted = cfg.muted;
        route.tap_mode = cfg.tap_mode;
        route.update_targets();
        Ok(())
    }

    pub fn snap_all(&mut self) {
        let mut ch = 0usize;
        while ch < CHANNELS {
            if let Some(strip) = self.channels.get_mut(ch) {
                strip.fader_smoother.snap_to_target();
            }
            if let Some(row) = self.routes.get_mut(ch) {
                let mut s = 0usize;
                while s < SENDS {
                    if let Some(route) = row.get_mut(s) {
                        route.gain_smoother.snap_to_target();
                        route.mode_smoother.snap_to_target();
                    }
                    s += 1;
                }
            }
            ch += 1;
        }
        let mut s = 0usize;
        while s < SENDS {
            if let Some(master) = self.send_masters.get_mut(s) {
                master.fader_smoother.snap_to_target();
            }
            s += 1;
        }
    }

    pub fn reset_state(&mut self) {
        self.snap_all();
        self.stats.reset();
    }

    pub fn channel_fader_value(&self, channel: usize) -> Option<f32> {
        self.channels
            .get(channel)
            .map(|strip| strip.fader_smoother.current())
    }

    pub fn send_master_value(&self, send: usize) -> Option<f32> {
        self.send_masters
            .get(send)
            .map(|master| master.fader_smoother.current())
    }

    pub fn route_gain_value(&self, channel: usize, send: usize) -> Option<f32> {
        self.routes
            .get(channel)
            .and_then(|row| row.get(send))
            .map(|route| route.gain_smoother.current())
    }

    pub fn route_tap_blend(&self, channel: usize, send: usize) -> Option<f32> {
        self.routes
            .get(channel)
            .and_then(|row| row.get(send))
            .map(|route| route.mode_smoother.current())
    }

    pub fn route_tap_mode(&self, channel: usize, send: usize) -> Option<SendTapMode> {
        self.routes
            .get(channel)
            .and_then(|row| row.get(send))
            .map(|route| route.tap_mode)
    }

    pub fn is_settled(&self) -> bool {
        let mut ch = 0usize;
        while ch < CHANNELS {
            if let Some(strip) = self.channels.get(ch)
                && !strip.fader_smoother.is_settled()
            {
                return false;
            }
            if let Some(row) = self.routes.get(ch) {
                let mut s = 0usize;
                while s < SENDS {
                    if let Some(route) = row.get(s)
                        && (!route.gain_smoother.is_settled() || !route.mode_smoother.is_settled())
                    {
                        return false;
                    }
                    s += 1;
                }
            }
            ch += 1;
        }
        let mut s = 0usize;
        while s < SENDS {
            if let Some(master) = self.send_masters.get(s)
                && !master.fader_smoother.is_settled()
            {
                return false;
            }
            s += 1;
        }
        true
    }

    pub fn process_frame(&mut self, inputs: &[f32; CHANNELS]) -> [f32; SENDS] {
        let mut outputs = [0.0f32; SENDS];
        if self.config.bypass {
            let mut ch = 0usize;
            while ch < CHANNELS {
                if let Some(sample) = inputs.get(ch) {
                    let _ = sanitize_sample_tracked(*sample, &mut self.stats);
                }
                ch += 1;
            }
            return outputs;
        }

        let mut ch = 0usize;
        while ch < CHANNELS {
            let pre_sample = match inputs.get(ch) {
                Some(v) => sanitize_sample_tracked(*v, &mut self.stats),
                None => 0.0,
            };
            let fader = match self.channels.get_mut(ch) {
                Some(strip) => strip.fader_smoother.next_sample(),
                None => 0.0,
            };
            let post_sample = sanitize_sample(pre_sample * fader);

            if let Some(row) = self.routes.get_mut(ch) {
                let mut s = 0usize;
                while s < SENDS {
                    if let Some(route) = row.get_mut(s) {
                        let send_gain = route.gain_smoother.next_sample();
                        let post_blend = route.mode_smoother.next_sample().clamp(0.0, 1.0);
                        let tapped = pre_sample * (1.0 - post_blend) + post_sample * post_blend;
                        if let Some(acc) = outputs.get_mut(s) {
                            *acc += tapped * send_gain;
                        }
                    }
                    s += 1;
                }
            }
            ch += 1;
        }

        let ceiling = self.config.safety_ceiling;
        let mut s = 0usize;
        while s < SENDS {
            let master = match self.send_masters.get_mut(s) {
                Some(m) => m.fader_smoother.next_sample(),
                None => 0.0,
            };
            if let Some(out) = outputs.get_mut(s) {
                *out = sanitize_and_clamp(*out * master, ceiling, &mut self.stats);
            }
            s += 1;
        }

        outputs
    }

    pub fn process_block(
        &mut self,
        inputs: &[[f32; CHANNELS]],
        outputs: &mut [[f32; SENDS]],
    ) -> usize {
        let frames = inputs.len().min(outputs.len());
        let mut i = 0usize;
        while i < frames {
            if let (Some(inp), Some(out)) = (inputs.get(i), outputs.get_mut(i)) {
                *out = self.process_frame(inp);
            }
            i += 1;
        }
        frames
    }
}

#[cfg(test)]
mod tests;
