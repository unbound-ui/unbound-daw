#![no_std]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_FAST_ATTACK_MS: f32 = 0.05;
const MAX_FAST_ATTACK_MS: f32 = 50.0;
const MIN_FAST_RELEASE_MS: f32 = 1.0;
const MAX_FAST_RELEASE_MS: f32 = 500.0;
const MIN_SLOW_ATTACK_MS: f32 = 2.0;
const MAX_SLOW_ATTACK_MS: f32 = 500.0;
const MIN_SLOW_RELEASE_MS: f32 = 10.0;
const MAX_SLOW_RELEASE_MS: f32 = 2_000.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MAX_TOTAL_GAIN_DB: f32 = 36.0;
const MIN_GAIN_SMOOTHING_MS: f32 = 0.1;
const MAX_GAIN_SMOOTHING_MS: f32 = 200.0;
const MIN_SIDECHAIN_HPF_ACTIVE_HZ: f32 = 10.0;
const MAX_SIDECHAIN_HPF_NYQUIST_RATIO: f32 = 0.45;
const MIN_SOFT_CLIP_THRESHOLD: f32 = 0.1;
const MAX_SOFT_CLIP_THRESHOLD: f32 = 2.0;
const SOFT_CLIP_KNEE_RATIO: f32 = 0.75;
const MIN_SENSITIVITY: f32 = 0.25;
const MAX_SENSITIVITY: f32 = 8.0;
const DENORMAL_GUARD_F32: f32 = 1.0e-30;
const ENVELOPE_NOISE_FLOOR: f32 = 1.0e-4;
const SILENCE_DBFS: f32 = -120.0;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const TAU_F64: f64 = core::f64::consts::TAU;
const SQRT_2_F64: f64 = core::f64::consts::SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidFastAttackMs,
    InvalidFastReleaseMs,
    InvalidSlowAttackMs,
    InvalidSlowReleaseMs,
    InvalidEnvelopeTimeOrdering,
    InvalidAttackGainDb,
    InvalidSustainGainDb,
    InvalidGainSmoothingMs,
    InvalidStereoLink,
    InvalidSidechainHpfHz,
    InvalidSoftClipThreshold,
    InvalidSensitivity,
    InvalidDryWetMix,
    InvalidOutputTrimDb,
    BufferLengthMismatch,
}

impl TransientShaperError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidFastAttackMs => {
                "快包络启动时间无效：必须为有限值且位于 0.05 毫秒至 50 毫秒之间"
            }
            Self::InvalidFastReleaseMs => {
                "快包络释放时间无效：必须为有限值且位于 1 毫秒至 500 毫秒之间"
            }
            Self::InvalidSlowAttackMs => {
                "慢包络启动时间无效：必须为有限值且位于 2 毫秒至 500 毫秒之间"
            }
            Self::InvalidSlowReleaseMs => {
                "慢包络释放时间无效：必须为有限值且位于 10 毫秒至 2000 毫秒之间"
            }
            Self::InvalidEnvelopeTimeOrdering => {
                "双包络时间常数顺序无效：慢包络启动与释放时间均必须严格大于快包络对应时间"
            }
            Self::InvalidAttackGainDb => "瞬态增益无效：必须为有限值且位于 -24 分贝至 +24 分贝之间",
            Self::InvalidSustainGainDb => {
                "延音增益无效：必须为有限值且位于 -24 分贝至 +24 分贝之间"
            }
            Self::InvalidGainSmoothingMs => {
                "增益平滑时间无效：必须为有限值且位于 0.1 毫秒至 200 毫秒之间"
            }
            Self::InvalidStereoLink => "立体声链接比例无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidSidechainHpfHz => {
                "侧链高通截止频率无效：必须为 0 Hz（关闭）或位于 10 Hz 至采样率 0.45 倍之间"
            }
            Self::InvalidSoftClipThreshold => {
                "输出软削波阈值无效：必须为有限值且位于 0.1 至 2.0 之间"
            }
            Self::InvalidSensitivity => "差分检测灵敏度无效：必须为有限值且位于 0.25 至 8.0 之间",
            Self::InvalidDryWetMix => "干湿混合比例无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => {
                "输出补偿增益无效：必须为有限值且位于 -24 分贝至 +24 分贝之间"
            }
            Self::BufferLengthMismatch => "立体声缓冲区长度不一致：左声道与右声道采样点数必须相等",
        }
    }
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for TransientShaperError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperConfig {
    pub sample_rate_hz: f32,
    pub fast_attack_ms: f32,
    pub fast_release_ms: f32,
    pub slow_attack_ms: f32,
    pub slow_release_ms: f32,
    pub attack_gain_db: f32,
    pub sustain_gain_db: f32,
    pub gain_smoothing_ms: f32,
    pub stereo_link: f32,
    pub sidechain_hpf_hz: f32,
    pub soft_clip_enabled: bool,
    pub soft_clip_threshold: f32,
    pub sensitivity: f32,
    pub dry_wet_mix: f32,
    pub output_trim_db: f32,
}

