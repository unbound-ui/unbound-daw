use super::{
    BatchOffsetOptions, BreakpointId, ClipGainEnvelope, ClipGainError, ClipId,
    GainInterpolationKind, GainStagePoint, PreFaderGainRegistry, TrackId, apply_pre_fader_gain,
    db_to_linear, gain_db_bounds, linear_to_db, validate_curve_tension, validate_gain_db,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn db_linear_roundtrip_and_mute_floor() {
    let (min_db, max_db) = gain_db_bounds();
    assert!(approx_eq(min_db, -144.0, 1e-9));
    assert!(approx_eq(max_db, 36.0, 1e-9));
    assert!(approx_eq(db_to_linear(0.0), 1.0, 1e-12));
    assert!(approx_eq(db_to_linear(6.020_599_913_279_624), 2.0, 1e-9));
    assert!(approx_eq(db_to_linear(-144.0), 0.0, 1e-12));
    assert!(approx_eq(linear_to_db(0.0), -144.0, 1e-9));
    assert!(approx_eq(linear_to_db(1.0), 0.0, 1e-9));
    assert!(approx_eq(linear_to_db(db_to_linear(-12.5)), -12.5, 1e-9));
    assert_eq!(
        validate_gain_db(f64::NAN),
        Err(ClipGainError::NonFiniteGainDb)
    );
    assert_eq!(
        validate_gain_db(40.0),
        Err(ClipGainError::GainOutOfRange { gain_db: 40.0 })
    );
    assert_eq!(
        validate_curve_tension(1.5),
        Err(ClipGainError::CurveTensionOutOfRange { tension: 1.5 })
    );
}

#[test]
fn labels_are_simplified_chinese() {
    assert_eq!(GainInterpolationKind::Linear.label_zh(), "线性插值");
    assert_eq!(GainInterpolationKind::StepHold.label_zh(), "阶跃保持");
    assert_eq!(GainInterpolationKind::BezierCurve.label_zh(), "贝塞尔曲线");
    assert_eq!(GainInterpolationKind::LogarithmicDb.label_zh(), "对数分贝");
    assert_eq!(
        GainStagePoint::PreFaderClipLine.label_zh(),
        "推子前片段增益线"
    );
    let msg = ClipGainError::NothingToUndo.to_string();
    assert!(msg.contains("撤销"));
}

#[test]
fn interpolation_modes_behave_deterministically() {
    let mut env = match ClipGainEnvelope::new(
        ClipId(10),
        TrackId(1),
        1000,
        GainStagePoint::PreFaderClipLine,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "{}", e);
            return;
        }
    };
    assert!(
        env.add_breakpoint(
            BreakpointId(1),
            0,
            -20.0,
            GainInterpolationKind::Linear,
            0.0
        )
        .is_ok()
    );
    assert!(
        env.add_breakpoint(
            BreakpointId(2),
            100,
            0.0,
            GainInterpolationKind::StepHold,
            0.0
        )
        .is_ok()
    );
    assert!(
        env.add_breakpoint(
            BreakpointId(3),
            200,
            12.0,
            GainInterpolationKind::BezierCurve,
            1.0
        )
        .is_ok()
    );
    assert!(
        env.add_breakpoint(
            BreakpointId(4),
            300,
            24.0,
            GainInterpolationKind::LogarithmicDb,
            0.0
        )
        .is_ok()
    );
    assert!(
        env.add_breakpoint(
            BreakpointId(5),
            400,
            0.0,
            GainInterpolationKind::Linear,
            0.0
        )
        .is_ok()
    );

    assert!(approx_eq(env.evaluate_at(50).gain_db, -10.0, 1e-9));
    assert!(approx_eq(env.evaluate_at(150).gain_db, 0.0, 1e-9));
    let bez_mid = env.evaluate_at(250).gain_db;
    assert!(bez_mid > 12.0 && bez_mid < 18.0);
    let log_mid = env.evaluate_at(350).gain_db;
    let lin_mid_amp = 0.5 * (db_to_linear(24.0) + db_to_linear(0.0));
    assert!(approx_eq(log_mid, linear_to_db(lin_mid_amp), 1e-9));
}

