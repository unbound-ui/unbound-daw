use super::{
    BoundaryPolicy, MusicalDivision, NudgeContext, NudgeDirection, NudgePreset, NudgeSpecEngine,
    NudgeSpecError, NudgeUnitKind, NudgeUnitStep, SmpteFrameRate,
};

#[test]
fn context_validation_rejects_invalid_parameters() {
    let mut ctx = NudgeContext::standard_default();
    ctx.sample_rate_hz = 0;
    assert_eq!(
        NudgeSpecEngine::new(ctx).err(),
        Some(NudgeSpecError::InvalidSampleRate { sample_rate_hz: 0 })
    );

    let mut ctx = NudgeContext::standard_default();
    ctx.bpm_millis = 5_000;
    assert_eq!(
        NudgeSpecEngine::new(ctx).err(),
        Some(NudgeSpecError::InvalidTempo { bpm_millis: 5_000 })
    );

    let mut ctx = NudgeContext::standard_default();
    ctx.time_sig_denominator = 3;
    assert_eq!(
        NudgeSpecEngine::new(ctx).err(),
        Some(NudgeSpecError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        })
    );

    let mut ctx = NudgeContext::standard_default();
    ctx.ppq = 0;
    assert_eq!(
        NudgeSpecEngine::new(ctx).err(),
        Some(NudgeSpecError::InvalidPpq { ppq: 0 })
    );

    let mut ctx = NudgeContext::standard_default();
    ctx.subframes_per_frame = 0;
    assert_eq!(
        NudgeSpecEngine::new(ctx).err(),
        Some(NudgeSpecError::InvalidSmpteSubframes {
            subframes_per_frame: 0,
        })
    );

    let mut ctx = NudgeContext::standard_default();
    ctx.min_position_samples = 100;
    ctx.max_position_samples = 50;
    assert_eq!(
        NudgeSpecEngine::new(ctx).err(),
        Some(NudgeSpecError::InvalidBoundaryRange {
            min_samples: 100,
            max_samples: 50,
        })
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let err = NudgeSpecError::TimelineBoundaryExceeded {
        position_samples: -10,
        min_samples: 0,
        max_samples: 1000,
    };
    let text = err.to_string();
    assert!(text.contains("超出时间线安全边界"));

    let empty = NudgeSpecError::EmptyPresetLabel.to_string();
    assert!(empty.contains("不能为空"));
}

#[test]
fn step_to_samples_ratio_exact_for_all_four_units() {
    let engine = NudgeSpecEngine::new(NudgeContext::standard_default()).ok();
    assert!(engine.is_some());
    let engine = match engine {
        Some(v) => v,
        None => return,
    };

    let samples_ratio = engine.step_to_samples_ratio(NudgeUnitStep::Samples { samples: 256 });
    assert!(samples_ratio.is_ok());
    if let Ok(r) = samples_ratio {
        assert_eq!(r.whole_samples, 256);
        assert_eq!(r.remainder_num, 0);
    }

    let ms_ratio = engine.step_to_samples_ratio(NudgeUnitStep::Milliseconds {
        microseconds: 10_000,
    });
    assert!(ms_ratio.is_ok());
    if let Ok(r) = ms_ratio {
        assert_eq!(r.whole_samples, 480);
        assert_eq!(r.remainder_num, 0);
    }

    let bar_ratio = engine.step_to_samples_ratio(NudgeUnitStep::BarsBeats {
        bars: 1,
        beats: 0,
        ticks: 0,
        division: None,
        division_count: 0,
    });
    assert!(bar_ratio.is_ok());
    if let Ok(r) = bar_ratio {
        assert_eq!(r.whole_samples, 96_000);
        assert_eq!(r.remainder_num, 0);
    }

    let subframe_ratio = engine.step_to_samples_ratio(NudgeUnitStep::SmpteSubframe {
        frames: 1,
        subframes: 0,
    });
    assert!(subframe_ratio.is_ok());
    if let Ok(r) = subframe_ratio {
        assert_eq!(r.whole_samples, 1_600);
        assert_eq!(r.remainder_num, 0);
    }
}

#[test]
fn smpte_2997_preserves_exact_remainder() {
    let mut ctx = NudgeContext::standard_default();
    ctx.frame_rate = SmpteFrameRate::Fps2997NonDrop;
    ctx.subframes_per_frame = 80;
    let engine = match NudgeSpecEngine::new(ctx) {
        Ok(v) => v,
        Err(_) => return,
    };

    let ratio = engine.step_to_samples_ratio(NudgeUnitStep::SmpteSubframe {
        frames: 1,
        subframes: 0,
    });
    assert!(ratio.is_ok());
    if let Ok(r) = ratio {
        assert_eq!(r.whole_samples, 1_601);
        assert!(r.remainder_num > 0);
        assert_eq!(r.denominator, 30_000 * 80);
    }
}

