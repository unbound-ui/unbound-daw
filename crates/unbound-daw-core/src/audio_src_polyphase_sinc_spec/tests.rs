use super::{
    PolyphaseSincConfig, SrcQualityPreset, SrcSpecError, StandardSampleRate, bessel_i0,
    build_polyphase_sinc_spec, build_preset_spec, common_rate_conversion_matrix,
    estimate_required_taps, gcd_u32, kaiser_attenuation_from_beta, kaiser_beta_from_attenuation,
    kaiser_window_weight, normalized_sinc, reduce_sample_rate_ratio, reduce_standard_ratio,
};

#[test]
fn reduces_standard_sample_rate_ratios() -> Result<(), SrcSpecError> {
    let r_441_48 = reduce_standard_ratio(StandardSampleRate::Hz44100, StandardSampleRate::Hz48000)?;
    assert_eq!(r_441_48.up_factor, 160);
    assert_eq!(r_441_48.down_factor, 147);
    assert_eq!(r_441_48.gcd, 300);
    assert!(r_441_48.is_upsampling);
    assert!(!r_441_48.is_downsampling);
    assert!(!r_441_48.is_identity);

    let r_48_441 = reduce_standard_ratio(StandardSampleRate::Hz48000, StandardSampleRate::Hz44100)?;
    assert_eq!(r_48_441.up_factor, 147);
    assert_eq!(r_48_441.down_factor, 160);
    assert!(r_48_441.is_downsampling);

    let r_441_882 =
        reduce_standard_ratio(StandardSampleRate::Hz44100, StandardSampleRate::Hz88200)?;
    assert_eq!(r_441_882.up_factor, 2);
    assert_eq!(r_441_882.down_factor, 1);

    let r_48_192 =
        reduce_standard_ratio(StandardSampleRate::Hz48000, StandardSampleRate::Hz192000)?;
    assert_eq!(r_48_192.up_factor, 4);
    assert_eq!(r_48_192.down_factor, 1);

    let r_96_96 = reduce_standard_ratio(StandardSampleRate::Hz96000, StandardSampleRate::Hz96000)?;
    assert_eq!(r_96_96.up_factor, 1);
    assert_eq!(r_96_96.down_factor, 1);
    assert!(r_96_96.is_identity);

    assert_eq!(gcd_u32(44_100, 192_000), 300);
    let matrix = common_rate_conversion_matrix()?;
    assert_eq!(matrix.len(), 25);
    assert_eq!(
        StandardSampleRate::from_hz(88_200),
        Some(StandardSampleRate::Hz88200)
    );
    assert_eq!(StandardSampleRate::from_hz(32_000), None);
    Ok(())
}

#[test]
fn validates_kaiser_bessel_and_sinc_math() -> Result<(), SrcSpecError> {
    assert!((bessel_i0(0.0)? - 1.0).abs() < 1e-12);
    assert!((bessel_i0(1.0)? - 1.266_065_877_752_008_4).abs() < 1e-10);
    assert!((normalized_sinc(0.0) - 1.0).abs() < 1e-12);
    assert!(normalized_sinc(1.0).abs() < 1e-12);
    assert!(normalized_sinc(-2.0).abs() < 1e-12);

    let beta_90 = kaiser_beta_from_attenuation(90.0)?;
    let att_roundtrip = kaiser_attenuation_from_beta(beta_90)?;
    assert!((att_roundtrip - 90.0).abs() < 1e-4);

    let w_left = kaiser_window_weight(0, 33, beta_90)?;
    let w_right = kaiser_window_weight(32, 33, beta_90)?;
    let w_center = kaiser_window_weight(16, 33, beta_90)?;
    assert!((w_left - w_right).abs() < 1e-12);
    assert!((w_center - 1.0).abs() < 1e-12);
    assert!(w_left < w_center);

    let taps = estimate_required_taps(96.0, 2_000.0, 48_000)?;
    assert!(taps >= 140);
    Ok(())
}