impl Default for TransientShaperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            fast_attack_ms: 0.5,
            fast_release_ms: 25.0,
            slow_attack_ms: 20.0,
            slow_release_ms: 250.0,
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            gain_smoothing_ms: 2.0,
            stereo_link: 1.0,
            sidechain_hpf_hz: 80.0,
            soft_clip_enabled: true,
            soft_clip_threshold: 0.95,
            sensitivity: 1.0,
            dry_wet_mix: 1.0,
            output_trim_db: 0.0,
        }
    }
}

impl TransientShaperConfig {
    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !in_range_f32(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        if !in_range_f32(self.fast_attack_ms, MIN_FAST_ATTACK_MS, MAX_FAST_ATTACK_MS) {
            return Err(TransientShaperError::InvalidFastAttackMs);
        }
        if !in_range_f32(
            self.fast_release_ms,
            MIN_FAST_RELEASE_MS,
            MAX_FAST_RELEASE_MS,
        ) {
            return Err(TransientShaperError::InvalidFastReleaseMs);
        }
        if !in_range_f32(self.slow_attack_ms, MIN_SLOW_ATTACK_MS, MAX_SLOW_ATTACK_MS) {
            return Err(TransientShaperError::InvalidSlowAttackMs);
        }
        if !in_range_f32(
            self.slow_release_ms,
            MIN_SLOW_RELEASE_MS,
            MAX_SLOW_RELEASE_MS,
        ) {
            return Err(TransientShaperError::InvalidSlowReleaseMs);
        }
        if self.slow_attack_ms <= self.fast_attack_ms
            || self.slow_release_ms <= self.fast_release_ms
        {
            return Err(TransientShaperError::InvalidEnvelopeTimeOrdering);
        }
        if !in_range_f32(self.attack_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidAttackGainDb);
        }
        if !in_range_f32(self.sustain_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidSustainGainDb);
        }
        if !in_range_f32(
            self.gain_smoothing_ms,
            MIN_GAIN_SMOOTHING_MS,
            MAX_GAIN_SMOOTHING_MS,
        ) {
            return Err(TransientShaperError::InvalidGainSmoothingMs);
        }
        if !in_range_f32(self.stereo_link, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidStereoLink);
        }
        let max_hpf = self.sample_rate_hz * MAX_SIDECHAIN_HPF_NYQUIST_RATIO;
        if !self.sidechain_hpf_hz.is_finite()
            || (self.sidechain_hpf_hz != 0.0
                && (self.sidechain_hpf_hz < MIN_SIDECHAIN_HPF_ACTIVE_HZ
                    || self.sidechain_hpf_hz >= max_hpf))
        {
            return Err(TransientShaperError::InvalidSidechainHpfHz);
        }
        if !in_range_f32(
            self.soft_clip_threshold,
            MIN_SOFT_CLIP_THRESHOLD,
            MAX_SOFT_CLIP_THRESHOLD,
        ) {
            return Err(TransientShaperError::InvalidSoftClipThreshold);
        }
        if !in_range_f32(self.sensitivity, MIN_SENSITIVITY, MAX_SENSITIVITY) {
            return Err(TransientShaperError::InvalidSensitivity);
        }
        if !in_range_f32(self.dry_wet_mix, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidDryWetMix);
        }
        if !in_range_f32(self.output_trim_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperTelemetry {
    pub attack_gain_db: f32,
    pub sustain_gain_db: f32,
    pub total_gain_db: f32,
    pub fast_envelope: f32,
    pub slow_envelope: f32,
    pub attack_diff: f32,
    pub sustain_diff: f32,
    pub output_peak_linear: f32,
    pub output_peak_dbfs: f32,
    pub soft_clip_active: bool,
    pub processed_frames: u64,
}

impl Default for TransientShaperTelemetry {
    fn default() -> Self {
        Self {
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            total_gain_db: 0.0,
            fast_envelope: 0.0,
            slow_envelope: 0.0,
            attack_diff: 0.0,
            sustain_diff: 0.0,
            output_peak_linear: 0.0,
            output_peak_dbfs: SILENCE_DBFS,
            soft_clip_active: false,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SidechainHighPass {
    prev_in: f32,
    prev_out: f32,
}

impl SidechainHighPass {
    fn new() -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32, alpha: f32, enabled: bool) -> f32 {
        let x = sanitize_sample(input);
        if !enabled {
            self.prev_in = x;
            self.prev_out = x;
            return x;
        }
        let y = sanitize_sample(alpha * (self.prev_out + x - self.prev_in));
        self.prev_in = x;
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct DualEnvelopeFollower {
    fast_env: f32,
    slow_env: f32,
}

impl DualEnvelopeFollower {
    fn new() -> Self {
        Self {
            fast_env: 0.0,
            slow_env: 0.0,
        }
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
    }

    fn update(&mut self, level: f32, coeffs: &EnvelopeCoeffs) -> (f32, f32) {
        let x = sanitize_sample(level.abs());
        let fast_c = if x > self.fast_env {
            coeffs.fast_attack
        } else {
            coeffs.fast_release
        };
        let slow_c = if x > self.slow_env {
            coeffs.slow_attack
        } else {
            coeffs.slow_release
        };
        self.fast_env = sanitize_sample(self.fast_env + fast_c * (x - self.fast_env));
        self.slow_env = sanitize_sample(self.slow_env + slow_c * (x - self.slow_env));
        (self.fast_env, self.slow_env)
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelGainState {
    smoothed_attack_db: f32,
    smoothed_sustain_db: f32,
}

impl ChannelGainState {
    fn new() -> Self {
        Self {
            smoothed_attack_db: 0.0,
            smoothed_sustain_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.smoothed_attack_db = 0.0;
        self.smoothed_sustain_db = 0.0;
    }

    fn step(
        &mut self,
        env_fast: f32,
        env_slow: f32,
        config: &TransientShaperConfig,
        smooth_coeff: f32,
    ) -> (f32, f32, f32, f32, f32) {
        let attack_diff = (env_fast - env_slow).max(0.0);
        let sustain_diff = (env_slow - env_fast).max(0.0);
        let denom = env_fast.max(env_slow) + ENVELOPE_NOISE_FLOOR;
        let attack_ratio = ((attack_diff / denom) * config.sensitivity).clamp(0.0, 1.0);
        let sustain_ratio = ((sustain_diff / denom) * config.sensitivity).clamp(0.0, 1.0);

        let target_attack_db = attack_ratio * config.attack_gain_db;
        let target_sustain_db = sustain_ratio * config.sustain_gain_db;

        self.smoothed_attack_db = sanitize_sample(
            self.smoothed_attack_db + smooth_coeff * (target_attack_db - self.smoothed_attack_db),
        );
        self.smoothed_sustain_db = sanitize_sample(
            self.smoothed_sustain_db
                + smooth_coeff * (target_sustain_db - self.smoothed_sustain_db),
        );

        let total_db = (self.smoothed_attack_db + self.smoothed_sustain_db)
            .clamp(-MAX_TOTAL_GAIN_DB, MAX_TOTAL_GAIN_DB);
        (
            self.smoothed_attack_db,
            self.smoothed_sustain_db,
            total_db,
            attack_diff,
            sustain_diff,
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeCoeffs {
    fast_attack: f32,
    fast_release: f32,
    slow_attack: f32,
    slow_release: f32,
    gain_smooth: f32,
    sidechain_hpf_alpha: f32,
    sidechain_hpf_enabled: bool,
    output_trim_linear: f32,
}

impl EnvelopeCoeffs {
    fn from_config(config: &TransientShaperConfig) -> Self {
        let sr = config.sample_rate_hz;
        let hpf_enabled = config.sidechain_hpf_hz >= MIN_SIDECHAIN_HPF_ACTIVE_HZ;
        let hpf_alpha = if hpf_enabled {
            one_pole_hpf_alpha(config.sidechain_hpf_hz, sr)
        } else {
            0.0
        };
        Self {
            fast_attack: time_constant_coeff(config.fast_attack_ms, sr),
            fast_release: time_constant_coeff(config.fast_release_ms, sr),
            slow_attack: time_constant_coeff(config.slow_attack_ms, sr),
            slow_release: time_constant_coeff(config.slow_release_ms, sr),
            gain_smooth: time_constant_coeff(config.gain_smoothing_ms, sr),
            sidechain_hpf_alpha: hpf_alpha,
            sidechain_hpf_enabled: hpf_enabled,
            output_trim_linear: db_to_linear(config.output_trim_db),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DualEnvelopeTransientShaper {
    config: TransientShaperConfig,
    coeffs: EnvelopeCoeffs,
    sc_hpf: [SidechainHighPass; 2],
    followers: [DualEnvelopeFollower; 2],
    gain_states: [ChannelGainState; 2],
    telemetry: TransientShaperTelemetry,
}

impl DualEnvelopeTransientShaper {
    pub fn new(config: TransientShaperConfig) -> Result<Self, TransientShaperError> {
        config.validate()?;
        let coeffs = EnvelopeCoeffs::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            sc_hpf: [SidechainHighPass::new(), SidechainHighPass::new()],
            followers: [DualEnvelopeFollower::new(), DualEnvelopeFollower::new()],
            gain_states: [ChannelGainState::new(), ChannelGainState::new()],
            telemetry: TransientShaperTelemetry::default(),
        })
    }

    pub fn config(&self) -> TransientShaperConfig {
        self.config
    }

    pub fn update_config(
        &mut self,
        config: TransientShaperConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate()?;
        let sample_rate_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1e-3;
        self.config = config;
        self.coeffs = EnvelopeCoeffs::from_config(&config);
        if sample_rate_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sc_hpf[0].reset();
        self.sc_hpf[1].reset();
        self.followers[0].reset();
        self.followers[1].reset();
        self.gain_states[0].reset();
        self.gain_states[1].reset();
        self.telemetry = TransientShaperTelemetry::default();
    }

    pub fn reset_peak_hold(&mut self) {
        self.telemetry.output_peak_linear = 0.0;
        self.telemetry.output_peak_dbfs = SILENCE_DBFS;
        self.telemetry.soft_clip_active = false;
    }

    pub fn telemetry(&self) -> TransientShaperTelemetry {
        self.telemetry
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let sc = self.sc_hpf[0].process(
            dry,
            self.coeffs.sidechain_hpf_alpha,
            self.coeffs.sidechain_hpf_enabled,
        );
        let (env_fast, env_slow) = self.followers[0].update(sc, &self.coeffs);
        let (atk_db, sus_db, total_db, atk_diff, sus_diff) =
            self.gain_states[0].step(env_fast, env_slow, &self.config, self.coeffs.gain_smooth);

        let shaped = dry * db_to_linear(total_db);
        let mixed =
            (dry + self.config.dry_wet_mix * (shaped - dry)) * self.coeffs.output_trim_linear;
        let (out, clipped) = apply_output_guard(
            mixed,
            self.config.soft_clip_enabled,
            self.config.soft_clip_threshold,
        );

        let abs_out = out.abs();
        if abs_out > self.telemetry.output_peak_linear {
            self.telemetry.output_peak_linear = abs_out;
            self.telemetry.output_peak_dbfs = linear_to_dbfs(abs_out);
        }
        self.telemetry.attack_gain_db = atk_db;
        self.telemetry.sustain_gain_db = sus_db;
        self.telemetry.total_gain_db = total_db;
        self.telemetry.fast_envelope = env_fast;
        self.telemetry.slow_envelope = env_slow;
        self.telemetry.attack_diff = atk_diff;
        self.telemetry.sustain_diff = sus_diff;
        self.telemetry.soft_clip_active = clipped;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        out
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);

        let sc_l = self.sc_hpf[0].process(
            dry_l,
            self.coeffs.sidechain_hpf_alpha,
            self.coeffs.sidechain_hpf_enabled,
        );
        let sc_r = self.sc_hpf[1].process(
            dry_r,
            self.coeffs.sidechain_hpf_alpha,
            self.coeffs.sidechain_hpf_enabled,
        );

        let (fast_l, slow_l) = self.followers[0].update(sc_l, &self.coeffs);
        let (fast_r, slow_r) = self.followers[1].update(sc_r, &self.coeffs);

        let linked_fast = fast_l.max(fast_r);
        let linked_slow = slow_l.max(slow_r);
        let link = self.config.stereo_link;

        let eff_fast_l = fast_l + link * (linked_fast - fast_l);
        let eff_slow_l = slow_l + link * (linked_slow - slow_l);
        let eff_fast_r = fast_r + link * (linked_fast - fast_r);
        let eff_slow_r = slow_r + link * (linked_slow - slow_r);

        let (atk_db_l, sus_db_l, total_db_l, atk_diff_l, sus_diff_l) = self.gain_states[0].step(
            eff_fast_l,
            eff_slow_l,
            &self.config,
            self.coeffs.gain_smooth,
        );
        let (atk_db_r, sus_db_r, total_db_r, atk_diff_r, sus_diff_r) = self.gain_states[1].step(
            eff_fast_r,
            eff_slow_r,
            &self.config,
            self.coeffs.gain_smooth,
        );

        let shaped_l = dry_l * db_to_linear(total_db_l);
        let shaped_r = dry_r * db_to_linear(total_db_r);
        let mixed_l =
            (dry_l + self.config.dry_wet_mix * (shaped_l - dry_l)) * self.coeffs.output_trim_linear;
        let mixed_r =
            (dry_r + self.config.dry_wet_mix * (shaped_r - dry_r)) * self.coeffs.output_trim_linear;

        let (out_l, clipped_l) = apply_output_guard(
            mixed_l,
            self.config.soft_clip_enabled,
            self.config.soft_clip_threshold,
        );
        let (out_r, clipped_r) = apply_output_guard(
            mixed_r,
            self.config.soft_clip_enabled,
            self.config.soft_clip_threshold,
        );

        let peak = out_l.abs().max(out_r.abs());
        if peak > self.telemetry.output_peak_linear {
            self.telemetry.output_peak_linear = peak;
            self.telemetry.output_peak_dbfs = linear_to_dbfs(peak);
        }
        self.telemetry.attack_gain_db = 0.5 * (atk_db_l + atk_db_r);
        self.telemetry.sustain_gain_db = 0.5 * (sus_db_l + sus_db_r);
        self.telemetry.total_gain_db = 0.5 * (total_db_l + total_db_r);
        self.telemetry.fast_envelope = linked_fast;
        self.telemetry.slow_envelope = linked_slow;
        self.telemetry.attack_diff = atk_diff_l.max(atk_diff_r);
        self.telemetry.sustain_diff = sus_diff_l.max(sus_diff_r);
        self.telemetry.soft_clip_active = clipped_l || clipped_r;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}

fn in_range_f32(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_GUARD_F32 {
        0.0
    } else {
        x
    }
}

fn apply_output_guard(sample: f32, enabled: bool, threshold: f32) -> (f32, bool) {
    let x = sanitize_sample(sample);
    if !enabled {
        return (x, false);
    }
    let abs_x = x.abs();
    let knee = threshold * SOFT_CLIP_KNEE_RATIO;
    if abs_x <= knee {
        return (x, false);
    }
    let headroom = (threshold - knee).max(1.0e-5);
    let excess = (abs_x - knee) / headroom;
    let shaped_mag = knee + headroom * tanh_f32(excess);
    let out = if x < 0.0 { -shaped_mag } else { shaped_mag };
    (sanitize_sample(out), true)
}

fn time_constant_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_samples = (sample_rate_hz as f64) * (time_ms as f64 * 0.001);
    if tau_samples <= 1.0e-9 {
        return 1.0;
    }
    let coeff = 1.0 - exp_f64(-1.0 / tau_samples);
    (coeff as f32).clamp(0.0, 1.0)
}

fn one_pole_hpf_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let omega = TAU_F64 * (cutoff_hz as f64) / (sample_rate_hz as f64);
    (exp_f64(-omega) as f32).clamp(0.0, 0.999_99)
}

fn db_to_linear(db: f32) -> f32 {
    let factor = (db as f64) * (LN_10 / 20.0);
    sanitize_sample(exp_f64(factor) as f32)
}

fn linear_to_dbfs(linear: f32) -> f32 {
    let mag = sanitize_sample(linear.abs());
    if mag <= 1.0e-6 {
        return SILENCE_DBFS;
    }
    let db = (20.0 * ln_f64(mag as f64) / LN_10) as f32;
    db.max(SILENCE_DBFS)
}

fn tanh_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 10.0 {
        return 1.0;
    }
    if x <= -10.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * (x as f64));
    ((e2 - 1.0) / (e2 + 1.0)) as f32
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_nan() {
            1.0
        } else if x > 0.0 {
            f64::MAX
        } else {
            0.0
        };
    }
    let clamped = x.clamp(-700.0, 700.0);
    let scaled = clamped / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = clamped - (k as f64) * LN_2;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0
                                + r * (1.0 / 5_040.0 + r * (1.0 / 40_320.0 + r / 362_880.0))))))));
    let pow2_k = f64::from_bits(((1023 + k) as u64) << 52);
    pow2_k * poly
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -276.310_211_159_285_5;
    }
    let mut val = x;
    let mut exp_adjust = 0_i32;
    if (val.to_bits() >> 52) & 0x7ff == 0 {
        val *= 4_503_599_627_370_496.0;
        exp_adjust = -52;
    }
    let bits = val.to_bits();
    let mut exp = (((bits >> 52) & 0x7ff) as i32) - 1023 + exp_adjust;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
    if m > SQRT_2_F64 {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let series = u
        * (1.0
            + u2 * (1.0 / 3.0
                + u2 * (1.0 / 5.0 + u2 * (1.0 / 7.0 + u2 * (1.0 / 9.0 + u2 * (1.0 / 11.0))))));
    2.0 * series + (exp as f64) * LN_2
}

#[cfg(test)]
mod tests;
