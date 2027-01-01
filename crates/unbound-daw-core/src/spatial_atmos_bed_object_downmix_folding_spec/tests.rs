use std::collections::{BTreeMap, BTreeSet};

use super::{
    BedChannelMetadata, ChannelLabel, ChannelLayer, DirectionVector, DownmixConfig,
    DownmixFoldingError, DownmixMode, EnergyNormalizationMode, HeightFoldingPolicy,
    LfeRoutingPolicy, ObjectFrameSample, ObjectPosition, ObjectRenderMetadata, PhaseFoldingPolicy,
    Polarity, SpeakerLayout, TrimParameters, build_downmix_folding_matrix, db_to_linear,
    map_object_to_target_gains, render_downmix_block, render_downmix_frame,
    validate_folding_matrix,
};

#[test]
fn layout_channel_counts_and_direction_vectors_are_valid() {
    let expected = [
        (SpeakerLayout::Stereo20, 2, false, false),
        (SpeakerLayout::Quad40, 4, false, false),
        (SpeakerLayout::Surround51, 6, true, false),
        (SpeakerLayout::Surround71, 8, true, false),
        (SpeakerLayout::Atmos514, 10, true, true),
        (SpeakerLayout::Atmos712, 10, true, true),
        (SpeakerLayout::Atmos714, 12, true, true),
        (SpeakerLayout::Atmos916, 16, true, true),
    ];

    for (layout, count, has_lfe, has_height) in expected {
        assert_eq!(layout.channel_count(), count);
        assert_eq!(layout.has_lfe(), has_lfe);
        assert_eq!(layout.has_height_channels(), has_height);
        assert!(!layout.name().is_empty());
        assert_eq!(layout.to_string(), layout.name());

        for (idx, ch) in layout.channels().into_iter().enumerate() {
            assert_eq!(layout.channel_index(ch), Some(idx));
            assert!(!ch.code().is_empty());
            assert_eq!(ch.to_string(), ch.code());
            let dir = ch.direction();
            if ch.layer() == ChannelLayer::Lfe {
                assert!(dir.norm() < 1.0e-12);
                assert_eq!(
                    dir.normalized(),
                    DirectionVector {
                        x: 0.0,
                        y: 0.0,
                        z: 0.0
                    }
                );
            } else {
                assert!((dir.norm() - 1.0).abs() < 1.0e-9);
                assert!((dir.normalized().norm() - 1.0).abs() < 1.0e-9);
            }
        }
    }
}

#[test]
fn atmos_714_to_stereo_loro_conserves_constant_power() -> Result<(), String> {
    let cfg = DownmixConfig::new(
        SpeakerLayout::Atmos714,
        SpeakerLayout::Stereo20,
        DownmixMode::LoRo,
    );
    let matrix = build_downmix_folding_matrix(&cfg).map_err(|e| e.to_string())?;
    let report = validate_folding_matrix(&matrix, &cfg).map_err(|e| e.to_string())?;

    assert_eq!(report.height_channels_folded, 4);
    assert!(!report.lfe_folded_to_mains);
    assert!(report.total_active_cells >= 11);
    for (ch, power) in &report.source_row_powers {
        if *ch == ChannelLabel::Lfe {
            assert!(power.abs() < 1.0e-12);
        } else {
            assert!((*power - 1.0).abs() < 1.0e-9);
        }
    }
    Ok(())
}

