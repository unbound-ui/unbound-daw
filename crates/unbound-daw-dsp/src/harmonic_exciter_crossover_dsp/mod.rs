#![no_std]

use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const FRAC_1_SQRT_2_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 20.0;
const MAX_CROSSOVER_RATIO: f32 = 0.45;
const MIN_CROSSOVER_GAP_HZ: f32 = 20.0;
const MIN_DC_CUTOFF_HZ: f32 = 5.0;
const MAX_DC_CUTOFF_HZ: f32 = 120.0;
const MAX_DRIVE: f32 = 24.0;
const MAX_BAND_GAIN_DB: f32 = 24.0;
const MIN_BAND_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_CEILING_DB: f32 = 0.0;
const MIN_OUTPUT_CEILING_DB: f32 = -24.0;
const MAX_SMOOTH_MS: f32 = 500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicExciterError {
    InvalidSampleRate,
    InvalidLowMidFrequency,
    InvalidMidHighFrequency,
    CrossoverFrequenciesTooClose,
    InvalidDcCutoffFrequency,
    InvalidDrive,
    InvalidEvenRatio,
    InvalidOddRatio,
    InvalidBandMix,
    InvalidBandGainDb,
    InvalidDryWetMix,
    InvalidOutputCeilingDb,
    InvalidSmoothingMs,
    BufferLengthMismatch,
    ChannelIndexOutOfRange,
}

impl HarmonicExciterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 至 384000 Hz 之间的有限值",
            Self::InvalidLowMidFrequency => "低中分频点必须是合法范围的有限频率值",
            Self::InvalidMidHighFrequency => "中高分频点必须是合法范围的有限频率值",
            Self::CrossoverFrequenciesTooClose => "低中分频点必须至少低于中高分频点 20 Hz",
            Self::InvalidDcCutoffFrequency => "直流消除高通截止频率必须在 5 至 120 Hz 之间",
            Self::InvalidDrive => "谐波驱动强度必须是 0 至 24 之间的有限值",
            Self::InvalidEvenRatio => "偶次谐波比例必须是 0 至 1 之间的有限值",
            Self::InvalidOddRatio => "奇次谐波比例必须是 0 至 1 之间的有限值",
            Self::InvalidBandMix => "频段干湿混合比例必须是 0 至 1 之间的有限值",
            Self::InvalidBandGainDb => "频段输出增益必须在 -24 至 24 dB 之间",
            Self::InvalidDryWetMix => "全局干湿混合比例必须是 0 至 1 之间的有限值",
            Self::InvalidOutputCeilingDb => "输出保护上限必须在 -24 至 0 dB 之间",
            Self::InvalidSmoothingMs => "参数平滑时间必须是 0 至 500 ms 之间的有限值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::ChannelIndexOutOfRange => "声道索引超出立体声范围",
        }
    }
}