#[test]
fn builds_normalized_polyphase_table_for_441_to_48() -> Result<(), SrcSpecError> {
    let spec = build_preset_spec(44_100, 48_000, SrcQualityPreset::Standard)?;
    assert_eq!(spec.num_phases, 160);
    assert_eq!(spec.taps_per_phase, 16);
    assert_eq!(spec.total_taps, 2_560);
    assert_eq!(spec.phases.len(), 160);
    for (idx, phase_sum) in spec.phase_sums.iter().enumerate() {
        assert!(
            (*phase_sum - 1.0).abs() < 1e-12,
            "phase {idx} sum mismatch: {phase_sum}"
        );
    }
    assert!(spec.group_delay.input_delay_samples > 7.0);
    assert!(spec.group_delay.output_delay_samples > 8.0);
    assert!(spec.group_delay.delay_ms > 0.0);
    assert!(spec.group_delay.residual_output_samples.abs() <= 0.5);
    assert!(spec.stopband.measured_attenuation_db > 55.0);

    let spec_again = build_preset_spec(44_100, 48_000, SrcQualityPreset::Standard)?;
    assert_eq!(spec.fingerprint, spec_again.fingerprint);
    Ok(())
}

#[test]
fn compares_all_quality_presets_monotonically() -> Result<(), SrcSpecError> {
    let draft = build_preset_spec(48_000, 96_000, SrcQualityPreset::Draft)?;
    let standard = build_preset_spec(48_000, 96_000, SrcQualityPreset::Standard)?;
    let high = build_preset_spec(48_000, 96_000, SrcQualityPreset::High)?;
    let mastering = build_preset_spec(48_000, 96_000, SrcQualityPreset::Mastering)?;

    assert!(draft.taps_per_phase < standard.taps_per_phase);
    assert!(standard.taps_per_phase < high.taps_per_phase);
    assert!(high.taps_per_phase < mastering.taps_per_phase);

    assert!(draft.beta < standard.beta);
    assert!(standard.beta < high.beta);
    assert!(high.beta < mastering.beta);

    assert!(draft.group_delay.delay_ms < mastering.group_delay.delay_ms);
    assert!(mastering.stopband.empirical_attenuation_db > draft.stopband.empirical_attenuation_db);
    Ok(())
}

#[test]
fn handles_downsampling_and_phase_cap() -> Result<(), SrcSpecError> {
    let config = PolyphaseSincConfig {
        src_rate_hz: 96_000,
        dst_rate_hz: 44_100,
        taps_per_phase: 24,
        max_phases: 64,
        target_attenuation_db: 100.0,
        cutoff_margin: 0.90,
    };
    let spec = build_polyphase_sinc_spec(&config)?;
    assert_eq!(spec.ratio.up_factor, 147);
    assert_eq!(spec.ratio.down_factor, 320);
    assert_eq!(spec.num_phases, 64);
    assert!(spec.cutoff_ratio < (0.90 / 64.0));
    for sum in &spec.phase_sums {
        assert!((*sum - 1.0).abs() < 1e-12);
    }
    assert!(spec.stopband.measured_attenuation_db > 65.0);
    assert!(spec.stopband.transition_width_hz > 0.0);
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let err_rate = reduce_sample_rate_ratio(0, 48_000);
    assert!(matches!(
        err_rate,
        Err(SrcSpecError::InvalidSampleRate { .. })
    ));
    if let Err(err) = err_rate {
        assert!(err.to_string().contains("采样率无效"));
    }

    let err_taps = build_polyphase_sinc_spec(&PolyphaseSincConfig {
        src_rate_hz: 44_100,
        dst_rate_hz: 48_000,
        taps_per_phase: 2,
        max_phases: 160,
        target_attenuation_db: 90.0,
        cutoff_margin: 0.9,
    });
    assert!(matches!(
        err_taps,
        Err(SrcSpecError::InvalidTapsPerPhase { .. })
    ));
    if let Err(err) = err_taps {
        assert!(err.to_string().contains("每相抽头数无效"));
    }

    let err_att = kaiser_beta_from_attenuation(10.0);
    assert!(matches!(
        err_att,
        Err(SrcSpecError::InvalidAttenuationDb { .. })
    ));
    if let Err(err) = err_att {
        assert!(err.to_string().contains("目标阻带衰减无效"));
    }

    let err_width = estimate_required_taps(90.0, 30_000.0, 48_000);
    assert!(matches!(
        err_width,
        Err(SrcSpecError::InvalidTransitionWidth { .. })
    ));
    if let Err(err) = err_width {
        assert!(err.to_string().contains("过渡带宽度无效"));
    }
}
