use super::{
    FilterTopology, FormantFilterConfig, FormantFilterError, FormantVowelFilterDsp, VoiceProfile,
    VowelPreset, interpolate_vowel_pair,
};

fn build_impulse(len: usize) -> [f32; 256] {
    let mut buf = [0.0_f32; 256];
    if len > 0 {
        buf[0] = 1.0;
    }
    buf
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, sample_rate_hz: f32) {
    let two_pi = 2.0 * core::f32::consts::PI;
    for (idx, sample) in buf.iter_mut().enumerate() {
        let phase = two_pi * freq_hz * (idx as f32) / sample_rate_hz;
        *sample = super::sin_approx(phase) * 0.5;
    }
}

fn rms(buf: &[f32]) -> f32 {
    let mut sum = 0.0_f32;
    for &s in buf {
        sum += s * s;
    }
    super::sqrt_approx(sum / buf.len() as f32)
}

#[test]
fn rejects_invalid_config_parameters_with_chinese_messages() {
    let mut cfg = FormantFilterConfig::default();
    cfg.sample_rate_hz = 100.0;
    let err = FormantVowelFilterDsp::new(cfg).err();
    assert_eq!(err, Some(FormantFilterError::InvalidSampleRate));
    assert!(
        FormantFilterError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = FormantFilterConfig::default();
    cfg.morph_position = 5.0;
    assert_eq!(
        FormantVowelFilterDsp::new(cfg).err(),
        Some(FormantFilterError::InvalidMorphPosition)
    );

    cfg = FormantFilterConfig::default();
    cfg.formant_shift_semitones = 20.0;
    assert_eq!(
        FormantVowelFilterDsp::new(cfg).err(),
        Some(FormantFilterError::InvalidFormantShift)
    );

    cfg = FormantFilterConfig::default();
    cfg.resonance_scale = 0.1;
    assert_eq!(
        FormantVowelFilterDsp::new(cfg).err(),
        Some(FormantFilterError::InvalidResonance)
    );

    cfg = FormantFilterConfig::default();
    cfg.mix = -0.1;
    assert_eq!(
        FormantVowelFilterDsp::new(cfg).err(),
        Some(FormantFilterError::InvalidMix)
    );

    cfg = FormantFilterConfig::default();
    cfg.output_gain_db = 40.0;
    assert_eq!(
        FormantVowelFilterDsp::new(cfg).err(),
        Some(FormantFilterError::InvalidOutputGain)
    );

    cfg = FormantFilterConfig::default();
    cfg.stereo_spread_semitones = 5.0;
    assert_eq!(
        FormantVowelFilterDsp::new(cfg).err(),
        Some(FormantFilterError::InvalidStereoSpread)
    );

    cfg = FormantFilterConfig::default();
    cfg.tilt_db = -30.0;
    assert_eq!(
        FormantVowelFilterDsp::new(cfg).err(),
        Some(FormantFilterError::InvalidTilt)
    );

    cfg = FormantFilterConfig::default();
    cfg.drive = 1.5;
    assert_eq!(
        FormantVowelFilterDsp::new(cfg).err(),
        Some(FormantFilterError::InvalidDrive)
    );

    cfg = FormantFilterConfig::default();
    cfg.active_bands = 0;
    assert_eq!(
        FormantVowelFilterDsp::new(cfg).err(),
        Some(FormantFilterError::InvalidBandCount)
    );
}

#[test]
fn vowel_a_emphasizes_f1_over_distant_frequency() {
    let cfg = FormantFilterConfig::default();
    let mut dsp = match FormantVowelFilterDsp::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    dsp.set_vowel(VowelPreset::A);

    let mut l_f1 = [0.0_f32; 512];
    let mut r_f1 = [0.0_f32; 512];
    fill_sine(&mut l_f1, 730.0, 48_000.0);
    r_f1.copy_from_slice(&l_f1);
    let res_f1 = dsp.process_stereo_block(&mut l_f1, &mut r_f1);
    assert!(res_f1.is_ok());

    dsp.reset();
    let mut l_off = [0.0_f32; 512];
    let mut r_off = [0.0_f32; 512];
    fill_sine(&mut l_off, 1_650.0, 48_000.0);
    r_off.copy_from_slice(&l_off);
    let res_off = dsp.process_stereo_block(&mut l_off, &mut r_off);
    assert!(res_off.is_ok());

    assert!(rms(&l_f1[128..]) > rms(&l_off[128..]) * 2.0);
}

#[test]
fn bypass_and_dry_mix_preserve_input_samples() {
    let mut cfg = FormantFilterConfig::default();
    cfg.bypass = true;
    let mut dsp = match FormantVowelFilterDsp::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };

    let (ol, or) = dsp.process_sample(0.42, -0.37);
    assert!((ol - 0.42).abs() < 1.0e-6);
    assert!((or + 0.37).abs() < 1.0e-6);

    dsp.set_bypass(false);
    assert!(dsp.set_mix(0.0).is_ok());
    dsp.snap_smoothers();
    let (ml, mr) = dsp.process_sample(0.25, -0.5);
    assert!((ml - 0.25).abs() < 1.0e-4);
    assert!((mr + 0.5).abs() < 1.0e-4);
}

