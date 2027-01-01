#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    LinkedRms,
    Independent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoftLimitMode {
    Off,
    SoftKnee,
    SoftTanh,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransientEnvelopeError {
    InvalidSampleRate,
    InvalidAttackDb,
    InvalidSustainDb,
    InvalidOutputGainDb,
    InvalidTimeConstant,
    InvalidTimeOrdering,
    InvalidSensitivity,
    InvalidStereoLink,
    InvalidMix,
    InvalidSoftLimitCeilingDb,
    InvalidSoftLimitKneeDb,
    InvalidSmoothMs,
    StereoLengthMismatch,
    InterleavedOddLength,
}

impl TransientEnvelopeError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidAttackDb => "起音塑形增益必须为有限值且位于 -24 dB 至 24 dB 之间",
            Self::InvalidSustainDb => "延音塑形增益必须为有限值且位于 -24 dB 至 24 dB 之间",
            Self::InvalidOutputGainDb => "输出增益必须为有限值且位于 -24 dB 至 24 dB 之间",
            Self::InvalidTimeConstant => "包络时间常数必须为有限正数且位于允许范围内",
            Self::InvalidTimeOrdering => "快包络时间常数必须小于慢包络时间常数",
            Self::InvalidSensitivity => "检波灵敏度必须为有限值且位于 0.1 至 4.0 之间",
            Self::InvalidStereoLink => "立体声联动系数必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿混合比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidSoftLimitCeilingDb => "软限幅上限必须为有限值且位于 -12 dB 至 0 dB 之间",
            Self::InvalidSoftLimitKneeDb => "软限幅拐点宽度必须为有限值且位于 0.5 dB 至 12 dB 之间",
            Self::InvalidSmoothMs => "参数平滑时间必须为有限值且位于 0.05 ms 至 200 ms 之间",
            Self::StereoLengthMismatch => "立体声左右声道缓冲区长度必须完全一致",
            Self::InterleavedOddLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl core::fmt::Display for TransientEnvelopeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for TransientEnvelopeError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientEnvelopeConfig {
    pub sample_rate_hz: f64,
    pub attack_db: f64,
    pub sustain_db: f64,
    pub output_gain_db: f64,
    pub fast_attack_ms: f64,
    pub fast_release_ms: f64,
    pub slow_attack_ms: f64,
    pub slow_release_ms: f64,
    pub sensitivity: f64,
    pub stereo_link: f64,
    pub stereo_link_mode: StereoLinkMode,
    pub mix: f64,
    pub bypass: bool,
    pub smooth_ms: f64,
    pub soft_limit_mode: SoftLimitMode,
    pub soft_limit_ceiling_db: f64,
    pub soft_limit_knee_db: f64,
}

impl TransientEnvelopeConfig {
    pub fn default_balanced(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_db: 0.0,
            sustain_db: 0.0,
            output_gain_db: 0.0,
            fast_attack_ms: 0.5,
            fast_release_ms: 15.0,
            slow_attack_ms: 15.0,
            slow_release_ms: 140.0,
            sensitivity: 1.0,
            stereo_link: 1.0,
            stereo_link_mode: StereoLinkMode::LinkedMax,
            mix: 1.0,
            bypass: false,
            smooth_ms: 5.0,
            soft_limit_mode: SoftLimitMode::SoftKnee,
            soft_limit_ceiling_db: -0.3,
            soft_limit_knee_db: 3.0,
        }
    }

    pub fn drum_punch(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_db: 6.0,
            sustain_db: -3.0,
            output_gain_db: -1.0,
            fast_attack_ms: 0.4,
            fast_release_ms: 12.0,
            slow_attack_ms: 12.0,
            slow_release_ms: 120.0,
            sensitivity: 1.25,
            stereo_link: 0.9,
            stereo_link_mode: StereoLinkMode::LinkedMax,
            mix: 1.0,
            bypass: false,
            smooth_ms: 4.0,
            soft_limit_mode: SoftLimitMode::SoftKnee,
            soft_limit_ceiling_db: -0.5,
            soft_limit_knee_db: 3.0,
        }
    }

    pub fn sustain_tame(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_db: 0.0,
            sustain_db: -9.0,
            output_gain_db: 0.0,
            fast_attack_ms: 0.6,
            fast_release_ms: 18.0,
            slow_attack_ms: 18.0,
            slow_release_ms: 180.0,
            sensitivity: 1.1,
            stereo_link: 1.0,
            stereo_link_mode: StereoLinkMode::LinkedRms,
            mix: 1.0,
            bypass: false,
            smooth_ms: 5.0,
            soft_limit_mode: SoftLimitMode::SoftKnee,
            soft_limit_ceiling_db: -0.3,
            soft_limit_knee_db: 3.0,
        }
    }

    pub fn room_bloom(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_db: -2.0,
            sustain_db: 7.5,
            output_gain_db: -1.5,
            fast_attack_ms: 0.8,
            fast_release_ms: 20.0,
            slow_attack_ms: 20.0,
            slow_release_ms: 220.0,
            sensitivity: 1.0,
            stereo_link: 0.85,
            stereo_link_mode: StereoLinkMode::LinkedRms,
            mix: 0.85,
            bypass: false,
            smooth_ms: 6.0,
            soft_limit_mode: SoftLimitMode::SoftTanh,
            soft_limit_ceiling_db: -0.3,
            soft_limit_knee_db: 3.0,
        }
    }

    pub fn validate(&self) -> Result<(), TransientEnvelopeError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TransientEnvelopeError::InvalidSampleRate);
        }
        if !self.attack_db.is_finite()
            || self.attack_db < MIN_SHAPE_DB
            || self.attack_db > MAX_SHAPE_DB
        {
            return Err(TransientEnvelopeError::InvalidAttackDb);
        }
        if !self.sustain_db.is_finite()
            || self.sustain_db < MIN_SHAPE_DB
            || self.sustain_db > MAX_SHAPE_DB
        {
            return Err(TransientEnvelopeError::InvalidSustainDb);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(TransientEnvelopeError::InvalidOutputGainDb);
        }
        if !self.fast_attack_ms.is_finite()
            || self.fast_attack_ms < MIN_FAST_ATTACK_MS
            || self.fast_attack_ms > MAX_FAST_ATTACK_MS
            || !self.fast_release_ms.is_finite()
            || self.fast_release_ms < MIN_FAST_RELEASE_MS
            || self.fast_release_ms > MAX_FAST_RELEASE_MS
            || !self.slow_attack_ms.is_finite()
            || self.slow_attack_ms < MIN_SLOW_ATTACK_MS
            || self.slow_attack_ms > MAX_SLOW_ATTACK_MS
            || !self.slow_release_ms.is_finite()
            || self.slow_release_ms < MIN_SLOW_RELEASE_MS
            || self.slow_release_ms > MAX_SLOW_RELEASE_MS
        {
            return Err(TransientEnvelopeError::InvalidTimeConstant);
        }
        if self.fast_attack_ms >= self.slow_attack_ms
            || self.fast_release_ms >= self.slow_release_ms
        {
            return Err(TransientEnvelopeError::InvalidTimeOrdering);
        }
        if !self.sensitivity.is_finite()
            || self.sensitivity < MIN_SENSITIVITY
            || self.sensitivity > MAX_SENSITIVITY
        {
            return Err(TransientEnvelopeError::InvalidSensitivity);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(TransientEnvelopeError::InvalidStereoLink);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TransientEnvelopeError::InvalidMix);
        }
        if !self.soft_limit_ceiling_db.is_finite()
            || self.soft_limit_ceiling_db < MIN_CEILING_DB
            || self.soft_limit_ceiling_db > MAX_CEILING_DB
        {
            return Err(TransientEnvelopeError::InvalidSoftLimitCeilingDb);
        }
        if !self.soft_limit_knee_db.is_finite()
            || self.soft_limit_knee_db < MIN_KNEE_DB
            || self.soft_limit_knee_db > MAX_KNEE_DB
        {
            return Err(TransientEnvelopeError::InvalidSoftLimitKneeDb);
        }
        if !self.smooth_ms.is_finite()
            || self.smooth_ms < MIN_SMOOTH_MS
            || self.smooth_ms > MAX_SMOOTH_MS
        {
            return Err(TransientEnvelopeError::InvalidSmoothMs);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientEnvelopeTelemetry {
    pub processed_frames: u64,
    pub attack_gain_db_peak: f64,
    pub sustain_gain_db_peak: f64,
    pub output_peak_linear: f64,
    pub sanitized_non_finite_count: u64,
    pub flushed_denormal_count: u64,
    pub limited_sample_count: u64,
}

impl TransientEnvelopeTelemetry {
    pub fn zeroed() -> Self {
        Self {
            processed_frames: 0,
            attack_gain_db_peak: 0.0,
            sustain_gain_db_peak: 0.0,
            output_peak_linear: 0.0,
            sanitized_non_finite_count: 0,
            flushed_denormal_count: 0,
            limited_sample_count: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct DualEnvelopeFollower {
    fast_env: f64,
    slow_env: f64,
    sustain_ref: f64,
}

impl DualEnvelopeFollower {
    fn new() -> Self {
        Self {
            fast_env: 0.0,
            slow_env: 0.0,
            sustain_ref: 0.0,
        }
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.sustain_ref = 0.0;
    }

    fn step(
        &mut self,
        level: f64,
        fast_att: f64,
        fast_rel: f64,
        slow_att: f64,
        slow_rel: f64,
        ref_rel: f64,
        flushed_denormals: &mut u64,
    ) -> (f64, f64) {
        let fast_coeff = if level > self.fast_env {
            fast_att
        } else {
            fast_rel
        };
        let slow_coeff = if level > self.slow_env {
            slow_att
        } else {
            slow_rel
        };
        self.fast_env = flush_denormal(
            self.fast_env * fast_coeff + level * (1.0 - fast_coeff),
            flushed_denormals,
        );
        self.slow_env = flush_denormal(
            self.slow_env * slow_coeff + level * (1.0 - slow_coeff),
            flushed_denormals,
        );
        let ref_coeff = if self.slow_env > self.sustain_ref {
            slow_att
        } else {
            ref_rel
        };
        self.sustain_ref = flush_denormal(
            self.sustain_ref * ref_coeff + self.slow_env * (1.0 - ref_coeff),
            flushed_denormals,
        );

        let denom = self.slow_env + ENV_EPSILON;
        let raw_attack = (self.fast_env - self.slow_env) / denom;
        let attack_activity = clamp_f64(raw_attack, 0.0, 1.0);

        let tail_diff = (self.slow_env - self.fast_env) / (self.sustain_ref + ENV_EPSILON);
        let sustain_activity = clamp_f64(tail_diff, 0.0, 1.0);

        (attack_activity, sustain_activity)
    }
}

#[derive(Clone, Copy, Debug)]
struct CoeffCache {
    fast_att: f64,
    fast_rel: f64,
    slow_att: f64,
    slow_rel: f64,
    ref_rel: f64,
    smooth_coeff: f64,
    ceiling_linear: f64,
    knee_width_linear: f64,
}

impl CoeffCache {
    fn from_config(cfg: &TransientEnvelopeConfig) -> Self {
        let ceiling_linear = db_to_linear(cfg.soft_limit_ceiling_db);
        let knee_start_linear = db_to_linear(cfg.soft_limit_ceiling_db - cfg.soft_limit_knee_db);
        let knee_width_linear = max_f64(ceiling_linear - knee_start_linear, ENV_EPSILON);
        Self {
            fast_att: time_ms_to_coeff(cfg.fast_attack_ms, cfg.sample_rate_hz),
            fast_rel: time_ms_to_coeff(cfg.fast_release_ms, cfg.sample_rate_hz),
            slow_att: time_ms_to_coeff(cfg.slow_attack_ms, cfg.sample_rate_hz),
            slow_rel: time_ms_to_coeff(cfg.slow_release_ms, cfg.sample_rate_hz),
            ref_rel: time_ms_to_coeff(cfg.slow_release_ms * 2.5, cfg.sample_rate_hz),
            smooth_coeff: time_ms_to_coeff(cfg.smooth_ms, cfg.sample_rate_hz),
            ceiling_linear,
            knee_width_linear,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TransientShaperEnvelopeDsp {
    config: TransientEnvelopeConfig,
    coeffs: CoeffCache,
    left_det: DualEnvelopeFollower,
    right_det: DualEnvelopeFollower,
    linked_det: DualEnvelopeFollower,
    current_attack_db: f64,
    current_sustain_db: f64,
    current_output_db: f64,
    current_mix: f64,
    left_gain_db: f64,
    right_gain_db: f64,
    bypass_blend: f64,
    telemetry: TransientEnvelopeTelemetry,
}

impl TransientShaperEnvelopeDsp {
    pub fn new(config: TransientEnvelopeConfig) -> Result<Self, TransientEnvelopeError> {
        config.validate()?;
        let coeffs = CoeffCache::from_config(&config);
        let initial_bypass = if config.bypass { 1.0 } else { 0.0 };
        Ok(Self {
            config,
            coeffs,
            left_det: DualEnvelopeFollower::new(),
            right_det: DualEnvelopeFollower::new(),
            linked_det: DualEnvelopeFollower::new(),
            current_attack_db: config.attack_db,
            current_sustain_db: config.sustain_db,
            current_output_db: config.output_gain_db,
            current_mix: config.mix,
            left_gain_db: 0.0,
            right_gain_db: 0.0,
            bypass_blend: initial_bypass,
            telemetry: TransientEnvelopeTelemetry::zeroed(),
        })
    }

    pub fn config(&self) -> TransientEnvelopeConfig {
        self.config
    }

    pub fn telemetry(&self) -> TransientEnvelopeTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = TransientEnvelopeTelemetry::zeroed();
    }

    pub fn reset(&mut self) {
        self.left_det.reset();
        self.right_det.reset();
        self.linked_det.reset();
        self.left_gain_db = 0.0;
        self.right_gain_db = 0.0;
        self.current_attack_db = self.config.attack_db;
        self.current_sustain_db = self.config.sustain_db;
        self.current_output_db = self.config.output_gain_db;
        self.current_mix = self.config.mix;
        self.bypass_blend = if self.config.bypass { 1.0 } else { 0.0 };
        self.telemetry = TransientEnvelopeTelemetry::zeroed();
    }

    pub fn set_config(
        &mut self,
        config: TransientEnvelopeConfig,
    ) -> Result<(), TransientEnvelopeError> {
        config.validate()?;
        self.config = config;
        self.coeffs = CoeffCache::from_config(&config);
        Ok(())
    }

    pub fn set_attack_db(&mut self, attack_db: f64) -> Result<(), TransientEnvelopeError> {
        if !attack_db.is_finite() || attack_db < MIN_SHAPE_DB || attack_db > MAX_SHAPE_DB {
            return Err(TransientEnvelopeError::InvalidAttackDb);
        }
        self.config.attack_db = attack_db;
        Ok(())
    }

    pub fn set_sustain_db(&mut self, sustain_db: f64) -> Result<(), TransientEnvelopeError> {
        if !sustain_db.is_finite() || sustain_db < MIN_SHAPE_DB || sustain_db > MAX_SHAPE_DB {
            return Err(TransientEnvelopeError::InvalidSustainDb);
        }
        self.config.sustain_db = sustain_db;
        Ok(())
    }

    pub fn set_output_gain_db(
        &mut self,
        output_gain_db: f64,
    ) -> Result<(), TransientEnvelopeError> {
        if !output_gain_db.is_finite()
            || output_gain_db < MIN_OUTPUT_GAIN_DB
            || output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(TransientEnvelopeError::InvalidOutputGainDb);
        }
        self.config.output_gain_db = output_gain_db;
        Ok(())
    }

    pub fn set_stereo_link(&mut self, stereo_link: f64) -> Result<(), TransientEnvelopeError> {
        if !stereo_link.is_finite() || stereo_link < 0.0 || stereo_link > 1.0 {
            return Err(TransientEnvelopeError::InvalidStereoLink);
        }
        self.config.stereo_link = stereo_link;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), TransientEnvelopeError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(TransientEnvelopeError::InvalidMix);
        }
        self.config.mix = mix;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn process_mono_sample(&mut self, input: f64) -> f64 {
        let (out, _) = self.process_stereo_sample(input, input);
        out
    }

    pub fn process_stereo_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_sample(
            left,
            &mut self.telemetry.sanitized_non_finite_count,
            &mut self.telemetry.flushed_denormal_count,
        );
        let in_r = sanitize_sample(
            right,
            &mut self.telemetry.sanitized_non_finite_count,
            &mut self.telemetry.flushed_denormal_count,
        );

        let sc = self.coeffs.smooth_coeff;
        self.current_attack_db = self.current_attack_db * sc + self.config.attack_db * (1.0 - sc);
        self.current_sustain_db =
            self.current_sustain_db * sc + self.config.sustain_db * (1.0 - sc);
        self.current_output_db =
            self.current_output_db * sc + self.config.output_gain_db * (1.0 - sc);
        self.current_mix = self.current_mix * sc + self.config.mix * (1.0 - sc);
        let bypass_target = if self.config.bypass { 1.0 } else { 0.0 };
        self.bypass_blend = self.bypass_blend * sc + bypass_target * (1.0 - sc);

        let abs_l = abs_f64(in_l);
        let abs_r = abs_f64(in_r);

        let (att_l_ind, sus_l_ind) = self.left_det.step(
            abs_l,
            self.coeffs.fast_att,
            self.coeffs.fast_rel,
            self.coeffs.slow_att,
            self.coeffs.slow_rel,
            self.coeffs.ref_rel,
            &mut self.telemetry.flushed_denormal_count,
        );
        let (att_r_ind, sus_r_ind) = self.right_det.step(
            abs_r,
            self.coeffs.fast_att,
            self.coeffs.fast_rel,
            self.coeffs.slow_att,
            self.coeffs.slow_rel,
            self.coeffs.ref_rel,
            &mut self.telemetry.flushed_denormal_count,
        );

        let linked_level = match self.config.stereo_link_mode {
            StereoLinkMode::LinkedMax => max_f64(abs_l, abs_r),
            StereoLinkMode::LinkedRms => sqrt_core(0.5 * (abs_l * abs_l + abs_r * abs_r)),
            StereoLinkMode::Independent => 0.5 * (abs_l + abs_r),
        };
        let (att_link, sus_link) = self.linked_det.step(
            linked_level,
            self.coeffs.fast_att,
            self.coeffs.fast_rel,
            self.coeffs.slow_att,
            self.coeffs.slow_rel,
            self.coeffs.ref_rel,
            &mut self.telemetry.flushed_denormal_count,
        );

        let link = match self.config.stereo_link_mode {
            StereoLinkMode::Independent => 0.0,
            StereoLinkMode::LinkedMax | StereoLinkMode::LinkedRms => self.config.stereo_link,
        };

        let sens = self.config.sensitivity;
        let att_l = clamp_f64(
            (att_l_ind * (1.0 - link) + att_link * link) * sens,
            0.0,
            1.0,
        );
        let att_r = clamp_f64(
            (att_r_ind * (1.0 - link) + att_link * link) * sens,
            0.0,
            1.0,
        );
        let sus_l = clamp_f64(
            (sus_l_ind * (1.0 - link) + sus_link * link) * sens,
            0.0,
            1.0,
        );
        let sus_r = clamp_f64(
            (sus_r_ind * (1.0 - link) + sus_link * link) * sens,
            0.0,
            1.0,
        );

        let att_db_l = att_l * self.current_attack_db;
        let att_db_r = att_r * self.current_attack_db;
        let sus_db_l = sus_l * self.current_sustain_db;
        let sus_db_r = sus_r * self.current_sustain_db;

        let target_gain_db_l = att_db_l + sus_db_l;
        let target_gain_db_r = att_db_r + sus_db_r;

        self.left_gain_db = flush_denormal(
            self.left_gain_db * sc + target_gain_db_l * (1.0 - sc),
            &mut self.telemetry.flushed_denormal_count,
        );
        self.right_gain_db = flush_denormal(
            self.right_gain_db * sc + target_gain_db_r * (1.0 - sc),
            &mut self.telemetry.flushed_denormal_count,
        );

        let out_gain = db_to_linear(self.current_output_db);
        let wet_l = in_l * db_to_linear(self.left_gain_db) * out_gain;
        let wet_r = in_r * db_to_linear(self.right_gain_db) * out_gain;

        let mixed_l = in_l * (1.0 - self.current_mix) + wet_l * self.current_mix;
        let mixed_r = in_r * (1.0 - self.current_mix) + wet_r * self.current_mix;

        let out_l_pre = mixed_l * (1.0 - self.bypass_blend) + in_l * self.bypass_blend;
        let out_r_pre = mixed_r * (1.0 - self.bypass_blend) + in_r * self.bypass_blend;

        let (out_l, lim_l) = apply_soft_limit(
            out_l_pre,
            self.config.soft_limit_mode,
            self.coeffs.ceiling_linear,
            self.coeffs.knee_width_linear,
        );
        let (out_r, lim_r) = apply_soft_limit(
            out_r_pre,
            self.config.soft_limit_mode,
            self.coeffs.ceiling_linear,
            self.coeffs.knee_width_linear,
        );

        let final_l = flush_denormal(out_l, &mut self.telemetry.flushed_denormal_count);
        let final_r = flush_denormal(out_r, &mut self.telemetry.flushed_denormal_count);

        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        if lim_l {
            self.telemetry.limited_sample_count =
                self.telemetry.limited_sample_count.saturating_add(1);
        }
        if lim_r {
            self.telemetry.limited_sample_count =
                self.telemetry.limited_sample_count.saturating_add(1);
        }
        let att_peak_frame = max_abs_signed(att_db_l, att_db_r);
        if abs_f64(att_peak_frame) > abs_f64(self.telemetry.attack_gain_db_peak) {
            self.telemetry.attack_gain_db_peak = att_peak_frame;
        }
        let sus_peak_frame = max_abs_signed(sus_db_l, sus_db_r);
        if abs_f64(sus_peak_frame) > abs_f64(self.telemetry.sustain_gain_db_peak) {
            self.telemetry.sustain_gain_db_peak = sus_peak_frame;
        }
        let peak_out = max_f64(abs_f64(final_l), abs_f64(final_r));
        if peak_out > self.telemetry.output_peak_linear {
            self.telemetry.output_peak_linear = peak_out;
        }

        (final_l, final_r)
    }

    pub fn process_mono_block(
        &mut self,
        samples: &mut [f64],
    ) -> Result<(), TransientEnvelopeError> {
        for sample in samples.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TransientEnvelopeError> {
        if left.len() != right.len() {
            return Err(TransientEnvelopeError::StereoLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        buffer: &mut [f64],
    ) -> Result<(), TransientEnvelopeError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(TransientEnvelopeError::InterleavedOddLength);
        }
        let frames = buffer.len() / 2;
        for idx in 0..frames {
            let l_idx = idx * 2;
            let r_idx = l_idx + 1;
            let (out_l, out_r) = self.process_stereo_sample(buffer[l_idx], buffer[r_idx]);
            buffer[l_idx] = out_l;
            buffer[r_idx] = out_r;
        }
        Ok(())
    }
}

const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_SHAPE_DB: f64 = -24.0;
const MAX_SHAPE_DB: f64 = 24.0;
const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_FAST_ATTACK_MS: f64 = 0.05;
const MAX_FAST_ATTACK_MS: f64 = 20.0;
const MIN_FAST_RELEASE_MS: f64 = 1.0;
const MAX_FAST_RELEASE_MS: f64 = 200.0;
const MIN_SLOW_ATTACK_MS: f64 = 2.0;
const MAX_SLOW_ATTACK_MS: f64 = 500.0;
const MIN_SLOW_RELEASE_MS: f64 = 20.0;
const MAX_SLOW_RELEASE_MS: f64 = 2000.0;
const MIN_SENSITIVITY: f64 = 0.1;
const MAX_SENSITIVITY: f64 = 4.0;
const MIN_CEILING_DB: f64 = -12.0;
const MAX_CEILING_DB: f64 = 0.0;
const MIN_KNEE_DB: f64 = 0.5;
const MAX_KNEE_DB: f64 = 12.0;
const MIN_SMOOTH_MS: f64 = 0.05;
const MAX_SMOOTH_MS: f64 = 200.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const ENV_EPSILON: f64 = 1.0e-9;
const LN2: f64 = core::f64::consts::LN_2;
const LN10_OVER_20: f64 = 0.11512925464970229;

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn max_abs_signed(a: f64, b: f64) -> f64 {
    if abs_f64(a) >= abs_f64(b) { a } else { b }
}

fn flush_denormal(x: f64, counter: &mut u64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x != 0.0 && abs_f64(x) < DENORMAL_THRESHOLD {
        *counter = counter.saturating_add(1);
        0.0
    } else {
        x
    }
}

fn sanitize_sample(x: f64, non_finite_count: &mut u64, denormal_count: &mut u64) -> f64 {
    if !x.is_finite() {
        *non_finite_count = non_finite_count.saturating_add(1);
        return 0.0;
    }
    flush_denormal(x, denormal_count)
}

fn apply_soft_limit(x: f64, mode: SoftLimitMode, ceiling: f64, knee_width: f64) -> (f64, bool) {
    match mode {
        SoftLimitMode::Off => (x, false),
        SoftLimitMode::SoftTanh => {
            let abs_x = abs_f64(x);
            if abs_x <= ENV_EPSILON {
                return (x, false);
            }
            let ratio = x / ceiling;
            let shaped = ceiling * tanh_core(ratio);
            let engaged = abs_x > ceiling * 0.75;
            (shaped, engaged)
        }
        SoftLimitMode::SoftKnee => {
            let sign = if x < 0.0 { -1.0 } else { 1.0 };
            let abs_x = abs_f64(x);
            let threshold = max_f64(ceiling - knee_width, 0.0);
            if abs_x <= threshold {
                (x, false)
            } else {
                let excess = (abs_x - threshold) / knee_width;
                let compressed = threshold + knee_width * tanh_core(excess);
                (sign * compressed, true)
            }
        }
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = max_f64(time_ms * 0.001 * sample_rate_hz, 1.0);
    exp_core(-1.0 / samples)
}

fn db_to_linear(db: f64) -> f64 {
    exp_core(db * LN10_OVER_20)
}

fn exp_core(x: f64) -> f64 {
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k_float = clamped / LN2;
    let mut k = k_float as i32;
    if (k as f64) > k_float {
        k -= 1;
    }
    let r = clamped - (k as f64) * LN2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let exp_r = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    ldexp_pow2(exp_r, k)
}

fn ldexp_pow2(mut val: f64, mut exp: i32) -> f64 {
    while exp > 0 {
        val *= 2.0;
        exp -= 1;
    }
    while exp < 0 {
        val *= 0.5;
        exp += 1;
    }
    val
}

fn tanh_core(x: f64) -> f64 {
    if x > 10.0 {
        1.0
    } else if x < -10.0 {
        -1.0
    } else {
        let e2x = exp_core(2.0 * x);
        (e2x - 1.0) / (e2x + 1.0)
    }
}

fn sqrt_core(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x >= 1.0 { x * 0.5 } else { 1.0 };
    for _ in 0..12 {
        guess = 0.5 * (guess + x / guess);
    }
    guess
}

#[cfg(test)]
mod tests;
