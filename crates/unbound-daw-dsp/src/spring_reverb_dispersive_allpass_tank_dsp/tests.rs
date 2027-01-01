use super::{
    SpringReverbConfig, SpringReverbDispersiveAllpassTankDsp, SpringReverbError, max_safe_decay,
    supported_allpass_stage_range, supported_sample_rate_range_hz, supported_spring_count_range,
};
use core::fmt::Write;

struct FixedMessageBuffer {
    bytes: [u8; 256],
    len: usize,
}

impl FixedMessageBuffer {
    fn new() -> Self {
        Self {
            bytes: [0u8; 256],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        match core::str::from_utf8(&self.bytes[..self.len]) {
            Ok(s) => s,
            Err(_) => "",
        }
    }
}

impl Write for FixedMessageBuffer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let src = s.as_bytes();
        let avail = self.bytes.len().saturating_sub(self.len);
        let copy_len = if src.len() < avail { src.len() } else { avail };
        let mut i = 0;
        while i < copy_len {
            self.bytes[self.len + i] = src[i];
            i += 1;
        }
        self.len += copy_len;
        Ok(())
    }
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn sine_wave(index: usize, freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let phase = (index as f32) * core::f32::consts::TAU * freq_hz / sample_rate_hz;
    let cycles = (phase / core::f32::consts::TAU) as i32;
    let mut x = phase - (cycles as f32) * core::f32::consts::TAU;
    if x > core::f32::consts::PI {
        x -= core::f32::consts::TAU;
    } else if x < -core::f32::consts::PI {
        x += core::f32::consts::TAU;
    }
    if x > core::f32::consts::FRAC_PI_2 {
        x = core::f32::consts::PI - x;
    } else if x < -core::f32::consts::FRAC_PI_2 {
        x = -core::f32::consts::PI - x;
    }
    let x2 = x * x;
    x * (1.0 + x2 * (-0.166_666_67 + x2 * (0.008_333_334 + x2 * -0.000_198_412_7)))
}

#[test]
fn validation_and_simplified_chinese_errors() {
    let (min_sr, max_sr) = supported_sample_rate_range_hz();
    assert!(min_sr >= 8_000.0 && max_sr <= 192_000.0);
    let (min_st, max_st) = supported_allpass_stage_range();
    assert_eq!((min_st, max_st), (2, 12));
    let (min_sp, max_sp) = supported_spring_count_range();
    assert_eq!((min_sp, max_sp), (2, 3));
    assert!(max_safe_decay() < 1.0);

    let all_errors = [
        SpringReverbError::InvalidSampleRate,
        SpringReverbError::InvalidDispersionAmount,
        SpringReverbError::InvalidDispersionCutoff,
        SpringReverbError::InvalidAllpassStageCount,
        SpringReverbError::InvalidSpringCount,
        SpringReverbError::InvalidDecay,
        SpringReverbError::InvalidCrossCoupling,
        SpringReverbError::InvalidDampingCutoff,
        SpringReverbError::InvalidTensionPeakFrequency,
        SpringReverbError::InvalidTensionPeakGainDb,
        SpringReverbError::InvalidTensionPeakQ,
        SpringReverbError::InvalidDrive,
        SpringReverbError::InvalidAsymmetry,
        SpringReverbError::InvalidDripIntensity,
        SpringReverbError::InvalidStereoSpread,
        SpringReverbError::InvalidMix,
        SpringReverbError::InvalidSmoothingTime,
        SpringReverbError::InvalidKickVelocity,
        SpringReverbError::BufferLengthMismatch,
    ];

    for err in all_errors {
        let mut buf = FixedMessageBuffer::new();
        let written = write!(&mut buf, "{}", err);
        assert!(written.is_ok());
        let text = buf.as_str();
        assert!(!text.is_empty());
        assert_eq!(text, err.message());
        for ch in text.chars() {
            assert!(!ch.is_ascii_alphabetic());
        }
    }

    let mut cfg = SpringReverbConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidSampleRate));

    cfg = SpringReverbConfig::default();
    cfg.dispersion_amount = 1.2;
    assert_eq!(
        cfg.validate(),
        Err(SpringReverbError::InvalidDispersionAmount)
    );

    cfg = SpringReverbConfig::default();
    cfg.dispersion_cutoff_hz = 23_000.0;
    assert_eq!(
        cfg.validate(),
        Err(SpringReverbError::InvalidDispersionCutoff)
    );

    cfg = SpringReverbConfig::default();
    cfg.allpass_stages = 1;
    assert_eq!(
        cfg.validate(),
        Err(SpringReverbError::InvalidAllpassStageCount)
    );

    cfg = SpringReverbConfig::default();
    cfg.spring_count = 4;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidSpringCount));

    cfg = SpringReverbConfig::default();
    cfg.decay = 0.99;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidDecay));

    cfg = SpringReverbConfig::default();
    cfg.cross_coupling = 0.8;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidCrossCoupling));

    cfg = SpringReverbConfig::default();
    cfg.damping_cutoff_hz = 100.0;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidDampingCutoff));

    cfg = SpringReverbConfig::default();
    cfg.tension_peak_hz = 900.0;
    assert_eq!(
        cfg.validate(),
        Err(SpringReverbError::InvalidTensionPeakFrequency)
    );

    cfg = SpringReverbConfig::default();
    cfg.tension_peak_gain_db = 18.0;
    assert_eq!(
        cfg.validate(),
        Err(SpringReverbError::InvalidTensionPeakGainDb)
    );

    cfg = SpringReverbConfig::default();
    cfg.tension_peak_q = 0.1;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidTensionPeakQ));

    cfg = SpringReverbConfig::default();
    cfg.drive = -0.1;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidDrive));

    cfg = SpringReverbConfig::default();
    cfg.asymmetry = 1.5;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidAsymmetry));

    cfg = SpringReverbConfig::default();
    cfg.drip_intensity = f32::NAN;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidDripIntensity));

    cfg = SpringReverbConfig::default();
    cfg.stereo_spread = -0.2;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidStereoSpread));

    cfg = SpringReverbConfig::default();
    cfg.mix = 1.1;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidMix));

    cfg = SpringReverbConfig::default();
    cfg.smoothing_ms = 500.0;
    assert_eq!(cfg.validate(), Err(SpringReverbError::InvalidSmoothingTime));

    let Ok(mut engine) = SpringReverbDispersiveAllpassTankDsp::new(SpringReverbConfig::default())
    else {
        assert!(false);
        return;
    };
    assert_eq!(
        engine.trigger_tank_kick(1.5),
        Err(SpringReverbError::InvalidKickVelocity)
    );
    let mut left = [0.0f32; 4];
    let mut right = [0.0f32; 3];
    assert_eq!(
        engine.process_stereo_in_place(&mut left, &mut right),
        Err(SpringReverbError::BufferLengthMismatch)
    );
}

