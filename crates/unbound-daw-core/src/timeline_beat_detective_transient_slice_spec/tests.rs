use super::*;

fn make_standard_drum_group() -> Result<DrumGroupSpec, BeatDetectiveError> {
    let range = SampleRange::new(10_000, 106_000)?;
    Ok(DrumGroupSpec {
        group_name: String::from("主鼓组"),
        sample_rate_hz: 48_000,
        tracks: vec![
            DrumGroupTrack {
                track_id: 1,
                name: String::from("底鼓"),
                role: DrumTrackRole::Kick,
                is_guide_track: true,
                guide_weight_bps: 10_000,
                region_range: range,
                source_offset_samples: 4_800,
                source_total_samples: 120_000,
                phase_locked: true,
            },
            DrumGroupTrack {
                track_id: 2,
                name: String::from("军鼓"),
                role: DrumTrackRole::Snare,
                is_guide_track: true,
                guide_weight_bps: 9_500,
                region_range: range,
                source_offset_samples: 4_800,
                source_total_samples: 120_000,
                phase_locked: true,
            },
            DrumGroupTrack {
                track_id: 3,
                name: String::from("顶部吊麦"),
                role: DrumTrackRole::Overhead,
                is_guide_track: false,
                guide_weight_bps: 6_000,
                region_range: range,
                source_offset_samples: 4_800,
                source_total_samples: 120_000,
                phase_locked: true,
            },
        ],
    })
}

#[test]
fn test_transient_detection_sensitivity_min_interval_and_trigger_pad()
-> Result<(), BeatDetectiveError> {
    let group = make_standard_drum_group()?;
    let selection = SampleRange::new(10_000, 106_000)?;
    let candidates = vec![
        TransientCandidate {
            track_id: 1,
            sample_pos: 10_500,
            strength_bps: 8_500,
            peak_db_hundredths: -300,
            zero_crossing_offset: -12,
        },
        TransientCandidate {
            track_id: 3,
            sample_pos: 10_540,
            strength_bps: 7_200,
            peak_db_hundredths: -800,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 2,
            sample_pos: 10_900,
            strength_bps: 2_000,
            peak_db_hundredths: -2400,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 2,
            sample_pos: 11_200,
            strength_bps: 9_200,
            peak_db_hundredths: -150,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 2,
            sample_pos: 22_000,
            strength_bps: 8_800,
            peak_db_hundredths: -200,
            zero_crossing_offset: -8,
        },
    ];

    let cfg = TransientDetectionConfig {
        sensitivity_bps: 7_000,
        min_interval_samples: 1_500,
        trigger_pad_samples: 240,
        snap_cut_to_zero_crossing: true,
        merge_window_samples: 96,
        coincidence_anchor: CoincidenceAnchorPolicy::EarliestOnset,
        priority_mode: TransientPriorityMode::GuideTracksOnly,
    };

    let report = detect_group_transients(&group, &candidates, selection, &cfg)?;
    assert_eq!(report.threshold_bps, 3_000);
    assert_eq!(report.ignored_by_priority_mode, 1);
    assert_eq!(report.suppressed_by_sensitivity, 1);
    assert_eq!(report.suppressed_by_min_interval, 1);
    assert_eq!(report.detected.len(), 2);

    assert_eq!(report.detected[0].anchor_sample, 11_200);
    assert_eq!(report.detected[0].cut_sample, 10_960);
    assert_eq!(report.detected[0].trigger_pad_applied, 240);

    assert_eq!(report.detected[1].anchor_sample, 22_000);
    assert_eq!(report.detected[1].cut_sample, 21_752);
    assert_eq!(report.detected[1].trigger_pad_applied, 248);
    assert!(report.summary_zh().contains("瞬态侦测完成"));
    Ok(())
}