#[test]
fn morph_interpolation_moves_formants_monotonically_between_a_and_i() {
    let mid = interpolate_vowel_pair(VowelPreset::A, VowelPreset::I, 0.5);
    assert!(mid[0].frequency_hz < 730.0 && mid[0].frequency_hz > 270.0);
    assert!(mid[1].frequency_hz > 1_090.0 && mid[1].frequency_hz < 2_290.0);
}

#[test]
fn formant_shift_scales_frequencies_by_octave() {
    let cfg = FormantFilterConfig::default();
    let mut dsp = match FormantVowelFilterDsp::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let base_f1 = dsp.active_bands()[0].frequency_hz;
    assert!(dsp.set_formant_shift_semitones(12.0).is_ok());
    let shifted_f1 = dsp.active_bands()[0].frequency_hz;
    assert!((shifted_f1 / base_f1 - 2.0).abs() < 0.05);
}

#[test]
fn stereo_spread_creates_distinct_channel_outputs() {
    let mut cfg = FormantFilterConfig::default();
    cfg.stereo_spread_semitones = 1.5;
    let mut dsp = match FormantVowelFilterDsp::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let mut left = build_impulse(256);
    let mut right = build_impulse(256);
    let tel = dsp.process_stereo_block(&mut left, &mut right);
    assert!(tel.is_ok());
    let mut diff_sum = 0.0_f32;
    for i in 0..256 {
        diff_sum += (left[i] - right[i]).abs();
    }
    assert!(diff_sum > 0.05);
}

#[test]
fn sanitizes_non_finite_inputs_and_remains_stable() {
    let cfg = FormantFilterConfig::default();
    let mut dsp = match FormantVowelFilterDsp::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let (ol, or) = dsp.process_sample(f32::NAN, f32::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());

    let (ol2, or2) = dsp.process_sample(0.0, f32::NEG_INFINITY);
    assert!(ol2.is_finite());
    assert!(or2.is_finite());
}

#[test]
fn series_topology_and_voice_profiles_produce_finite_audio() {
    let profiles = [
        VoiceProfile::Male,
        VoiceProfile::Female,
        VoiceProfile::Child,
        VoiceProfile::Robot,
    ];
    for profile in profiles {
        let mut cfg = FormantFilterConfig::default();
        cfg.voice_profile = profile;
        cfg.topology = FilterTopology::Series;
        cfg.drive = 0.35;
        let mut dsp = match FormantVowelFilterDsp::new(cfg) {
            Ok(v) => v,
            Err(_) => return assert!(false),
        };
        let mut left = [0.0_f32; 256];
        let mut right = [0.0_f32; 256];
        fill_sine(&mut left, 440.0, 48_000.0);
        right.copy_from_slice(&left);
        let tel = dsp.process_stereo_block(&mut left, &mut right);
        assert!(tel.is_ok());
        for i in 0..256 {
            assert!(left[i].is_finite());
            assert!(right[i].is_finite());
        }
    }
}

#[test]
fn interleaved_processing_matches_planar_processing() {
    let cfg = FormantFilterConfig::default();
    let mut dsp_a = match FormantVowelFilterDsp::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let mut dsp_b = match FormantVowelFilterDsp::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };

    let mut left = [0.0_f32; 64];
    let mut right = [0.0_f32; 64];
    fill_sine(&mut left, 600.0, 48_000.0);
    fill_sine(&mut right, 900.0, 48_000.0);

    let mut interleaved = [0.0_f32; 128];
    for i in 0..64 {
        interleaved[i * 2] = left[i];
        interleaved[i * 2 + 1] = right[i];
    }

    assert!(dsp_a.process_stereo_block(&mut left, &mut right).is_ok());
    assert!(dsp_b.process_interleaved(&mut interleaved).is_ok());

    for i in 0..64 {
        assert!((left[i] - interleaved[i * 2]).abs() < 1.0e-6);
        assert!((right[i] - interleaved[i * 2 + 1]).abs() < 1.0e-6);
    }
}

#[test]
fn mismatched_buffer_lengths_return_error() {
    let cfg = FormantFilterConfig::default();
    let mut dsp = match FormantVowelFilterDsp::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let mut left = [0.0_f32; 8];
    let mut right = [0.0_f32; 7];
    assert_eq!(
        dsp.process_stereo_block(&mut left, &mut right).err(),
        Some(FormantFilterError::BufferLengthMismatch)
    );
    let mut odd = [0.0_f32; 5];
    assert_eq!(
        dsp.process_interleaved(&mut odd).err(),
        Some(FormantFilterError::BufferLengthMismatch)
    );
}

#[test]
fn magnitude_response_peaks_near_f1_for_vowel_a() {
    let cfg = FormantFilterConfig::default();
    let dsp = match FormantVowelFilterDsp::new(cfg) {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    let db_at_f1 = dsp.evaluate_magnitude_db(730.0);
    let db_at_low = dsp.evaluate_magnitude_db(120.0);
    assert!(db_at_f1 > db_at_low + 8.0);
}
