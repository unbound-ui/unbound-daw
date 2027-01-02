use super::*;

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    abs_f32(a - b) <= tol
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate: f32, amp: f32) {
    for (i, out) in buf.iter_mut().enumerate() {
        let phase = TWO_PI * freq_hz * (i as f32) / sample_rate;
        *out = sin_f32(phase) * amp;
    }
}

fn fill_noise(buf: &mut [f32], seed: u32, amp: f32) {
    let mut rng = XorShift32::new(seed);
    for out in buf.iter_mut() {
        *out = rng.next_bipolar() * amp;
    }
}

fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    for &x in buf {
        sum += x * x;
    }
    sqrt_f32(sum / (buf.len() as f32))
}

#[test]
fn pure_core_math_accuracy() {
    assert!(approx_eq(sqrt_f32(4.0), 2.0, 1.0e-5));
    assert!(approx_eq(sqrt_f32(9.0), 3.0, 1.0e-5));
    assert!(approx_eq(sqrt_f32(2.0), SQRT_2, 1.0e-5));
    assert!(approx_eq(sqrt_f32(0.0), 0.0, 1.0e-6));
    assert!(approx_eq(sqrt_f32(-5.0), 0.0, 1.0e-6));

    assert!(approx_eq(ln_f32(1.0), 0.0, 1.0e-5));
    assert!(approx_eq(ln_f32(2.0), LN_2, 1.0e-5));
    assert!(approx_eq(ln_f32(10.0), LN_10, 1.0e-4));
    assert!(approx_eq(log10_f32(100.0), 2.0, 1.0e-4));
    assert!(approx_eq(log10_f32(1000.0), 3.0, 1.0e-4));
    assert!(approx_eq(log2_f32(8.0), 3.0, 1.0e-4));

    assert!(approx_eq(exp_f32(0.0), 1.0, 1.0e-5));
    assert!(approx_eq(exp_f32(LN_2), 2.0, 1.0e-4));
    assert!(approx_eq(pow_f32(2.0, 3.0), 8.0, 1.0e-3));
    assert!(approx_eq(pow_f32(10.0, 2.0), 100.0, 5.0e-2));

    assert!(approx_eq(sin_f32(0.0), 0.0, 1.0e-5));
    assert!(approx_eq(sin_f32(HALF_PI), 1.0, 1.0e-4));
    assert!(approx_eq(sin_f32(-HALF_PI), -1.0, 1.0e-4));
    assert!(approx_eq(cos_f32(0.0), 1.0, 1.0e-5));
    assert!(approx_eq(cos_f32(PI), -1.0, 1.0e-4));
    assert!(approx_eq(tan_f32(0.0), 0.0, 1.0e-5));
    assert!(approx_eq(tanh_f32(0.0), 0.0, 1.0e-5));
    assert!(tanh_f32(5.0) > 0.99);
    assert!(tanh_f32(-5.0) < -0.99);

    assert!(approx_eq(db_to_linear(0.0), 1.0, 1.0e-4));
    assert!(approx_eq(db_to_linear(6.0206), 2.0, 1.0e-2));
    assert!(approx_eq(linear_to_db(1.0), 0.0, 1.0e-3));
    assert!(approx_eq(linear_to_db(0.5), -6.0206, 0.05));
}

#[test]
fn perceptual_scale_round_trips() {
    let freqs = [100.0, 440.0, 1000.0, 3500.0, 8000.0];
    for &f in &freqs {
        let m = hz_to_mel(f);
        assert!(approx_eq(mel_to_hz(m), f, f * 0.01));

        let e = hz_to_erb(f);
        assert!(approx_eq(erb_to_hz(e), f, f * 0.01));

        let b = hz_to_bark(f);
        assert!(approx_eq(bark_to_hz(b), f, f * 0.02));
    }
}

#[test]
fn presets_validate_successfully() {
    let presets = [
        VocoderConfig::default(),
        VocoderConfig::preset_classic_16_robot(),
        VocoderConfig::preset_warm_analog_12(),
        VocoderConfig::preset_intelligibility_24(),
        VocoderConfig::preset_whisper_noise_16(),
        VocoderConfig::preset_wide_chorus_20(),
    ];
    for cfg in &presets {
        assert_eq!(cfg.validate(), Ok(()));
        let built = VocoderChannelBankProcessor::new(*cfg);
        assert!(built.is_ok());
    }
}