#[test]
fn test_multi_track_coincidence_merge_and_phase_locked_slicing() -> Result<(), BeatDetectiveError> {
    let group = make_standard_drum_group()?;
    let selection = SampleRange::new(10_000, 58_000)?;
    let candidates = vec![
        TransientCandidate {
            track_id: 1,
            sample_pos: 10_000,
            strength_bps: 9_000,
            peak_db_hundredths: -200,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 3,
            sample_pos: 10_060,
            strength_bps: 8_500,
            peak_db_hundredths: -600,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 2,
            sample_pos: 22_120,
            strength_bps: 9_400,
            peak_db_hundredths: -100,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 3,
            sample_pos: 22_180,
            strength_bps: 8_000,
            peak_db_hundredths: -700,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 1,
            sample_pos: 34_000,
            strength_bps: 9_100,
            peak_db_hundredths: -200,
            zero_crossing_offset: 0,
        },
    ];

    let cfg = TransientDetectionConfig {
        sensitivity_bps: 6_500,
        min_interval_samples: 2_000,
        trigger_pad_samples: 200,
        snap_cut_to_zero_crossing: false,
        merge_window_samples: 100,
        coincidence_anchor: CoincidenceAnchorPolicy::EarliestOnset,
        priority_mode: TransientPriorityMode::WeightedSumAllTracks,
    };

    let report = detect_group_transients(&group, &candidates, selection, &cfg)?;
    assert_eq!(report.merged_cross_track_count, 2);
    assert_eq!(report.detected.len(), 3);
    assert_eq!(report.detected[0].contributing_tracks.len(), 2);
    assert_eq!(report.detected[0].anchor_sample, 10_000);
    assert_eq!(report.detected[0].cut_sample, 10_000);
    assert_eq!(report.detected[1].anchor_sample, 22_120);
    assert_eq!(report.detected[1].cut_sample, 21_920);

    let slice_plan = slice_drum_group_phase_locked(&group, selection, &report.detected)?;
    assert_eq!(slice_plan.slices.len(), 3);
    assert_eq!(slice_plan.max_phase_drift_samples(), 0);
    for slice in &slice_plan.slices {
        assert_eq!(slice.track_slices.len(), 3);
        for ts in slice.track_slices.values() {
            assert_eq!(ts.timeline_range, slice.original_range);
        }
    }
    Ok(())
}