#[test]
fn dispersive_allpass_chirp_transient_response() {
    let mut cfg_dry_disp = SpringReverbConfig::default();
    cfg_dry_disp.dispersion_amount = 0.0;
    let Ok(mut no_disp) = SpringReverbDispersiveAllpassTankDsp::new(cfg_dry_disp) else {
        assert!(false);
        return;
    };

    let mut cfg_high_disp = SpringReverbConfig::default();
    cfg_high_disp.dispersion_amount = 0.92;
    cfg_high_disp.allpass_stages = 10;
    cfg_high_disp.dispersion_cutoff_hz = 2_400.0;
    let Ok(mut high_disp) = SpringReverbDispersiveAllpassTankDsp::new(cfg_high_disp) else {
        assert!(false);
        return;
    };

    let mut dry_energy_tail = 0.0f32;
    let mut disp_energy_tail = 0.0f32;
    let mut disp_total_energy = 0.0f32;
    let mut disp_peak_abs = 0.0f32;

    let mut i = 0usize;
    while i < 512 {
        let impulse = if i == 0 { 1.0 } else { 0.0 };
        let y0 = no_disp.process_dispersion_only(impulse);
        let y1 = high_disp.process_dispersion_only(impulse);
        assert!(y0.is_finite());
        assert!(y1.is_finite());
        disp_total_energy += y1 * y1;
        if y1.abs() > disp_peak_abs {
            disp_peak_abs = y1.abs();
        }
        if i >= 4 {
            dry_energy_tail += y0 * y0;
            disp_energy_tail += y1 * y1;
        }
        i += 1;
    }

    assert!(dry_energy_tail < 1.0e-12);
    assert!(disp_energy_tail > 0.35);
    assert!(disp_peak_abs < 0.95);
    assert!(disp_total_energy > 0.95 && disp_total_energy < 1.05);
}

