use super::*;

#[test]
fn curve_endpoints_and_monotonicity() {
    for curve in GainEnvelopeCurve::all() {
        assert!(!curve.code().is_empty());
        assert!(!curve.label_zh().is_empty());
        assert!((curve.evaluate(0.0, 0.0) - 0.0).abs() < 1.0e-12);
        assert!((curve.evaluate(1.0, 0.0) - 1.0).abs() < 1.0e-12);
        let mut prev = curve.evaluate(0.0, 0.0);
        for step in 1..=20 {
            let t = step as f64 / 20.0;
            let val = curve.evaluate(t, 0.0);
            assert!(val >= prev - 1.0e-12);
            prev = val;
        }
    }
    assert!((GainEnvelopeCurve::Hold.evaluate(0.5, 0.0) - 0.0).abs() < 1.0e-12);
    assert!((GainEnvelopeCurve::Linear.evaluate(0.5, 0.0) - 0.5).abs() < 1.0e-12);
    assert!((GainEnvelopeCurve::SmoothStep.evaluate(0.5, 0.0) - 0.5).abs() < 1.0e-12);
    assert!((GainEnvelopeCurve::EqualPower.evaluate(0.5, 0.0) - (0.5_f64).sqrt()).abs() < 1.0e-6);
    assert!(GainEnvelopeCurve::Exponential.evaluate(0.5, 0.5) < 0.5);
    assert!(GainEnvelopeCurve::Logarithmic.evaluate(0.5, 0.5) > 0.5);
}