#[test]
fn test_quantize_strength_exclude_within_and_swing() -> Result<(), BeatDetectiveError> {
    let group = make_standard_drum_group()?;
    let selection = SampleRange::new(10_000, 58_000)?;
    let candidates = vec![
        TransientCandidate {
            track_id: 1,
            sample_pos: 10_000,
            strength_bps: 9_500,
            peak_db_hundredths: -100,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 2,
            sample_pos: 16_200,
            strength_bps: 9_000,
            peak_db_hundredths: -200,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 1,
            sample_pos: 22_900,
            strength_bps: 9_200,
            peak_db_hundredths: -150,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 2,
            sample_pos: 27_400,
            strength_bps: 8_900,
            peak_db_hundredths: -250,
            zero_crossing_offset: 0,
        },
    ];

    let det_cfg = TransientDetectionConfig {
        sensitivity_bps: 7_000,
        min_interval_samples: 1_000,
        trigger_pad_samples: 150,
        snap_cut_to_zero_crossing: false,
        merge_window_samples: 64,
        coincidence_anchor: CoincidenceAnchorPolicy::EarliestOnset,
        priority_mode: TransientPriorityMode::GuideTracksOnly,
    };
    let det = detect_group_transients(&group, &candidates, selection, &det_cfg)?;
    let slice_plan = slice_drum_group_phase_locked(&group, selection, &det.detected)?;

    let grid = QuantizeGridSpec {
        sample_rate_hz: 48_000,
        tempo_milli_bpm: 120_000,
        grid_origin_sample: 10_000,
        division: GridDivision::Sixteenth,
        swing_bps: 0,
    };
    assert_eq!(grid.nominal_step_samples(), 6_000);

    let conform_cfg = SliceConformConfig {
        strength_bps: 5_000,
        exclude_within_bps: 1_000,
        include_within_bps: 9_000,
        preserve_first_slice_start: true,
        min_slice_spacing_samples: 1_000,
        collision_policy: QuantizeCollisionPolicy::ClampWithMinSpacing,
    };

    let report = conform_slices_to_grid(&slice_plan, &grid, &conform_cfg)?;
    assert_eq!(
        report.slices[0].decision,
        QuantizeDecision::PreservedFirstSlice
    );
    assert_eq!(report.slices[0].applied_shift_samples, 0);

    assert_eq!(
        report.slices[1].decision,
        QuantizeDecision::ExcludedWithinWindow
    );
    assert_eq!(report.slices[1].applied_shift_samples, 0);
    assert_eq!(report.excluded_within_count, 1);

    assert_eq!(report.slices[2].decision, QuantizeDecision::MovedEarlier);
    assert_eq!(report.slices[2].raw_grid_delta_samples, -900);
    assert_eq!(report.slices[2].applied_shift_samples, -450);

    assert_eq!(report.slices[3].decision, QuantizeDecision::MovedLater);
    assert_eq!(report.slices[3].raw_grid_delta_samples, 600);
    assert_eq!(report.slices[3].applied_shift_samples, 300);

    let swing_grid = QuantizeGridSpec {
        sample_rate_hz: 48_000,
        tempo_milli_bpm: 120_000,
        grid_origin_sample: 10_000,
        division: GridDivision::Eighth,
        swing_bps: 1_667,
    };
    assert_eq!(swing_grid.nominal_step_samples(), 12_000);
    assert_eq!(swing_grid.grid_sample_at(0), 10_000);
    assert_eq!(swing_grid.grid_sample_at(1), 24_000);
    assert_eq!(swing_grid.grid_sample_at(2), 34_000);
    Ok(())
}

#[test]
fn test_gap_fill_tail_extension_overlap_trim_and_crossfade_blend() -> Result<(), BeatDetectiveError>
{
    let group = make_standard_drum_group()?;
    let selection = SampleRange::new(10_000, 58_000)?;
    let candidates = vec![
        TransientCandidate {
            track_id: 1,
            sample_pos: 10_000,
            strength_bps: 9_500,
            peak_db_hundredths: -100,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 2,
            sample_pos: 21_200,
            strength_bps: 9_500,
            peak_db_hundredths: -100,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 1,
            sample_pos: 34_800,
            strength_bps: 9_500,
            peak_db_hundredths: -100,
            zero_crossing_offset: 0,
        },
    ];

    let det_cfg = TransientDetectionConfig {
        sensitivity_bps: 7_000,
        min_interval_samples: 1_000,
        trigger_pad_samples: 200,
        snap_cut_to_zero_crossing: false,
        merge_window_samples: 64,
        coincidence_anchor: CoincidenceAnchorPolicy::EarliestOnset,
        priority_mode: TransientPriorityMode::GuideTracksOnly,
    };
    let grid = QuantizeGridSpec {
        sample_rate_hz: 48_000,
        tempo_milli_bpm: 120_000,
        grid_origin_sample: 10_000,
        division: GridDivision::Eighth,
        swing_bps: 0,
    };
    let conform_cfg = SliceConformConfig {
        strength_bps: 10_000,
        exclude_within_bps: 0,
        include_within_bps: 10_000,
        preserve_first_slice_start: true,
        min_slice_spacing_samples: 1_000,
        collision_policy: QuantizeCollisionPolicy::ClampWithMinSpacing,
    };
    let gap_xf_cfg = GapFillCrossfadeConfig {
        fill_gaps_enabled: true,
        max_fill_gap_samples: Some(2_400),
        crossfade_enabled: true,
        crossfade_length_samples: 240,
        crossfade_curve: CrossfadeCurve::EqualPower,
        crossfade_alignment: CrossfadeAlignment::PreSeam,
        max_slice_crossfade_fraction_bps: 2_500,
        protect_next_transient: true,
    };

    let result = run_beat_detective_pipeline(
        &group,
        &candidates,
        selection,
        &det_cfg,
        &grid,
        &conform_cfg,
        &gap_xf_cfg,
    )?;

    assert!(result.audit.passed);
    assert_eq!(result.audit.max_inter_track_phase_drift_samples, 0);
    assert_eq!(result.timeline.seams.len(), 2);

    assert_eq!(
        result.timeline.seams[0].gap_fill_status,
        GapFillStatus::FilledFullyByTailExtension {
            extended_samples: 800
        }
    );
    assert_eq!(result.timeline.seams[1].overlap_trimmed_samples, 1_600);

    let xf0 = match result.timeline.seams[0].crossfade_window {
        Some(win) => win,
        None => {
            return Err(BeatDetectiveError::MonotonicityViolation {
                detail: String::from("预期首处接缝应生成交叉淡化窗口"),
            });
        }
    };
    assert_eq!(xf0.end, result.timeline.slices[1].final_range.start);
    assert_eq!(xf0.len(), 240);

    let mid_sample = xf0.start + xf0.len() / 2;
    let instr = result.timeline.playback_instruction_at(1, mid_sample)?;
    match instr {
        PlaybackSampleInstruction::CrossfadeBlend {
            left_gain,
            right_gain,
            ..
        } => {
            let power_sum = left_gain * left_gain + right_gain * right_gain;
            assert!((power_sum - 1.0).abs() < 1e-6);
        }
        _ => {
            return Err(BeatDetectiveError::MonotonicityViolation {
                detail: String::from("交叉淡化窗口中点应返回双片段混合指令"),
            });
        }
    }
    Ok(())
}