#[test]
fn validation_rejects_invalid_configs_with_chinese_messages() {
    let mut cfg = VocoderConfig::default();

    cfg.sample_rate = 1000.0;
    let err = cfg.validate().err();
    assert_eq!(err, Some(VocoderError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message().contains("采样率"));
        assert!(!e.code().is_empty());
    }

    cfg = VocoderConfig::default();
    cfg.band_count = 2;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidBandCount));
    cfg.band_count = 64;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidBandCount));

    cfg = VocoderConfig::default();
    cfg.low_freq_hz = 10.0;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidFrequencyRange));
    cfg.low_freq_hz = 5000.0;
    cfg.high_freq_hz = 2000.0;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidFrequencyRange));

    cfg = VocoderConfig::default();
    cfg.analysis_q = 0.05;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidBandwidthQ));

    cfg = VocoderConfig::default();
    cfg.attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidEnvelopeTime));

    cfg = VocoderConfig::default();
    cfg.formant_shift_semitones = 36.0;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidFormantShift));

    cfg = VocoderConfig::default();
    cfg.carrier_shift_bands = 25;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidCarrierShift));

    cfg = VocoderConfig::default();
    cfg.carrier_freq_hz = 5.0;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidCarrierParameter));

    cfg = VocoderConfig::default();
    cfg.sibilance_cutoff_hz = 50.0;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidSibilanceConfig));

    cfg = VocoderConfig::default();
    cfg.stereo_width = 3.5;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidStereoWidth));

    cfg = VocoderConfig::default();
    cfg.dry_wet_mix = 1.5;
    assert_eq!(cfg.validate(), Err(VocoderError::InvalidGainOrMix));
}

#[test]
fn band_center_spacings_are_strictly_monotonic() {
    let spacings = [
        BandSpacing::Linear,
        BandSpacing::Logarithmic,
        BandSpacing::Mel,
        BandSpacing::Erb,
        BandSpacing::Bark,
    ];
    let mut centers = [0.0f32; MAX_BANDS];
    for &spacing in &spacings {
        let res = compute_band_centers(16, 100.0, 8000.0, spacing, &mut centers);
        assert_eq!(res, Ok(()));
        assert!(approx_eq(centers[0], 100.0, 2.0));
        assert!(approx_eq(centers[15], 8000.0, 80.0));
        for i in 1..16 {
            assert!(centers[i] > centers[i - 1]);
        }
        for i in 16..MAX_BANDS {
            assert_eq!(centers[i], 0.0);
        }
    }
}

#[test]
fn biquad_bandpass_peaks_at_center_and_attenuates_skirts() {
    let sr = 48000.0;
    let center = 1000.0;
    let bp = BiquadCoeffs::bandpass_skirt(sr, center, 4.0);
    let mag_center = bp.magnitude_at(sr, center);
    let mag_low = bp.magnitude_at(sr, 125.0);
    let mag_high = bp.magnitude_at(sr, 8000.0);
    assert!(approx_eq(mag_center, 1.0, 0.05));
    assert!(mag_low < 0.08);
    assert!(mag_high < 0.08);
}

#[test]
fn cascaded_topologies_have_steeper_rejection_than_2nd_order() {
    let mut cfg2 = VocoderConfig::default();
    cfg2.topology = FilterTopology::BiquadBandpass2nd;
    cfg2.band_count = 8;
    let p2 = match VocoderChannelBankProcessor::new(cfg2) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut cfg6 = cfg2;
    cfg6.topology = FilterTopology::CascadedBandpass6th;
    let p6 = match VocoderChannelBankProcessor::new(cfg6) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let f_center = p2.telemetry().band_snapshots[4].center_hz;
    let far_freq = f_center * 0.25;
    let db2 = match p2.band_magnitude_db(4, far_freq, false) {
        Ok(v) => v,
        Err(_) => 0.0,
    };
    let db6 = match p6.band_magnitude_db(4, far_freq, false) {
        Ok(v) => v,
        Err(_) => 0.0,
    };
    assert!(db6 < db2 - 12.0);
}

