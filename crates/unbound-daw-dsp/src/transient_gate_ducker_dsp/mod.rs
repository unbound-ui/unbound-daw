use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192000.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const EPSILON_AMP: f32 = 1.0e-9;
const LN_10: f32 = 2.3025851;
const LN_2: f32 = 0.6931472;
const INV_LN_2: f32 = 1.442695;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuckerError {
    InvalidSampleRate,
    InvalidTransientThreshold,
    InvalidMinTriggerInterval,
    InvalidDuckDepth,
    InvalidAttackMs,
    InvalidHoldMs,
    InvalidReleaseMs,
    InvalidGateThreshold,
    InvalidGateRange,
    InvalidHysteresis,
    InvalidSidechainLink,
    InvalidMix,
    InvalidOutputGain,
    ChannelLengthMismatch,
}

impl DuckerError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在合法区间内",
            Self::InvalidTransientThreshold => "瞬态触发阈值参数越界或非有限值",
            Self::InvalidMinTriggerInterval => "最小触发间隔参数越界或非有限值",
            Self::InvalidDuckDepth => "闪避衰减深度参数越界或非有限值",
            Self::InvalidAttackMs => "起音时间参数越界或非有限值",
            Self::InvalidHoldMs => "保持时间参数越界或非有限值",
            Self::InvalidReleaseMs => "释放时间参数越界或非有限值",
            Self::InvalidGateThreshold => "门控阈值参数越界或非有限值",
            Self::InvalidGateRange => "门控衰减范围参数越界或非有限值",
            Self::InvalidHysteresis => "门控滞回宽度参数越界或非有限值",
            Self::InvalidSidechainLink => "侧链联动系数必须在零到一之间",
            Self::InvalidMix => "干湿混合比必须在零到一之间",
            Self::InvalidOutputGain => "输出增益参数越界或非有限值",
            Self::ChannelLengthMismatch => "左右声道或外部侧链缓冲区长度不一致",
        }
    }
}

impl fmt::Display for DuckerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DuckerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerMode {
    Internal,
    ExternalKey,
    Hybrid,
}

impl TriggerMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Internal => "内部瞬态触发",
            Self::ExternalKey => "外部侧链触发",
            Self::Hybrid => "混合触发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    Idle,
    Triggered,
    Holding,
    Releasing,
}

impl GateState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Triggered => "触发闪避",
            Self::Holding => "保持衰减",
            Self::Releasing => "释放恢复",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuckerConfig {
    pub sample_rate_hz: f32,
    pub transient_threshold_db: f32,
    pub min_trigger_interval_ms: f32,
    pub duck_depth_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub gate_threshold_db: f32,
    pub gate_range_db: f32,
    pub hysteresis_db: f32,
    pub sidechain_link: f32,
    pub mix: f32,
    pub output_gain_db: f32,
    pub trigger_mode: TriggerMode,
    pub bypass: bool,
}

impl Default for DuckerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            transient_threshold_db: 6.0,
            min_trigger_interval_ms: 40.0,
            duck_depth_db: 12.0,
            attack_ms: 2.0,
            hold_ms: 35.0,
            release_ms: 140.0,
            gate_threshold_db: -48.0,
            gate_range_db: 18.0,
            hysteresis_db: 3.0,
            sidechain_link: 1.0,
            mix: 1.0,
            output_gain_db: 0.0,
            trigger_mode: TriggerMode::Internal,
            bypass: false,
        }
    }
}