#[test]
fn test_anti_collision_crossfade_clamping_and_transient_protection()
-> Result<(), BeatDetectiveError> {
    let range = SampleRange::new(0, 4_000)?;
    let group = DrumGroupSpec {
        group_name: String::from("高速军鼓滚奏"),
        sample_rate_hz: 48_000,
        tracks: vec![DrumGroupTrack {
            track_id: 1,
            name: String::from("军鼓"),
            role: DrumTrackRole::Snare,
            is_guide_track: true,
            guide_weight_bps: 10_000,
            region_range: range,
            source_offset_samples: 2_000,
            source_total_samples: 10_000,
            phase_locked: true,
        }],
    };
    let candidates = vec![
        TransientCandidate {
            track_id: 1,
            sample_pos: 100,
            strength_bps: 9_000,
            peak_db_hundredths: -200,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 1,
            sample_pos: 500,
            strength_bps: 9_000,
            peak_db_hundredths: -200,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 1,
            sample_pos: 900,
            strength_bps: 9_000,
            peak_db_hundredths: -200,
            zero_crossing_offset: 0,
        },
    ];
    let det_cfg = TransientDetectionConfig {
        sensitivity_bps: 7_000,
        min_interval_samples: 200,
        trigger_pad_samples: 40,
        snap_cut_to_zero_crossing: false,
        merge_window_samples: 16,
        coincidence_anchor: CoincidenceAnchorPolicy::EarliestOnset,
        priority_mode: TransientPriorityMode::GuideTracksOnly,
    };
    let grid = QuantizeGridSpec {
        sample_rate_hz: 48_000,
        tempo_milli_bpm: 120_000,
        grid_origin_sample: 0,
        division: GridDivision::CustomSamples(400),
        swing_bps: 0,
    };
    let conform_cfg = SliceConformConfig {
        strength_bps: 0,
        exclude_within_bps: 0,
        include_within_bps: 10_000,
        preserve_first_slice_start: false,
        min_slice_spacing_samples: 100,
        collision_policy: QuantizeCollisionPolicy::ClampWithMinSpacing,
    };
    let gap_xf_cfg = GapFillCrossfadeConfig {
        fill_gaps_enabled: true,
        max_fill_gap_samples: None,
        crossfade_enabled: true,
        crossfade_length_samples: 360,
        crossfade_curve: CrossfadeCurve::SCurve,
        crossfade_alignment: CrossfadeAlignment::CenteredOnSeam,
        max_slice_crossfade_fraction_bps: 5_000,
        protect_next_transient: true,
    };

    let result = run_beat_detective_pipeline(
        &group,
        &candidates,
        range,
        &det_cfg,
        &grid,
        &conform_cfg,
        &gap_xf_cfg,
    )?;
    assert!(result.audit.passed);
    assert_eq!(result.audit.crossfade_collision_count, 0);
    for seam in &result.timeline.seams {
        if let Some(xf) = seam.crossfade_window {
            let right_anchor = result.timeline.slices[seam.right_slice_index].transient_anchor;
            assert!(xf.end <= right_anchor);
        }
    }
    Ok(())
}