#[test]
fn static_trim_bypass_and_pre_fader_apply() {
    let mut env = match ClipGainEnvelope::new(
        ClipId(20),
        TrackId(2),
        512,
        GainStagePoint::PreFaderClipLine,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "{}", e);
            return;
        }
    };
    assert!(
        env.add_breakpoint(
            BreakpointId(1),
            100,
            -6.0,
            GainInterpolationKind::Linear,
            0.0
        )
        .is_ok()
    );
    assert!(env.set_static_trim_db(6.0).is_ok());
    let eval = env.evaluate_at(100);
    assert!(approx_eq(eval.gain_db, 0.0, 1e-9));
    assert!(approx_eq(apply_pre_fader_gain(0.5, &eval), 0.5, 1e-9));
    assert!(approx_eq(apply_pre_fader_gain(f64::NAN, &eval), 0.0, 1e-9));

    env.set_bypassed(true);
    let bypassed_eval = env.evaluate_at(100);
    assert!(approx_eq(bypassed_eval.gain_db, 6.0, 1e-9));
}

#[test]
fn batch_offset_range_clamping_and_boundary_anchors() {
    let mut env = match ClipGainEnvelope::new(
        ClipId(30),
        TrackId(3),
        1000,
        GainStagePoint::PreFaderClipLine,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "{}", e);
            return;
        }
    };
    assert!(
        env.add_breakpoint(
            BreakpointId(1),
            100,
            0.0,
            GainInterpolationKind::Linear,
            0.0
        )
        .is_ok()
    );
    assert!(
        env.add_breakpoint(
            BreakpointId(2),
            200,
            30.0,
            GainInterpolationKind::Linear,
            0.0
        )
        .is_ok()
    );
    assert!(
        env.add_breakpoint(
            BreakpointId(3),
            500,
            -10.0,
            GainInterpolationKind::Linear,
            0.0
        )
        .is_ok()
    );

    let strict_err = env.batch_offset_range(
        100,
        200,
        BatchOffsetOptions {
            delta_db: 10.0,
            clamp_to_bounds: false,
            create_boundary_anchors: false,
        },
        &mut || BreakpointId(99),
    );
    assert_eq!(
        strict_err,
        Err(ClipGainError::BatchOffsetWouldClip { clamped_count: 1 })
    );
    assert!(approx_eq(env.evaluate_at(200).gain_db, 30.0, 1e-9));

    let mut next_id = 100u64;
    let report = match env.batch_offset_range(
        100,
        200,
        BatchOffsetOptions {
            delta_db: 10.0,
            clamp_to_bounds: true,
            create_boundary_anchors: true,
        },
        &mut || {
            let id = BreakpointId(next_id);
            next_id += 1;
            id
        },
    ) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty(), "{}", e);
            return;
        }
    };
    assert_eq!(report.affected_count, 2);
    assert_eq!(report.clamped_high_count, 1);
    assert_eq!(report.clamped_low_count, 0);
    assert!(approx_eq(report.min_after_db, 10.0, 1e-9));
    assert!(approx_eq(report.max_after_db, 36.0, 1e-9));
    assert!(env.breakpoints().contains_key(&99));
    assert!(env.breakpoints().contains_key(&201));
    assert!(approx_eq(env.evaluate_at(500).gain_db, -10.0, 1e-9));
}

