#[cfg(test)]
mod tests;

const TWO_PI: f64 = 6.283_185_307_179_586;
const PI: f64 = 3.141_592_653_589_793;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const LN_2: f64 = 0.693_147_180_559_945_3;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const LN_10: f64 = 2.302_585_092_994_046;
const SPEED_OF_SOUND_MPS: f64 = 343.0;
const HORN_RADIUS_M: f64 = 0.185;
const DRUM_RADIUS_M: f64 = 0.155;
const DELAY_LEN: usize = 512;
const DELAY_MASK: usize = DELAY_LEN - 1;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_CROSSOVER_HZ: f32 = 250.0;
const MAX_CROSSOVER_HZ: f32 = 2_400.0;
const MIN_MIC_SPREAD_DEG: f32 = 30.0;
const MAX_MIC_SPREAD_DEG: f32 = 180.0;
const MIN_MIC_DISTANCE_M: f32 = 0.25;
const MAX_MIC_DISTANCE_M: f32 = 2.0;
const MIN_DRIVE_DB: f32 = 0.0;
const MAX_DRIVE_DB: f32 = 24.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotarySpeed {
    Brake,
    Slow,
    Fast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CabinetModel {
    Classic122,
    Bright147,
    Compact145,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotaryError {
    InvalidSampleRate,
    InvalidParameter,
    BufferMismatch,
    EmptyBuffer,
}

impl core::fmt::Display for RotaryError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidSampleRate => f.write_str("采样率无效，必须在 8000 至 192000 Hz 之间"),
            Self::InvalidParameter => f.write_str("旋转音箱参数超出有效范围或包含非有限值"),
            Self::BufferMismatch => f.write_str("输入输出缓冲区长度不一致"),
            Self::EmptyBuffer => f.write_str("输入输出缓冲区不能为空"),
        }
    }
}

impl core::error::Error for RotaryError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotaryParams {
    pub speed: RotarySpeed,
    pub cabinet: CabinetModel,
    pub crossover_hz: f32,
    pub horn_slow_hz: f32,
    pub horn_fast_hz: f32,
    pub drum_slow_hz: f32,
    pub drum_fast_hz: f32,
    pub horn_accel_sec: f32,
    pub horn_decel_sec: f32,
    pub drum_accel_sec: f32,
    pub drum_decel_sec: f32,
    pub mic_spread_deg: f32,
    pub mic_distance_m: f32,
    pub doppler_depth: f32,
    pub stereo_width: f32,
    pub drive_db: f32,
    pub cabinet_resonance: f32,
    pub horn_level: f32,
    pub drum_level: f32,
    pub mix: f32,
    pub output_gain_db: f32,
}

impl Default for RotaryParams {
    fn default() -> Self {
        Self {
            speed: RotarySpeed::Slow,
            cabinet: CabinetModel::Classic122,
            crossover_hz: 800.0,
            horn_slow_hz: 0.67,
            horn_fast_hz: 6.75,
            drum_slow_hz: 0.60,
            drum_fast_hz: 5.65,
            horn_accel_sec: 0.9,
            horn_decel_sec: 1.3,
            drum_accel_sec: 3.4,
            drum_decel_sec: 4.2,
            mic_spread_deg: 110.0,
            mic_distance_m: 0.50,
            doppler_depth: 1.0,
            stereo_width: 1.0,
            drive_db: 4.5,
            cabinet_resonance: 0.55,
            horn_level: 1.0,
            drum_level: 1.0,
            mix: 1.0,
            output_gain_db: 0.0,
        }
    }
}

