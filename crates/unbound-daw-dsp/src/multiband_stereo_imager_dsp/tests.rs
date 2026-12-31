use super::{
    BandParams, ImagerBand, MultibandImagerConfig, MultibandImagerError, MultibandStereoImagerDsp,
    sin_cos_f64, sqrt_f64,
};

fn build_default_dsp() -> Result<MultibandStereoImagerDsp, MultibandImagerError> {
    MultibandStereoImagerDsp::with_sample_rate(48_000.0)
}

fn measure_sine_rms(
    dsp: &mut MultibandStereoImagerDsp,
    freq_hz: f64,
    sample_rate_hz: f64,
    warmup_frames: usize,
    measure_frames: usize,
) -> (f64, f64) {
    dsp.reset();
    let omega = 2.0 * core::f64::consts::PI * freq_hz / sample_rate_hz;
    let mut sum_l_sq = 0.0;
    let mut sum_r_sq = 0.0;
    let total = warmup_frames + measure_frames;
    for n in 0..total {
        let (s, _) = sin_cos_f64(omega * n as f64);
        let x = (s * 0.5) as f32;
        let (out_l, out_r) = dsp.process_frame(x, x);
        if n >= warmup_frames {
            sum_l_sq += (out_l as f64) * (out_l as f64);
            sum_r_sq += (out_r as f64) * (out_r as f64);
        }
    }
    let inv_n = 1.0 / measure_frames as f64;
    (sqrt_f64(sum_l_sq * inv_n), sqrt_f64(sum_r_sq * inv_n))
}

#[test]
fn unity_magnitude_flatness_across_lr4_crossovers() {
    let Ok(mut dsp) = build_default_dsp() else {
        assert!(false, "默认 DSP 初始化失败");
        return;
    };
    let input_rms = 0.5 * sqrt_f64(0.5);
    let test_freqs = [45.0, 120.0, 320.0, 800.0, 1_800.0, 4_000.0, 10_000.0];
    for freq in test_freqs {
        let (out_l, out_r) = measure_sine_rms(&mut dsp, freq, 48_000.0, 4_096, 4_096);
        let ratio_l = out_l / input_rms;
        let ratio_r = out_r / input_rms;
        assert!(
            (ratio_l - 1.0).abs() < 0.015,
            "freq={freq}Hz 左声道幅值偏离 unity: ratio={ratio_l}"
        );
        assert!(
            (ratio_r - 1.0).abs() < 0.015,
            "freq={freq}Hz 右声道幅值偏离 unity: ratio={ratio_r}"
        );
    }
}

#[test]
fn correlation_meter_tracks_mono_anticorrelated_and_orthogonal() {
    let Ok(mut dsp) = build_default_dsp() else {
        assert!(false, "默认 DSP 初始化失败");
        return;
    };
    let omega = 2.0 * core::f64::consts::PI * 1_000.0 / 48_000.0;
    let mut left = [0.0_f32; 4_096];
    let mut right = [0.0_f32; 4_096];

    for i in 0..4_096 {
        let (s, _) = sin_cos_f64(omega * i as f64);
        left[i] = (s * 0.5) as f32;
        right[i] = (s * 0.5) as f32;
    }
    let Ok(mono_tel) = dsp.process_block(&mut left, &mut right) else {
        assert!(false, "处理单声道块失败");
        return;
    };
    assert!(
        mono_tel.overall_correlation > 0.99,
        "mono correlation={}",
        mono_tel.overall_correlation
    );
    assert!(!mono_tel.any_phase_alert);

    dsp.reset();
    for i in 0..4_096 {
        let (s, _) = sin_cos_f64(omega * i as f64);
        left[i] = (s * 0.5) as f32;
        right[i] = (-s * 0.5) as f32;
    }
    let Ok(anti_tel) = dsp.process_block(&mut left, &mut right) else {
        assert!(false, "处理反相块失败");
        return;
    };
    assert!(
        anti_tel.overall_correlation < -0.99,
        "anti correlation={}",
        anti_tel.overall_correlation
    );
    assert!(anti_tel.any_phase_alert);

    dsp.reset();
    for i in 0..4_096 {
        let (s, c) = sin_cos_f64(omega * i as f64);
        left[i] = (s * 0.5) as f32;
        right[i] = (c * 0.5) as f32;
    }
    let Ok(quad_tel) = dsp.process_block(&mut left, &mut right) else {
        assert!(false, "处理正交块失败");
        return;
    };
    assert!(
        quad_tel.overall_correlation.abs() < 0.05,
        "quad correlation={}",
        quad_tel.overall_correlation
    );
}