#[test]
fn subframe_range_and_zero_step_are_rejected() {
    let engine = match NudgeSpecEngine::new(NudgeContext::standard_default()) {
        Ok(v) => v,
        Err(_) => return,
    };

    assert_eq!(
        engine.validate_step(NudgeUnitStep::SmpteSubframe {
            frames: 0,
            subframes: 80,
        }),
        Err(NudgeSpecError::InvalidSubframeRange {
            subframes: 80,
            subframes_per_frame: 80,
        })
    );

    assert_eq!(
        engine.validate_step(NudgeUnitStep::Samples { samples: 0 }),
        Err(NudgeSpecError::InvalidStepMagnitude {
            unit: NudgeUnitKind::Samples,
            raw_value: 0,
        })
    );

    assert_eq!(
        engine.validate_step(NudgeUnitStep::Milliseconds { microseconds: 0 }),
        Err(NudgeSpecError::InvalidStepMagnitude {
            unit: NudgeUnitKind::Milliseconds,
            raw_value: 0,
        })
    );
}

#[test]
fn unit_switch_preserves_equivalent_step_with_bounded_error() {
    let mut engine = match NudgeSpecEngine::new(NudgeContext::standard_default()) {
        Ok(v) => v,
        Err(_) => return,
    };

    let set_res = engine.set_step_for_unit(NudgeUnitStep::Milliseconds {
        microseconds: 25_000,
    });
    assert!(set_res.is_ok());
    let sw = engine.switch_unit(NudgeUnitKind::Milliseconds, false);
    assert!(sw.is_ok());

    let to_sub = engine.switch_unit(NudgeUnitKind::SmpteSubframe, true);
    assert!(to_sub.is_ok());
    if let Ok(report) = to_sub {
        assert_eq!(report.previous_unit, NudgeUnitKind::Milliseconds);
        assert_eq!(report.current_unit, NudgeUnitKind::SmpteSubframe);
        assert_eq!(report.previous_delta_samples, 1_200);
        assert_eq!(report.equivalent_target_samples, 1_200);
        assert_eq!(report.rounding_error_samples, 0);
        assert_eq!(
            report.equivalent_target_step,
            NudgeUnitStep::SmpteSubframe {
                frames: 0,
                subframes: 60,
            }
        );
    }

    let to_bars = engine.switch_unit(NudgeUnitKind::BarsBeats, true);
    assert!(to_bars.is_ok());
    if let Ok(report) = to_bars {
        assert_eq!(report.current_unit, NudgeUnitKind::BarsBeats);
        assert_eq!(report.equivalent_target_samples, 1_200);
    }
}

#[test]
fn boundary_reject_and_clamp_policies_behave_safely() {
    let mut ctx = NudgeContext::standard_default();
    ctx.min_position_samples = 0;
    ctx.max_position_samples = 500;
    let mut engine = match NudgeSpecEngine::new(ctx) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(
        engine
            .set_step_for_unit(NudgeUnitStep::Samples { samples: 300 })
            .is_ok()
    );

    assert_eq!(
        engine.apply_nudge(100, NudgeDirection::Backward, BoundaryPolicy::Reject),
        Err(NudgeSpecError::TimelineBoundaryExceeded {
            position_samples: -200,
            min_samples: 0,
            max_samples: 500,
        })
    );

    let clamped_low = engine.apply_nudge(100, NudgeDirection::Backward, BoundaryPolicy::Clamp);
    assert!(clamped_low.is_ok());
    if let Ok(res) = clamped_low {
        assert_eq!(res.new_position_samples, 0);
        assert_eq!(res.signed_delta_samples, -100);
        assert!(res.clamped);
    }

    let clamped_high = engine.apply_nudge(400, NudgeDirection::Forward, BoundaryPolicy::Clamp);
    assert!(clamped_high.is_ok());
    if let Ok(res) = clamped_high {
        assert_eq!(res.new_position_samples, 500);
        assert_eq!(res.signed_delta_samples, 100);
        assert!(res.clamped);
    }
}