#[test]
fn test_handle_shortfall_partial_gap_fill_and_audit_warning() -> Result<(), BeatDetectiveError> {
    let range = SampleRange::new(0, 24_000)?;
    let group = DrumGroupSpec {
        group_name: String::from("短余量鼓组"),
        sample_rate_hz: 48_000,
        tracks: vec![
            DrumGroupTrack {
                track_id: 1,
                name: String::from("底鼓"),
                role: DrumTrackRole::Kick,
                is_guide_track: true,
                guide_weight_bps: 10_000,
                region_range: range,
                source_offset_samples: 100,
                source_total_samples: 24_300,
                phase_locked: true,
            },
            DrumGroupTrack {
                track_id: 2,
                name: String::from("军鼓"),
                role: DrumTrackRole::Snare,
                is_guide_track: true,
                guide_weight_bps: 10_000,
                region_range: range,
                source_offset_samples: 100,
                source_total_samples: 24_150,
                phase_locked: true,
            },
        ],
    };

    let slices = vec![
        PhaseLockedSlice {
            slice_index: 0,
            transient_anchor: 200,
            trigger_pad_applied: 200,
            original_range: SampleRange::new(0, 23_900)?,
            track_slices: build_manual_track_slices(&group, SampleRange::new(0, 23_900)?)?,
        },
        PhaseLockedSlice {
            slice_index: 1,
            transient_anchor: 23_950,
            trigger_pad_applied: 50,
            original_range: SampleRange::new(23_900, 24_000)?,
            track_slices: build_manual_track_slices(&group, SampleRange::new(23_900, 24_000)?)?,
        },
    ];
    let plan = DrumGroupSlicePlan {
        group_name: group.group_name.clone(),
        sample_rate_hz: group.sample_rate_hz,
        selection: range,
        track_order: vec![1, 2],
        slices,
    };
    let grid = QuantizeGridSpec {
        sample_rate_hz: 48_000,
        tempo_milli_bpm: 120_000,
        grid_origin_sample: 0,
        division: GridDivision::CustomSamples(25_000),
        swing_bps: 0,
    };
    let conform_cfg = SliceConformConfig {
        strength_bps: 10_000,
        exclude_within_bps: 0,
        include_within_bps: 10_000,
        preserve_first_slice_start: true,
        min_slice_spacing_samples: 100,
        collision_policy: QuantizeCollisionPolicy::ClampWithMinSpacing,
    };
    let conform = conform_slices_to_grid(&plan, &grid, &conform_cfg)?;
    let gap_xf_cfg = GapFillCrossfadeConfig {
        fill_gaps_enabled: true,
        max_fill_gap_samples: None,
        crossfade_enabled: true,
        crossfade_length_samples: 64,
        crossfade_curve: CrossfadeCurve::EqualPower,
        crossfade_alignment: CrossfadeAlignment::PreSeam,
        max_slice_crossfade_fraction_bps: 2_500,
        protect_next_transient: true,
    };
    let timeline = fill_gaps_and_plan_crossfades(&conform, &gap_xf_cfg)?;
    let audit = audit_finalized_timeline(&group, &timeline, true);

    assert!(audit.passed);
    assert_eq!(audit.unfilled_gap_count, 1);
    assert!(audit.total_unfilled_gap_samples > 0);
    assert_eq!(
        timeline.seams[0].degrade_reason,
        CrossfadeDegradeReason::SkippedDueToUnfilledGap
    );
    assert!(timeline.seams[0].crossfade_window.is_none());
    Ok(())
}