impl fmt::Display for HarmonicExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for HarmonicExciterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverTopology {
    LinkwitzRiley4,
    ZeroPhaseComplement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectionMode {
    SoftClip,
    HardClip,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandExciterConfig {
    pub enabled: bool,
    pub drive: f32,
    pub even_ratio: f32,
    pub odd_ratio: f32,
    pub mix: f32,
    pub output_gain_db: f32,
}

impl BandExciterConfig {
    pub fn subtle(even_ratio: f32, odd_ratio: f32) -> Self {
        Self {
            enabled: true,
            drive: 1.5,
            even_ratio,
            odd_ratio,
            mix: 0.35,
            output_gain_db: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), HarmonicExciterError> {
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > MAX_DRIVE {
            return Err(HarmonicExciterError::InvalidDrive);
        }
        if !self.even_ratio.is_finite() || self.even_ratio < 0.0 || self.even_ratio > 1.0 {
            return Err(HarmonicExciterError::InvalidEvenRatio);
        }
        if !self.odd_ratio.is_finite() || self.odd_ratio < 0.0 || self.odd_ratio > 1.0 {
            return Err(HarmonicExciterError::InvalidOddRatio);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(HarmonicExciterError::InvalidBandMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_BAND_GAIN_DB
            || self.output_gain_db > MAX_BAND_GAIN_DB
        {
            return Err(HarmonicExciterError::InvalidBandGainDb);
        }
        Ok(())
    }
}

impl Default for BandExciterConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            drive: 1.0,
            even_ratio: 0.5,
            odd_ratio: 0.5,
            mix: 0.5,
            output_gain_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicExciterConfig {
    pub sample_rate: f32,
    pub low_mid_hz: f32,
    pub mid_high_hz: f32,
    pub dc_block_enabled: bool,
    pub dc_cutoff_hz: f32,
    pub dry_wet: f32,
    pub output_ceiling_db: f32,
    pub smoothing_ms: f32,
    pub topology: CrossoverTopology,
    pub protection: ProtectionMode,
    pub low: BandExciterConfig,
    pub mid: BandExciterConfig,
    pub high: BandExciterConfig,
}

impl HarmonicExciterConfig {
    pub fn mastering_default(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            low_mid_hz: 180.0,
            mid_high_hz: 3_200.0,
            dc_block_enabled: true,
            dc_cutoff_hz: 20.0,
            dry_wet: 0.5,
            output_ceiling_db: -0.3,
            smoothing_ms: 8.0,
            topology: CrossoverTopology::ZeroPhaseComplement,
            protection: ProtectionMode::SoftClip,
            low: BandExciterConfig::subtle(0.65, 0.25),
            mid: BandExciterConfig::subtle(0.45, 0.55),
            high: BandExciterConfig::subtle(0.75, 0.35),
        }
    }

    pub fn validate(&self) -> Result<(), HarmonicExciterError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(HarmonicExciterError::InvalidSampleRate);
        }
        let max_xover = self.sample_rate * MAX_CROSSOVER_RATIO;
        if !self.low_mid_hz.is_finite()
            || self.low_mid_hz < MIN_CROSSOVER_HZ
            || self.low_mid_hz >= max_xover
        {
            return Err(HarmonicExciterError::InvalidLowMidFrequency);
        }
        if !self.mid_high_hz.is_finite()
            || self.mid_high_hz < MIN_CROSSOVER_HZ
            || self.mid_high_hz > max_xover
        {
            return Err(HarmonicExciterError::InvalidMidHighFrequency);
        }
        if self.mid_high_hz - self.low_mid_hz < MIN_CROSSOVER_GAP_HZ {
            return Err(HarmonicExciterError::CrossoverFrequenciesTooClose);
        }
        if !self.dc_cutoff_hz.is_finite()
            || self.dc_cutoff_hz < MIN_DC_CUTOFF_HZ
            || self.dc_cutoff_hz > MAX_DC_CUTOFF_HZ
            || self.dc_cutoff_hz >= max_xover
        {
            return Err(HarmonicExciterError::InvalidDcCutoffFrequency);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(HarmonicExciterError::InvalidDryWetMix);
        }
        if !self.output_ceiling_db.is_finite()
            || self.output_ceiling_db < MIN_OUTPUT_CEILING_DB
            || self.output_ceiling_db > MAX_OUTPUT_CEILING_DB
        {
            return Err(HarmonicExciterError::InvalidOutputCeilingDb);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTH_MS
        {
            return Err(HarmonicExciterError::InvalidSmoothingMs);
        }
        self.low.validate()?;
        self.mid.validate()?;
        self.high.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ExciterTelemetry {
    pub frames_processed: u64,
    pub peak_input: f32,
    pub peak_output: f32,
    pub peak_dc_removed: f32,
    pub protected_samples: u64,
    pub sanitized_samples: u64,
}

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn lowpass(sample_rate: f64, cutoff_hz: f64, q: f64) -> Self {
        let w0 = TAU_F64 * cutoff_hz / sample_rate;
        let cos_w = cos_f64(w0);
        let alpha = sin_f64(w0) / (2.0 * q);
        let a0 = 1.0 + alpha;
        let one_minus = 1.0 - cos_w;
        Self {
            b0: (0.5 * one_minus) / a0,
            b1: one_minus / a0,
            b2: (0.5 * one_minus) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass(sample_rate: f64, cutoff_hz: f64, q: f64) -> Self {
        let w0 = TAU_F64 * cutoff_hz / sample_rate;
        let cos_w = cos_f64(w0);
        let alpha = sin_f64(w0) / (2.0 * q);
        let a0 = 1.0 + alpha;
        let one_plus = 1.0 + cos_w;
        Self {
            b0: (0.5 * one_plus) / a0,
            b1: (-one_plus) / a0,
            b2: (0.5 * one_plus) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn allpass_2nd(sample_rate: f64, cutoff_hz: f64, q: f64) -> Self {
        let w0 = TAU_F64 * cutoff_hz / sample_rate;
        let cos_w = cos_f64(w0);
        let alpha = sin_f64(w0) / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b0 = (1.0 - alpha) / a0;
        let b1 = (-2.0 * cos_w) / a0;
        Self {
            b0,
            b1,
            b2: 1.0,
            a1: b1,
            a2: b0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = if abs_f64(next_z1) < 1.0e-30 {
            0.0
        } else {
            next_z1
        };
        self.z2 = if abs_f64(next_z2) < 1.0e-30 {
            0.0
        } else {
            next_z2
        };
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct LinkwitzRiley4 {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
    ap_comp: Biquad,
}

impl LinkwitzRiley4 {
    fn new(sample_rate: f64, cutoff_hz: f64) -> Self {
        Self {
            lp1: Biquad::lowpass(sample_rate, cutoff_hz, FRAC_1_SQRT_2_F64),
            lp2: Biquad::lowpass(sample_rate, cutoff_hz, FRAC_1_SQRT_2_F64),
            hp1: Biquad::highpass(sample_rate, cutoff_hz, FRAC_1_SQRT_2_F64),
            hp2: Biquad::highpass(sample_rate, cutoff_hz, FRAC_1_SQRT_2_F64),
            ap_comp: Biquad::allpass_2nd(sample_rate, cutoff_hz, FRAC_1_SQRT_2_F64),
        }
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
        self.ap_comp.reset();
    }

    fn split_lr4(&mut self, input: f64) -> (f64, f64) {
        let lp = self.lp2.process(self.lp1.process(input));
        let hp = self.hp2.process(self.hp1.process(input));
        (lp, hp)
    }

    fn split_complement(&mut self, input: f64) -> (f64, f64) {
        let lp = self.lp2.process(self.lp1.process(input));
        let aligned = self.ap_comp.process(input);
        let hp = aligned - lp;
        (lp, hp)
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    pole: f64,
    x_prev: f64,
    y_prev: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64, cutoff_hz: f64) -> Self {
        let w = TAU_F64 * cutoff_hz / sample_rate;
        let pole = exp_f64(-w).clamp(0.9, 0.9999);
        Self {
            pole,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let y = input - self.x_prev + self.pole * self.y_prev;
        self.x_prev = input;
        self.y_prev = if abs_f64(y) < 1.0e-30 { 0.0 } else { y };
        self.y_prev
    }
}

#[derive(Debug, Clone, Copy)]
struct SmoothParam {
    current: f64,
    target: f64,
    coeff: f64,
}

impl SmoothParam {
    fn new(initial: f64, coeff: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn set_target(&mut self, target: f64, coeff: f64) {
        self.target = target;
        self.coeff = coeff;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        let delta = self.target - self.current;
        if abs_f64(delta) < 1.0e-12 {
            self.current = self.target;
        } else {
            self.current += (1.0 - self.coeff) * delta;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    xover_low_mid: LinkwitzRiley4,
    xover_mid_high: LinkwitzRiley4,
    low_phase_align: Biquad,
    dc_low: DcBlocker,
    dc_mid: DcBlocker,
    dc_high: DcBlocker,
    dc_out: DcBlocker,
}

impl ChannelState {
    fn new(config: &HarmonicExciterConfig) -> Self {
        let sr = config.sample_rate as f64;
        Self {
            xover_low_mid: LinkwitzRiley4::new(sr, config.low_mid_hz as f64),
            xover_mid_high: LinkwitzRiley4::new(sr, config.mid_high_hz as f64),
            low_phase_align: Biquad::allpass_2nd(sr, config.mid_high_hz as f64, FRAC_1_SQRT_2_F64),
            dc_low: DcBlocker::new(sr, config.dc_cutoff_hz as f64),
            dc_mid: DcBlocker::new(sr, config.dc_cutoff_hz as f64),
            dc_high: DcBlocker::new(sr, config.dc_cutoff_hz as f64),
            dc_out: DcBlocker::new(sr, config.dc_cutoff_hz as f64),
        }
    }

    fn reset(&mut self) {
        self.xover_low_mid.reset();
        self.xover_mid_high.reset();
        self.low_phase_align.reset();
        self.dc_low.reset();
        self.dc_mid.reset();
        self.dc_high.reset();
        self.dc_out.reset();
    }

    fn split_bands(&mut self, input: f64, topology: CrossoverTopology) -> (f64, f64, f64) {
        match topology {
            CrossoverTopology::LinkwitzRiley4 => {
                let (low_raw, rest) = self.xover_low_mid.split_lr4(input);
                let low = self.low_phase_align.process(low_raw);
                let (mid, high) = self.xover_mid_high.split_lr4(rest);
                (low, mid, high)
            }
            CrossoverTopology::ZeroPhaseComplement => {
                let (low_raw, rest) = self.xover_low_mid.split_complement(input);
                let low = self.low_phase_align.process(low_raw);
                let (mid, high) = self.xover_mid_high.split_complement(rest);
                (low, mid, high)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct HarmonicExciterProcessor {
    config: HarmonicExciterConfig,
    channels: [ChannelState; 2],
    dry_wet_smooth: SmoothParam,
    ceiling_smooth: SmoothParam,
    band_drive_smooth: [SmoothParam; 3],
    band_even_smooth: [SmoothParam; 3],
    band_odd_smooth: [SmoothParam; 3],
    band_mix_smooth: [SmoothParam; 3],
    band_gain_smooth: [SmoothParam; 3],
    telemetry: ExciterTelemetry,
}

impl HarmonicExciterProcessor {
    pub fn new(config: HarmonicExciterConfig) -> Result<Self, HarmonicExciterError> {
        config.validate()?;
        let coeff = smoothing_coeff(config.sample_rate as f64, config.smoothing_ms as f64);
        let bands = [config.low, config.mid, config.high];
        let mut band_drive_smooth = [SmoothParam::new(0.0, coeff); 3];
        let mut band_even_smooth = [SmoothParam::new(0.0, coeff); 3];
        let mut band_odd_smooth = [SmoothParam::new(0.0, coeff); 3];
        let mut band_mix_smooth = [SmoothParam::new(0.0, coeff); 3];
        let mut band_gain_smooth = [SmoothParam::new(1.0, coeff); 3];
        for (idx, band) in bands.iter().enumerate() {
            band_drive_smooth[idx] = SmoothParam::new(band.drive as f64, coeff);
            band_even_smooth[idx] = SmoothParam::new(band.even_ratio as f64, coeff);
            band_odd_smooth[idx] = SmoothParam::new(band.odd_ratio as f64, coeff);
            band_mix_smooth[idx] = SmoothParam::new(band.mix as f64, coeff);
            band_gain_smooth[idx] =
                SmoothParam::new(db_to_linear_f64(band.output_gain_db as f64), coeff);
        }
        let ch = ChannelState::new(&config);
        Ok(Self {
            config,
            channels: [ch, ch],
            dry_wet_smooth: SmoothParam::new(config.dry_wet as f64, coeff),
            ceiling_smooth: SmoothParam::new(
                db_to_linear_f64(config.output_ceiling_db as f64),
                coeff,
            ),
            band_drive_smooth,
            band_even_smooth,
            band_odd_smooth,
            band_mix_smooth,
            band_gain_smooth,
            telemetry: ExciterTelemetry::default(),
        })
    }

    pub fn config(&self) -> HarmonicExciterConfig {
        self.config
    }

    pub fn telemetry(&self) -> ExciterTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = ExciterTelemetry::default();
    }

    pub fn set_config(
        &mut self,
        config: HarmonicExciterConfig,
    ) -> Result<(), HarmonicExciterError> {
        config.validate()?;
        let rebuild_filters = config.sample_rate != self.config.sample_rate
            || config.low_mid_hz != self.config.low_mid_hz
            || config.mid_high_hz != self.config.mid_high_hz
            || config.dc_cutoff_hz != self.config.dc_cutoff_hz;
        self.config = config;
        let coeff = smoothing_coeff(config.sample_rate as f64, config.smoothing_ms as f64);
        self.dry_wet_smooth.set_target(config.dry_wet as f64, coeff);
        self.ceiling_smooth
            .set_target(db_to_linear_f64(config.output_ceiling_db as f64), coeff);
        let bands = [config.low, config.mid, config.high];
        for (idx, band) in bands.iter().enumerate() {
            self.band_drive_smooth[idx].set_target(band.drive as f64, coeff);
            self.band_even_smooth[idx].set_target(band.even_ratio as f64, coeff);
            self.band_odd_smooth[idx].set_target(band.odd_ratio as f64, coeff);
            self.band_mix_smooth[idx].set_target(band.mix as f64, coeff);
            self.band_gain_smooth[idx]
                .set_target(db_to_linear_f64(band.output_gain_db as f64), coeff);
        }
        if rebuild_filters {
            let ch = ChannelState::new(&config);
            self.channels = [ch, ch];
        }
        Ok(())
    }

    pub fn set_band_config(
        &mut self,
        band_index: usize,
        band: BandExciterConfig,
    ) -> Result<(), HarmonicExciterError> {
        band.validate()?;
        let mut next = self.config;
        match band_index {
            0 => next.low = band,
            1 => next.mid = band,
            2 => next.high = band,
            _ => return Err(HarmonicExciterError::ChannelIndexOutOfRange),
        }
        self.set_config(next)
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
        self.dry_wet_smooth.snap(self.config.dry_wet as f64);
        self.ceiling_smooth
            .snap(db_to_linear_f64(self.config.output_ceiling_db as f64));
        let bands = [self.config.low, self.config.mid, self.config.high];
        for (idx, band) in bands.iter().enumerate() {
            self.band_drive_smooth[idx].snap(band.drive as f64);
            self.band_even_smooth[idx].snap(band.even_ratio as f64);
            self.band_odd_smooth[idx].snap(band.odd_ratio as f64);
            self.band_mix_smooth[idx].snap(band.mix as f64);
            self.band_gain_smooth[idx].snap(db_to_linear_f64(band.output_gain_db as f64));
        }
        self.telemetry = ExciterTelemetry::default();
    }

    pub fn process_sample(&mut self, channel: usize, sample: f32) -> f32 {
        let ch_idx = channel.min(1);
        let dry_wet = self.dry_wet_smooth.next();
        let ceiling = self.ceiling_smooth.next();
        let drives = [
            self.band_drive_smooth[0].next(),
            self.band_drive_smooth[1].next(),
            self.band_drive_smooth[2].next(),
        ];
        let evens = [
            self.band_even_smooth[0].next(),
            self.band_even_smooth[1].next(),
            self.band_even_smooth[2].next(),
        ];
        let odds = [
            self.band_odd_smooth[0].next(),
            self.band_odd_smooth[1].next(),
            self.band_odd_smooth[2].next(),
        ];
        let mixes = [
            self.band_mix_smooth[0].next(),
            self.band_mix_smooth[1].next(),
            self.band_mix_smooth[2].next(),
        ];
        let gains = [
            self.band_gain_smooth[0].next(),
            self.band_gain_smooth[1].next(),
            self.band_gain_smooth[2].next(),
        ];
        let out = self.process_channel_inner(
            ch_idx, sample, dry_wet, ceiling, drives, evens, odds, mixes, gains,
        );
        self.telemetry.frames_processed = self.telemetry.frames_processed.saturating_add(1);
        out
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_wet = self.dry_wet_smooth.next();
        let ceiling = self.ceiling_smooth.next();
        let drives = [
            self.band_drive_smooth[0].next(),
            self.band_drive_smooth[1].next(),
            self.band_drive_smooth[2].next(),
        ];
        let evens = [
            self.band_even_smooth[0].next(),
            self.band_even_smooth[1].next(),
            self.band_even_smooth[2].next(),
        ];
        let odds = [
            self.band_odd_smooth[0].next(),
            self.band_odd_smooth[1].next(),
            self.band_odd_smooth[2].next(),
        ];
        let mixes = [
            self.band_mix_smooth[0].next(),
            self.band_mix_smooth[1].next(),
            self.band_mix_smooth[2].next(),
        ];
        let gains = [
            self.band_gain_smooth[0].next(),
            self.band_gain_smooth[1].next(),
            self.band_gain_smooth[2].next(),
        ];
        let out_l = self
            .process_channel_inner(0, left, dry_wet, ceiling, drives, evens, odds, mixes, gains);
        let out_r = self.process_channel_inner(
            1, right, dry_wet, ceiling, drives, evens, odds, mixes, gains,
        );
        self.telemetry.frames_processed = self.telemetry.frames_processed.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            *s = self.process_sample(0, *s);
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HarmonicExciterError> {
        if left.len() != right.len() {
            return Err(HarmonicExciterError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn process_channel_inner(
        &mut self,
        channel: usize,
        sample: f32,
        dry_wet: f64,
        ceiling: f64,
        drives: [f64; 3],
        evens: [f64; 3],
        odds: [f64; 3],
        mixes: [f64; 3],
        gains: [f64; 3],
    ) -> f32 {
        let (dry_f32, sanitized) = sanitize_sample(sample);
        if sanitized {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        let abs_in = dry_f32.abs();
        if abs_in > self.telemetry.peak_input {
            self.telemetry.peak_input = abs_in;
        }
        let dry = dry_f32 as f64;
        let topology = self.config.topology;
        let dc_enabled = self.config.dc_block_enabled;
        let enabled = [
            self.config.low.enabled,
            self.config.mid.enabled,
            self.config.high.enabled,
        ];
        let state = &mut self.channels[channel];
        let (low_in, mid_in, high_in) = state.split_bands(dry, topology);
        let mut bands = [low_in, mid_in, high_in];
        let mut dc_removed_peak = 0.0_f64;
        for idx in 0..3 {
            let x = bands[idx];
            if !enabled[idx] {
                bands[idx] = x;
                continue;
            }
            let shaped = shape_harmonics(x, drives[idx], evens[idx], odds[idx]);
            let wet_band = if dc_enabled {
                let blocked = match idx {
                    0 => state.dc_low.process(shaped),
                    1 => state.dc_mid.process(shaped),
                    _ => state.dc_high.process(shaped),
                };
                let delta = abs_f64(shaped - blocked);
                if delta > dc_removed_peak {
                    dc_removed_peak = delta;
                }
                blocked
            } else {
                shaped
            };
            let blended = x + mixes[idx] * (wet_band - x);
            bands[idx] = blended * gains[idx];
        }
        let summed = bands[0] + bands[1] + bands[2];
        let wet_out = if dc_enabled {
            let blocked = state.dc_out.process(summed);
            let delta = abs_f64(summed - blocked);
            if delta > dc_removed_peak {
                dc_removed_peak = delta;
            }
            blocked
        } else {
            summed
        };
        let mixed = dry + dry_wet * (wet_out - dry);
        let (protected, triggered) =
            apply_output_protection(mixed, ceiling, self.config.protection);
        if triggered {
            self.telemetry.protected_samples = self.telemetry.protected_samples.saturating_add(1);
        }
        let dc_f32 = dc_removed_peak as f32;
        if dc_f32 > self.telemetry.peak_dc_removed {
            self.telemetry.peak_dc_removed = dc_f32;
        }
        let (clean, out_sanitized) = sanitize_sample(protected as f32);
        if out_sanitized {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        let abs_out = clean.abs();
        if abs_out > self.telemetry.peak_output {
            self.telemetry.peak_output = abs_out;
        }
        flush_denormal(clean)
    }
}

pub fn shape_harmonics(sample: f64, drive: f64, even_ratio: f64, odd_ratio: f64) -> f64 {
    if !sample.is_finite() || drive <= 0.0 || (even_ratio <= 0.0 && odd_ratio <= 0.0) {
        return sample;
    }
    let driven = sample * (1.0 + drive);
    let odd = tanh_f64(driven);
    let bias = tanh_f64(0.65);
    let even = tanh_f64(driven + 0.65) - bias;
    let total = even_ratio + odd_ratio;
    let w_even = even_ratio / total;
    let w_odd = odd_ratio / total;
    let norm = 1.0 + 0.25 * drive;
    let out = (w_odd * odd + w_even * even) / norm;
    if out.is_finite() { out } else { 0.0 }
}

pub fn apply_output_protection(sample: f64, ceiling: f64, mode: ProtectionMode) -> (f64, bool) {
    let safe_ceiling = if ceiling.is_finite() && ceiling > 1.0e-6 {
        ceiling
    } else {
        1.0
    };
    let clean = if sample.is_finite() { sample } else { 0.0 };
    match mode {
        ProtectionMode::Off => (clean, false),
        ProtectionMode::HardClip => {
            if clean > safe_ceiling {
                (safe_ceiling, true)
            } else if clean < -safe_ceiling {
                (-safe_ceiling, true)
            } else {
                (clean, false)
            }
        }
        ProtectionMode::SoftClip => {
            let abs_val = abs_f64(clean);
            let knee = 0.85 * safe_ceiling;
            if abs_val <= knee {
                (clean, false)
            } else {
                let sign = if clean >= 0.0 { 1.0 } else { -1.0 };
                let headroom = (safe_ceiling - knee).max(1.0e-6);
                let excess = (abs_val - knee) / headroom;
                let shaped = knee + headroom * tanh_f64(excess);
                (sign * shaped.min(safe_ceiling), true)
            }
        }
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn wrap_pi(mut x: f64) -> f64 {
    let turns = (x / TAU_F64) as i64;
    x -= (turns as f64) * TAU_F64;
    if x > PI_F64 {
        x -= TAU_F64;
    } else if x < -PI_F64 {
        x += TAU_F64;
    }
    x
}

fn sin_f64(x: f64) -> f64 {
    let mut t = wrap_pi(x);
    if t > PI_F64 * 0.5 {
        t = PI_F64 - t;
    } else if t < -PI_F64 * 0.5 {
        t = -PI_F64 - t;
    }
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 1_u32;
    while k <= 7 {
        let d1 = (2 * k) as f64;
        let d2 = (2 * k + 1) as f64;
        term *= -t2 / (d1 * d2);
        sum += term;
        k += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI_F64 * 0.5)
}

fn exp_f64(x: f64) -> f64 {
    if x > 80.0 {
        return f64::MAX * 0.25;
    }
    if x < -80.0 {
        return 0.0;
    }
    let k = if x >= 0.0 {
        (x / LN2_F64 + 0.5) as i32
    } else {
        (x / LN2_F64 - 0.5) as i32
    };
    let r = x - (k as f64) * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1_u32;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut result = sum;
    if k > 0 {
        let mut i = 0;
        while i < k {
            result *= 2.0;
            i += 1;
        }
    } else if k < 0 {
        let mut i = 0;
        let count = -k;
        while i < count {
            result *= 0.5;
            i += 1;
        }
    }
    result
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        1.0
    } else if x < -18.0 {
        -1.0
    } else {
        let e2x = exp_f64(2.0 * x);
        (e2x - 1.0) / (e2x + 1.0)
    }
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * 0.115_129_254_649_702_29)
}

fn flush_denormal(x: f32) -> f32 {
    if x.abs() < DENORMAL_THRESHOLD { 0.0 } else { x }
}

fn sanitize_sample(x: f32) -> (f32, bool) {
    if x.is_finite() {
        (flush_denormal(x), false)
    } else {
        (0.0, true)
    }
}

fn smoothing_coeff(sample_rate: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        0.0
    } else {
        let samples = sample_rate * smoothing_ms * 0.001;
        exp_f64(-1.0 / samples.max(1.0))
    }
}

#[cfg(test)]
mod tests;
