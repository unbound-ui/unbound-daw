use super::{
    AllpassDiffuserCascade, AllpassStageConfig, VelvetDecorrelationError, VelvetNoiseConfig,
    VelvetSequenceKind, apply_stereo_decorrelation_mix, build_decorrelation_spec_report,
    build_multichannel_velvet_bank, build_velvet_sparse_kernel, compute_binaural_coherence,
    compute_signal_energy, derive_channel_seed, evaluate_bank_energy_conservation,
    evaluate_multichannel_coherence_matrix, fnv1a_hash_bytes, solve_coherence_blend_gains,
};
use std::collections::BTreeMap;

fn default_config() -> VelvetNoiseConfig {
    VelvetNoiseConfig {
        sample_rate_hz: 48_000,
        duration_ms: 40.0,
        pulses_per_sec: 2_000.0,
        sequence_kind: VelvetSequenceKind::Original,
        seed: 0x2027_0102_0000_0187,
        normalize_unit_energy: true,
    }
}

#[test]
fn test_velvet_kernel_determinism_and_sparsity() -> Result<(), VelvetDecorrelationError> {
    let cfg = default_config();
    let k1 = build_velvet_sparse_kernel(&cfg, 0)?;
    let k2 = build_velvet_sparse_kernel(&cfg, 0)?;
    assert_eq!(k1.fingerprint, k2.fingerprint);
    assert_eq!(k1.pulses, k2.pulses);
    assert_eq!(k1.total_samples, 1_920);
    assert!(k1.pulse_count() >= 70);
    assert!(k1.sparsity_ratio() > 0.90);
    let energy = k1.recompute_energy_l2_sq();
    assert!((energy - 1.0).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn test_velvet_sequence_variants_conserve_energy() -> Result<(), VelvetDecorrelationError> {
    let variants = [
        VelvetSequenceKind::Original,
        VelvetSequenceKind::AdditiveRandom,
        VelvetSequenceKind::Extended,
        VelvetSequenceKind::DarkVelvet,
    ];
    for kind in variants {
        let mut cfg = default_config();
        cfg.sequence_kind = kind;
        let kernel = build_velvet_sparse_kernel(&cfg, 1)?;
        let report = kernel.verify_energy_conservation(0.01)?;
        assert!(report.conserved);
        assert!(report.deviation_db.abs() < 1.0e-9);
    }
    Ok(())
}

#[test]
fn test_multichannel_bank_decorrelation_and_report() -> Result<(), VelvetDecorrelationError> {
    let cfg = default_config();
    let report = build_decorrelation_spec_report(&cfg, 4, 0.05)?;
    assert_eq!(report.channel_count, 4);
    assert!(report.all_energies_conserved);
    assert_eq!(report.pulse_counts.len(), 4);
    assert_eq!(report.sparsity_ratios.len(), 4);
    assert_eq!(report.pairwise_coherence.len(), 16);
    for ch in 0..4 {
        let diag = match report.pairwise_coherence.get(&(ch, ch)) {
            Some(v) => *v,
            None => 0.0,
        };
        assert!((diag - 1.0).abs() < 1.0e-9);
    }
    assert!(report.max_abs_off_diagonal_coherence < 0.35);
    assert_ne!(
        derive_channel_seed(cfg.seed, 0),
        derive_channel_seed(cfg.seed, 1)
    );
    Ok(())
}

#[test]
fn test_sparse_convolution_matches_impulse() -> Result<(), VelvetDecorrelationError> {
    let cfg = default_config();
    let kernel = build_velvet_sparse_kernel(&cfg, 2)?;
    let impulse = [1.0, 0.0, 0.0, 0.0];
    let convolved = kernel.convolve_signal(&impulse)?;
    let dense = kernel.to_dense_ir();
    assert_eq!(convolved.len(), dense.len() + 3);
    for (i, v) in dense.iter().enumerate() {
        assert!((convolved[i] - v).abs() < 1.0e-12);
    }
    let e_out = compute_signal_energy(&convolved)?;
    assert!((e_out - 1.0).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn test_allpass_diffuser_cascade_energy_preservation() -> Result<(), VelvetDecorrelationError> {
    let cascade_l = AllpassDiffuserCascade::default_decorrelation_cascade(48_000, 0, 6, 0.62)?;
    let cascade_r = AllpassDiffuserCascade::default_decorrelation_cascade(48_000, 1, 6, 0.62)?;
    let ir_l = cascade_l.impulse_response(8_192)?;
    let ir_r = cascade_r.impulse_response(8_192)?;
    let eval = compute_binaural_coherence(&ir_l, &ir_r)?;
    assert!(eval.abs_coherence < 0.35);
    let gain_l_db = cascade_l.energy_gain_db(8_192)?;
    let gain_r_db = cascade_r.energy_gain_db(8_192)?;
    assert!(gain_l_db.abs() < 0.15);
    assert!(gain_r_db.abs() < 0.15);
    Ok(())
}

#[test]
fn test_coherence_control_law_and_stereo_mix() -> Result<(), VelvetDecorrelationError> {
    let law_half = solve_coherence_blend_gains(0.5)?;
    assert!((law_half.energy_sum_sq - 1.0).abs() < 1.0e-12);
    assert!((law_half.dry_gain * law_half.dry_gain - 0.5).abs() < 1.0e-12);
    assert!((law_half.wet_gain * law_half.wet_gain - 0.5).abs() < 1.0e-12);

    let law_neg = solve_coherence_blend_gains(-0.25)?;
    assert!((law_neg.energy_sum_sq - 1.0).abs() < 1.0e-12);
    assert!((law_neg.wet_right_polarity + 1.0).abs() < 1.0e-12);

    let cfg = default_config();
    let bank = build_multichannel_velvet_bank(&cfg, 2)?;
    let k0 = match bank.get(&0) {
        Some(k) => k,
        None => return Err(VelvetDecorrelationError::EmptyKernel),
    };
    let k1 = match bank.get(&1) {
        Some(k) => k,
        None => return Err(VelvetDecorrelationError::EmptyKernel),
    };
    let wet_l = k0.to_dense_ir();
    let wet_r = k1.to_dense_ir();
    let dry = vec![0.0; wet_l.len()];
    let (out_l, out_r) = apply_stereo_decorrelation_mix(&dry, &dry, &wet_l, &wet_r, 0.0)?;
    let e_l = compute_signal_energy(&out_l)?;
    let e_r = compute_signal_energy(&out_r)?;
    assert!((e_l - 1.0).abs() < 1.0e-12);
    assert!((e_r - 1.0).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn test_error_messages_and_boundary_validation() {
    let mut bad_rate = default_config();
    bad_rate.sample_rate_hz = 1_000;
    let err_rate = build_velvet_sparse_kernel(&bad_rate, 0);
    assert!(matches!(
        err_rate,
        Err(VelvetDecorrelationError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err_rate {
        assert!(!e.message_zh().is_empty());
        assert!(e.message_zh().contains("采样率"));
    }

    let mut bad_density = default_config();
    bad_density.pulses_per_sec = 30_000.0;
    let err_density = build_velvet_sparse_kernel(&bad_density, 0);
    assert!(matches!(
        err_density,
        Err(VelvetDecorrelationError::InvalidPulseDensity { .. })
    ));

    let bad_stage = AllpassDiffuserCascade::new(vec![AllpassStageConfig {
        stage_index: 0,
        delay_samples: 12,
        feedback_gain: 1.0,
    }]);
    assert!(matches!(
        bad_stage,
        Err(VelvetDecorrelationError::InvalidAllpassGain { .. })
    ));

    let dup_stage = AllpassDiffuserCascade::new(vec![
        AllpassStageConfig {
            stage_index: 3,
            delay_samples: 17,
            feedback_gain: 0.5,
        },
        AllpassStageConfig {
            stage_index: 3,
            delay_samples: 23,
            feedback_gain: -0.5,
        },
    ]);
    assert!(matches!(
        dup_stage,
        Err(VelvetDecorrelationError::DuplicateStageIndex { stage_index: 3 })
    ));

    let err_coh = solve_coherence_blend_gains(1.5);
    assert!(matches!(
        err_coh,
        Err(VelvetDecorrelationError::InvalidCoherenceTarget { .. })
    ));

    let empty_bank = BTreeMap::new();
    assert!(matches!(
        evaluate_bank_energy_conservation(&empty_bank, 0.5),
        Err(VelvetDecorrelationError::EmptyKernelList)
    ));
    let empty_signals = BTreeMap::new();
    assert!(matches!(
        evaluate_multichannel_coherence_matrix(&empty_signals),
        Err(VelvetDecorrelationError::EmptyKernelList)
    ));

    assert_ne!(fnv1a_hash_bytes(b"left"), fnv1a_hash_bytes(b"right"));
}