fn build_manual_track_slices(
    group: &DrumGroupSpec,
    range: SampleRange,
) -> Result<BTreeMap<u32, TrackClipSlice>, BeatDetectiveError> {
    let mut map = BTreeMap::new();
    for track in &group.tracks {
        let src_start = track
            .source_offset_samples
            .saturating_add(range.start.saturating_sub(track.region_range.start));
        let src_end = src_start.saturating_add(range.len());
        map.insert(
            track.track_id,
            TrackClipSlice {
                track_id: track.track_id,
                timeline_range: range,
                source_range: SampleRange::new(src_start, src_end)?,
                head_handle_available: src_start,
                tail_handle_available: track.source_total_samples.saturating_sub(src_end),
            },
        );
    }
    Ok(map)
}

#[test]
fn test_quantize_inversion_policies_and_presets() -> Result<(), BeatDetectiveError> {
    let group = make_standard_drum_group()?;
    let selection = SampleRange::new(10_000, 58_000)?;
    let candidates = vec![
        TransientCandidate {
            track_id: 1,
            sample_pos: 10_000,
            strength_bps: 9_000,
            peak_db_hundredths: -200,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 2,
            sample_pos: 12_500,
            strength_bps: 9_000,
            peak_db_hundredths: -200,
            zero_crossing_offset: 0,
        },
    ];
    let det_cfg = TransientDetectionConfig {
        sensitivity_bps: 7_000,
        min_interval_samples: 500,
        trigger_pad_samples: 100,
        snap_cut_to_zero_crossing: false,
        merge_window_samples: 64,
        coincidence_anchor: CoincidenceAnchorPolicy::EarliestOnset,
        priority_mode: TransientPriorityMode::GuideTracksOnly,
    };
    let det = detect_group_transients(&group, &candidates, selection, &det_cfg)?;
    let plan = slice_drum_group_phase_locked(&group, selection, &det.detected)?;
    let grid = QuantizeGridSpec {
        sample_rate_hz: 48_000,
        tempo_milli_bpm: 120_000,
        grid_origin_sample: 10_000,
        division: GridDivision::Quarter,
        swing_bps: 0,
    };

    let reject_cfg = SliceConformConfig {
        strength_bps: 10_000,
        exclude_within_bps: 0,
        include_within_bps: 10_000,
        preserve_first_slice_start: true,
        min_slice_spacing_samples: 500,
        collision_policy: QuantizeCollisionPolicy::RejectOnInversion,
    };
    let err = conform_slices_to_grid(&plan, &grid, &reject_cfg);
    assert!(matches!(
        err,
        Err(BeatDetectiveError::QuantizeInversionRejected { .. })
    ));

    let clamp_cfg = SliceConformConfig {
        collision_policy: QuantizeCollisionPolicy::ClampWithMinSpacing,
        ..reject_cfg
    };
    let clamped = conform_slices_to_grid(&plan, &grid, &clamp_cfg)?;
    assert_eq!(clamped.clamped_count, 1);
    assert_eq!(
        clamped.slices[1].decision,
        QuantizeDecision::ClampedForMonotonicity
    );
    assert_eq!(clamped.slices[1].conformed_range.start, 10_500);

    let presets = [
        BeatDetectivePreset::TightRockDrums,
        BeatDetectivePreset::NaturalGroovePocket,
        BeatDetectivePreset::SwingJazzBrushes,
        BeatDetectivePreset::HighSpeedMetalDoubleKick,
    ];
    for preset in presets {
        assert!(!preset.label_zh().is_empty());
        let (p_det, p_grid, p_conf, p_gxf) = preset.build_configs(48_000, 120_000, 10_000);
        p_det.validate(&group)?;
        p_grid.validate()?;
        p_conf.validate()?;
        p_gxf.validate()?;
    }
    Ok(())
}