#[test]
fn coprime_delays_and_bounded_decay_stability() {
    let mut cfg = SpringReverbConfig::default();
    cfg.spring_count = 3;
    cfg.decay = max_safe_decay();
    cfg.cross_coupling = 0.45;
    cfg.tension_peak_gain_db = 9.0;
    cfg.drive = 1.0;
    cfg.asymmetry = 0.8;
    cfg.mix = 1.0;

    let Ok(mut engine) = SpringReverbDispersiveAllpassTankDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let delays = engine.spring_delay_samples();
    assert_ne!(delays[0], delays[1]);
    assert_ne!(delays[1], delays[2]);
    assert_ne!(delays[0], delays[2]);
    assert_eq!(gcd(delays[0], delays[1]), 1);
    assert_eq!(gcd(delays[1], delays[2]), 1);
    assert_eq!(gcd(delays[0], delays[2]), 1);

    let mut max_abs = 0.0f32;
    let mut i = 0usize;
    while i < 2_000 {
        let s = if i < 256 {
            sine_wave(i, 440.0, cfg.sample_rate_hz) * 0.9
        } else {
            0.0
        };
        let (l, r) = engine.process_frame(s, s);
        assert!(l.is_finite() && r.is_finite());
        if l.abs() > max_abs {
            max_abs = l.abs();
        }
        if r.abs() > max_abs {
            max_abs = r.abs();
        }
        i += 1;
    }
    assert!(max_abs > 0.05 && max_abs < 8.0);

    let mut early_energy = 0.0f32;
    let mut j = 0usize;
    while j < 4_000 {
        let (l, r) = engine.process_frame(0.0, 0.0);
        assert!(l.is_finite() && r.is_finite());
        early_energy += l * l + r * r;
        j += 1;
    }

    let mut k = 0usize;
    while k < 32_000 {
        let (l, r) = engine.process_frame(0.0, 0.0);
        assert!(l.is_finite() && r.is_finite());
        k += 1;
    }

    let mut late_energy = 0.0f32;
    let mut m = 0usize;
    while m < 4_000 {
        let (l, r) = engine.process_frame(0.0, 0.0);
        assert!(l.is_finite() && r.is_finite());
        late_energy += l * l + r * r;
        m += 1;
    }

    assert!(early_energy > 0.01);
    assert!(late_energy < early_energy * 0.5);
}

#[test]
fn damping_lowpass_attenuates_high_frequencies_more_than_low() {
    let mut cfg = SpringReverbConfig::default();
    cfg.damping_cutoff_hz = 1_100.0;
    cfg.decay = 0.84;
    cfg.drive = 0.0;
    cfg.drip_intensity = 0.0;
    cfg.tension_peak_gain_db = 0.0;
    cfg.mix = 1.0;

    let Ok(mut low_engine) = SpringReverbDispersiveAllpassTankDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut high_engine) = SpringReverbDispersiveAllpassTankDsp::new(cfg) else {
        assert!(false);
        return;
    };

    let mut low_tail = 0.0f32;
    let mut high_tail = 0.0f32;
    let mut i = 0usize;
    while i < 14_000 {
        let low_in = if i < 2_000 {
            sine_wave(i, 260.0, cfg.sample_rate_hz) * 0.4
        } else {
            0.0
        };
        let high_in = if i < 2_000 {
            sine_wave(i, 7_500.0, cfg.sample_rate_hz) * 0.4
        } else {
            0.0
        };
        let (ll, lr) = low_engine.process_frame(low_in, low_in);
        let (hl, hr) = high_engine.process_frame(high_in, high_in);
        if i >= 4_000 {
            low_tail += ll * ll + lr * lr;
            high_tail += hl * hl + hr * hr;
        }
        i += 1;
    }

    assert!(low_tail > 0.01);
    assert!(high_tail < low_tail * 0.15);
}

#[test]
fn stereo_spread_controls_channel_width() {
    let mut mono_cfg = SpringReverbConfig::default();
    mono_cfg.stereo_spread = 0.0;
    mono_cfg.mix = 1.0;
    mono_cfg.smoothing_ms = 0.0;

    let mut wide_cfg = mono_cfg;
    wide_cfg.stereo_spread = 1.0;

    let Ok(mut mono_engine) = SpringReverbDispersiveAllpassTankDsp::new(mono_cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut wide_engine) = SpringReverbDispersiveAllpassTankDsp::new(wide_cfg) else {
        assert!(false);
        return;
    };

    let mut mono_diff = 0.0f32;
    let mut wide_diff = 0.0f32;
    let mut i = 0usize;
    while i < 6_000 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (ml, mr) = mono_engine.process_frame(x, x);
        let (wl, wr) = wide_engine.process_frame(x, x);
        mono_diff += (ml - mr).abs();
        wide_diff += (wl - wr).abs();
        i += 1;
    }

    assert!(mono_diff < 1.0e-6);
    assert!(wide_diff > 1.0);
}

