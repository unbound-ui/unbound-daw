use super::*;

#[test]
fn test_gain_envelope_piecewise_curves_and_db_bounds() -> Result<(), String> {
    let mut env = ClipGainEnvelope::new(1000, 0.0).map_err(|e| e.to_string())?;
    env.upsert_breakpoint(0, -12.0, GainCurveKind::Linear)
        .map_err(|e| e.to_string())?;
    env.upsert_breakpoint(200, 0.0, GainCurveKind::Logarithmic)
        .map_err(|e| e.to_string())?;
    env.upsert_breakpoint(600, 6.0, GainCurveKind::SCurve)
        .map_err(|e| e.to_string())?;
    env.upsert_breakpoint(1000, -6.0, GainCurveKind::Linear)
        .map_err(|e| e.to_string())?;

    let lin_mid = env.evaluate_total_db(100).map_err(|e| e.to_string())?;
    assert!((lin_mid - (-6.0)).abs() < 1e-9);

    let log_mid = env.evaluate_total_db(400).map_err(|e| e.to_string())?;
    assert!(log_mid > 3.0 && log_mid < 6.0);

    let s_mid = env.evaluate_total_db(800).map_err(|e| e.to_string())?;
    assert!((s_mid - 0.0).abs() < 1e-9);

    let linear_at_zero_db = env.evaluate_linear(200).map_err(|e| e.to_string())?;
    assert!((linear_at_zero_db - 1.0).abs() < 1e-9);

    let rendered = env.render_linear_curve(0, 10).map_err(|e| e.to_string())?;
    assert_eq!(rendered.len(), 10);
    for pair in rendered.windows(2) {
        assert!(pair[1] >= pair[0]);
    }
    Ok(())
}