#[test]
fn extreme_i128_overflow_is_prevented() {
    let mut ctx = NudgeContext::standard_default();
    ctx.min_position_samples = i128::MIN;
    ctx.max_position_samples = i128::MAX;
    let mut engine = match NudgeSpecEngine::new(ctx) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(
        engine
            .set_step_for_unit(NudgeUnitStep::Samples { samples: 1 })
            .is_ok()
    );

    assert_eq!(
        engine.apply_nudge(i128::MAX, NudgeDirection::Forward, BoundaryPolicy::Clamp),
        Err(NudgeSpecError::ArithmeticOverflow {
            operation: "时间线目标采样位置累加",
        })
    );
    assert_eq!(
        engine.apply_nudge(i128::MIN, NudgeDirection::Backward, BoundaryPolicy::Clamp),
        Err(NudgeSpecError::ArithmeticOverflow {
            operation: "时间线目标采样位置累加",
        })
    );
}

#[test]
fn presets_history_and_unit_coverage_work_deterministically() {
    let mut engine = match NudgeSpecEngine::new(NudgeContext::standard_default()) {
        Ok(v) => v,
        Err(_) => return,
    };
    let preset = NudgePreset {
        id: 1,
        label: "十六分音符微调".to_string(),
        step: NudgeUnitStep::BarsBeats {
            bars: 0,
            beats: 0,
            ticks: 0,
            division: Some(MusicalDivision::Sixteenth),
            division_count: 1,
        },
    };
    assert!(engine.register_preset(preset.clone()).is_ok());
    assert_eq!(
        engine.register_preset(preset),
        Err(NudgeSpecError::DuplicatePresetId { id: 1 })
    );
    assert!(engine.apply_preset(1).is_ok());
    assert_eq!(engine.presets_for_unit(NudgeUnitKind::BarsBeats).len(), 1);

    let seq = engine.apply_nudge_sequence(
        10_000,
        &[
            NudgeDirection::Forward,
            NudgeDirection::Forward,
            NudgeDirection::Backward,
        ],
        BoundaryPolicy::Reject,
    );
    assert_eq!(seq, Ok(16_000));
    assert_eq!(engine.history().len(), 3);
    assert!(engine.undo_last_nudge().is_ok());
    assert!(engine.undo_last_nudge().is_ok());
    assert!(engine.undo_last_nudge().is_ok());
    assert_eq!(engine.undo_last_nudge(), Err(NudgeSpecError::HistoryEmpty));

    let coverage = engine.audit_unit_coverage();
    assert!(coverage.complete);
    assert_eq!(coverage.configured_units.len(), 4);
    assert!(coverage.missing_units.is_empty());
    assert_eq!(coverage.preset_count, 1);

    assert!(engine.remove_preset(1).is_ok());
    assert_eq!(
        engine.remove_preset(1),
        Err(NudgeSpecError::PresetNotFound { id: 1 })
    );
}

#[test]
fn smpte_timecode_preview_supports_drop_and_non_drop() {
    let mut ctx = NudgeContext::standard_default();
    ctx.frame_rate = SmpteFrameRate::Fps30;
    let engine = match NudgeSpecEngine::new(ctx) {
        Ok(v) => v,
        Err(_) => return,
    };
    let tc = engine.preview_smpte_timecode(48_000 * 65 + 1_600 * 3 + 20 * 17);
    assert!(tc.is_ok());
    if let Ok(t) = tc {
        assert_eq!(t.hours, 0);
        assert_eq!(t.minutes, 1);
        assert_eq!(t.seconds, 5);
        assert_eq!(t.frames, 3);
        assert_eq!(t.subframes, 17);
        assert!(!t.drop_frame);
    }

    let mut df_ctx = NudgeContext::standard_default();
    df_ctx.frame_rate = SmpteFrameRate::Fps2997Drop;
    let df_engine = match NudgeSpecEngine::new(df_ctx) {
        Ok(v) => v,
        Err(_) => return,
    };
    let df_tc = df_engine.preview_smpte_timecode(48_000 * 60 + 1_602 * 2);
    assert!(df_tc.is_ok());
    if let Ok(t) = df_tc {
        assert!(t.drop_frame);
        assert_eq!(t.minutes, 1);
    }
}

#[test]
fn unit_mismatch_check_reports_error() {
    let engine = match NudgeSpecEngine::new(NudgeContext::standard_default()) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(
        engine.assert_step_matches_unit(
            NudgeUnitKind::Samples,
            NudgeUnitStep::Milliseconds {
                microseconds: 1_000,
            },
        ),
        Err(NudgeSpecError::UnitMismatch {
            expected: NudgeUnitKind::Samples,
            actual: NudgeUnitKind::Milliseconds,
        })
    );
}
