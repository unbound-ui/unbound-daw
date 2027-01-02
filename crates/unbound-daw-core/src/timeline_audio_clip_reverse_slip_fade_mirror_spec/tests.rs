use super::{
    AudioClipState, AudioSourceBounds, FadeCurveKind, FadeEnvelope, ReverseSlipError,
    ReverseSlipOperation, ReverseSlipSession, SlipClampPolicy,
};

fn sample_clip(clip_id: u64) -> Result<AudioClipState, ReverseSlipError> {
    let source = AudioSourceBounds::new(10, 1000, 48_000)?;
    let fade_in = FadeEnvelope::new(100, FadeCurveKind::Logarithmic, 0.4)?;
    let fade_out = FadeEnvelope::new(150, FadeCurveKind::Exponential, -0.25)?;
    Ok(AudioClipState {
        clip_id,
        source,
        timeline_start_frame: 200,
        clip_length_frames: 400,
        source_offset_frames: 300,
        reversed: false,
        fade_in,
        fade_out,
        anchor_offset_frames: 120,
        gain_db: -3.0,
    })
}

#[test]
fn fade_curve_mirror_is_involution() -> Result<(), ReverseSlipError> {
    let curves = [
        FadeCurveKind::Linear,
        FadeCurveKind::EqualPower,
        FadeCurveKind::Logarithmic,
        FadeCurveKind::Exponential,
        FadeCurveKind::SCurve,
    ];
    for curve in curves {
        assert_eq!(curve.mirror().mirror(), curve);
    }
    assert_eq!(
        FadeCurveKind::Logarithmic.mirror(),
        FadeCurveKind::Exponential
    );
    assert_eq!(
        FadeCurveKind::Exponential.mirror(),
        FadeCurveKind::Logarithmic
    );

    let env = FadeEnvelope::new(128, FadeCurveKind::Logarithmic, 0.6)?;
    let twice = env.mirror().mirror();
    assert_eq!(twice.length_samples, env.length_samples);
    assert_eq!(twice.curve, env.curve);
    assert!((twice.curvature - env.curvature).abs() < 1e-12);
    Ok(())
}

#[test]
fn double_reverse_restores_exact_state() -> Result<(), ReverseSlipError> {
    let clip = sample_clip(1)?;
    let mut session = ReverseSlipSession::new();
    session.insert_clip(clip)?;

    let first = session.apply(ReverseSlipOperation::ToggleReverse {
        clip_id: 1,
        mirror_fades: true,
        mirror_anchor: true,
    })?;
    assert!(first.after.reversed);
    assert_eq!(first.after.fade_in.length_samples, 150);
    assert_eq!(first.after.fade_in.curve, FadeCurveKind::Logarithmic);
    assert!((first.after.fade_in.curvature - 0.25).abs() < 1e-12);
    assert_eq!(first.after.fade_out.length_samples, 100);
    assert_eq!(first.after.fade_out.curve, FadeCurveKind::Exponential);
    assert!((first.after.fade_out.curvature - (-0.4)).abs() < 1e-12);
    assert_eq!(first.after.anchor_offset_frames, 280);

    let second = session.apply(ReverseSlipOperation::ToggleReverse {
        clip_id: 1,
        mirror_fades: true,
        mirror_anchor: true,
    })?;
    assert!(!second.after.reversed);
    assert_eq!(second.after, clip);
    Ok(())
}