#[test]
fn test_joint_zero_crossing_snap_and_quietest_fallback() -> Result<(), String> {
    let ch_l = [0.4_f32, 0.2, -0.1, -0.3, -0.05, 0.12, 0.35, 0.5];
    let ch_r = [0.5_f32, 0.3, 0.1, -0.2, -0.04, 0.15, 0.4, 0.6];
    let channels: [&[f32]; 2] = [&ch_l, &ch_r];

    let cfg = ZeroCrossingSearchConfig {
        window_radius_samples: 3,
        polarity: ZeroCrossingPolarity::Rising,
        silence_floor_amplitude: 1e-5,
        require_all_channels: true,
    };
    let result = find_joint_zero_crossing(&channels, 4, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(result.match_kind, ZeroCrossingMatchKind::JointZeroCrossing);
    assert_eq!(result.selected_sample, 5);
    assert_eq!(result.offset_from_target, 1);

    let dc_l = [0.8_f32, 0.7, 0.2, 0.15, 0.4, 0.9];
    let dc_r = [0.9_f32, 0.6, 0.3, 0.1, 0.5, 0.8];
    let dc_channels: [&[f32]; 2] = [&dc_l, &dc_r];
    let fallback = find_joint_zero_crossing(&dc_channels, 2, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(fallback.match_kind, ZeroCrossingMatchKind::QuietestFallback);
    assert_eq!(fallback.selected_sample, 3);
    assert_eq!(fallback.offset_from_target, 1);
    Ok(())
}

#[test]
fn test_equal_power_and_equal_gain_crossfade_scheduling() -> Result<(), String> {
    let eq_power = CrossfadeSchedule::build(CrossfadeSpec {
        splice_sample: 1000,
        duration_samples: 100,
        law: CrossfadeLaw::EqualPower,
        alignment: CrossfadeAlignment::Centered,
    })
    .map_err(|e| e.to_string())?;
    assert_eq!(eq_power.start_sample(), 950);
    assert_eq!(eq_power.end_sample(), 1050);

    let weights = eq_power.render_weights();
    assert_eq!(weights.len(), 100);
    for w in &weights {
        let power_sum = w.fade_out * w.fade_out + w.fade_in * w.fade_in;
        assert!((power_sum - 1.0).abs() < 1e-9);
    }

    let eq_gain = CrossfadeSchedule::build(CrossfadeSpec {
        splice_sample: 500,
        duration_samples: 4,
        law: CrossfadeLaw::EqualGain,
        alignment: CrossfadeAlignment::PostSplice,
    })
    .map_err(|e| e.to_string())?;
    for w in eq_gain.render_weights() {
        assert!((w.fade_out + w.fade_in - 1.0).abs() < 1e-9);
    }

    let outgoing = [1.0_f32; 4];
    let incoming = [1.0_f32; 4];
    let mut mixed = [0.0_f32; 4];
    eq_gain
        .mix_mono_buffers(&outgoing, &incoming, &mut mixed)
        .map_err(|e| e.to_string())?;
    for sample in mixed {
        assert!((sample - 1.0).abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn test_declick_ramp_slew_rate_limiting_and_discontinuity_detection() -> Result<(), String> {
    let cfg = DeClickRampConfig {
        sample_rate_hz: 48_000,
        max_db_per_ms: 24.0,
        max_linear_step_per_sample: 0.05,
        min_ramp_samples: 16,
        discontinuity_threshold: 0.25,
    };
    let targets = [1.0_f64, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let (smoothed, report) =
        apply_declick_gain_ramp(&targets, 1.0, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(smoothed.len(), targets.len());
    assert!(report.clamped_samples > 0);
    assert_eq!(report.ramp_segments, 1);
    assert!(report.max_applied_delta <= cfg.effective_max_step() + 1e-12);

    let wave_l = [0.05_f32, 0.06, 0.62, 0.60];
    let wave_r = [0.01_f32, 0.02, 0.03, 0.04];
    let hits =
        detect_splice_discontinuities(&[&wave_l, &wave_r], 2, 0.25).map_err(|e| e.to_string())?;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].0, 0);
    assert!(hits[0].1 > 0.5);
    Ok(())
}

#[test]
fn test_split_trim_heal_envelope_continuity() -> Result<(), String> {
    let mut env = ClipGainEnvelope::new(1000, -1.5).map_err(|e| e.to_string())?;
    env.upsert_breakpoint(0, -6.0, GainCurveKind::Linear)
        .map_err(|e| e.to_string())?;
    env.upsert_breakpoint(1000, 6.0, GainCurveKind::Linear)
        .map_err(|e| e.to_string())?;

    let mut session = ClipTimelineSession::new();
    session
        .insert_clip(AudioClip {
            clip_id: 1,
            timeline_start: 100,
            source_offset: 500,
            envelope: env,
        })
        .map_err(|e| e.to_string())?;

    let before_split_db = match session.clip(1) {
        Some(c) => c
            .envelope
            .evaluate_total_db(400)
            .map_err(|e| e.to_string())?,
        None => return Err(String::from("测试片段不存在")),
    };

    session
        .apply_batch_edits(&[ClipEditOp::Split {
            clip_id: 1,
            timeline_sample: 500,
            right_clip_id: 2,
        }])
        .map_err(|e| e.to_string())?;

    let left_end_db = match session.clip(1) {
        Some(c) => c
            .envelope
            .evaluate_total_db(400)
            .map_err(|e| e.to_string())?,
        None => return Err(String::from("左片段不存在")),
    };
    let right_start_db = match session.clip(2) {
        Some(c) => c.envelope.evaluate_total_db(0).map_err(|e| e.to_string())?,
        None => return Err(String::from("右片段不存在")),
    };
    assert!((before_split_db - left_end_db).abs() < 1e-9);
    assert!((before_split_db - right_start_db).abs() < 1e-9);

    session
        .apply_batch_edits(&[ClipEditOp::Heal {
            left_clip_id: 1,
            right_clip_id: 2,
        }])
        .map_err(|e| e.to_string())?;
    assert!(session.clip(2).is_none());
    let healed_len = match session.clip(1) {
        Some(c) => c.length_samples(),
        None => return Err(String::from("愈合后片段不存在")),
    };
    assert_eq!(healed_len, 1000);

    session
        .apply_batch_edits(&[
            ClipEditOp::TrimStart {
                clip_id: 1,
                new_timeline_start: 300,
            },
            ClipEditOp::TrimEnd {
                clip_id: 1,
                new_length_samples: 500,
            },
        ])
        .map_err(|e| e.to_string())?;
    let trimmed = match session.clip(1) {
        Some(c) => c,
        None => return Err(String::from("裁剪后片段不存在")),
    };
    assert_eq!(trimmed.timeline_start, 300);
    assert_eq!(trimmed.source_offset, 700);
    assert_eq!(trimmed.length_samples(), 500);
    let trimmed_mid_db = trimmed
        .envelope
        .evaluate_total_db(200)
        .map_err(|e| e.to_string())?;
    assert!((trimmed_mid_db - before_split_db).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_invalid_boundaries_and_chinese_error_messages() {
    let err_len = ClipGainEnvelope::new(0, 0.0);
    assert!(err_len.is_err());
    if let Err(e) = err_len {
        let msg = e.to_string();
        assert!(msg.contains("片段长度非法"));
    }

    let err_gain = ClipGainEnvelope::new(128, f64::NAN);
    assert!(err_gain.is_err());
    if let Err(e) = err_gain {
        assert!(e.to_string().contains("增益值非法"));
    }

    let err_xfade = CrossfadeSchedule::build(CrossfadeSpec {
        splice_sample: 10,
        duration_samples: 40,
        law: CrossfadeLaw::EqualPower,
        alignment: CrossfadeAlignment::PreSplice,
    });
    assert!(err_xfade.is_err());
    if let Err(e) = err_xfade {
        assert!(e.to_string().contains("交叉淡变区间下溢"));
    }

    let ch_a = [0.1_f32, -0.1, 0.2];
    let ch_b = [0.1_f32, -0.1];
    let cfg = ZeroCrossingSearchConfig {
        window_radius_samples: 1,
        polarity: ZeroCrossingPolarity::Any,
        silence_floor_amplitude: 0.0,
        require_all_channels: true,
    };
    let err_ch = find_joint_zero_crossing(&[&ch_a, &ch_b], 1, &cfg);
    assert!(err_ch.is_err());
    if let Err(e) = err_ch {
        assert!(e.to_string().contains("声道长度不一致"));
    }
}

#[test]
fn test_batch_edit_atomicity_and_session_audit() -> Result<(), String> {
    let mut env1 = ClipGainEnvelope::new(500, 0.0).map_err(|e| e.to_string())?;
    env1.upsert_breakpoint(0, 0.0, GainCurveKind::Linear)
        .map_err(|e| e.to_string())?;
    env1.upsert_breakpoint(1, -12.0, GainCurveKind::Linear)
        .map_err(|e| e.to_string())?;

    let env2 = ClipGainEnvelope::new(500, 0.0).map_err(|e| e.to_string())?;

    let mut session = ClipTimelineSession::new();
    session
        .insert_clip(AudioClip {
            clip_id: 10,
            timeline_start: 0,
            source_offset: 0,
            envelope: env1,
        })
        .map_err(|e| e.to_string())?;
    session
        .insert_clip(AudioClip {
            clip_id: 20,
            timeline_start: 400,
            source_offset: 400,
            envelope: env2,
        })
        .map_err(|e| e.to_string())?;

    let failed_batch = session.apply_batch_edits(&[
        ClipEditOp::Split {
            clip_id: 10,
            timeline_sample: 200,
            right_clip_id: 11,
        },
        ClipEditOp::Split {
            clip_id: 999,
            timeline_sample: 250,
            right_clip_id: 12,
        },
    ]);
    assert!(failed_batch.is_err());
    assert!(session.clip(11).is_none());

    let report = session.audit_session(0.5);
    assert!(!report.is_clean());
    assert!(report.audited_clip_ids.contains(&10));
    assert!(report.audited_clip_ids.contains(&20));
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Warning && f.message.contains("斜率过高"))
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Error && f.message.contains("缺少交叉淡变调度"))
    );
    Ok(())
}