#[test]
fn tank_kick_and_two_spring_mode_produce_clean_response() {
    let mut cfg = SpringReverbConfig::default();
    cfg.spring_count = 2;
    cfg.mix = 1.0;
    cfg.decay = 0.78;
    cfg.smoothing_ms = 0.0;

    let Ok(mut engine) = SpringReverbDispersiveAllpassTankDsp::new(cfg) else {
        assert!(false);
        return;
    };
    assert!(engine.trigger_tank_kick(0.9).is_ok());

    let mut energy = 0.0f32;
    let mut dc_sum = 0.0f32;
    let mut i = 0usize;
    while i < 8_000 {
        let (l, r) = engine.process_frame(0.0, 0.0);
        assert!(l.is_finite() && r.is_finite());
        energy += l * l + r * r;
        dc_sum += l + r;
        i += 1;
    }
    assert!(energy > 0.1);
    assert!((dc_sum / 16_000.0).abs() < 0.02);
    assert_eq!(engine.diagnostics().active_spring_count, 2);
}

#[test]
fn non_finite_and_denormal_sanitization() {
    let Ok(mut engine) = SpringReverbDispersiveAllpassTankDsp::new(SpringReverbConfig::default())
    else {
        assert!(false);
        return;
    };

    let bad_inputs = [
        (f32::NAN, 0.1),
        (0.2, f32::INFINITY),
        (f32::NEG_INFINITY, f32::NAN),
        (1.0e-40, -1.0e-40),
        (0.0, 0.0),
    ];

    for (l_in, r_in) in bad_inputs {
        let (l_out, r_out) = engine.process_frame(l_in, r_in);
        assert!(l_out.is_finite());
        assert!(r_out.is_finite());
        assert!(l_out == 0.0 || l_out.abs() >= 1.0e-24);
        assert!(r_out == 0.0 || r_out.abs() >= 1.0e-24);
    }

    let diag = engine.diagnostics();
    assert_eq!(diag.sanitized_non_finite_count, 4);
    assert_eq!(diag.processed_frames, 5);
}

#[test]
fn reset_is_bit_exact_deterministic_and_buffer_apis_match() {
    let cfg = SpringReverbConfig::default();
    let Ok(mut engine_a) = SpringReverbDispersiveAllpassTankDsp::new(cfg) else {
        assert!(false);
        return;
    };
    let Ok(mut engine_b) = SpringReverbDispersiveAllpassTankDsp::new(cfg) else {
        assert!(false);
        return;
    };

    assert!(engine_a.trigger_tank_kick(0.8).is_ok());
    let mut p = 0usize;
    while p < 256 {
        let _ = engine_a.process_frame(f32::NAN, 0.75);
        p += 1;
    }
    engine_a.reset();

    let diag_after_reset = engine_a.diagnostics();
    assert_eq!(diag_after_reset.sanitized_non_finite_count, 0);
    assert_eq!(diag_after_reset.processed_frames, 0);
    assert_eq!(diag_after_reset.tank_energy_rms_est, 0.0);

    let mut in_l = [0.0f32; 512];
    let mut in_r = [0.0f32; 512];
    let mut out_l = [0.0f32; 512];
    let mut out_r = [0.0f32; 512];
    let mut i = 0usize;
    while i < 512 {
        in_l[i] = sine_wave(i, 330.0, cfg.sample_rate_hz) * 0.5;
        in_r[i] = sine_wave(i, 520.0, cfg.sample_rate_hz) * 0.35;
        i += 1;
    }

    assert!(
        engine_a
            .process_stereo_buffer(&in_l, &in_r, &mut out_l, &mut out_r)
            .is_ok()
    );

    let mut j = 0usize;
    while j < 512 {
        let (bl, br) = engine_b.process_frame(in_l[j], in_r[j]);
        assert_eq!(out_l[j].to_bits(), bl.to_bits());
        assert_eq!(out_r[j].to_bits(), br.to_bits());
        j += 1;
    }

    engine_a.reset();
    let mut ip_l = in_l;
    let mut ip_r = in_r;
    assert!(
        engine_a
            .process_stereo_in_place(&mut ip_l, &mut ip_r)
            .is_ok()
    );
    let mut k = 0usize;
    while k < 512 {
        assert_eq!(ip_l[k].to_bits(), out_l[k].to_bits());
        assert_eq!(ip_r[k].to_bits(), out_r[k].to_bits());
        k += 1;
    }

    assert!(engine_a.set_mix(0.0).is_ok());
    engine_a.reset();
    let (dl, dr) = engine_a.process_frame(0.42, -0.37);
    assert!((dl - 0.42).abs() < 1.0e-6);
    assert!((dr + 0.37).abs() < 1.0e-6);
}