#[test]
fn reverse_sample_mapping_and_fade_symmetry() -> Result<(), ReverseSlipError> {
    let clip = sample_clip(2)?;
    let mut session = ReverseSlipSession::new();
    session.insert_clip(clip)?;

    let orig_first = session.sample_mapping(2, 0)?;
    let orig_last = session.sample_mapping(2, 399)?;
    assert_eq!(orig_first, 300);
    assert_eq!(orig_last, 699);

    let mut orig_gains = Vec::with_capacity(400);
    for idx in 0..400 {
        orig_gains.push(session.effective_fade_gain(2, idx)?);
    }

    session.apply(ReverseSlipOperation::ToggleReverse {
        clip_id: 2,
        mirror_fades: true,
        mirror_anchor: true,
    })?;

    assert_eq!(session.sample_mapping(2, 0)?, 699);
    assert_eq!(session.sample_mapping(2, 399)?, 300);
    assert_eq!(session.sample_mapping(2, 10)?, 689);

    let rev_in_gain = session.effective_fade_gain(2, 0)?;
    assert!((rev_in_gain - orig_gains[399]).abs() < 1e-12);
    let rev_mid = session.effective_fade_gain(2, 200)?;
    assert!((rev_mid - 1.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn slip_forward_and_reversed_respect_direction_and_clamp() -> Result<(), ReverseSlipError> {
    let clip = sample_clip(3)?;
    let mut session = ReverseSlipSession::new();
    session.insert_clip(clip)?;

    let r1 = session.apply(ReverseSlipOperation::SlipByFrames {
        clip_id: 3,
        delta_frames: 100,
        policy: SlipClampPolicy::StrictError,
    })?;
    assert_eq!(r1.after.source_offset_frames, 400);
    assert!(!r1.clamped);
    assert_eq!(r1.applied_delta_frames, 100);

    let err = session.apply(ReverseSlipOperation::SlipByFrames {
        clip_id: 3,
        delta_frames: 500,
        policy: SlipClampPolicy::StrictError,
    });
    assert!(matches!(err, Err(ReverseSlipError::SlipOutOfBounds { .. })));

    let clamped = session.apply(ReverseSlipOperation::SlipByFrames {
        clip_id: 3,
        delta_frames: 500,
        policy: SlipClampPolicy::ClampToSourceBounds,
    })?;
    assert_eq!(clamped.after.source_offset_frames, 600);
    assert!(clamped.clamped);
    assert_eq!(clamped.applied_delta_frames, 200);

    let rev_slip = session.apply(ReverseSlipOperation::ReverseAndSlip {
        clip_id: 3,
        delta_frames: 50,
        mirror_fades: true,
        mirror_anchor: false,
        policy: SlipClampPolicy::StrictError,
    })?;
    assert!(rev_slip.after.reversed);
    assert_eq!(rev_slip.after.source_offset_frames, 550);
    assert_eq!(rev_slip.applied_delta_frames, 50);
    assert_eq!(rev_slip.after.anchor_offset_frames, 120);
    Ok(())
}

#[test]
fn batch_operation_is_atomic_on_failure() -> Result<(), ReverseSlipError> {
    let clip_a = sample_clip(1)?;
    let clip_b = sample_clip(2)?;
    let mut session = ReverseSlipSession::new();
    session.insert_clip(clip_a)?;
    session.insert_clip(clip_b)?;
    let digest_before = session.snapshot_digest();
    let rev_before = session.revision();

    let ops = [
        ReverseSlipOperation::ToggleReverse {
            clip_id: 1,
            mirror_fades: true,
            mirror_anchor: true,
        },
        ReverseSlipOperation::SlipByFrames {
            clip_id: 2,
            delta_frames: 9999,
            policy: SlipClampPolicy::StrictError,
        },
    ];
    let err = session.apply_batch(&ops);
    assert!(matches!(err, Err(ReverseSlipError::SlipOutOfBounds { .. })));
    assert_eq!(session.snapshot_digest(), digest_before);
    assert_eq!(session.revision(), rev_before);
    assert_eq!(session.history_len(), 0);
    Ok(())
}

#[test]
fn undo_redo_and_audit_summary() -> Result<(), ReverseSlipError> {
    let clip = sample_clip(7)?;
    let mut session = ReverseSlipSession::new();
    session.insert_clip(clip)?;
    let initial_digest = session.snapshot_digest();

    session.apply(ReverseSlipOperation::ReverseAndSlip {
        clip_id: 7,
        delta_frames: -100,
        mirror_fades: true,
        mirror_anchor: true,
        policy: SlipClampPolicy::StrictError,
    })?;
    assert_eq!(session.history_len(), 1);
    assert_eq!(session.undone_len(), 0);

    let audit = session.audit_invariants()?;
    assert_eq!(audit.total_clips, 1);
    assert_eq!(audit.reversed_clips, 1);
    assert_eq!(audit.total_timeline_frames, 400);
    assert_eq!(audit.max_fade_ratio_bps, 6250);
    assert!(audit.clip_ids.contains(&7));

    let undone = session.undo_last();
    assert!(undone.is_some());
    assert_eq!(session.history_len(), 0);
    assert_eq!(session.undone_len(), 1);
    let restored = session.clip(7);
    assert_eq!(restored, Some(&clip));

    let redone = session.redo_last();
    assert!(redone.is_some());
    assert_eq!(session.history_len(), 1);
    assert_eq!(session.undone_len(), 0);
    assert_ne!(session.snapshot_digest(), initial_digest);
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let bad_source = AudioSourceBounds::new(1, 0, 48_000);
    assert!(bad_source.is_err());
    if let Err(err) = bad_source {
        assert!(err.to_string().contains("音频源"));
    }

    let bad_rate = AudioSourceBounds::new(1, 100, 0);
    assert!(bad_rate.is_err());

    let bad_curve = FadeEnvelope::new(10, FadeCurveKind::Linear, 1.5);
    assert!(matches!(
        bad_curve,
        Err(ReverseSlipError::InvalidFadeCurvature)
    ));

    let mut session = ReverseSlipSession::new();
    let empty_err = session.apply_batch(&[]);
    assert!(matches!(empty_err, Err(ReverseSlipError::EmptyBatch)));
    let missing_err = session.apply(ReverseSlipOperation::ToggleReverse {
        clip_id: 99,
        mirror_fades: true,
        mirror_anchor: true,
    });
    assert!(matches!(
        missing_err,
        Err(ReverseSlipError::ClipNotFound { clip_id: 99 })
    ));

    if let Ok(mut bad_clip) = sample_clip(11) {
        bad_clip.fade_in = FadeEnvelope::zero();
        bad_clip.fade_out = FadeEnvelope {
            length_samples: 401,
            curve: FadeCurveKind::Linear,
            curvature: 0.0,
        };
        let fade_err = session.insert_clip(bad_clip);
        assert!(matches!(
            fade_err,
            Err(ReverseSlipError::FadeExceedsClip { .. })
        ));
    }
}
