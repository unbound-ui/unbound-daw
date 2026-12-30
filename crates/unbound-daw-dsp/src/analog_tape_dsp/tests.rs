use std::f64::consts::{SQRT_2, TAU};

use assert_no_alloc::assert_no_alloc;

use crate::RenderSeed;

use super::config::{
    AnalogTapeConfig, TapeCalibrationLevel, TapeEqStandard, TapeFormulaKind, TapeFormulaPhysics,
    TapeHumFrequency, TapeOversamplingMode, TapeSpeedIps,
};
use super::engine::AnalogTapeEngine;
use super::error::{AnalogTapeDspError, db_to_linear};
use super::head_model::HeadResponseModel;
use super::hysteresis::JilesAthertonCore;
use super::oversampler::HalfBandOversampler4x;
use super::vu_ballistics::VuBallisticsChannel;
use super::wow_flutter::StereoWowFlutter;

fn dft_magnitude_at_freq(signal: &[f64], sample_rate_hz: f64, freq_hz: f64) -> f64 {
    let n = signal.len();
    if n == 0 {
        return 0.0;
    }
    let mut re = 0.0;
    let mut im = 0.0;
    let mut win_sum = 0.0;
    let inv_n = 1.0 / (n as f64);
    for (i, &sample) in signal.iter().enumerate() {
        let w = 0.5 - 0.5 * (TAU * (i as f64) * inv_n).cos();
        let angle = TAU * freq_hz * (i as f64) / sample_rate_hz;
        re += sample * w * angle.cos();
        im -= sample * w * angle.sin();
        win_sum += w;
    }
    2.0 * re.hypot(im) / win_sum.max(1e-12)
}

fn measure_harmonic_spectrum(
    config: AnalogTapeConfig,
    sample_rate_hz: f64,
    freq_hz: f64,
    level_vu_db: f64,
) -> (f64, f64, f64, f64, f64) {
    let total_frames = 32_768;
    let settle_frames = 8_192;
    let ref_rms = db_to_linear(config.calibration.reference_dbfs() + level_vu_db);
    let peak = ref_rms * SQRT_2;

    let mut left = vec![0.0_f32; total_frames];
    let mut right = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let s = (peak * (TAU * freq_hz * (i as f64) / sample_rate_hz).sin()) as f32;
        left[i] = s;
        right[i] = s;
    }

    let mut engine =
        AnalogTapeEngine::new(sample_rate_hz, config, RenderSeed::new(42)).expect("valid engine");
    engine
        .process_block(&mut left, &mut right)
        .expect("process block");

    let slice: Vec<f64> = left[settle_frames..]
        .iter()
        .map(|&v| f64::from(v))
        .collect();
    let h1 = dft_magnitude_at_freq(&slice, sample_rate_hz, freq_hz);
    let h2 = dft_magnitude_at_freq(&slice, sample_rate_hz, 2.0 * freq_hz);
    let h3 = dft_magnitude_at_freq(&slice, sample_rate_hz, 3.0 * freq_hz);
    let h4 = dft_magnitude_at_freq(&slice, sample_rate_hz, 4.0 * freq_hz);
    let h5 = dft_magnitude_at_freq(&slice, sample_rate_hz, 5.0 * freq_hz);
    let thd_pct = 100.0 * (h2 * h2 + h3 * h3 + h4 * h4 + h5 * h5).sqrt() / h1.max(1e-12);
    (thd_pct, h1, h2, h3, h5)
}