#[test]
fn db_linear_roundtrip_and_errors() {
    let unity = match db_to_linear(0.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((unity - 1.0).abs() < 1.0e-12);

    let half = match db_to_linear(-6.020_599_913_279_624) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((half - 0.5).abs() < 1.0e-9);

    let back = match linear_to_db(half, -96.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((back + 6.020_599_913_279_624).abs() < 1.0e-9);

    let silence = match linear_to_db(0.0, -96.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((silence + 96.0).abs() < 1.0e-12);

    assert!(db_to_linear(f64::NAN).is_err());
    assert!(linear_to_db(f64::INFINITY, -96.0).is_err());
    assert!(linear_to_db(0.5, f64::NAN).is_err());
}

#[test]
fn policy_validation_reports_chinese_errors() {
    assert!(GainEnvelopePolicy::standard().validate().is_ok());

    let cases = [
        GainEnvelopePolicy::new(0, -96.0, 24.0, 0.0, 128, 1, 16),
        GainEnvelopePolicy::new(48_000, 12.0, 12.0, 0.0, 128, 1, 16),
        GainEnvelopePolicy::new(48_000, -96.0, 24.0, 30.0, 128, 1, 16),
        GainEnvelopePolicy::new(48_000, -96.0, 24.0, 0.0, 0, 1, 16),
        GainEnvelopePolicy::new(48_000, -96.0, 24.0, 0.0, 128, 0, 16),
        GainEnvelopePolicy::new(48_000, -96.0, 24.0, 0.0, 128, 1, 0),
        GainEnvelopePolicy::new(48_000, f64::NAN, 24.0, 0.0, 128, 1, 16),
    ];

    for case in cases {
        match case {
            Ok(_) => assert!(false, "expected validation error"),
            Err(err) => {
                let text = err.to_string();
                assert!(!text.is_empty());
                assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
            }
        }
    }
}

#[test]
fn upsert_remove_and_spacing_constraints() -> Result<(), GainEnvelopeError> {
    let policy = GainEnvelopePolicy::new(48_000, -60.0, 12.0, 0.0, 3, 10, 8)?;
    let mut env = ClipGainEnvelope::new(100, policy)?;
    assert_eq!(env.policy().sample_rate, 48_000);
    assert!(env.is_empty());
    assert!((env.evaluate_db(50) - 0.0).abs() < 1.0e-12);

    env.upsert_node(GainEnvelopeNode::linear_at(0, -12.0)?)?;
    env.upsert_node(GainEnvelopeNode::linear_at(50, 0.0)?)?;
    env.upsert_node(GainEnvelopeNode::linear_at(100, -6.0)?)?;
    assert_eq!(env.nodes().len(), 3);
    assert!(env.node_at(50).is_some());
    assert!(env.node_at(25).is_none());

    assert!(matches!(
        env.upsert_node(GainEnvelopeNode::linear_at(75, 0.0)?),
        Err(GainEnvelopeError::TooManyNodes { .. })
    ));

    env.upsert_node(GainEnvelopeNode::with_curve(
        50,
        3.0,
        GainEnvelopeCurve::SmoothStep,
    )?)?;
    assert_eq!(env.nodes().len(), 3);
    assert!((env.evaluate_db(50) - 3.0).abs() < 1.0e-12);

    let removed = env.remove_node(50)?;
    assert_eq!(removed.position_samples, 50);
    assert!(matches!(
        env.remove_node(50),
        Err(GainEnvelopeError::NodeNotFound { position: 50 })
    ));
    assert!(matches!(
        env.upsert_node(GainEnvelopeNode::linear_at(5, 0.0)?),
        Err(GainEnvelopeError::NodeSpacingTooSmall { .. })
    ));
    assert!(matches!(
        env.upsert_node(GainEnvelopeNode::linear_at(101, 0.0)?),
        Err(GainEnvelopeError::PositionOutOfClip { .. })
    ));
    assert!(matches!(
        env.upsert_node(GainEnvelopeNode::linear_at(50, 20.0)?),
        Err(GainEnvelopeError::GainOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn interpolation_and_block_rendering() -> Result<(), GainEnvelopeError> {
    let policy = GainEnvelopePolicy::new(48_000, -60.0, 12.0, 0.0, 16, 1, 8)?;
    let env = ClipGainEnvelope::from_nodes(
        100,
        policy,
        vec![
            GainEnvelopeNode::new(0, -12.0, GainEnvelopeCurve::Linear, 0.0)?,
            GainEnvelopeNode::new(100, 0.0, GainEnvelopeCurve::Linear, 0.0)?,
        ],
    )?;

    assert!((env.evaluate_db(50) + 6.0).abs() < 1.0e-12);
    assert!((env.evaluate_db(25) + 9.0).abs() < 1.0e-12);
    assert!((env.evaluate_db(150) - 0.0).abs() < 1.0e-12);

    let db_block = env.render_db_block(0, 101)?;
    assert_eq!(db_block.len(), 101);
    assert!((db_block[0] + 12.0).abs() < 1.0e-12);
    assert!((db_block[50] + 6.0).abs() < 1.0e-12);
    assert!((db_block[100] - 0.0).abs() < 1.0e-12);

    let raw_lin = env.render_linear_block(0, 101, false)?;
    let smooth_lin = env.render_linear_block(0, 101, true)?;
    assert_eq!(raw_lin.len(), 101);
    assert_eq!(smooth_lin.len(), 101);
    assert!((raw_lin[0] - smooth_lin[0]).abs() < 1.0e-12);
    assert!(smooth_lin[50] <= raw_lin[50] + 1.0e-12);

    assert!(matches!(
        env.render_db_block(0, 0),
        Err(GainEnvelopeError::EmptyRange)
    ));
    assert!(matches!(
        env.render_linear_block(0, 0, true),
        Err(GainEnvelopeError::EmptyRange)
    ));
    Ok(())
}

#[test]
fn trim_shift_scale_offset_and_simplify() -> Result<(), GainEnvelopeError> {
    let policy = GainEnvelopePolicy::new(48_000, -60.0, 12.0, 0.0, 32, 1, 16)?;
    let env = ClipGainEnvelope::from_nodes(
        200,
        policy,
        vec![
            GainEnvelopeNode::linear_at(0, -12.0)?,
            GainEnvelopeNode::linear_at(50, -9.0)?,
            GainEnvelopeNode::linear_at(100, -6.0)?,
            GainEnvelopeNode::linear_at(200, 0.0)?,
        ],
    )?;

    let trimmed = env.trim_range(50, 150)?;
    assert_eq!(trimmed.clip_length_samples(), 100);
    assert!((trimmed.evaluate_db(0) + 9.0).abs() < 1.0e-12);
    assert!((trimmed.evaluate_db(100) + 3.0).abs() < 1.0e-12);
    assert!(matches!(
        env.trim_range(100, 100),
        Err(GainEnvelopeError::InvalidRange { .. })
    ));

    let shifted = env.shift_nodes(0)?;
    assert_eq!(shifted.digest_fnv64(), env.digest_fnv64());
    assert!(matches!(
        env.shift_nodes(10),
        Err(GainEnvelopeError::PositionOutOfClip { .. })
    ));

    let scaled = env.scale_time(2.0)?;
    assert_eq!(scaled.clip_length_samples(), 400);
    assert!((scaled.evaluate_db(200) + 6.0).abs() < 1.0e-12);
    assert!(matches!(
        env.scale_time(0.0),
        Err(GainEnvelopeError::InvalidScaleFactor { .. })
    ));

    let boosted = env.offset_gain_db(6.0, false)?;
    assert!((boosted.evaluate_db(200) - 6.0).abs() < 1.0e-12);
    assert!(matches!(
        env.offset_gain_db(20.0, false),
        Err(GainEnvelopeError::GainOutOfRange { .. })
    ));
    let clamped = env.offset_gain_db(20.0, true)?;
    assert!((clamped.evaluate_db(200) - 12.0).abs() < 1.0e-12);

    let simplified = env.simplify(0.01)?;
    assert_eq!(simplified.nodes().len(), 2);
    assert!(matches!(
        env.simplify(-0.1),
        Err(GainEnvelopeError::InvalidTolerance { .. })
    ));
    Ok(())
}

#[test]
fn stats_and_digest_determinism() -> Result<(), GainEnvelopeError> {
    let policy = GainEnvelopePolicy::standard();
    let env_a = ClipGainEnvelope::from_nodes(
        400,
        policy.clone(),
        vec![
            GainEnvelopeNode::linear_at(0, -6.0)?,
            GainEnvelopeNode::linear_at(200, 0.0)?,
            GainEnvelopeNode::linear_at(400, -6.0)?,
        ],
    )?;
    let env_b = ClipGainEnvelope::from_nodes(
        400,
        policy,
        vec![
            GainEnvelopeNode::linear_at(0, -6.0)?,
            GainEnvelopeNode::linear_at(200, 0.0)?,
            GainEnvelopeNode::linear_at(400, -6.0)?,
        ],
    )?;

    let stats_a = env_a.stats(50)?;
    let stats_b = env_b.stats(50)?;
    assert_eq!(stats_a.digest_fnv64, stats_b.digest_fnv64);
    assert_eq!(stats_a.node_count, 3);
    assert!((stats_a.min_gain_db + 6.0).abs() < 1.0e-12);
    assert!((stats_a.max_gain_db - 0.0).abs() < 1.0e-12);
    assert!((stats_a.peak_linear - 1.0).abs() < 1.0e-12);
    assert!(stats_a.rms_linear > 0.5 && stats_a.rms_linear < 1.0);
    assert_eq!(stats_a.span_samples, 400);
    Ok(())
}

#[test]
fn from_nodes_rejects_unsorted_and_duplicate_positions() -> Result<(), GainEnvelopeError> {
    let policy = GainEnvelopePolicy::standard();
    assert!(matches!(
        ClipGainEnvelope::from_nodes(
            100,
            policy.clone(),
            vec![
                GainEnvelopeNode::linear_at(50, 0.0)?,
                GainEnvelopeNode::linear_at(20, 0.0)?,
            ],
        ),
        Err(GainEnvelopeError::UnsortedNodes { prev: 50, next: 20 })
    ));
    assert!(matches!(
        ClipGainEnvelope::from_nodes(
            100,
            policy,
            vec![
                GainEnvelopeNode::linear_at(50, 0.0)?,
                GainEnvelopeNode::linear_at(50, -3.0)?,
            ],
        ),
        Err(GainEnvelopeError::DuplicatePosition { position: 50 })
    ));
    assert!(matches!(
        GainEnvelopeNode::new(0, 0.0, GainEnvelopeCurve::Linear, 1.5),
        Err(GainEnvelopeError::InvalidTension { .. })
    ));
    Ok(())
}
