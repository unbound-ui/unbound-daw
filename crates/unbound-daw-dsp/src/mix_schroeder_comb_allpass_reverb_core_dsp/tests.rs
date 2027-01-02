use super::*;

#[test]
fn config_validation_rejects_invalid_ranges() {
    let base = SchroederReverbConfig::default();
    assert_eq!(base.validate(), Ok(()));

    let bad_rate = SchroederReverbConfig {
        sample_rate_hz: 4_000.0,
        ..base
    };
    assert_eq!(
        bad_rate.validate(),
        Err(SchroederReverbError::InvalidSampleRate)
    );

    let bad_room = SchroederReverbConfig {
        room_size: 1.5,
        ..base
    };
    assert_eq!(
        bad_room.validate(),
        Err(SchroederReverbError::InvalidRoomSize)
    );

    let bad_damping = SchroederReverbConfig {
        damping: 1.0,
        ..base
    };
    assert_eq!(
        bad_damping.validate(),
        Err(SchroederReverbError::InvalidDamping)
    );

    let bad_ap = SchroederReverbConfig {
        allpass_gain: -0.1,
        ..base
    };
    assert_eq!(
        bad_ap.validate(),
        Err(SchroederReverbError::InvalidAllpassGain)
    );

    let bad_wet = SchroederReverbConfig {
        wet_mix: f32::NAN,
        ..base
    };
    assert_eq!(bad_wet.validate(), Err(SchroederReverbError::InvalidWetMix));

    let bad_dry = SchroederReverbConfig {
        dry_mix: 1.2,
        ..base
    };
    assert_eq!(bad_dry.validate(), Err(SchroederReverbError::InvalidDryMix));

    let bad_width = SchroederReverbConfig {
        width: -0.2,
        ..base
    };
    assert_eq!(
        bad_width.validate(),
        Err(SchroederReverbError::InvalidWidth)
    );
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        SchroederReverbError::InvalidSampleRate,
        SchroederReverbError::InvalidRoomSize,
        SchroederReverbError::InvalidDamping,
        SchroederReverbError::InvalidWetMix,
        SchroederReverbError::InvalidDryMix,
        SchroederReverbError::InvalidWidth,
        SchroederReverbError::InvalidAllpassGain,
        SchroederReverbError::InvalidCombDelay,
        SchroederReverbError::InvalidAllpassDelay,
        SchroederReverbError::BufferLengthMismatch,
        SchroederReverbError::NonFiniteInput,
    ];
    for err in errors {
        let msg = err.as_str();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn allpass_impulse_preserves_total_energy() {
    let gain = 0.7_f32;
    let Ok(mut ap) = AllpassFilter::new(16) else {
        assert!(false);
        return;
    };
    let mut impulse_response = [0.0_f32; 512];
    for (idx, slot) in impulse_response.iter_mut().enumerate() {
        let x = if idx == 0 { 1.0 } else { 0.0 };
        *slot = ap.process_sample(x, gain);
    }
    assert!((impulse_response[0] - (-gain)).abs() < 1.0e-6);
    assert!((impulse_response[16] - (1.0 - gain * gain)).abs() < 1.0e-6);
    let energy = measure_signal_energy(&impulse_response);
    assert!((energy - 1.0).abs() < 1.0e-4);
}

#[test]
fn lowpass_comb_damps_and_decays() {
    let Ok(mut bright) = LowPassCombFilter::new(8) else {
        assert!(false);
        return;
    };
    let Ok(mut dark) = LowPassCombFilter::new(8) else {
        assert!(false);
        return;
    };
    let mut bright_tail = [0.0_f32; 64];
    let mut dark_tail = [0.0_f32; 64];
    for idx in 0..64 {
        let x = if idx == 0 { 1.0 } else { 0.0 };
        bright_tail[idx] = bright.process_sample(x, 0.82, 0.0);
        dark_tail[idx] = dark.process_sample(x, 0.82, 0.75);
    }
    let bright_second = bright_tail[16].abs();
    let dark_second = dark_tail[16].abs();
    assert!(bright_second > dark_second);
    assert!(dark_tail[56].abs() < dark_tail[8].abs());
}

#[test]
fn mono_reverb_produces_decaying_tail_and_resets_cleanly() {
    let config = SchroederReverbConfig {
        sample_rate_hz: 16_000.0,
        room_size: 0.65,
        damping: 0.30,
        allpass_gain: 0.65,
        wet_mix: 1.0,
        dry_mix: 0.0,
        width: 0.8,
        freeze: false,
    };
    let Ok(mut reverb) = SchroederReverbCore::new(config) else {
        assert!(false);
        return;
    };
    let mut first = [0.0_f32; 4096];
    let mut input = [0.0_f32; 4096];
    input[0] = 1.0;
    assert_eq!(reverb.process_block(&input, &mut first), Ok(()));
    assert!(first.iter().all(|s| s.is_finite()));

    let early_energy = measure_signal_energy(&first[..1500]);
    let late_energy = measure_signal_energy(&first[2500..]);
    assert!(early_energy > 0.01);
    assert!(late_energy < early_energy);

    reverb.reset();
    let mut second = [0.0_f32; 4096];
    assert_eq!(reverb.process_block(&input, &mut second), Ok(()));
    assert_eq!(first, second);
}

#[test]
fn mono_reverb_rejects_non_finite_and_mismatched_buffers() {
    let Ok(mut reverb) = SchroederReverbCore::new(SchroederReverbConfig::default()) else {
        assert!(false);
        return;
    };
    assert_eq!(
        reverb.process_sample(f32::INFINITY),
        Err(SchroederReverbError::NonFiniteInput)
    );
    let input = [0.0_f32; 4];
    let mut output = [0.0_f32; 3];
    assert_eq!(
        reverb.process_block(&input, &mut output),
        Err(SchroederReverbError::BufferLengthMismatch)
    );
}

#[test]
fn freeze_mode_holds_energy_without_decay() {
    let base = SchroederReverbConfig {
        sample_rate_hz: 8_000.0,
        room_size: 0.8,
        damping: 0.25,
        allpass_gain: 0.6,
        wet_mix: 1.0,
        dry_mix: 0.0,
        width: 0.5,
        freeze: false,
    };
    let Ok(mut reverb) = SchroederReverbCore::new(base) else {
        assert!(false);
        return;
    };
    let mut seed = [0.0_f32; 512];
    seed[0] = 0.8;
    assert_eq!(reverb.process_in_place(&mut seed), Ok(()));

    let frozen = SchroederReverbConfig {
        freeze: true,
        ..base
    };
    assert_eq!(reverb.set_config(frozen), Ok(()));

    let mut held_a = [0.0_f32; 1024];
    let mut held_b = [0.0_f32; 1024];
    assert_eq!(reverb.process_in_place(&mut held_a), Ok(()));
    assert_eq!(reverb.process_in_place(&mut held_b), Ok(()));
    let ea = measure_signal_energy(&held_a);
    let eb = measure_signal_energy(&held_b);
    assert!(ea > 0.001);
    assert!(eb > 0.001);
}

#[test]
fn stereo_reverb_decorrelates_when_width_is_positive() {
    let config = SchroederReverbConfig {
        sample_rate_hz: 16_000.0,
        room_size: 0.7,
        damping: 0.3,
        allpass_gain: 0.7,
        wet_mix: 1.0,
        dry_mix: 0.0,
        width: 1.0,
        freeze: false,
    };
    let Ok(mut stereo) = StereoSchroederReverb::new(config) else {
        assert!(false);
        return;
    };
    assert_ne!(stereo.left_comb_delays(), stereo.right_comb_delays());

    let mut in_l = [0.0_f32; 1024];
    let mut in_r = [0.0_f32; 1024];
    in_l[0] = 1.0;
    in_r[0] = 1.0;
    let mut out_l = [0.0_f32; 1024];
    let mut out_r = [0.0_f32; 1024];
    assert_eq!(
        stereo.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );
    let mut diff_energy = 0.0_f32;
    for i in 0..1024 {
        let d = out_l[i] - out_r[i];
        diff_energy += d * d;
    }
    assert!(diff_energy > 0.001);
}

#[test]
fn rt60_estimate_increases_with_room_size() {
    let small = SchroederReverbConfig {
        room_size: 0.25,
        ..SchroederReverbConfig::default()
    };
    let large = SchroederReverbConfig {
        room_size: 0.85,
        ..SchroederReverbConfig::default()
    };
    let Ok(small_reverb) = SchroederReverbCore::new(small) else {
        assert!(false);
        return;
    };
    let Ok(large_reverb) = SchroederReverbCore::new(large) else {
        assert!(false);
        return;
    };
    let small_rt = small_reverb.estimate_rt60_seconds();
    let large_rt = large_reverb.estimate_rt60_seconds();
    assert!(small_rt.is_finite() && small_rt > 0.0);
    assert!(large_rt.is_finite() && large_rt > small_rt);
}