#[test]
fn rejects_invalid_sample_rate_and_out_of_range_params() {
    let default_cfg = AnalogTapeConfig::default();
    assert!(matches!(
        AnalogTapeEngine::new(0.0, default_cfg, RenderSeed::new(1)),
        Err(AnalogTapeDspError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        AnalogTapeEngine::new(f64::NAN, default_cfg, RenderSeed::new(1)),
        Err(AnalogTapeDspError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        AnalogTapeEngine::new(500_000.0, default_cfg, RenderSeed::new(1)),
        Err(AnalogTapeDspError::InvalidSampleRate { .. })
    ));

    let bad_drive = AnalogTapeConfig {
        input_drive_db: 30.0,
        ..default_cfg
    };
    assert!(matches!(
        bad_drive.validate(),
        Err(AnalogTapeDspError::OutOfRangeParam {
            field: "input_drive_db",
            ..
        })
    ));

    let nan_bias = AnalogTapeConfig {
        bias_trim: f64::NAN,
        ..default_cfg
    };
    assert!(matches!(
        nan_bias.validate(),
        Err(AnalogTapeDspError::NonFiniteParam {
            field: "bias_trim",
            ..
        })
    ));

    let mut engine =
        AnalogTapeEngine::new(48_000.0, default_cfg, RenderSeed::new(7)).expect("valid engine");
    let mut l = [0.0_f32; 8];
    let mut r = [0.0_f32; 7];
    assert!(matches!(
        engine.process_block(&mut l, &mut r),
        Err(AnalogTapeDspError::BufferLengthMismatch {
            left_len: 8,
            right_len: 7
        })
    ));

    let mut odd = [0.0_f32; 5];
    assert!(matches!(
        engine.process_interleaved(&mut odd),
        Err(AnalogTapeDspError::OddInterleavedLength { len: 5 })
    ));
}

#[test]
fn oversampler_4x_passband_flat_and_aliasing_suppression_exceeds_72db() {
    let sr = 48_000.0;
    let mut os_4x = HalfBandOversampler4x::new(TapeOversamplingMode::X4);
    let mut os_1x = HalfBandOversampler4x::new(TapeOversamplingMode::X1);
    assert!(os_4x.latency_samples() > 0);
    assert_eq!(os_1x.latency_samples(), 0);

    let passband_frames = 8192;
    let settle = 1024;
    let mut pass_out = Vec::with_capacity(passband_frames - settle);
    for i in 0..passband_frames {
        let x = (TAU * 1_000.0 * (i as f64) / sr).sin();
        let y = os_4x.process_sample(x, |s| s);
        if i >= settle {
            pass_out.push(y);
        }
    }
    let pass_mag = dft_magnitude_at_freq(&pass_out, sr, 1_000.0);
    let pass_db = 20.0 * pass_mag.max(1e-12).log10();
    assert!(
        pass_db.abs() < 0.01,
        "passband gain error {pass_db} dB exceeded 0.01 dB"
    );

    os_4x.reset();
    os_1x.reset();
    let test_frames = 16_384;
    let freq_hz = 10_000.0;
    let drive = db_to_linear(6.0);
    let mut out_4x = Vec::with_capacity(test_frames - settle);
    let mut out_1x = Vec::with_capacity(test_frames - settle);

    for i in 0..test_frames {
        let x = drive * (TAU * freq_hz * (i as f64) / sr).sin();
        let y4 = os_4x.process_sample(x, |s| (0.65 * s).tanh());
        let y1 = os_1x.process_sample(x, |s| (0.65 * s).tanh());
        if i >= settle {
            out_4x.push(y4);
            out_1x.push(y1);
        }
    }

    let fund_4x = dft_magnitude_at_freq(&out_4x, sr, freq_hz);
    let alias_3rd_4x = dft_magnitude_at_freq(&out_4x, sr, 18_000.0);
    let alias_5th_4x = dft_magnitude_at_freq(&out_4x, sr, 2_000.0);
    let alias_peak_4x = alias_3rd_4x.max(alias_5th_4x);
    let suppression_4x_db = 20.0 * (fund_4x / alias_peak_4x.max(1e-15)).log10();

    let fund_1x = dft_magnitude_at_freq(&out_1x, sr, freq_hz);
    let alias_3rd_1x = dft_magnitude_at_freq(&out_1x, sr, 18_000.0);
    let alias_5th_1x = dft_magnitude_at_freq(&out_1x, sr, 2_000.0);
    let alias_peak_1x = alias_3rd_1x.max(alias_5th_1x);
    let suppression_1x_db = 20.0 * (fund_1x / alias_peak_1x.max(1e-15)).log10();

    assert!(
        suppression_4x_db >= 72.0,
        "4x anti-aliasing suppression {suppression_4x_db:.2} dB < 72 dB"
    );
    assert!(
        suppression_4x_db - suppression_1x_db >= 35.0,
        "4x improvement over 1x was {:.2} dB (< 35 dB)",
        suppression_4x_db - suppression_1x_db
    );
}

#[test]
fn jiles_atherton_hysteresis_loop_has_positive_area() {
    let internal_sr = 48_000.0 * 4.0;
    let physics =
        TapeFormulaPhysics::for_combination(TapeFormulaKind::Type456, TapeSpeedIps::Ips15);
    let mut core = JilesAthertonCore::new(internal_sr, physics, 0.0, 1.0);

    let freq_hz = 100.0;
    let period_samples = (internal_sr / freq_hz) as usize;
    let settle_periods = 4;

    for i in 0..(period_samples * settle_periods) {
        let x = 1.6 * (TAU * freq_hz * (i as f64) / internal_sr).sin();
        let _ = core.process_sample(x);
    }

    let mut xs = Vec::with_capacity(period_samples);
    let mut ys = Vec::with_capacity(period_samples);
    for i in 0..period_samples {
        let x = 1.6 * (TAU * freq_hz * (i as f64) / internal_sr).sin();
        let y = core.process_sample(x);
        xs.push(x);
        ys.push(y);
    }

    let mut area = 0.0;
    for i in 0..period_samples {
        let next = (i + 1) % period_samples;
        area += xs[i] * ys[next] - xs[next] * ys[i];
    }
    let loop_area = 0.5 * area.abs();
    assert!(
        loop_area > 1e-3,
        "hysteresis loop area {loop_area} must be strictly positive"
    );
}

#[test]
fn thd_ladder_0vu_and_6vu_and_bias_even_harmonics() {
    let base_cfg = AnalogTapeConfig {
        speed: TapeSpeedIps::Ips15,
        eq_standard: TapeEqStandard::Nab,
        calibration: TapeCalibrationLevel::RefMinus18Dbfs,
        oversampling: TapeOversamplingMode::X4,
        input_drive_db: 0.0,
        output_trim_db: 0.0,
        bias_trim: 0.0,
        saturation_amount: 1.0,
        head_bump_db: 0.0,
        wow_amount: 0.0,
        flutter_amount: 0.0,
        hiss_enabled: false,
        hum_frequency: TapeHumFrequency::Off,
        dry_wet: 1.0,
        auto_gain_comp: true,
        bypass: false,
        ..AnalogTapeConfig::default()
    };

    let (thd_gp9, _, _, _, _) = measure_harmonic_spectrum(
        AnalogTapeConfig {
            formula: TapeFormulaKind::TypeGp9,
            ..base_cfg
        },
        48_000.0,
        1_000.0,
        0.0,
    );
    let (thd_456, _, h2_zero, h3_zero, _) = measure_harmonic_spectrum(
        AnalogTapeConfig {
            formula: TapeFormulaKind::Type456,
            ..base_cfg
        },
        48_000.0,
        1_000.0,
        0.0,
    );
    let (thd_250, _, _, _, _) = measure_harmonic_spectrum(
        AnalogTapeConfig {
            formula: TapeFormulaKind::Type250,
            ..base_cfg
        },
        48_000.0,
        1_000.0,
        0.0,
    );

    assert!(
        thd_gp9 < thd_456 && thd_456 < thd_250,
        "expected GP9 ({thd_gp9:.3}%) < 456 ({thd_456:.3}%) < 250 ({thd_250:.3}%)"
    );
    assert!(
        (0.25..=1.5).contains(&thd_gp9)
            && (0.25..=1.5).contains(&thd_456)
            && (0.25..=1.5).contains(&thd_250),
        "0 VU THD out of 0.25%..=1.5%: GP9={thd_gp9:.3}%, 456={thd_456:.3}%, 250={thd_250:.3}%"
    );
    assert!(
        h3_zero > h2_zero * 3.0,
        "expected odd harmonic dominance at zero bias: h3={h3_zero}, h2={h2_zero}"
    );

    let (thd_456_hot, _, h2_hot, h3_hot, _) = measure_harmonic_spectrum(
        AnalogTapeConfig {
            formula: TapeFormulaKind::Type456,
            ..base_cfg
        },
        48_000.0,
        1_000.0,
        6.0,
    );
    assert!(
        (2.0..=7.0).contains(&thd_456_hot),
        "+6 VU THD {thd_456_hot:.3}% out of 2.0%..=7.0%"
    );
    assert!(
        h3_hot > h2_hot * 3.0,
        "expected odd harmonic dominance at +6 VU zero bias: h3={h3_hot}, h2={h2_hot}"
    );

    let (_, _, h2_biased, _, _) = measure_harmonic_spectrum(
        AnalogTapeConfig {
            formula: TapeFormulaKind::Type456,
            bias_trim: 0.7,
            ..base_cfg
        },
        48_000.0,
        1_000.0,
        0.0,
    );
    assert!(
        h2_biased > h2_zero * 4.0,
        "expected bias trim to raise 2nd harmonic: biased={h2_biased}, zero={h2_zero}"
    );
}

#[test]
fn head_model_bump_tracks_ips_and_gap_loss_monotonic() {
    let sr = 48_000.0;
    let model_7_5 = HeadResponseModel::new(
        sr,
        TapeFormulaPhysics::for_combination(TapeFormulaKind::Type456, TapeSpeedIps::Ips7_5),
        3.5,
    );
    let model_15 = HeadResponseModel::new(
        sr,
        TapeFormulaPhysics::for_combination(TapeFormulaKind::Type456, TapeSpeedIps::Ips15),
        3.5,
    );
    let model_30 = HeadResponseModel::new(
        sr,
        TapeFormulaPhysics::for_combination(TapeFormulaKind::Type456, TapeSpeedIps::Ips30),
        3.5,
    );

    assert!(model_7_5.magnitude_db(sr, 45.0) > model_7_5.magnitude_db(sr, 1_000.0) + 2.5);
    assert!(model_15.magnitude_db(sr, 68.0) > model_15.magnitude_db(sr, 1_000.0) + 2.5);
    assert!(model_30.magnitude_db(sr, 105.0) > model_30.magnitude_db(sr, 1_000.0) + 2.5);

    let hf_7_5 = model_7_5.magnitude_db(sr, 14_000.0);
    let hf_15 = model_15.magnitude_db(sr, 14_000.0);
    let hf_30 = model_30.magnitude_db(sr, 14_000.0);
    assert!(
        hf_7_5 < hf_15 && hf_15 < hf_30,
        "expected monotonic HF gap loss: 7.5={hf_7_5:.2} dB, 15={hf_15:.2} dB, 30={hf_30:.2} dB"
    );
}

#[test]
fn wow_flutter_modulation_bands_and_rms_pitch_deviation() {
    let sr = 48_000.0;
    let physics =
        TapeFormulaPhysics::for_combination(TapeFormulaKind::Type456, TapeSpeedIps::Ips15);
    let mut wf = StereoWowFlutter::new(
        sr,
        RenderSeed::new(1234),
        physics.wow_depth_pct,
        physics.flutter_depth_pct,
        0.25,
        0.25,
    );

    let carrier_hz = 3_000.0;
    let total_frames = 96_000;
    let settle = 4_800;
    let mut out_l = Vec::with_capacity(total_frames - settle);
    let mut out_r = Vec::with_capacity(total_frames - settle);

    for i in 0..total_frames {
        let s = (TAU * carrier_hz * (i as f64) / sr).sin();
        let (l, r) = wf.process_frame(s, s);
        if i >= settle {
            out_l.push(l);
            out_r.push(r);
        }
    }

    let mut crossings = Vec::new();
    for i in 1..out_l.len() {
        let prev = out_l[i - 1];
        let curr = out_l[i];
        if prev <= 0.0 && curr > 0.0 {
            let frac = -prev / (curr - prev);
            crossings.push((i - 1) as f64 + frac);
        }
    }

    let mut dev_sq_sum = 0.0;
    let mut count = 0usize;
    for pair in crossings.windows(2) {
        let period_samples = pair[1] - pair[0];
        if period_samples > 1.0 {
            let inst_freq = sr / period_samples;
            let rel_dev_pct = 100.0 * (inst_freq - carrier_hz) / carrier_hz;
            dev_sq_sum += rel_dev_pct * rel_dev_pct;
            count += 1;
        }
    }
    let rms_dev_pct = (dev_sq_sum / (count.max(1) as f64)).sqrt();
    assert!(
        rms_dev_pct > 0.005 && rms_dev_pct <= 0.35,
        "wow/flutter RMS pitch deviation {rms_dev_pct:.4}% out of (0.005%, 0.35%]"
    );

    let lr_diff_max = out_l
        .iter()
        .zip(out_r.iter())
        .map(|(l, r)| (l - r).abs())
        .fold(0.0_f64, f64::max);
    assert!(
        lr_diff_max > 1e-4,
        "expected subtle stereo azimuth drift between L and R"
    );

    let wow_sideband = dft_magnitude_at_freq(&out_l, sr, carrier_hz + 0.55)
        + dft_magnitude_at_freq(&out_l, sr, carrier_hz + 1.17);
    let flutter_sideband = dft_magnitude_at_freq(&out_l, sr, carrier_hz + 8.3)
        + dft_magnitude_at_freq(&out_l, sr, carrier_hz + 14.7);
    let out_of_band = dft_magnitude_at_freq(&out_l, sr, carrier_hz + 80.0)
        + dft_magnitude_at_freq(&out_l, sr, carrier_hz + 150.0);
    assert!(
        wow_sideband > out_of_band * 3.0 && flutter_sideband > out_of_band * 3.0,
        "expected sidebands concentrated in wow/flutter bands: wow={wow_sideband}, flutter={flutter_sideband}, oob={out_of_band}"
    );
}

#[test]
fn noise_floor_speed_monotonicity_hum_peaks_and_determinism() {
    let sr = 48_000.0;
    let frames = 24_000;
    let measure_rms = |speed: TapeSpeedIps| -> (f64, Vec<f32>) {
        let cfg = AnalogTapeConfig {
            speed,
            hiss_enabled: true,
            hiss_level_db: -72.0,
            hum_frequency: TapeHumFrequency::Off,
            wow_amount: 0.0,
            flutter_amount: 0.0,
            ..AnalogTapeConfig::default()
        };
        let mut l = vec![0.0_f32; frames];
        let mut r = vec![0.0_f32; frames];
        let mut engine = AnalogTapeEngine::new(sr, cfg, RenderSeed::new(99)).expect("valid engine");
        engine.process_block(&mut l, &mut r).expect("process");
        let rms =
            (l.iter().map(|&v| f64::from(v) * f64::from(v)).sum::<f64>() / (frames as f64)).sqrt();
        (rms, l)
    };

    let (rms_7_5, _) = measure_rms(TapeSpeedIps::Ips7_5);
    let (rms_15_a, buf_15_a) = measure_rms(TapeSpeedIps::Ips15);
    let (rms_15_b, buf_15_b) = measure_rms(TapeSpeedIps::Ips15);
    let (rms_30, _) = measure_rms(TapeSpeedIps::Ips30);

    assert!(
        rms_30 < rms_15_a && rms_15_a < rms_7_5,
        "expected hiss RMS 30 IPS ({rms_30}) < 15 IPS ({rms_15_a}) < 7.5 IPS ({rms_7_5})"
    );
    assert_eq!(buf_15_a, buf_15_b);
    assert!((rms_15_a - rms_15_b).abs() <= 1e-12);

    for (hum_mode, target_hz) in [
        (TapeHumFrequency::Hz50, 50.0),
        (TapeHumFrequency::Hz60, 60.0),
    ] {
        let cfg = AnalogTapeConfig {
            hiss_enabled: false,
            hum_frequency: hum_mode,
            hum_level_db: -60.0,
            wow_amount: 0.0,
            flutter_amount: 0.0,
            ..AnalogTapeConfig::default()
        };
        let mut l = vec![0.0_f32; 48_000];
        let mut r = vec![0.0_f32; 48_000];
        let mut engine = AnalogTapeEngine::new(sr, cfg, RenderSeed::new(55)).expect("valid engine");
        engine.process_block(&mut l, &mut r).expect("process");
        let sig: Vec<f64> = l.iter().map(|&v| f64::from(v)).collect();
        let target_mag = dft_magnitude_at_freq(&sig, sr, target_hz);
        let neighbor_mag = dft_magnitude_at_freq(&sig, sr, target_hz + 17.0);
        assert!(
            target_mag > neighbor_mag * 20.0,
            "expected strong hum peak at {target_hz} Hz: target={target_mag}, neighbor={neighbor_mag}"
        );
    }
}

#[test]
fn vu_ballistics_iec_step_response_rise_time_and_overshoot() {
    let sr = 48_000.0;
    let mut vu = VuBallisticsChannel::new(sr, -18.0);
    let total_samples = (sr * 1.0) as usize;
    let mut rise_99_ms = None;
    let mut max_pos = 0.0_f64;

    for i in 0..total_samples {
        vu.process_rectified_drive(1.0);
        let pos = vu.needle_linear();
        if pos > max_pos {
            max_pos = pos;
        }
        if rise_99_ms.is_none() && pos >= 0.99 {
            rise_99_ms = Some((i as f64) * 1000.0 / sr);
        }
    }

    let rise_ms = rise_99_ms.expect("VU meter must reach 99% within 1 second");
    let overshoot_pct = (max_pos - 1.0) * 100.0;
    assert!(
        (270.0..=330.0).contains(&rise_ms),
        "IEC VU 99% rise time {rise_ms:.2} ms outside [270, 330] ms"
    );
    assert!(
        (1.0..=1.5).contains(&overshoot_pct),
        "IEC VU overshoot {overshoot_pct:.3}% outside [1.0%, 1.5%]"
    );
}

#[test]
fn rt_process_block_zero_heap_allocations() {
    let sr = 48_000.0;
    let cfg = AnalogTapeConfig {
        hum_frequency: TapeHumFrequency::Hz60,
        ..AnalogTapeConfig::default()
    };
    let mut engine = AnalogTapeEngine::new(sr, cfg, RenderSeed::new(777)).expect("valid engine");
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    let mut interleaved = [0.0_f32; 256];
    for i in 0..256 {
        let s = (0.12 * (TAU * 440.0 * (i as f64) / sr).sin()) as f32;
        left[i] = s;
        right[i] = -s;
    }
    for i in 0..128 {
        interleaved[2 * i] = left[i];
        interleaved[2 * i + 1] = right[i];
    }

    let updated_cfg = AnalogTapeConfig {
        input_drive_db: 3.0,
        bias_trim: 0.2,
        ..cfg
    };

    assert_no_alloc(|| {
        let _ = engine.process_frame(0.05, -0.05);
        let _ = engine.process_block(&mut left, &mut right);
        let _ = engine.process_interleaved(&mut interleaved);
        let _ = engine.set_config(updated_cfg);
        let _ = engine.process_block(&mut left, &mut right);
    });
}

#[test]
fn nan_inf_and_denormal_injection_produces_finite_output() {
    let sr = 48_000.0;
    let mut engine = AnalogTapeEngine::new(sr, AnalogTapeConfig::default(), RenderSeed::new(101))
        .expect("valid engine");

    let mut left = vec![0.0_f32; 512];
    let mut right = vec![0.0_f32; 512];
    left[0] = f32::NAN;
    right[0] = f32::INFINITY;
    left[1] = f32::NEG_INFINITY;
    right[1] = f32::MIN_POSITIVE * 1e-10;
    for i in 2..512 {
        let s = (0.1 * (TAU * 1_000.0 * (i as f64) / sr).sin()) as f32;
        left[i] = s;
        right[i] = s;
    }

    let telemetry = engine
        .process_block(&mut left, &mut right)
        .expect("process block");
    for (&l, &r) in left.iter().zip(right.iter()) {
        assert!(l.is_finite(), "left output was non-finite: {l}");
        assert!(r.is_finite(), "right output was non-finite: {r}");
    }
    assert!(telemetry.input_vu_l.is_finite());
    assert!(telemetry.output_vu_l.is_finite());
    assert!(telemetry.peak_dbfs_l.is_finite());
}

#[test]
fn rt_chunked_matches_offline_within_1e_6() {
    let sr = 48_000.0;
    let frames = 4_096;
    let cfg = AnalogTapeConfig {
        speed: TapeSpeedIps::Ips15,
        formula: TapeFormulaKind::Type456,
        eq_standard: TapeEqStandard::Ccir,
        calibration: TapeCalibrationLevel::RefMinus18Dbfs,
        oversampling: TapeOversamplingMode::X4,
        input_drive_db: 4.0,
        output_trim_db: -1.0,
        bias_trim: 0.15,
        saturation_amount: 0.9,
        head_bump_db: 2.0,
        wow_amount: 0.25,
        flutter_amount: 0.2,
        hiss_enabled: true,
        hiss_level_db: -70.0,
        hum_frequency: TapeHumFrequency::Hz60,
        hum_level_db: -80.0,
        dry_wet: 0.85,
        auto_gain_comp: true,
        bypass: false,
    };
    let seed = RenderSeed::new(2026);

    let mut in_l = Vec::with_capacity(frames);
    let mut in_r = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / sr;
        let l = (0.14 * (TAU * 220.0 * t).sin() + 0.06 * (TAU * 1_760.0 * t).sin()) as f32;
        let r = (0.12 * (TAU * 330.0 * t).sin() + 0.05 * (TAU * 2_640.0 * t).sin()) as f32;
        in_l.push(l);
        in_r.push(r);
    }

    let (off_l, off_r, _) =
        AnalogTapeEngine::render_offline_stereo(sr, cfg, seed, &in_l, &in_r).expect("offline");

    for block_size in [64usize, 128, 256, 512] {
        let mut engine = AnalogTapeEngine::new(sr, cfg, seed).expect("rt engine");
        let mut rt_l = in_l.clone();
        let mut rt_r = in_r.clone();
        let mut offset = 0;
        while offset < frames {
            let end = (offset + block_size).min(frames);
            engine
                .process_block(&mut rt_l[offset..end], &mut rt_r[offset..end])
                .expect("rt block");
            offset = end;
        }

        let mut max_abs_diff = 0.0_f64;
        for i in 0..frames {
            let dl = (f64::from(rt_l[i]) - f64::from(off_l[i])).abs();
            let dr = (f64::from(rt_r[i]) - f64::from(off_r[i])).abs();
            max_abs_diff = max_abs_diff.max(dl).max(dr);
        }
        assert!(
            max_abs_diff <= 1e-6,
            "RT block_size={block_size} diverged from offline: max_abs_diff={max_abs_diff}"
        );
    }
}