#[test]
fn test_validation_errors_and_simplified_chinese_messages() {
    let err_sr = BeatDetectiveError::InvalidSampleRate {
        sample_rate_hz: 4_000,
    };
    assert!(err_sr.to_string().contains("采样率非法"));

    let err_tempo = BeatDetectiveError::InvalidTempoMilliBpm {
        tempo_milli_bpm: 5_000,
    };
    assert!(err_tempo.to_string().contains("速度非法"));

    let err_sens = BeatDetectiveError::InvalidSensitivity {
        sensitivity_bps: 12_000,
    };
    assert!(err_sens.to_string().contains("瞬态灵敏度非法"));

    let err_excl = BeatDetectiveError::ExcludeExceedsInclude {
        exclude_within_bps: 4_000,
        include_within_bps: 2_000,
    };
    assert!(err_excl.to_string().contains("排除窗口"));

    assert_eq!(DrumTrackRole::Kick.label_zh(), "底鼓");
    assert_eq!(CrossfadeCurve::EqualPower.label_zh(), "等功率淡化曲线");
    assert_eq!(CrossfadeAlignment::PreSeam.label_zh(), "接缝前侧对齐");
    assert_eq!(BeatDetectiveLimits::ppq_ticks_per_quarter(), 960);

    let (g_out, g_in) = CrossfadeCurve::EqualPower.evaluate_gains(0.5);
    assert!(((g_out * g_out + g_in * g_in) - 1.0).abs() < 1e-12);
    let (l_out, l_in) = CrossfadeCurve::Linear.evaluate_gains(0.25);
    assert!((l_out - 0.75).abs() < 1e-12);
    assert!((l_in - 0.25).abs() < 1e-12);
    let (s_out, s_in) = CrossfadeCurve::SCurve.evaluate_gains(0.5);
    assert!((s_out - 0.5).abs() < 1e-12);
    assert!((s_in - 0.5).abs() < 1e-12);
}