#[test]
fn band_width_zero_collapses_side_and_mono_maker_centers_sub() {
    let Ok(mut dsp) = build_default_dsp() else {
        assert!(false, "默认 DSP 初始化失败");
        return;
    };
    assert!(dsp.set_band_width(ImagerBand::Low, 0.0).is_ok());
    assert!(dsp.set_band_width(ImagerBand::High, 2.0).is_ok());

    let omega_low = 2.0 * core::f64::consts::PI * 50.0 / 48_000.0;
    let mut low_diff = 0.0_f64;
    for i in 0..8_192 {
        let (s, _) = sin_cos_f64(omega_low * i as f64);
        let (out_l, out_r) = dsp.process_frame((s * 0.5) as f32, (-s * 0.5) as f32);
        if i >= 4_096 {
            let d = (out_l - out_r) as f64;
            low_diff += d * d;
        }
    }
    assert!(sqrt_f64(low_diff / 4_096.0) < 0.05);

    let Ok(mut dsp_mm) = build_default_dsp() else {
        assert!(false, "低频收单 DSP 初始化失败");
        return;
    };
    assert!(dsp_mm.set_mono_maker(true, 120.0).is_ok());
    let mut side_rms_sq = 0.0_f64;
    for i in 0..8_192 {
        let (s, _) = sin_cos_f64(omega_low * i as f64);
        let (out_l, out_r) = dsp_mm.process_frame((s * 0.5) as f32, (-s * 0.5) as f32);
        if i >= 4_096 {
            let side = (out_l - out_r) as f64 * 0.5;
            side_rms_sq += side * side;
        }
    }
    assert!(sqrt_f64(side_rms_sq / 4_096.0) < 0.08);
}

#[test]
fn mute_solo_and_bypass_behave_deterministically() {
    let Ok(mut dsp) = build_default_dsp() else {
        assert!(false, "默认 DSP 初始化失败");
        return;
    };
    let muted = BandParams {
        mute: true,
        ..BandParams::default()
    };
    for band in [
        ImagerBand::Low,
        ImagerBand::LowMid,
        ImagerBand::HighMid,
        ImagerBand::High,
    ] {
        assert!(dsp.set_band_params(band, muted).is_ok());
    }
    for _ in 0..512 {
        let (l, r) = dsp.process_frame(0.5, -0.3);
        assert!(l.abs() < 1.0e-6 && r.abs() < 1.0e-6);
    }

    dsp.set_bypass(true);
    let (bl, br) = dsp.process_frame(0.25, -0.75);
    assert!((bl - 0.25).abs() < 1.0e-6);
    assert!((br + 0.75).abs() < 1.0e-6);

    dsp.set_bypass(false);
    let solo_high = BandParams {
        solo: true,
        ..BandParams::default()
    };
    assert!(dsp.set_band_params(ImagerBand::High, solo_high).is_ok());
    let omega_high = 2.0 * core::f64::consts::PI * 8_000.0 / 48_000.0;
    let mut peak = 0.0_f32;
    for i in 0..2_048 {
        let (s, _) = sin_cos_f64(omega_high * i as f64);
        let (l, r) = dsp.process_frame((s * 0.5) as f32, (s * 0.5) as f32);
        if l.abs() > peak {
            peak = l.abs();
        }
        if r.abs() > peak {
            peak = r.abs();
        }
    }
    assert!(peak > 0.3);
}

#[test]
fn non_finite_inputs_are_sanitized_and_validation_messages_are_zh() {
    let Ok(mut dsp) = build_default_dsp() else {
        assert!(false, "默认 DSP 初始化失败");
        return;
    };
    let (l, r) = dsp.process_frame(f32::NAN, f32::INFINITY);
    assert!(l == 0.0 && r == 0.0);
    let tel = dsp.telemetry();
    assert!(tel.sanitized_samples >= 2);
    assert_eq!(tel.processed_frames, 1);

    let bad_sr = MultibandImagerConfig {
        sample_rate_hz: 1_000.0,
        ..MultibandImagerConfig::default()
    };
    assert_eq!(
        MultibandStereoImagerDsp::new(bad_sr).err(),
        Some(MultibandImagerError::InvalidSampleRate)
    );

    let bad_xo = MultibandImagerConfig {
        crossover_hz: [500.0, 510.0, 4_000.0],
        ..MultibandImagerConfig::default()
    };
    assert_eq!(
        MultibandStereoImagerDsp::new(bad_xo).err(),
        Some(MultibandImagerError::InvalidCrossoverFrequencies)
    );

    let mut short_l = [0.0_f32; 8];
    let mut short_r = [0.0_f32; 7];
    assert_eq!(
        dsp.process_block(&mut short_l, &mut short_r).err(),
        Some(MultibandImagerError::InvalidBlockLength)
    );

    let bad_band = ImagerBand::from_index(4);
    assert_eq!(bad_band.err(), Some(MultibandImagerError::InvalidBandIndex));

    assert!(dsp.set_band_width(ImagerBand::LowMid, f32::NAN).is_err());
    assert!(dsp.set_band_pan(ImagerBand::HighMid, 1.5).is_err());
    assert!(dsp.set_band_gain_db(ImagerBand::Low, 30.0).is_err());
    assert!(dsp.set_output_gain_db(-30.0).is_err());
    assert!(dsp.set_mono_maker(true, 10.0).is_err());

    let mut buf = [0_u8; 256];
    let written = {
        let mut writer = FixedBufWriter {
            buf: &mut buf,
            len: 0,
        };
        assert!(
            core::fmt::Write::write_fmt(
                &mut writer,
                format_args!("{}", MultibandImagerError::InvalidSampleRate)
            )
            .is_ok()
        );
        writer.len
    };
    let rendered = core::str::from_utf8(&buf[..written]);
    assert!(matches!(rendered, Ok(text) if text.contains("采样率无效")));
}

struct FixedBufWriter<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl core::fmt::Write for FixedBufWriter<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len().saturating_sub(self.len);
        if bytes.len() > avail {
            return Err(core::fmt::Error);
        }
        self.buf[self.len..self.len + bytes.len()].copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }
}