impl DuckerConfig {
    pub fn validate(&self) -> Result<(), DuckerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DuckerError::InvalidSampleRate);
        }
        if !self.transient_threshold_db.is_finite()
            || self.transient_threshold_db < 0.5
            || self.transient_threshold_db > 48.0
        {
            return Err(DuckerError::InvalidTransientThreshold);
        }
        if !self.min_trigger_interval_ms.is_finite()
            || self.min_trigger_interval_ms < 5.0
            || self.min_trigger_interval_ms > 1000.0
        {
            return Err(DuckerError::InvalidMinTriggerInterval);
        }
        if !self.duck_depth_db.is_finite() || self.duck_depth_db < 0.0 || self.duck_depth_db > 60.0
        {
            return Err(DuckerError::InvalidDuckDepth);
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.1 || self.attack_ms > 200.0 {
            return Err(DuckerError::InvalidAttackMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > 2000.0 {
            return Err(DuckerError::InvalidHoldMs);
        }
        if !self.release_ms.is_finite() || self.release_ms < 5.0 || self.release_ms > 4000.0 {
            return Err(DuckerError::InvalidReleaseMs);
        }
        if !self.gate_threshold_db.is_finite()
            || self.gate_threshold_db < -80.0
            || self.gate_threshold_db > 0.0
        {
            return Err(DuckerError::InvalidGateThreshold);
        }
        if !self.gate_range_db.is_finite() || self.gate_range_db < 0.0 || self.gate_range_db > 80.0
        {
            return Err(DuckerError::InvalidGateRange);
        }
        if !self.hysteresis_db.is_finite() || self.hysteresis_db < 0.0 || self.hysteresis_db > 24.0
        {
            return Err(DuckerError::InvalidHysteresis);
        }
        if !self.sidechain_link.is_finite()
            || self.sidechain_link < 0.0
            || self.sidechain_link > 1.0
        {
            return Err(DuckerError::InvalidSidechainLink);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(DuckerError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < -24.0
            || self.output_gain_db > 24.0
        {
            return Err(DuckerError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuckerTelemetry {
    pub state: GateState,
    pub gain_reduction_db: f32,
    pub peak_gain_reduction_db: f32,
    pub transient_score_db: f32,
    pub trigger_count: u64,
    pub sanitized_samples: u64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct TransientGateDucker {
    config: DuckerConfig,
    state: GateState,
    fast_env: f32,
    slow_env: f32,
    gate_open: bool,
    gate_gain_db: f32,
    duck_gain_db: f32,
    hold_remaining: u32,
    cooldown_remaining: u32,
    fast_coeff: f32,
    slow_coeff: f32,
    attack_coeff: f32,
    release_coeff: f32,
    gate_attack_coeff: f32,
    gate_release_coeff: f32,
    output_gain_lin: f32,
    hold_samples: u32,
    cooldown_samples: u32,
    last_transient_score_db: f32,
    last_gr_db: f32,
    peak_gr_db: f32,
    trigger_count: u64,
    sanitized_samples: u64,
    processed_frames: u64,
}

impl TransientGateDucker {
    pub fn new(config: DuckerConfig) -> Result<Self, DuckerError> {
        config.validate()?;
        let mut instance = Self {
            config,
            state: GateState::Idle,
            fast_env: 0.0,
            slow_env: 0.0,
            gate_open: true,
            gate_gain_db: 0.0,
            duck_gain_db: 0.0,
            hold_remaining: 0,
            cooldown_remaining: 0,
            fast_coeff: 0.0,
            slow_coeff: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            gate_attack_coeff: 0.0,
            gate_release_coeff: 0.0,
            output_gain_lin: 1.0,
            hold_samples: 0,
            cooldown_samples: 0,
            last_transient_score_db: 0.0,
            last_gr_db: 0.0,
            peak_gr_db: 0.0,
            trigger_count: 0,
            sanitized_samples: 0,
            processed_frames: 0,
        };
        instance.recompute_coeffs();
        Ok(instance)
    }

    pub fn config(&self) -> DuckerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: DuckerConfig) -> Result<(), DuckerError> {
        config.validate()?;
        self.config = config;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.state = GateState::Idle;
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.gate_open = true;
        self.gate_gain_db = 0.0;
        self.duck_gain_db = 0.0;
        self.hold_remaining = 0;
        self.cooldown_remaining = 0;
        self.last_transient_score_db = 0.0;
        self.last_gr_db = 0.0;
        self.peak_gr_db = 0.0;
        self.trigger_count = 0;
        self.sanitized_samples = 0;
        self.processed_frames = 0;
    }

    pub fn reset_peak_meter(&mut self) {
        self.peak_gr_db = 0.0;
    }

    pub fn telemetry(&self) -> DuckerTelemetry {
        DuckerTelemetry {
            state: self.state,
            gain_reduction_db: self.last_gr_db,
            peak_gain_reduction_db: self.peak_gr_db,
            transient_score_db: self.last_transient_score_db,
            trigger_count: self.trigger_count,
            sanitized_samples: self.sanitized_samples,
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_frame_with_key(left, right, 0.0, 0.0)
    }

    pub fn process_frame_with_key(
        &mut self,
        left: f32,
        right: f32,
        key_left: f32,
        key_right: f32,
    ) -> (f32, f32) {
        let (clean_l, bad_l) = sanitize_sample(left);
        let (clean_r, bad_r) = sanitize_sample(right);
        let (clean_kl, bad_kl) = sanitize_sample(key_left);
        let (clean_kr, bad_kr) = sanitize_sample(key_right);
        self.sanitized_samples = self
            .sanitized_samples
            .saturating_add(bad_l + bad_r + bad_kl + bad_kr);
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            self.last_gr_db = 0.0;
            return (clean_l, clean_r);
        }

        let int_det = linked_peak(clean_l, clean_r, self.config.sidechain_link);
        let ext_det = linked_peak(clean_kl, clean_kr, self.config.sidechain_link);
        let det = match self.config.trigger_mode {
            TriggerMode::Internal => int_det,
            TriggerMode::ExternalKey => ext_det,
            TriggerMode::Hybrid => max_f32(int_det, ext_det),
        };

        self.fast_env =
            flush_denormal(self.fast_coeff * self.fast_env + (1.0 - self.fast_coeff) * det);
        self.slow_env =
            flush_denormal(self.slow_coeff * self.slow_env + (1.0 - self.slow_coeff) * det);

        let ratio = (self.fast_env + EPSILON_AMP) / (self.slow_env + EPSILON_AMP);
        let score_db = max_f32(0.0, linear_to_db(ratio));
        self.last_transient_score_db = score_db;

        if self.cooldown_remaining > 0 {
            self.cooldown_remaining -= 1;
        }

        if score_db >= self.config.transient_threshold_db && self.cooldown_remaining == 0 {
            self.state = GateState::Triggered;
            self.hold_remaining = self.hold_samples;
            self.cooldown_remaining = self.cooldown_samples;
            self.trigger_count = self.trigger_count.saturating_add(1);
        }

        let duck_target_db = match self.state {
            GateState::Idle => 0.0,
            GateState::Triggered => {
                if self.duck_gain_db >= self.config.duck_depth_db - 0.15 {
                    self.state = GateState::Holding;
                }
                self.config.duck_depth_db
            }
            GateState::Holding => {
                if self.hold_remaining > 0 {
                    self.hold_remaining -= 1;
                    self.config.duck_depth_db
                } else {
                    self.state = GateState::Releasing;
                    0.0
                }
            }
            GateState::Releasing => {
                if self.duck_gain_db <= 0.05 {
                    self.duck_gain_db = 0.0;
                    self.state = GateState::Idle;
                }
                0.0
            }
        };

        let duck_coeff = if duck_target_db > self.duck_gain_db {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.duck_gain_db =
            flush_denormal(duck_coeff * self.duck_gain_db + (1.0 - duck_coeff) * duck_target_db);

        let det_db = linear_to_db(max_f32(int_det, EPSILON_AMP));
        if self.gate_open {
            if det_db < self.config.gate_threshold_db - self.config.hysteresis_db {
                self.gate_open = false;
            }
        } else if det_db >= self.config.gate_threshold_db {
            self.gate_open = true;
        }

        let gate_target_db = if self.gate_open {
            0.0
        } else {
            self.config.gate_range_db
        };
        let gate_coeff = if gate_target_db > self.gate_gain_db {
            self.gate_attack_coeff
        } else {
            self.gate_release_coeff
        };
        self.gate_gain_db =
            flush_denormal(gate_coeff * self.gate_gain_db + (1.0 - gate_coeff) * gate_target_db);

        let total_gr_db = clamp_f32(self.duck_gain_db + self.gate_gain_db, 0.0, 96.0);
        self.last_gr_db = total_gr_db;
        if total_gr_db > self.peak_gr_db {
            self.peak_gr_db = total_gr_db;
        }

        let atten_lin = db_to_linear(-total_gr_db);
        let wet_l = clean_l * atten_lin * self.output_gain_lin;
        let wet_r = clean_r * atten_lin * self.output_gain_lin;
        let dry_mix = 1.0 - self.config.mix;
        let out_l = flush_denormal(clean_l * dry_mix + wet_l * self.config.mix);
        let out_r = flush_denormal(clean_r * dry_mix + wet_r * self.config.mix);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        key_left: Option<&[f32]>,
        key_right: Option<&[f32]>,
    ) -> Result<(), DuckerError> {
        let len = left.len();
        if right.len() != len {
            return Err(DuckerError::ChannelLengthMismatch);
        }
        if let Some(kl) = key_left
            && kl.len() != len
        {
            return Err(DuckerError::ChannelLengthMismatch);
        }
        if let Some(kr) = key_right
            && kr.len() != len
        {
            return Err(DuckerError::ChannelLengthMismatch);
        }
        for i in 0..len {
            let kl = key_left.map_or(0.0, |s| s[i]);
            let kr = key_right.map_or(0.0, |s| s[i]);
            let (out_l, out_r) = self.process_frame_with_key(left[i], right[i], kl, kr);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(())
    }

    fn recompute_coeffs(&mut self) {
        let sr = self.config.sample_rate_hz;
        self.fast_coeff = one_pole_coeff_ms(1.5, sr);
        self.slow_coeff = one_pole_coeff_ms(60.0, sr);
        self.attack_coeff = one_pole_coeff_ms(self.config.attack_ms, sr);
        self.release_coeff = one_pole_coeff_ms(self.config.release_ms, sr);
        self.gate_attack_coeff = one_pole_coeff_ms(1.0, sr);
        self.gate_release_coeff = one_pole_coeff_ms(80.0, sr);
        self.output_gain_lin = db_to_linear(self.config.output_gain_db);
        self.hold_samples = ((self.config.hold_ms * 0.001) * sr) as u32;
        self.cooldown_samples = ((self.config.min_trigger_interval_ms * 0.001) * sr) as u32;
    }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn clamp_f32(x: f32, min_val: f32, max_val: f32) -> f32 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn sanitize_sample(x: f32) -> (f32, u64) {
    if !x.is_finite() {
        (0.0, 1)
    } else if abs_f32(x) < DENORMAL_THRESHOLD {
        (0.0, 0)
    } else {
        (x, 0)
    }
}

fn linked_peak(left: f32, right: f32, link: f32) -> f32 {
    let peak = max_f32(abs_f32(left), abs_f32(right));
    let avg = 0.5 * (abs_f32(left) + abs_f32(right));
    avg + (peak - avg) * link
}

fn one_pole_coeff_ms(ms: f32, sample_rate_hz: f32) -> f32 {
    let clamped_ms = max_f32(ms, 0.05);
    let samples = clamped_ms * 0.001 * sample_rate_hz;
    exp_f32(-1.0 / samples)
}

fn exp_f32(x: f32) -> f32 {
    if x < -87.0 {
        return 0.0;
    }
    if x > 87.0 {
        return f32::from_bits(0x7f7f_ffff);
    }
    let scaled = x * INV_LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = x - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let poly = 1.0 + r + 0.5 * r2 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0);
    let exp_bits = ((k + 127).clamp(1, 254) as u32) << 23;
    poly * f32::from_bits(exp_bits)
}

fn ln_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return -87.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mant = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    let y = (mant - 1.0) / (mant + 1.0);
    let y2 = y * y;
    let series = 2.0 * y * (1.0 + y2 * (1.0 / 3.0) + y2 * y2 * (1.0 / 5.0));
    (exp as f32) * LN_2 + series
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * (LN_10 * 0.05))
}

fn linear_to_db(lin: f32) -> f32 {
    20.0 * (ln_f32(max_f32(lin, EPSILON_AMP)) / LN_10)
}

#[cfg(test)]
mod tests;