#[test]
fn test_neighbor_crossfade_collision_clamping_triggers_anti_collision()
-> Result<(), BeatDetectiveError> {
    let range = SampleRange::new(0, 4_000)?;
    let group = DrumGroupSpec {
        group_name: String::from("相邻淡化碰撞测试组"),
        sample_rate_hz: 48_000,
        tracks: vec![DrumGroupTrack {
            track_id: 1,
            name: String::from("通鼓"),
            role: DrumTrackRole::Tom,
            is_guide_track: true,
            guide_weight_bps: 10_000,
            region_range: range,
            source_offset_samples: 2_000,
            source_total_samples: 10_000,
            phase_locked: true,
        }],
    };
    let slices = vec![
        PhaseLockedSlice {
            slice_index: 0,
            transient_anchor: 100,
            trigger_pad_applied: 100,
            original_range: SampleRange::new(0, 1_000)?,
            track_slices: build_manual_track_slices(&group, SampleRange::new(0, 1_000)?)?,
        },
        PhaseLockedSlice {
            slice_index: 1,
            transient_anchor: 1_050,
            trigger_pad_applied: 50,
            original_range: SampleRange::new(1_000, 1_200)?,
            track_slices: build_manual_track_slices(&group, SampleRange::new(1_000, 1_200)?)?,
        },
        PhaseLockedSlice {
            slice_index: 2,
            transient_anchor: 1_250,
            trigger_pad_applied: 50,
            original_range: SampleRange::new(1_200, 4_000)?,
            track_slices: build_manual_track_slices(&group, SampleRange::new(1_200, 4_000)?)?,
        },
    ];
    let plan = DrumGroupSlicePlan {
        group_name: group.group_name.clone(),
        sample_rate_hz: group.sample_rate_hz,
        selection: range,
        track_order: vec![1],
        slices,
    };
    let grid = QuantizeGridSpec {
        sample_rate_hz: 48_000,
        tempo_milli_bpm: 120_000,
        grid_origin_sample: 0,
        division: GridDivision::CustomSamples(200),
        swing_bps: 0,
    };
    let conform_cfg = SliceConformConfig {
        strength_bps: 0,
        exclude_within_bps: 0,
        include_within_bps: 10_000,
        preserve_first_slice_start: false,
        min_slice_spacing_samples: 50,
        collision_policy: QuantizeCollisionPolicy::ClampWithMinSpacing,
    };
    let conform = conform_slices_to_grid(&plan, &grid, &conform_cfg)?;
    let gap_xf_cfg = GapFillCrossfadeConfig {
        fill_gaps_enabled: true,
        max_fill_gap_samples: None,
        crossfade_enabled: true,
        crossfade_length_samples: 300,
        crossfade_curve: CrossfadeCurve::Linear,
        crossfade_alignment: CrossfadeAlignment::CenteredOnSeam,
        max_slice_crossfade_fraction_bps: 5_000,
        protect_next_transient: false,
    };
    let timeline = fill_gaps_and_plan_crossfades(&conform, &gap_xf_cfg)?;
    let audit = audit_finalized_timeline(&group, &timeline, false);
    assert!(audit.passed);
    assert_eq!(audit.crossfade_collision_count, 0);
    if let (Some(w0), Some(w1)) = (
        timeline.seams[0].crossfade_window,
        timeline.seams[1].crossfade_window,
    ) {
        assert!(w0.end <= w1.start);
    }
    Ok(())
}

#[test]
fn test_audit_detects_phase_drift_and_slice_overlap() -> Result<(), BeatDetectiveError> {
    let group = make_standard_drum_group()?;
    let selection = SampleRange::new(10_000, 58_000)?;
    let candidates = vec![
        TransientCandidate {
            track_id: 1,
            sample_pos: 10_000,
            strength_bps: 9_000,
            peak_db_hundredths: -200,
            zero_crossing_offset: 0,
        },
        TransientCandidate {
            track_id: 2,
            sample_pos: 22_000,
            strength_bps: 9_000,
            peak_db_hundredths: -200,
            zero_crossing_offset: 0,
        },
    ];
    let (det_cfg, grid, conform_cfg, gap_xf_cfg) =
        BeatDetectivePreset::TightRockDrums.build_configs(48_000, 120_000, 10_000);
    let mut res = run_beat_detective_pipeline(
        &group,
        &candidates,
        selection,
        &det_cfg,
        &grid,
        &conform_cfg,
        &gap_xf_cfg,
    )?;
    assert!(res.audit.passed);
    assert!(res.summary_zh().contains("时序单调性审计通过"));

    if let Some(ts) = res.timeline.slices[0].track_slices.get_mut(&2) {
        ts.timeline_range.start = ts.timeline_range.start.saturating_add(5);
    }
    res.timeline.slices[0].final_range.end = res.timeline.slices[1].final_range.start + 100;

    let bad_audit = audit_finalized_timeline(&group, &res.timeline, true);
    assert!(!bad_audit.passed);
    assert!(bad_audit.max_inter_track_phase_drift_samples >= 5);
    assert!(
        bad_audit
            .issues
            .iter()
            .any(|i| i.code == "PHASE_LOCK_DRIFT")
    );
    assert!(bad_audit.issues.iter().any(|i| i.code == "SLICE_OVERLAP"));
    assert!(bad_audit.summary_zh().contains("未通过"));
    Ok(())
}