#[test]
fn atmos_916_to_stereo_ltrt_encodes_quadrature_phase() -> Result<(), String> {
    let cfg = DownmixConfig::new(
        SpeakerLayout::Atmos916,
        SpeakerLayout::Stereo20,
        DownmixMode::LtRt,
    );
    let matrix = build_downmix_folding_matrix(&cfg).map_err(|e| e.to_string())?;
    let report = validate_folding_matrix(&matrix, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(report.height_channels_folded, 6);

    let ls_to_l = matrix
        .cell(ChannelLabel::Ls, ChannelLabel::L)
        .ok_or_else(|| "缺少 Ls 至 L 单元".to_string())?;
    let rs_to_r = matrix
        .cell(ChannelLabel::Rs, ChannelLabel::R)
        .ok_or_else(|| "缺少 Rs 至 R 单元".to_string())?;

    assert!(ls_to_l.gain.abs() < 1.0e-9);
    assert!(ls_to_l.quadrature_gain > 0.99);
    assert!((ls_to_l.phase_degrees - 90.0).abs() < 1.0e-9);

    assert!(rs_to_r.gain.abs() < 1.0e-9);
    assert!(rs_to_r.quadrature_gain < -0.99);
    assert!((rs_to_r.phase_degrees + 90.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn atmos_714_to_712_and_712_to_714_preserve_height_layer() -> Result<(), String> {
    let cfg_down = DownmixConfig::new(
        SpeakerLayout::Atmos714,
        SpeakerLayout::Atmos712,
        DownmixMode::StandardItuBs775,
    );
    let mat_down = build_downmix_folding_matrix(&cfg_down).map_err(|e| e.to_string())?;
    let report_down = validate_folding_matrix(&mat_down, &cfg_down).map_err(|e| e.to_string())?;
    assert_eq!(report_down.height_channels_folded, 0);
    assert!(
        mat_down
            .cell(ChannelLabel::Ltf, ChannelLabel::Ltm)
            .is_some()
    );
    assert!(
        mat_down
            .cell(ChannelLabel::Rtr, ChannelLabel::Rtm)
            .is_some()
    );

    let cfg_up = DownmixConfig::new(
        SpeakerLayout::Atmos712,
        SpeakerLayout::Atmos714,
        DownmixMode::StandardItuBs775,
    );
    let mat_up = build_downmix_folding_matrix(&cfg_up).map_err(|e| e.to_string())?;
    let report_up = validate_folding_matrix(&mat_up, &cfg_up).map_err(|e| e.to_string())?;
    assert_eq!(report_up.height_channels_folded, 0);
    assert!(mat_up.cell(ChannelLabel::Ltm, ChannelLabel::Ltf).is_some());
    assert!(mat_up.cell(ChannelLabel::Ltm, ChannelLabel::Ltr).is_some());
    Ok(())
}

#[test]
fn height_mid_layer_blend_and_drop_policies_work() -> Result<(), String> {
    let mut cfg_blend = DownmixConfig::new(
        SpeakerLayout::Atmos714,
        SpeakerLayout::Surround51,
        DownmixMode::LoRo,
    );
    cfg_blend.height_policy = HeightFoldingPolicy::MidLayerBlend { ear_ratio: 0.25 };
    let mat_blend = build_downmix_folding_matrix(&cfg_blend).map_err(|e| e.to_string())?;
    let ltf_l = mat_blend
        .cell(ChannelLabel::Ltf, ChannelLabel::L)
        .ok_or_else(|| "缺少 Ltf 至 L 单元".to_string())?;
    let ltf_ls = mat_blend
        .cell(ChannelLabel::Ltf, ChannelLabel::Ls)
        .ok_or_else(|| "缺少 Ltf 至 Ls 单元".to_string())?;
    assert!((ltf_l.power() - 0.25).abs() < 1.0e-9);
    assert!((ltf_ls.power() - 0.75).abs() < 1.0e-9);

    let mut cfg_drop = cfg_blend.clone();
    cfg_drop.height_policy = HeightFoldingPolicy::DropHeight;
    let mat_drop = build_downmix_folding_matrix(&cfg_drop).map_err(|e| e.to_string())?;
    let report_drop = validate_folding_matrix(&mat_drop, &cfg_drop).map_err(|e| e.to_string())?;
    assert_eq!(report_drop.height_channels_folded, 0);
    assert!(mat_drop.row_cells(ChannelLabel::Ltf).is_empty());
    Ok(())
}

#[test]
fn trim_polarity_and_bed_override_are_applied_deterministically() -> Result<(), String> {
    let mut cfg = DownmixConfig::new(
        SpeakerLayout::Atmos712,
        SpeakerLayout::Atmos712,
        DownmixMode::Direct,
    );
    cfg.normalization = EnergyNormalizationMode::None;
    cfg.trims = TrimParameters {
        surround_trim_db: -6.0,
        height_trim_db: -3.0,
        top_trim_db: 3.0,
        surround_polarity: Polarity::Inverted,
        height_polarity: Polarity::Normal,
        top_polarity: Polarity::Inverted,
        direct_render_override: false,
    };
    cfg.bed_overrides.insert(
        ChannelLabel::C,
        BedChannelMetadata {
            channel: ChannelLabel::C,
            trim_gain_db: 0.0,
            polarity: Polarity::Normal,
            muted: true,
        },
    );

    let mat_a = build_downmix_folding_matrix(&cfg).map_err(|e| e.to_string())?;
    let mat_b = build_downmix_folding_matrix(&cfg).map_err(|e| e.to_string())?;
    assert_eq!(mat_a, mat_b);

    let ls = mat_a
        .cell(ChannelLabel::Ls, ChannelLabel::Ls)
        .ok_or_else(|| "缺少 Ls 单元".to_string())?;
    assert!((ls.gain + db_to_linear(-6.0)).abs() < 1.0e-9);
    assert!((ls.phase_degrees - 180.0).abs() < 1.0e-9);

    let ltm = mat_a
        .cell(ChannelLabel::Ltm, ChannelLabel::Ltm)
        .ok_or_else(|| "缺少 Ltm 单元".to_string())?;
    assert!((ltm.gain + db_to_linear(3.0)).abs() < 1.0e-9);
    assert!(mat_a.cell(ChannelLabel::C, ChannelLabel::C).is_none());
    Ok(())
}

#[test]
fn lfe_fold_to_mains_with_lowpass_block_filters_step_signal() -> Result<(), String> {
    let mut cfg = DownmixConfig::new(
        SpeakerLayout::Surround51,
        SpeakerLayout::Stereo20,
        DownmixMode::LoRo,
    );
    cfg.lfe_policy = LfeRoutingPolicy::FoldToMainsWithLowPass {
        gain_db: -3.0,
        cutoff_hz: 80.0,
    };

    let matrix = build_downmix_folding_matrix(&cfg).map_err(|e| e.to_string())?;
    let report = validate_folding_matrix(&matrix, &cfg).map_err(|e| e.to_string())?;
    assert!(report.lfe_folded_to_mains);

    let mut frame = BTreeMap::new();
    frame.insert(ChannelLabel::Lfe, 1.0);
    let bed_frames = vec![frame.clone(), frame.clone(), frame.clone(), frame];
    let obj_frames = vec![Vec::new(), Vec::new(), Vec::new(), Vec::new()];

    let out_a =
        render_downmix_block(&cfg, &bed_frames, &obj_frames, 48_000).map_err(|e| e.to_string())?;
    let out_b =
        render_downmix_block(&cfg, &bed_frames, &obj_frames, 48_000).map_err(|e| e.to_string())?;
    assert_eq!(out_a, out_b);
    assert_eq!(out_a.frames.len(), 4);

    let first_l = out_a.frames[0]
        .samples
        .get(&ChannelLabel::L)
        .copied()
        .unwrap_or(0.0);
    let last_l = out_a.frames[3]
        .samples
        .get(&ChannelLabel::L)
        .copied()
        .unwrap_or(0.0);
    assert!(first_l > 0.0);
    assert!(last_l > first_l);
    assert!(out_a.block_energy_ratio > 0.0);
    Ok(())
}

#[test]
fn object_height_folding_and_snap_to_speaker_behave_deterministically() -> Result<(), String> {
    let trims = TrimParameters::default();
    let obj_snap = ObjectRenderMetadata {
        object_id: 11,
        position: ObjectPosition {
            x: -0.5,
            y: 0.866,
            z: 0.0,
        },
        divergence: 0.0,
        gain_db: 0.0,
        polarity: Polarity::Normal,
        snap_to_speaker: true,
        excluded_channels: BTreeSet::new(),
    };
    let gains_snap = map_object_to_target_gains(
        &obj_snap,
        SpeakerLayout::Surround51,
        &trims,
        HeightFoldingPolicy::CollapseToEar,
        EnergyNormalizationMode::ConstantPower,
    )
    .map_err(|e| e.to_string())?;
    assert!((gains_snap.get(&ChannelLabel::L).copied().unwrap_or(0.0) - 1.0).abs() < 1.0e-9);

    let obj_height = ObjectRenderMetadata {
        object_id: 12,
        position: ObjectPosition {
            x: 0.6,
            y: 0.4,
            z: 0.9,
        },
        divergence: 0.2,
        gain_db: 0.0,
        polarity: Polarity::Normal,
        snap_to_speaker: false,
        excluded_channels: BTreeSet::new(),
    };
    let gains_ear = map_object_to_target_gains(
        &obj_height,
        SpeakerLayout::Stereo20,
        &trims,
        HeightFoldingPolicy::CollapseToEar,
        EnergyNormalizationMode::ConstantPower,
    )
    .map_err(|e| e.to_string())?;
    let ear_power: f64 = gains_ear.values().map(|g| g * g).sum();
    assert!((ear_power - 1.0).abs() < 1.0e-9);

    let gains_drop = map_object_to_target_gains(
        &obj_height,
        SpeakerLayout::Stereo20,
        &trims,
        HeightFoldingPolicy::DropHeight,
        EnergyNormalizationMode::ConstantPower,
    )
    .map_err(|e| e.to_string())?;
    assert!(gains_drop.values().all(|g| g.abs() < 1.0e-12));
    Ok(())
}

#[test]
fn frame_downmix_combines_bed_and_object_with_loudness_and_amplitude_modes() -> Result<(), String> {
    let mut cfg = DownmixConfig::new(
        SpeakerLayout::Atmos714,
        SpeakerLayout::Quad40,
        DownmixMode::StandardItuBs775,
    );
    cfg.normalization = EnergyNormalizationMode::LoudnessWeighted;
    cfg.phase_policy = PhaseFoldingPolicy::PolarityInvertedSurrounds;

    let mat = build_downmix_folding_matrix(&cfg).map_err(|e| e.to_string())?;
    let _report = validate_folding_matrix(&mat, &cfg).map_err(|e| e.to_string())?;

    let mut bed = BTreeMap::new();
    bed.insert(ChannelLabel::L, 0.5);
    bed.insert(ChannelLabel::Ls, 0.25);

    let obj = ObjectFrameSample {
        metadata: ObjectRenderMetadata {
            object_id: 7,
            position: ObjectPosition {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            },
            divergence: 0.1,
            gain_db: -3.0,
            polarity: Polarity::Normal,
            snap_to_speaker: false,
            excluded_channels: BTreeSet::new(),
        },
        sample: 0.4,
    };

    let out_a =
        render_downmix_frame(&cfg, &bed, std::slice::from_ref(&obj)).map_err(|e| e.to_string())?;
    let out_b =
        render_downmix_frame(&cfg, &bed, std::slice::from_ref(&obj)).map_err(|e| e.to_string())?;
    assert_eq!(out_a, out_b);
    assert!(out_a.input_energy > 0.0);
    assert!(out_a.output_energy > 0.0);
    assert!(out_a.peak_amplitude > 0.0);

    cfg.normalization = EnergyNormalizationMode::ConstantAmplitude;
    let mat_amp = build_downmix_folding_matrix(&cfg).map_err(|e| e.to_string())?;
    let _report_amp = validate_folding_matrix(&mat_amp, &cfg).map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn invalid_inputs_are_rejected_with_simplified_chinese_errors() {
    let mut cfg_trim = DownmixConfig::new(
        SpeakerLayout::Atmos714,
        SpeakerLayout::Stereo20,
        DownmixMode::LoRo,
    );
    cfg_trim.trims.surround_trim_db = 30.0;
    let err_trim = build_downmix_folding_matrix(&cfg_trim);
    assert!(matches!(
        err_trim,
        Err(DownmixFoldingError::InvalidTrimGain { .. })
    ));
    if let Err(e) = err_trim {
        assert!(e.to_string().contains("修剪增益参数无效"));
    }

    let mut cfg_lfe = DownmixConfig::new(
        SpeakerLayout::Surround51,
        SpeakerLayout::Stereo20,
        DownmixMode::LoRo,
    );
    cfg_lfe.lfe_policy = LfeRoutingPolicy::FoldToMainsWithLowPass {
        gain_db: 0.0,
        cutoff_hz: 500.0,
    };
    let err_lfe = build_downmix_folding_matrix(&cfg_lfe);
    assert!(matches!(
        err_lfe,
        Err(DownmixFoldingError::InvalidLfeParameter { .. })
    ));
    if let Err(e) = err_lfe {
        assert!(e.to_string().contains("低频效果声道路由参数无效"));
    }

    let mut cfg_blend = DownmixConfig::new(
        SpeakerLayout::Atmos714,
        SpeakerLayout::Stereo20,
        DownmixMode::LoRo,
    );
    cfg_blend.height_policy = HeightFoldingPolicy::MidLayerBlend { ear_ratio: 1.5 };
    let err_blend = build_downmix_folding_matrix(&cfg_blend);
    assert!(matches!(
        err_blend,
        Err(DownmixFoldingError::InvalidHeightBlendRatio { .. })
    ));
    if let Err(e) = err_blend {
        assert!(e.to_string().contains("高度层混合比例无效"));
    }

    let cfg_ok = DownmixConfig::new(
        SpeakerLayout::Stereo20,
        SpeakerLayout::Stereo20,
        DownmixMode::LoRo,
    );
    let mut bad_bed = BTreeMap::new();
    bad_bed.insert(ChannelLabel::L, f64::NAN);
    let err_nan = render_downmix_frame(&cfg_ok, &bad_bed, &[]);
    assert!(matches!(
        err_nan,
        Err(DownmixFoldingError::NonFiniteSample { .. })
    ));
    if let Err(e) = err_nan {
        assert!(e.to_string().contains("非有限数值"));
    }

    let mut bad_ch = BTreeMap::new();
    bad_ch.insert(ChannelLabel::Ltf, 0.5);
    let err_ch = render_downmix_frame(&cfg_ok, &bad_ch, &[]);
    assert!(matches!(
        err_ch,
        Err(DownmixFoldingError::UnknownSourceChannel { .. })
    ));
    if let Err(e) = err_ch {
        assert!(e.to_string().contains("不属于源扬声器布局"));
    }

    let bad_obj = ObjectRenderMetadata {
        object_id: 99,
        position: ObjectPosition {
            x: 2.0,
            y: 0.0,
            z: 0.0,
        },
        divergence: 0.0,
        gain_db: 0.0,
        polarity: Polarity::Normal,
        snap_to_speaker: false,
        excluded_channels: BTreeSet::new(),
    };
    let err_pos = map_object_to_target_gains(
        &bad_obj,
        SpeakerLayout::Stereo20,
        &TrimParameters::default(),
        HeightFoldingPolicy::CollapseToEar,
        EnergyNormalizationMode::ConstantPower,
    );
    assert!(matches!(
        err_pos,
        Err(DownmixFoldingError::InvalidObjectPosition { .. })
    ));
    if let Err(e) = err_pos {
        assert!(e.to_string().contains("空间坐标"));
    }

    let err_rate = render_downmix_block(&cfg_ok, &[], &[], 1_000);
    assert!(matches!(
        err_rate,
        Err(DownmixFoldingError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err_rate {
        assert!(e.to_string().contains("采样率无效"));
    }

    let err_mismatch = render_downmix_block(&cfg_ok, &[BTreeMap::new()], &[], 48_000);
    assert!(matches!(
        err_mismatch,
        Err(DownmixFoldingError::FrameCountMismatch { .. })
    ));
    if let Err(e) = err_mismatch {
        assert!(e.to_string().contains("帧数不一致"));
    }
}

#[test]
fn validate_folding_matrix_detects_tampered_energy_and_bounds() -> Result<(), String> {
    let mut cfg = DownmixConfig::new(
        SpeakerLayout::Surround51,
        SpeakerLayout::Stereo20,
        DownmixMode::LoRo,
    );
    let mut matrix = build_downmix_folding_matrix(&cfg).map_err(|e| e.to_string())?;
    if let Some(cell) = matrix.weights.get_mut(&(ChannelLabel::C, ChannelLabel::L)) {
        cell.gain = 2.0;
    }
    let err_energy = validate_folding_matrix(&matrix, &cfg);
    assert!(matches!(
        err_energy,
        Err(DownmixFoldingError::EnergyConservationViolation { .. })
    ));
    if let Err(e) = err_energy {
        assert!(e.to_string().contains("折叠能量未守恒"));
    }

    cfg.max_coefficient_gain_linear = 1.5;
    let err_bound = validate_folding_matrix(&matrix, &cfg);
    assert!(matches!(
        err_bound,
        Err(DownmixFoldingError::MatrixCoefficientOutOfRange { .. })
    ));
    if let Err(e) = err_bound {
        assert!(e.to_string().contains("折叠矩阵系数超限"));
    }
    Ok(())
}