impl RotaryParams {
    pub fn validate(&self) -> Result<(), RotaryError> {
        let valid_range = |v: f32, lo: f32, hi: f32| v.is_finite() && v >= lo && v <= hi;
        if !valid_range(self.crossover_hz, MIN_CROSSOVER_HZ, MAX_CROSSOVER_HZ)
            || !valid_range(self.horn_slow_hz, 0.1, 3.0)
            || !valid_range(self.horn_fast_hz, 2.0, 12.0)
            || !valid_range(self.drum_slow_hz, 0.1, 3.0)
            || !valid_range(self.drum_fast_hz, 1.5, 10.0)
            || !valid_range(self.horn_accel_sec, 0.05, 10.0)
            || !valid_range(self.horn_decel_sec, 0.05, 12.0)
            || !valid_range(self.drum_accel_sec, 0.1, 15.0)
            || !valid_range(self.drum_decel_sec, 0.1, 18.0)
            || !valid_range(self.mic_spread_deg, MIN_MIC_SPREAD_DEG, MAX_MIC_SPREAD_DEG)
            || !valid_range(self.mic_distance_m, MIN_MIC_DISTANCE_M, MAX_MIC_DISTANCE_M)
            || !valid_range(self.doppler_depth, 0.0, 2.0)
            || !valid_range(self.stereo_width, 0.0, 1.5)
            || !valid_range(self.drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB)
            || !valid_range(self.cabinet_resonance, 0.0, 1.0)
            || !valid_range(self.horn_level, 0.0, 2.0)
            || !valid_range(self.drum_level, 0.0, 2.0)
            || !valid_range(self.mix, 0.0, 1.0)
            || !valid_range(self.output_gain_db, MIN_OUTPUT_GAIN_DB, MAX_OUTPUT_GAIN_DB)
        {
            return Err(RotaryError::InvalidParameter);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RotaryTelemetry {
    pub horn_angle_rad: f32,
    pub drum_angle_rad: f32,
    pub horn_rpm: f32,
    pub drum_rpm: f32,
    pub horn_doppler_ms_l: f32,
    pub horn_doppler_ms_r: f32,
    pub drum_doppler_ms_l: f32,
    pub drum_doppler_ms_r: f32,
    pub tube_drive_peak: f32,
    pub output_peak_l: f32,
    pub output_peak_r: f32,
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
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_lowpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let safe_fc = freq_hz.clamp(20.0, sample_rate * 0.45);
        let w0 = TWO_PI * safe_fc / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        self.b0 = (one_minus_cos * 0.5) * inv_a0;
        self.b1 = one_minus_cos * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_highpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let safe_fc = freq_hz.clamp(20.0, sample_rate * 0.45);
        let w0 = TWO_PI * safe_fc / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        self.b0 = (one_plus_cos * 0.5) * inv_a0;
        self.b1 = (-one_plus_cos) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_peaking(&mut self, sample_rate: f64, freq_hz: f64, q: f64, gain_db: f64) {
        let safe_fc = freq_hz.clamp(20.0, sample_rate * 0.45);
        let a = pow10_f64(gain_db.clamp(-18.0, 18.0) * 0.025);
        let w0 = TWO_PI * safe_fc / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * q.max(0.2));
        let a0 = 1.0 + alpha / a;
        let inv_a0 = 1.0 / a0;
        self.b0 = (1.0 + alpha * a) * inv_a0;
        self.b1 = (-2.0 * cos_w) * inv_a0;
        self.b2 = (1.0 - alpha * a) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha / a) * inv_a0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        let z1 = self.b1 * x - self.a1 * y + self.z2;
        let z2 = self.b2 * x - self.a2 * y;
        self.z1 = flush_denormal_f64(z1);
        self.z2 = flush_denormal_f64(z2);
        flush_denormal_f64(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    state: f64,
}

impl OnePoleLowpass {
    fn new() -> Self {
        Self { state: 0.0 }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, x: f64, sample_rate: f64, cutoff_hz: f64) -> f64 {
        let fc = cutoff_hz.clamp(120.0, sample_rate * 0.45);
        let alpha = 1.0 - exp_f64(-TWO_PI * fc / sample_rate);
        self.state = flush_denormal_f64(self.state + alpha * (x - self.state));
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
struct FractionalDelayLine {
    buf: [f32; DELAY_LEN],
    write_idx: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; DELAY_LEN],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; DELAY_LEN];
        self.write_idx = 0;
    }

    fn write(&mut self, sample: f64) {
        self.buf[self.write_idx] = sanitize_output_f32(sample);
        self.write_idx = (self.write_idx + 1) & DELAY_MASK;
    }

    fn read_cubic(&self, delay_samples: f64) -> f64 {
        let max_delay = (DELAY_LEN - 4) as f64;
        let clamped = delay_samples.clamp(1.0, max_delay);
        let read_pos = (self.write_idx as f64) - clamped;
        let base_floor = floor_f64(read_pos);
        let frac = read_pos - base_floor;
        let i1 = (base_floor as isize).rem_euclid(DELAY_LEN as isize) as usize;
        let i0 = i1.wrapping_sub(1) & DELAY_MASK;
        let i2 = (i1 + 1) & DELAY_MASK;
        let i3 = (i1 + 2) & DELAY_MASK;
        let y0 = f64::from(self.buf[i0]);
        let y1 = f64::from(self.buf[i1]);
        let y2 = f64::from(self.buf[i2]);
        let y3 = f64::from(self.buf[i3]);
        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        flush_denormal_f64(((c3 * frac + c2) * frac + c1) * frac + c0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RotaryLeslieSpeakerDsp {
    sample_rate: f64,
    params: RotaryParams,
    horn_angle: f64,
    drum_angle: f64,
    horn_hz: f64,
    drum_hz: f64,
    xo_lp1: Biquad,
    xo_lp2: Biquad,
    xo_hp1: Biquad,
    xo_hp2: Biquad,
    cab_mode1_l: Biquad,
    cab_mode1_r: Biquad,
    cab_mode2_l: Biquad,
    cab_mode2_r: Biquad,
    cab_baffle_l: Biquad,
    cab_baffle_r: Biquad,
    horn_delay_l: FractionalDelayLine,
    horn_delay_r: FractionalDelayLine,
    drum_delay_l: FractionalDelayLine,
    drum_delay_r: FractionalDelayLine,
    horn_air_l: OnePoleLowpass,
    horn_air_r: OnePoleLowpass,
    drum_air_l: OnePoleLowpass,
    drum_air_r: OnePoleLowpass,
    dc_prev_in: f64,
    dc_prev_out: f64,
    telemetry: RotaryTelemetry,
}

impl RotaryLeslieSpeakerDsp {
    pub fn new(sample_rate_hz: f32, params: RotaryParams) -> Result<Self, RotaryError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(RotaryError::InvalidSampleRate);
        }
        params.validate()?;
        let sr = f64::from(sample_rate_hz);
        let mut engine = Self {
            sample_rate: sr,
            params,
            horn_angle: 0.0,
            drum_angle: 0.45,
            horn_hz: target_horn_hz(&params),
            drum_hz: target_drum_hz(&params),
            xo_lp1: Biquad::identity(),
            xo_lp2: Biquad::identity(),
            xo_hp1: Biquad::identity(),
            xo_hp2: Biquad::identity(),
            cab_mode1_l: Biquad::identity(),
            cab_mode1_r: Biquad::identity(),
            cab_mode2_l: Biquad::identity(),
            cab_mode2_r: Biquad::identity(),
            cab_baffle_l: Biquad::identity(),
            cab_baffle_r: Biquad::identity(),
            horn_delay_l: FractionalDelayLine::new(),
            horn_delay_r: FractionalDelayLine::new(),
            drum_delay_l: FractionalDelayLine::new(),
            drum_delay_r: FractionalDelayLine::new(),
            horn_air_l: OnePoleLowpass::new(),
            horn_air_r: OnePoleLowpass::new(),
            drum_air_l: OnePoleLowpass::new(),
            drum_air_r: OnePoleLowpass::new(),
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            telemetry: RotaryTelemetry::default(),
        };
        engine.reconfigure_filters();
        engine.update_telemetry_geometry(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        Ok(engine)
    }

    pub fn set_params(&mut self, params: RotaryParams) -> Result<(), RotaryError> {
        params.validate()?;
        let filters_dirty = (params.crossover_hz - self.params.crossover_hz).abs() > 1e-4
            || params.cabinet != self.params.cabinet
            || (params.cabinet_resonance - self.params.cabinet_resonance).abs() > 1e-4;
        self.params = params;
        if filters_dirty {
            self.reconfigure_filters();
        }
        Ok(())
    }

    pub fn params(&self) -> RotaryParams {
        self.params
    }

    pub fn set_speed(&mut self, speed: RotarySpeed) {
        self.params.speed = speed;
    }

    pub fn set_cabinet_model(&mut self, model: CabinetModel) {
        if self.params.cabinet != model {
            self.params.cabinet = model;
            self.reconfigure_filters();
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), RotaryError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(RotaryError::InvalidSampleRate);
        }
        self.sample_rate = f64::from(sample_rate_hz);
        self.reconfigure_filters();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.horn_angle = 0.0;
        self.drum_angle = 0.45;
        self.horn_hz = target_horn_hz(&self.params);
        self.drum_hz = target_drum_hz(&self.params);
        self.xo_lp1.reset();
        self.xo_lp2.reset();
        self.xo_hp1.reset();
        self.xo_hp2.reset();
        self.cab_mode1_l.reset();
        self.cab_mode1_r.reset();
        self.cab_mode2_l.reset();
        self.cab_mode2_r.reset();
        self.cab_baffle_l.reset();
        self.cab_baffle_r.reset();
        self.horn_delay_l.reset();
        self.horn_delay_r.reset();
        self.drum_delay_l.reset();
        self.drum_delay_r.reset();
        self.horn_air_l.reset();
        self.horn_air_r.reset();
        self.drum_air_l.reset();
        self.drum_air_r.reset();
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.telemetry = RotaryTelemetry::default();
    }

    pub fn process_sample(&mut self, input_l: f32, input_r: f32) -> (f32, f32) {
        let dry_l = sanitize_sample_f64(input_l);
        let dry_r = sanitize_sample_f64(input_r);
        let mono_in = 0.5 * (dry_l + dry_r);

        let drive_gain = pow10_f64(f64::from(self.params.drive_db) * 0.05);
        let driven = saturate_tube(mono_in, drive_gain);
        let drive_peak = driven.abs();
        let dc_clean = driven - self.dc_prev_in + 0.996 * self.dc_prev_out;
        self.dc_prev_in = flush_denormal_f64(driven);
        self.dc_prev_out = flush_denormal_f64(dc_clean);

        let low = self.xo_lp2.process(self.xo_lp1.process(dc_clean));
        let high = self.xo_hp2.process(self.xo_hp1.process(dc_clean));

        self.advance_rotors();

        let half_spread_rad = f64::from(self.params.mic_spread_deg) * (0.5 * PI / 180.0);
        let mic_dist = f64::from(self.params.mic_distance_m);
        let doppler_scale = f64::from(self.params.doppler_depth);
        let ms_per_sample = 1_000.0 / self.sample_rate;

        let (horn_delay_s_l, horn_dir_l, horn_fc_l) = rotor_mic_model(
            self.horn_angle - half_spread_rad,
            HORN_RADIUS_M,
            mic_dist,
            true,
            self.params.cabinet,
        );
        let (horn_delay_s_r, horn_dir_r, horn_fc_r) = rotor_mic_model(
            self.horn_angle + half_spread_rad,
            HORN_RADIUS_M,
            mic_dist,
            true,
            self.params.cabinet,
        );
        let (drum_delay_s_l, drum_dir_l, drum_fc_l) = rotor_mic_model(
            self.drum_angle - half_spread_rad,
            DRUM_RADIUS_M,
            mic_dist,
            false,
            self.params.cabinet,
        );
        let (drum_delay_s_r, drum_dir_r, drum_fc_r) = rotor_mic_model(
            self.drum_angle + half_spread_rad,
            DRUM_RADIUS_M,
            mic_dist,
            false,
            self.params.cabinet,
        );

        let base_horn_samples = (mic_dist / SPEED_OF_SOUND_MPS) * self.sample_rate;
        let base_drum_samples = base_horn_samples;

        let h_tap_l = (base_horn_samples
            + (horn_delay_s_l * self.sample_rate - base_horn_samples) * doppler_scale)
            .max(2.0);
        let h_tap_r = (base_horn_samples
            + (horn_delay_s_r * self.sample_rate - base_horn_samples) * doppler_scale)
            .max(2.0);
        let d_tap_l = (base_drum_samples
            + (drum_delay_s_l * self.sample_rate - base_drum_samples) * doppler_scale)
            .max(2.0);
        let d_tap_r = (base_drum_samples
            + (drum_delay_s_r * self.sample_rate - base_drum_samples) * doppler_scale)
            .max(2.0);

        self.horn_delay_l.write(high);
        self.horn_delay_r.write(high);
        self.drum_delay_l.write(low);
        self.drum_delay_r.write(low);

        let horn_raw_l = self.horn_delay_l.read_cubic(h_tap_l) * horn_dir_l;
        let horn_raw_r = self.horn_delay_r.read_cubic(h_tap_r) * horn_dir_r;
        let drum_raw_l = self.drum_delay_l.read_cubic(d_tap_l) * drum_dir_l;
        let drum_raw_r = self.drum_delay_r.read_cubic(d_tap_r) * drum_dir_r;

        let horn_l = self
            .horn_air_l
            .process(horn_raw_l, self.sample_rate, horn_fc_l)
            * f64::from(self.params.horn_level);
        let horn_r = self
            .horn_air_r
            .process(horn_raw_r, self.sample_rate, horn_fc_r)
            * f64::from(self.params.horn_level);
        let drum_l = self
            .drum_air_l
            .process(drum_raw_l, self.sample_rate, drum_fc_l)
            * f64::from(self.params.drum_level);
        let drum_r = self
            .drum_air_r
            .process(drum_raw_r, self.sample_rate, drum_fc_r)
            * f64::from(self.params.drum_level);

        let cab_in_l = horn_l + drum_l;
        let cab_in_r = horn_r + drum_r;

        let cab_l = self
            .cab_baffle_l
            .process(self.cab_mode2_l.process(self.cab_mode1_l.process(cab_in_l)));
        let cab_r = self
            .cab_baffle_r
            .process(self.cab_mode2_r.process(self.cab_mode1_r.process(cab_in_r)));

        let mid = 0.5 * (cab_l + cab_r);
        let side = 0.5 * (cab_l - cab_r) * f64::from(self.params.stereo_width);
        let wet_l = mid + side;
        let wet_r = mid - side;

        let mix = f64::from(self.params.mix);
        let out_gain = pow10_f64(f64::from(self.params.output_gain_db) * 0.05);
        let out_l = (dry_l * (1.0 - mix) + wet_l * mix) * out_gain;
        let out_r = (dry_r * (1.0 - mix) + wet_r * mix) * out_gain;

        let final_l = sanitize_output_f32(out_l);
        let final_r = sanitize_output_f32(out_r);

        self.update_telemetry_geometry(
            h_tap_l * ms_per_sample,
            h_tap_r * ms_per_sample,
            d_tap_l * ms_per_sample,
            d_tap_r * ms_per_sample,
            drive_peak,
            f64::from(final_l.abs()),
            f64::from(final_r.abs()),
        );

        (final_l, final_r)
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), RotaryError> {
        let len = in_l.len();
        if len == 0 {
            return Err(RotaryError::EmptyBuffer);
        }
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(RotaryError::BufferMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_sample(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), RotaryError> {
        let len = input.len();
        if len == 0 {
            return Err(RotaryError::EmptyBuffer);
        }
        if output.len() != len || !len.is_multiple_of(2) {
            return Err(RotaryError::BufferMismatch);
        }
        let mut i = 0;
        while i < len {
            let (l, r) = self.process_sample(input[i], input[i + 1]);
            output[i] = l;
            output[i + 1] = r;
            i += 2;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> RotaryTelemetry {
        self.telemetry
    }

    fn advance_rotors(&mut self) {
        let horn_target = target_horn_hz(&self.params);
        let drum_target = target_drum_hz(&self.params);
        let horn_tau = if horn_target > self.horn_hz {
            f64::from(self.params.horn_accel_sec)
        } else {
            f64::from(self.params.horn_decel_sec)
        };
        let drum_tau = if drum_target > self.drum_hz {
            f64::from(self.params.drum_accel_sec)
        } else {
            f64::from(self.params.drum_decel_sec)
        };
        let horn_coeff = 1.0 - exp_f64(-1.0 / (horn_tau.max(0.05) * self.sample_rate));
        let drum_coeff = 1.0 - exp_f64(-1.0 / (drum_tau.max(0.1) * self.sample_rate));
        self.horn_hz = flush_denormal_f64(self.horn_hz + horn_coeff * (horn_target - self.horn_hz));
        self.drum_hz = flush_denormal_f64(self.drum_hz + drum_coeff * (drum_target - self.drum_hz));

        self.horn_angle =
            wrap_angle_rad(self.horn_angle + TWO_PI * self.horn_hz / self.sample_rate);
        self.drum_angle =
            wrap_angle_rad(self.drum_angle + TWO_PI * self.drum_hz / self.sample_rate);
    }

    fn reconfigure_filters(&mut self) {
        let xo = f64::from(self.params.crossover_hz);
        let butterworth_q = 0.707_106_781_186_547_6;
        self.xo_lp1.set_lowpass(self.sample_rate, xo, butterworth_q);
        self.xo_lp2.set_lowpass(self.sample_rate, xo, butterworth_q);
        self.xo_hp1
            .set_highpass(self.sample_rate, xo, butterworth_q);
        self.xo_hp2
            .set_highpass(self.sample_rate, xo, butterworth_q);

        let res = f64::from(self.params.cabinet_resonance);
        let (f1, g1, f2, g2, baffle_hz) = match self.params.cabinet {
            CabinetModel::Classic122 => (165.0, 4.2 * res, 410.0, 2.8 * res, 5_600.0),
            CabinetModel::Bright147 => (190.0, 3.4 * res, 620.0, 3.2 * res, 7_800.0),
            CabinetModel::Compact145 => (220.0, 4.6 * res, 480.0, 3.6 * res, 6_400.0),
        };
        self.cab_mode1_l.set_peaking(self.sample_rate, f1, 1.4, g1);
        self.cab_mode1_r.set_peaking(self.sample_rate, f1, 1.4, g1);
        self.cab_mode2_l.set_peaking(self.sample_rate, f2, 1.8, g2);
        self.cab_mode2_r.set_peaking(self.sample_rate, f2, 1.8, g2);
        self.cab_baffle_l
            .set_lowpass(self.sample_rate, baffle_hz, 0.75);
        self.cab_baffle_r
            .set_lowpass(self.sample_rate, baffle_hz, 0.75);
    }

    fn update_telemetry_geometry(
        &mut self,
        h_ms_l: f64,
        h_ms_r: f64,
        d_ms_l: f64,
        d_ms_r: f64,
        drive_peak: f64,
        out_peak_l: f64,
        out_peak_r: f64,
    ) {
        self.telemetry.horn_angle_rad = self.horn_angle as f32;
        self.telemetry.drum_angle_rad = self.drum_angle as f32;
        self.telemetry.horn_rpm = (self.horn_hz * 60.0) as f32;
        self.telemetry.drum_rpm = (self.drum_hz * 60.0) as f32;
        self.telemetry.horn_doppler_ms_l = h_ms_l as f32;
        self.telemetry.horn_doppler_ms_r = h_ms_r as f32;
        self.telemetry.drum_doppler_ms_l = d_ms_l as f32;
        self.telemetry.drum_doppler_ms_r = d_ms_r as f32;
        let prev_drive = f64::from(self.telemetry.tube_drive_peak) * 0.999;
        let prev_l = f64::from(self.telemetry.output_peak_l) * 0.999;
        let prev_r = f64::from(self.telemetry.output_peak_r) * 0.999;
        self.telemetry.tube_drive_peak = prev_drive.max(drive_peak) as f32;
        self.telemetry.output_peak_l = prev_l.max(out_peak_l) as f32;
        self.telemetry.output_peak_r = prev_r.max(out_peak_r) as f32;
    }
}

fn target_horn_hz(params: &RotaryParams) -> f64 {
    match params.speed {
        RotarySpeed::Brake => 0.0,
        RotarySpeed::Slow => f64::from(params.horn_slow_hz),
        RotarySpeed::Fast => f64::from(params.horn_fast_hz),
    }
}

fn target_drum_hz(params: &RotaryParams) -> f64 {
    match params.speed {
        RotarySpeed::Brake => 0.0,
        RotarySpeed::Slow => f64::from(params.drum_slow_hz),
        RotarySpeed::Fast => f64::from(params.drum_fast_hz),
    }
}

fn rotor_mic_model(
    rel_angle: f64,
    radius_m: f64,
    mic_distance_m: f64,
    is_horn: bool,
    cabinet: CabinetModel,
) -> (f64, f64, f64) {
    let (_, cos_a) = sin_cos_f64(rel_angle);
    let dist_sq = mic_distance_m * mic_distance_m + radius_m * radius_m
        - 2.0 * mic_distance_m * radius_m * cos_a;
    let dist = sqrt_f64(dist_sq.max(0.01));
    let delay_sec = dist / SPEED_OF_SOUND_MPS;
    let atten = (mic_distance_m / dist).clamp(0.45, 1.45);
    let directivity = if is_horn {
        let front_factor = 0.55 + 0.45 * cos_a;
        let max_fc = match cabinet {
            CabinetModel::Classic122 => 6_200.0,
            CabinetModel::Bright147 => 8_800.0,
            CabinetModel::Compact145 => 7_200.0,
        };
        let fc = 1_100.0 + (max_fc - 1_100.0) * (0.5 + 0.5 * cos_a);
        (front_factor * atten, fc)
    } else {
        let front_factor = 0.72 + 0.28 * cos_a;
        let fc = 450.0 + 750.0 * (0.5 + 0.5 * cos_a);
        (front_factor * atten, fc)
    };
    (delay_sec, directivity.0, directivity.1)
}

fn saturate_tube(x: f64, drive_gain: f64) -> f64 {
    let shaped = (x * drive_gain) + 0.08 * (x * drive_gain) * (x * drive_gain);
    let norm = 1.0 / (1.0 + 0.25 * (drive_gain - 1.0).max(0.0));
    tanh_f64(shaped) * norm
}

fn sanitize_sample_f64(value: f32) -> f64 {
    if value.is_finite() {
        flush_denormal_f64(f64::from(value).clamp(-16.0, 16.0))
    } else {
        0.0
    }
}

fn sanitize_output_f32(value: f64) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let clean = flush_denormal_f64(value).clamp(-4.0, 4.0);
    let out = clean as f32;
    if !out.is_finite() || out.abs() < 1e-30 {
        0.0
    } else {
        out
    }
}

fn flush_denormal_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < 1e-24 {
        0.0
    } else {
        value
    }
}

fn wrap_angle_rad(angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let k = floor_f64(angle / TWO_PI);
    let wrapped = angle - k * TWO_PI;
    if wrapped < 0.0 {
        wrapped + TWO_PI
    } else if wrapped >= TWO_PI {
        wrapped - TWO_PI
    } else {
        wrapped
    }
}

fn floor_f64(x: f64) -> f64 {
    let trunc = x as i64;
    let t = trunc as f64;
    if t > x { t - 1.0 } else { t }
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = wrap_angle_rad(angle);
    if x > PI {
        x -= TWO_PI;
    }
    let mut sign_cos = 1.0;
    if x > HALF_PI {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -HALF_PI {
        x = -PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let s = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    let c = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0 + x2 * (-1.0 / 3_628_800.0 + x2 / 479_001_600.0)))));
    (s, c * sign_cos)
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = x;
    if y > 1.0 {
        let mut s = 1.0;
        while y >= 4.0 {
            y *= 0.25;
            s *= 2.0;
        }
        let mut r = 0.5 * (y + 1.0);
        for _ in 0..6 {
            r = 0.5 * (r + y / r);
        }
        r * s
    } else {
        let mut s = 1.0;
        while y < 0.25 {
            y *= 4.0;
            s *= 0.5;
        }
        let mut r = 0.5 * (y + 1.0);
        for _ in 0..6 {
            r = 0.5 * (r + y / r);
        }
        r * s
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    let xc = x.clamp(-40.0, 40.0);
    let kf = floor_f64(xc * INV_LN_2 + 0.5);
    let k = kf as i32;
    let r = xc - kf * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..=12 {
        term *= r / (i as f64);
        sum += term;
    }
    let exp_bits = (((k + 1023) as u64) & 0x7FF) << 52;
    sum * f64::from_bits(exp_bits)
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 18.0 {
        return 1.0;
    }
    if x <= -18.0 {
        return -1.0;
    }
    if x >= 0.0 {
        let e = exp_f64(-2.0 * x);
        (1.0 - e) / (1.0 + e)
    } else {
        let e = exp_f64(2.0 * x);
        (e - 1.0) / (e + 1.0)
    }
}
