use super::{
    ClipFadeSpec, ClipGainEnvelopeError, ClipGainEnvelopeSpec, ClipGainNode, EnvelopeSlopeKind,
    FadeCurveKind, GainClampPolicy,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn clamp_policy_validates_and_converts() -> Result<(), ClipGainEnvelopeError> {
    let policy = GainClampPolicy::new(-60.0, 12.0, -60.0)?;
    let (low, low_clamped) = policy.clamp_db(-80.0)?;
    assert!(approx_eq(low, -60.0, 1e-9));
    assert!(low_clamped);
    let (high, high_clamped) = policy.clamp_db(18.0)?;
    assert!(approx_eq(high, 12.0, 1e-9));
    assert!(high_clamped);
    assert!(approx_eq(policy.db_to_linear(-60.0)?, 0.0, 1e-9));
    assert!(approx_eq(policy.db_to_linear(0.0)?, 1.0, 1e-9));
    assert!(approx_eq(
        policy.db_to_linear(6.020599913279624)?,
        2.0,
        1e-6
    ));
    assert!(approx_eq(policy.linear_to_db(0.0)?, -60.0, 1e-9));
    assert!(approx_eq(policy.linear_to_db(1.0)?, 0.0, 1e-9));
    assert_eq!(
        policy.linear_to_db(-0.5),
        Err(ClipGainEnvelopeError::NegativeLinearGain { linear: -0.5 })
    );
    assert_eq!(
        GainClampPolicy::new(10.0, 10.0, 10.0),
        Err(ClipGainEnvelopeError::InvalidClampRange {
            min_db: 10.0,
            max_db: 10.0
        })
    );
    assert_eq!(
        GainClampPolicy::new(-24.0, 12.0, -30.0),
        Err(ClipGainEnvelopeError::InvalidSilenceFloor {
            silence_floor_db: -30.0,
            min_db: -24.0,
        })
    );
    Ok(())
}

#[test]
fn envelope_slope_interpolation_covers_all_modes() -> Result<(), ClipGainEnvelopeError> {
    let policy = GainClampPolicy::default();
    let fade = ClipFadeSpec::default();

    let mut linear_spec = ClipGainEnvelopeSpec::new(1000, 0.0, policy, fade)?;
    linear_spec.upsert_node(ClipGainNode::new(
        1,
        0,
        0.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?)?;
    linear_spec.upsert_node(ClipGainNode::new(
        2,
        1000,
        -12.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?)?;
    assert!(approx_eq(
        linear_spec.evaluate_envelope_db(500)?,
        -6.0,
        1e-9
    ));
    assert!(approx_eq(
        linear_spec.segment_slope_db_per_sample(0)?.unwrap_or(0.0),
        -0.012,
        1e-9
    ));

    let mut hold_spec = ClipGainEnvelopeSpec::new(1000, 0.0, policy, fade)?;
    hold_spec.upsert_node(ClipGainNode::new(1, 0, -3.0, EnvelopeSlopeKind::Hold, 1.0)?)?;
    hold_spec.upsert_node(ClipGainNode::new(
        2,
        1000,
        6.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?)?;
    assert!(approx_eq(hold_spec.evaluate_envelope_db(500)?, -3.0, 1e-9));
    assert!(approx_eq(hold_spec.evaluate_envelope_db(1000)?, 6.0, 1e-9));

    let mut ease_in_spec = ClipGainEnvelopeSpec::new(1000, 0.0, policy, fade)?;
    ease_in_spec.upsert_node(ClipGainNode::new(
        1,
        0,
        0.0,
        EnvelopeSlopeKind::EaseIn,
        2.0,
    )?)?;
    ease_in_spec.upsert_node(ClipGainNode::new(
        2,
        1000,
        12.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?)?;
    assert!(approx_eq(
        ease_in_spec.evaluate_envelope_db(500)?,
        3.0,
        1e-9
    ));

    let mut ease_out_spec = ClipGainEnvelopeSpec::new(1000, 0.0, policy, fade)?;
    ease_out_spec.upsert_node(ClipGainNode::new(
        1,
        0,
        0.0,
        EnvelopeSlopeKind::EaseOut,
        2.0,
    )?)?;
    ease_out_spec.upsert_node(ClipGainNode::new(
        2,
        1000,
        12.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?)?;
    assert!(approx_eq(
        ease_out_spec.evaluate_envelope_db(500)?,
        9.0,
        1e-9
    ));

    let mut scurve_spec = ClipGainEnvelopeSpec::new(1000, 0.0, policy, fade)?;
    scurve_spec.upsert_node(ClipGainNode::new(
        1,
        0,
        0.0,
        EnvelopeSlopeKind::SCurve,
        1.0,
    )?)?;
    scurve_spec.upsert_node(ClipGainNode::new(
        2,
        1000,
        10.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?)?;
    assert!(approx_eq(scurve_spec.evaluate_envelope_db(500)?, 5.0, 1e-9));
    Ok(())
}

#[test]
fn pre_fx_gain_combines_base_envelope_clamp_and_fade() -> Result<(), ClipGainEnvelopeError> {
    let policy = GainClampPolicy::new(-48.0, 12.0, -48.0)?;
    let fade = ClipFadeSpec {
        fade_in_samples: 100,
        fade_out_samples: 100,
        fade_in_curve: FadeCurveKind::Linear,
        fade_out_curve: FadeCurveKind::Linear,
    };
    let mut spec = ClipGainEnvelopeSpec::new(1000, 6.0, policy, fade)?;
    spec.upsert_node(ClipGainNode::new(
        1,
        0,
        10.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?)?;

    let mid = spec.compose_pre_fx_gain(500)?;
    assert!(mid.was_clamped);
    assert!(approx_eq(mid.clamped_combined_db, 12.0, 1e-9));
    assert!(approx_eq(mid.fade_linear, 1.0, 1e-9));
    assert!(approx_eq(
        mid.combined_pre_fx_linear,
        policy.db_to_linear(12.0)?,
        1e-9
    ));

    let in_sample = spec.compose_pre_fx_gain(50)?;
    assert!(approx_eq(in_sample.fade_linear, 0.5, 1e-9));
    assert!(approx_eq(
        in_sample.combined_pre_fx_linear,
        policy.db_to_linear(12.0)? * 0.5,
        1e-9
    ));

    let out_sample = spec.compose_pre_fx_gain(950)?;
    assert!(approx_eq(out_sample.fade_linear, 0.5, 1e-9));
    assert!(approx_eq(
        out_sample.combined_pre_fx_linear,
        policy.db_to_linear(12.0)? * 0.5,
        1e-9
    ));

    let block = spec.evaluate_block_linear(495, 10)?;
    assert_eq!(block.len(), 10);
    assert!(approx_eq(block[5], mid.combined_pre_fx_linear, 1e-9));
    Ok(())
}

#[test]
fn disabled_nodes_and_invariants_are_enforced() -> Result<(), ClipGainEnvelopeError> {
    let policy = GainClampPolicy::default();
    let fade = ClipFadeSpec {
        fade_in_samples: 600,
        fade_out_samples: 500,
        fade_in_curve: FadeCurveKind::EqualPower,
        fade_out_curve: FadeCurveKind::EqualPower,
    };
    assert_eq!(
        ClipGainEnvelopeSpec::new(1000, 0.0, policy, fade),
        Err(ClipGainEnvelopeError::FadeExceedsClipLength {
            fade_in: 600,
            fade_out: 500,
            clip_length: 1000,
        })
    );

    let mut spec = ClipGainEnvelopeSpec::new(1000, 0.0, policy, ClipFadeSpec::default())?;
    spec.upsert_node(ClipGainNode::new(
        10,
        0,
        0.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?)?;
    spec.upsert_node(ClipGainNode::new(
        20,
        500,
        -24.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?)?;
    spec.upsert_node(ClipGainNode::new(
        30,
        1000,
        0.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?)?;
    assert_eq!(spec.active_node_count(), 3);

    spec.set_node_disabled(20, true)?;
    assert!(spec.is_node_disabled(20));
    assert_eq!(spec.active_node_count(), 2);
    assert!(approx_eq(spec.evaluate_envelope_db(500)?, 0.0, 1e-9));

    let dup_err = spec.upsert_node(ClipGainNode::new(
        10,
        200,
        3.0,
        EnvelopeSlopeKind::Linear,
        1.0,
    )?);
    assert_eq!(
        dup_err,
        Err(ClipGainEnvelopeError::DuplicateNodeId {
            node_id: 10,
            existing_offset: 0,
        })
    );

    let removed = spec.remove_node_at(500);
    assert!(removed.is_some());
    assert!(!spec.is_node_disabled(20));
    spec.audit_invariants()?;
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = ClipGainEnvelopeError::OffsetOutOfBounds {
        offset: 1200,
        clip_length: 1000,
    };
    let text = err.to_string();
    assert!(text.contains("采样偏移"));
    assert!(text.contains("片段长度"));
}