#[test]
fn envelope_follower_modes_track_and_decay() {
    let modes = [
        EnvelopeDetectorMode::Peak,
        EnvelopeDetectorMode::Rms,
        EnvelopeDetectorMode::HybridPeakRms,
        EnvelopeDetectorMode::HilbertQuad,
    ];
    for &mode in &modes {
        let mut env = EnvelopeFollower::new(48000.0, 2.0, 25.0, 1.0, 10.0, 0.25, mode);
        let mut peak_seen = 0.0f32;
        for i in 0..1024 {
            let s = sin_f32(TWO_PI * 440.0 * (i as f32) / 48000.0) * 0.8;
            let v = env.process(s);
            assert!(is_finite_f32(v));
            if v > peak_seen {
                peak_seen = v;
            }
        }
        assert!(peak_seen > 0.25);

        let mut after_decay = peak_seen;
        for _ in 0..4096 {
            after_decay = env.process(0.0);
        }
        assert!(after_decay < peak_seen * 0.35);
    }
}

#[test]
fn silence_in_produces_silence_out_for_external_carrier() {
    let mut cfg = VocoderConfig::default();
    cfg.carrier_mode = CarrierSourceMode::External;
    cfg.sibilance_mode = SibilanceMode::Bypass;
    let mut proc = match VocoderChannelBankProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for _ in 0..512 {
        let (l, r) = proc.process_sample(0.0, 0.0);
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
    }
}