#[test]
fn registry_undo_redo_and_locked_clip_protection() {
    let mut reg = PreFaderGainRegistry::new();
    let env = match ClipGainEnvelope::new(
        ClipId(40),
        TrackId(7),
        2048,
        GainStagePoint::PreFaderClipLine,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "{}", e);
            return;
        }
    };
    reg.register_clip(env);
    let bp1 = match reg.add_breakpoint(ClipId(40), 100, 3.0, GainInterpolationKind::Linear, 0.0) {
        Ok(b) => b,
        Err(e) => {
            assert!(e.to_string().is_empty(), "{}", e);
            return;
        }
    };
    let bp2 = match reg.add_breakpoint(ClipId(40), 400, -3.0, GainInterpolationKind::Linear, 0.0) {
        Ok(b) => b,
        Err(e) => {
            assert!(e.to_string().is_empty(), "{}", e);
            return;
        }
    };
    assert_eq!(reg.clip_ids_for_track(TrackId(7)).len(), 1);
    assert_eq!(reg.summary().total_breakpoints, 2);

    assert!(
        reg.batch_offset_clip_range(
            ClipId(40),
            0,
            500,
            BatchOffsetOptions {
                delta_db: 2.0,
                clamp_to_bounds: true,
                create_boundary_anchors: false,
            }
        )
        .is_ok()
    );
    let eval_after = reg.evaluate_clip_at(ClipId(40), 100);
    assert!(eval_after.is_ok());
    if let Ok(e) = eval_after {
        assert!(approx_eq(e.gain_db, 5.0, 1e-9));
    }

    assert!(reg.undo().is_ok());
    if let Ok(e) = reg.evaluate_clip_at(ClipId(40), 100) {
        assert!(approx_eq(e.gain_db, 3.0, 1e-9));
    }

    assert!(reg.redo().is_ok());
    if let Ok(e) = reg.evaluate_clip_at(ClipId(40), 400) {
        assert!(approx_eq(e.gain_db, -1.0, 1e-9));
    }

    assert!(reg.remove_breakpoint(ClipId(40), bp1.id).is_ok());
    assert!(reg.remove_breakpoint(ClipId(40), bp2.id).is_ok());
    assert_eq!(reg.summary().total_breakpoints, 0);
}

#[test]
fn collinear_simplification_and_block_evaluation() {
    let mut env = match ClipGainEnvelope::new(
        ClipId(50),
        TrackId(9),
        100,
        GainStagePoint::PreFaderClipLine,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "{}", e);
            return;
        }
    };
    assert!(
        env.add_breakpoint(BreakpointId(1), 0, 0.0, GainInterpolationKind::Linear, 0.0)
            .is_ok()
    );
    assert!(
        env.add_breakpoint(BreakpointId(2), 50, 5.0, GainInterpolationKind::Linear, 0.0)
            .is_ok()
    );
    assert!(
        env.add_breakpoint(
            BreakpointId(3),
            100,
            10.0,
            GainInterpolationKind::Linear,
            0.0
        )
        .is_ok()
    );

    let before_block = env.evaluate_block_linear(0, 101);
    let removed = env.simplify_collinear(1e-6);
    assert_eq!(removed, Ok(1));
    assert_eq!(env.breakpoint_count(), 2);
    let after_block = env.evaluate_block_linear(0, 101);
    assert_eq!(before_block.len(), after_block.len());
    for (a, b) in before_block.iter().zip(after_block.iter()) {
        assert!(approx_eq(*a, *b, 1e-9));
    }
}

#[test]
fn move_selection_and_error_guards() {
    let mut env = match ClipGainEnvelope::new(
        ClipId(60),
        TrackId(11),
        500,
        GainStagePoint::PostClipGainTrim,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty(), "{}", e);
            return;
        }
    };
    assert!(
        env.add_breakpoint(
            BreakpointId(1),
            100,
            0.0,
            GainInterpolationKind::Linear,
            0.0
        )
        .is_ok()
    );
    assert!(
        env.add_breakpoint(
            BreakpointId(2),
            200,
            2.0,
            GainInterpolationKind::Linear,
            0.0
        )
        .is_ok()
    );
    assert_eq!(
        env.move_breakpoint(BreakpointId(1), 200),
        Err(ClipGainError::DuplicateBreakpointTime {
            clip_id: ClipId(60),
            frame_offset: 200
        })
    );
    assert!(env.move_breakpoint(BreakpointId(1), 150).is_ok());
    assert_eq!(env.select_range(140, 210), Ok(2));
    assert!(env.batch_offset_selected(-4.0, true).is_ok());
    assert!(approx_eq(env.evaluate_at(150).gain_db, -4.0, 1e-9));
    assert!(approx_eq(env.evaluate_at(200).gain_db, -2.0, 1e-9));

    env.set_locked(true);
    assert_eq!(
        env.set_static_trim_db(1.0),
        Err(ClipGainError::ClipProtected(ClipId(60)))
    );
}