#[test]
fn internal_carrier_modes_generate_bounded_finite_output() {
    let modes = [
        CarrierSourceMode::InternalSawStack,
        CarrierSourceMode::InternalPulse,
        CarrierSourceMode::InternalNoise,
        CarrierSourceMode::HybridSawNoise,
    ];
    let mut mod_buf = [0.0f32; 512];
    let car_buf = [0.0f32; 512];
    let mut out_l = [0.0f32; 512];
    let mut out_r = [0.0f32; 512];
    fill_sine(&mut mod_buf, 620.0, 48000.0, 0.7);

    for &mode in &modes {
        let mut cfg = VocoderConfig::default();
        cfg.carrier_mode = mode;
        let mut proc = match VocoderChannelBankProcessor::new(cfg) {
            Ok(p) => p,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let res = proc.process_block(&mod_buf, &car_buf, &mut out_l, &mut out_r);
        assert_eq!(res, Ok(512));
        for i in 0..512 {
            assert!(is_finite_f32(out_l[i]));
            assert!(is_finite_f32(out_r[i]));
            assert!(abs_f32(out_l[i]) < 8.0);
            assert!(abs_f32(out_r[i]) < 8.0);
        }
        assert!(rms(&out_l) > 0.005);
    }
}

#[test]
fn freeze_captures_and_retains_envelopes_during_silence() {
    let mut cfg = VocoderConfig::default();
    cfg.carrier_mode = CarrierSourceMode::InternalSawStack;
    cfg.sibilance_mode = SibilanceMode::Bypass;
    let mut proc = match VocoderChannelBankProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut mod_buf = [0.0f32; 1024];
    let car_buf = [0.0f32; 1024];
    let mut out_l = [0.0f32; 1024];
    let mut out_r = [0.0f32; 1024];
    fill_sine(&mut mod_buf, 880.0, 48000.0, 0.85);
    assert_eq!(
        proc.process_block(&mod_buf, &car_buf, &mut out_l, &mut out_r),
        Ok(1024)
    );

    proc.set_freeze(true);
    let mut frozen = [0.0f32; MAX_BANDS];
    proc.frozen_envelopes(&mut frozen);
    let mut max_env = 0.0f32;
    for &v in &frozen[..16] {
        if v > max_env {
            max_env = v;
        }
    }
    assert!(max_env > 0.02);

    let silence = [0.0f32; 1024];
    assert_eq!(
        proc.process_block(&silence, &car_buf, &mut out_l, &mut out_r),
        Ok(1024)
    );
    assert!(rms(&out_l) > 0.005);
    assert!(proc.telemetry().freeze_active);
}

#[test]
fn band_mute_and_solo_control_routing() {
    let mut cfg = VocoderConfig::default();
    cfg.carrier_mode = CarrierSourceMode::InternalSawStack;
    cfg.sibilance_mode = SibilanceMode::Bypass;
    let mut proc = match VocoderChannelBankProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    for i in 0..cfg.band_count {
        assert_eq!(proc.set_band_mute(i, true), Ok(()));
    }
    assert_eq!(proc.telemetry().active_band_count, 0);
    assert_eq!(
        proc.set_band_mute(99, true),
        Err(VocoderError::InvalidBandIndex)
    );

    let mut mod_buf = [0.0f32; 256];
    let car_buf = [0.0f32; 256];
    let mut out_l = [0.0f32; 256];
    let mut out_r = [0.0f32; 256];
    fill_noise(&mut mod_buf, 0x1234_5678, 0.8);
    assert_eq!(
        proc.process_block(&mod_buf, &car_buf, &mut out_l, &mut out_r),
        Ok(256)
    );
    assert!(rms(&out_l) < 1.0e-5);
    assert!(rms(&out_r) < 1.0e-5);

    assert_eq!(proc.set_band_mute(5, false), Ok(()));
    assert_eq!(proc.set_band_solo(5, true), Ok(()));
    assert_eq!(proc.telemetry().active_band_count, 1);
}

#[test]
fn stereo_modes_and_width_produce_expected_balance() {
    let mut mod_buf = [0.0f32; 512];
    let car_buf = [0.0f32; 512];
    let mut out_l = [0.0f32; 512];
    let mut out_r = [0.0f32; 512];
    fill_noise(&mut mod_buf, 0xdead_beef, 0.7);

    let mut mono_cfg = VocoderConfig::default();
    mono_cfg.stereo_mode = StereoFieldMode::Mono;
    mono_cfg.stereo_width = 0.0;
    let mut mono_proc = match VocoderChannelBankProcessor::new(mono_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        mono_proc.process_block(&mod_buf, &car_buf, &mut out_l, &mut out_r),
        Ok(512)
    );
    for i in 0..512 {
        assert!(approx_eq(out_l[i], out_r[i], 1.0e-5));
    }

    let mut wide_cfg = VocoderConfig::default();
    wide_cfg.stereo_mode = StereoFieldMode::AlternatingPan;
    wide_cfg.stereo_width = 1.8;
    let mut wide_proc = match VocoderChannelBankProcessor::new(wide_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        wide_proc.process_block(&mod_buf, &car_buf, &mut out_l, &mut out_r),
        Ok(512)
    );
    let mut diff_energy = 0.0f32;
    for i in 0..512 {
        let d = out_l[i] - out_r[i];
        diff_energy += d * d;
    }
    assert!(diff_energy > 0.001);
}

#[test]
fn formant_shift_moves_synthesis_filter_center() {
    let mut cfg = VocoderConfig::default();
    cfg.formant_shift_semitones = 0.0;
    let mut proc = match VocoderChannelBankProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let base_target = proc.telemetry().band_snapshots[8].target_center_hz;
    assert_eq!(proc.set_formant_shift_semitones(12.0), Ok(()));
    let shifted_target = proc.telemetry().band_snapshots[8].target_center_hz;
    assert!(approx_eq(
        shifted_target,
        base_target * 2.0,
        base_target * 0.05
    ));
}

#[test]
fn block_processing_validates_lengths_and_non_finite_values() {
    let mut proc = match VocoderChannelBankProcessor::new(VocoderConfig::default()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let empty: [f32; 0] = [];
    let mut empty_out_l: [f32; 0] = [];
    let mut empty_out_r: [f32; 0] = [];
    assert_eq!(
        proc.process_block(&empty, &empty, &mut empty_out_l, &mut empty_out_r),
        Err(VocoderError::InvalidBlockSize)
    );

    let a = [0.0f32; 8];
    let b = [0.0f32; 4];
    let mut out_l = [0.0f32; 8];
    let mut out_r = [0.0f32; 8];
    assert_eq!(
        proc.process_block(&a, &b, &mut out_l, &mut out_r),
        Err(VocoderError::InvalidBufferLength)
    );

    let mut bad = [0.0f32; 8];
    bad[3] = f32::NAN;
    assert_eq!(
        proc.process_block(&bad, &a, &mut out_l, &mut out_r),
        Err(VocoderError::NonFiniteInput)
    );
}

#[test]
fn sibilance_processor_responds_to_high_frequency_noise() {
    let mut cfg = VocoderConfig::default();
    cfg.sibilance_mode = SibilanceMode::UnvoicedSwitch;
    cfg.sibilance_cutoff_hz = 3500.0;
    cfg.sibilance_threshold = 0.08;
    let mut sib = SibilanceProcessor::new(cfg.sample_rate);
    sib.configure(&cfg);

    let mut low_buf = [0.0f32; 1024];
    fill_sine(&mut low_buf, 180.0, 48000.0, 0.8);
    for &x in &low_buf {
        let _ = sib.process(x);
    }
    let low_level = sib.level();

    sib.reset();
    let mut noise_buf = [0.0f32; 1024];
    fill_noise(&mut noise_buf, 0x9999_1111, 0.8);
    for &x in &noise_buf {
        let _ = sib.process(x);
    }
    let noise_level = sib.level();
    assert!(noise_level > low_level);
}

#[test]
fn dry_wet_zero_passes_pure_carrier() {
    let mut cfg = VocoderConfig::default();
    cfg.carrier_mode = CarrierSourceMode::External;
    cfg.dry_wet_mix = 0.0;
    cfg.output_gain_db = 0.0;
    let mut proc = match VocoderChannelBankProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut mod_buf = [0.0f32; 128];
    let mut car_buf = [0.0f32; 128];
    let mut out_l = [0.0f32; 128];
    let mut out_r = [0.0f32; 128];
    fill_noise(&mut mod_buf, 0x1111_2222, 0.9);
    fill_sine(&mut car_buf, 440.0, 48000.0, 0.5);
    assert_eq!(
        proc.process_block(&mod_buf, &car_buf, &mut out_l, &mut out_r),
        Ok(128)
    );
    for i in 0..128 {
        assert!(approx_eq(out_l[i], car_buf[i], 1.0e-5));
        assert!(approx_eq(out_r[i], car_buf[i], 1.0e-5));
    }
}

#[test]
fn determinism_and_reset_produce_identical_checksum() {
    let mut cfg = VocoderConfig::preset_intelligibility_24();
    cfg.carrier_mode = CarrierSourceMode::HybridSawNoise;
    let mut proc = match VocoderChannelBankProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut mod_buf = [0.0f32; 256];
    let car_buf = [0.0f32; 256];
    let mut out_l = [0.0f32; 256];
    let mut out_r = [0.0f32; 256];
    fill_noise(&mut mod_buf, 0xabcd_ef01, 0.75);

    assert_eq!(
        proc.process_block(&mod_buf, &car_buf, &mut out_l, &mut out_r),
        Ok(256)
    );
    let ck1 = proc.state_checksum();
    proc.reset();
    assert_eq!(proc.telemetry().total_frames_processed, 0);
    assert_eq!(
        proc.process_block(&mod_buf, &car_buf, &mut out_l, &mut out_r),
        Ok(256)
    );
    let ck2 = proc.state_checksum();
    assert_eq!(ck1, ck2);
}

#[test]
fn long_run_stability_no_nan_or_explosion() {
    let mut proc = match VocoderChannelBankProcessor::new(VocoderConfig::default()) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut rng = XorShift32::new(0x55aa_55aa);
    for _ in 0..24000 {
        let m = rng.next_bipolar() * 0.9;
        let (l, r) = proc.process_sample(m, 0.0);
        assert!(is_finite_f32(l));
        assert!(is_finite_f32(r));
        assert!(abs_f32(l) < 10.0);
        assert!(abs_f32(r) < 10.0);
    }
    assert_eq!(proc.telemetry().total_frames_processed, 24000);
}
