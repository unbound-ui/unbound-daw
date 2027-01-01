use super::{
    QuantizeGrid, RampCurve, RampDuration, SceneTempoSignatureError, SceneTempoSignatureSpec,
    SceneTempoSignatureTable, SignatureOverride, TempoOverride, TimeSignature, TransportSnapshot,
    build_tempo_ramp_plan, compute_switch_boundary, ticks_to_seconds,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn time_signature_validation_and_ticks() {
    let sig_4_4 = TimeSignature::new(4, 4);
    assert!(sig_4_4.is_ok());
    let sig = sig_4_4.ok().unwrap_or_default();
    assert!(!sig.is_compound());
    assert_eq!(sig.ticks_per_beat(960), Ok(960));
    assert_eq!(sig.ticks_per_bar(960), Ok(3840));
    let bar_sec = sig.bar_duration_seconds(120.0);
    assert!(matches!(bar_sec, Ok(v) if approx_eq(v, 2.0, 1e-9)));

    let sig_6_8 = TimeSignature::new(6, 8);
    assert!(sig_6_8.is_ok());
    let compound = sig_6_8.ok().unwrap_or_default();
    assert!(compound.is_compound());
    assert_eq!(compound.ticks_per_beat(960), Ok(480));
    assert_eq!(compound.ticks_per_bar(960), Ok(2880));

    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(SceneTempoSignatureError::InvalidTimeSignature {
            numerator: 0,
            denominator: 4
        })
    ));
    assert!(matches!(
        TimeSignature::new(4, 3),
        Err(SceneTempoSignatureError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    ));
    assert!(matches!(
        TimeSignature::new(33, 4),
        Err(SceneTempoSignatureError::InvalidTimeSignature {
            numerator: 33,
            denominator: 4
        })
    ));
    assert!(matches!(
        TimeSignature::new(4, 64),
        Err(SceneTempoSignatureError::InvalidTimeSignature {
            numerator: 4,
            denominator: 64
        })
    ));
}

#[test]
fn tempo_and_signature_override_resolution() {
    let inherit_bpm = TempoOverride::Inherit.resolve(128.0);
    assert!(matches!(inherit_bpm, Ok((v, false)) if approx_eq(v, 128.0, 1e-9)));

    let override_bpm = TempoOverride::Explicit(140.5).resolve(128.0);
    assert!(matches!(override_bpm, Ok((v, true)) if approx_eq(v, 140.5, 1e-9)));

    assert!(matches!(
        TempoOverride::Explicit(19.9).resolve(120.0),
        Err(SceneTempoSignatureError::InvalidBpm { .. })
    ));
    assert!(matches!(
        TempoOverride::Explicit(1000.0).resolve(120.0),
        Err(SceneTempoSignatureError::InvalidBpm { .. })
    ));
    assert!(matches!(
        TempoOverride::Explicit(f64::NAN).resolve(120.0),
        Err(SceneTempoSignatureError::InvalidBpm { .. })
    ));

    let global_sig = TimeSignature::default();
    assert_eq!(
        SignatureOverride::Inherit.resolve(global_sig),
        Ok((global_sig, false))
    );
    let sig_7_8 = TimeSignature {
        numerator: 7,
        denominator: 8,
    };
    assert_eq!(
        SignatureOverride::Explicit(sig_7_8).resolve(global_sig),
        Ok((sig_7_8, true))
    );
}

#[test]
fn quantized_switch_boundary_calculation() {
    let transport = TransportSnapshot {
        current_tick: 1200,
        current_bpm: 120.0,
        current_signature: TimeSignature::default(),
        sample_rate_hz: 48_000,
        ppq: 960,
    };

    let immediate = compute_switch_boundary(transport, QuantizeGrid::Immediate);
    assert!(matches!(
        immediate,
        Ok(b) if b.switch_tick == 1200 && b.wait_ticks == 0 && b.aligned_on_boundary
    ));

    let next_beat = compute_switch_boundary(transport, QuantizeGrid::Beat);
    assert!(matches!(
        next_beat,
        Ok(b) if b.switch_tick == 1920
            && b.wait_ticks == 720
            && b.target_bar_index == 0
            && b.target_beat_in_bar == 2
            && !b.aligned_on_boundary
    ));

    let next_bar = compute_switch_boundary(transport, QuantizeGrid::Bar);
    assert!(matches!(
        next_bar,
        Ok(b) if b.switch_tick == 3840
            && b.wait_ticks == 2640
            && b.target_bar_index == 1
            && b.target_beat_in_bar == 0
            && approx_eq(b.wait_seconds, 1.375, 1e-9)
            && b.wait_samples == 66_000
    ));

    let multi_bar = compute_switch_boundary(transport, QuantizeGrid::MultiBar(2));
    assert!(matches!(
        multi_bar,
        Ok(b) if b.switch_tick == 7680 && b.target_bar_index == 2
    ));

    let aligned = TransportSnapshot {
        current_tick: 3840,
        ..transport
    };
    let bar_aligned = compute_switch_boundary(aligned, QuantizeGrid::Bar);
    assert!(matches!(
        bar_aligned,
        Ok(b) if b.switch_tick == 3840 && b.wait_ticks == 0 && b.aligned_on_boundary
    ));

    assert!(matches!(
        compute_switch_boundary(transport, QuantizeGrid::Subdivision(0)),
        Err(SceneTempoSignatureError::InvalidQuantizeGrid { .. })
    ));
    assert!(matches!(
        compute_switch_boundary(transport, QuantizeGrid::MultiBar(0)),
        Err(SceneTempoSignatureError::InvalidQuantizeGrid { .. })
    ));
}

#[test]
fn tempo_ramp_curves_and_plans() {
    let linear_mid = RampCurve::Linear.evaluate(100.0, 140.0, 0.5);
    assert!(matches!(linear_mid, Ok(v) if approx_eq(v, 120.0, 1e-9)));

    let exp_mid = RampCurve::Exponential.evaluate(100.0, 400.0, 0.5);
    assert!(matches!(exp_mid, Ok(v) if approx_eq(v, 200.0, 1e-9)));

    let scurve_mid = RampCurve::SCurve.evaluate(100.0, 140.0, 0.5);
    assert!(matches!(scurve_mid, Ok(v) if approx_eq(v, 120.0, 1e-9)));
    let scurve_quarter = RampCurve::SCurve.evaluate(100.0, 200.0, 0.25);
    assert!(matches!(scurve_quarter, Ok(v) if approx_eq(v, 115.625, 1e-9)));

    assert!(matches!(
        RampCurve::Linear.evaluate(100.0, 140.0, 1.5),
        Err(SceneTempoSignatureError::InvalidProgress { .. })
    ));

    let plan_res = build_tempo_ramp_plan(
        120.0,
        150.0,
        RampCurve::Linear,
        RampDuration::Beats(4.0),
        TimeSignature::default(),
        960,
        4,
    );
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        assert_eq!(plan.total_ticks, 3840);
        assert!(approx_eq(plan.total_seconds, 2.0, 1e-9));
        assert_eq!(plan.samples.len(), 5);
        assert!(approx_eq(plan.samples[0].bpm, 120.0, 1e-9));
        assert!(approx_eq(plan.samples[2].bpm, 135.0, 1e-9));
        assert!(approx_eq(plan.samples[4].bpm, 150.0, 1e-9));
    }

    let instant_res = build_tempo_ramp_plan(
        120.0,
        150.0,
        RampCurve::Exponential,
        RampDuration::Immediate,
        TimeSignature::default(),
        960,
        8,
    );
    assert!(matches!(
        instant_res,
        Ok(p) if p.curve == RampCurve::Instant && p.samples.len() == 1 && approx_eq(p.samples[0].bpm, 150.0, 1e-9)
    ));

    assert!(matches!(
        build_tempo_ramp_plan(
            120.0,
            150.0,
            RampCurve::Linear,
            RampDuration::Seconds(2.0),
            TimeSignature::default(),
            960,
            0,
        ),
        Err(SceneTempoSignatureError::InvalidRampSegments { segments: 0 })
    ));
}

#[test]
fn scene_table_end_to_end_and_digest_determinism() {
    let table_res = SceneTempoSignatureTable::with_defaults(120.0, TimeSignature::default());
    assert!(table_res.is_ok());
    let mut table = match table_res {
        Ok(t) => t,
        Err(_) => return,
    };

    let intro = SceneTempoSignatureSpec {
        scene_id: "scene_intro".to_string(),
        display_name: "开场引子".to_string(),
        tempo_override: TempoOverride::Inherit,
        signature_override: SignatureOverride::Inherit,
        quantize: QuantizeGrid::Bar,
        ramp_curve: RampCurve::Instant,
        ramp_duration: RampDuration::Immediate,
    };
    let chorus = SceneTempoSignatureSpec {
        scene_id: "scene_chorus".to_string(),
        display_name: "副歌爆发".to_string(),
        tempo_override: TempoOverride::Explicit(138.0),
        signature_override: SignatureOverride::Explicit(TimeSignature {
            numerator: 7,
            denominator: 8,
        }),
        quantize: QuantizeGrid::Bar,
        ramp_curve: RampCurve::SCurve,
        ramp_duration: RampDuration::Beats(2.0),
    };

    assert!(table.register_scene(intro).is_ok());
    assert!(table.register_scene(chorus.clone()).is_ok());
    assert_eq!(table.len(), 2);
    assert!(matches!(
        table.register_scene(chorus),
        Err(SceneTempoSignatureError::DuplicateSceneId { .. })
    ));

    let transport = TransportSnapshot {
        current_tick: 960,
        current_bpm: 120.0,
        current_signature: TimeSignature::default(),
        sample_rate_hz: 48_000,
        ppq: 960,
    };
    let plan1 = table.plan_switch(Some("scene_intro"), "scene_chorus", transport, 4);
    let plan2 = table.plan_switch(Some("scene_intro"), "scene_chorus", transport, 4);
    assert!(plan1.is_ok());
    assert!(plan2.is_ok());
    if let (Ok(p1), Ok(p2)) = (plan1, plan2) {
        assert_eq!(p1.digest, p2.digest);
        assert!(p1.bpm_overridden);
        assert!(p1.signature_overridden);
        assert!(approx_eq(p1.effective_bpm, 138.0, 1e-9));
        assert_eq!(
            p1.effective_signature,
            TimeSignature {
                numerator: 7,
                denominator: 8,
            }
        );
        assert_eq!(p1.boundary.switch_tick, 3840);
        assert_eq!(p1.ramp.samples.len(), 5);
    }

    let missing = table.plan_switch(Some("scene_intro"), "unknown", transport, 4);
    assert!(matches!(
        missing,
        Err(SceneTempoSignatureError::SceneNotFound { .. })
    ));

    let sec = ticks_to_seconds(960, 120.0, 960);
    assert!(matches!(sec, Ok(v) if approx_eq(v, 0.5, 1e-9)));

    let err_text = SceneTempoSignatureError::InvalidBpm { bpm: 5.0 }.to_string();
    assert!(err_text.contains("速度 BPM 非法"));
    assert!(err_text.contains("范围内"));

    assert!(table.remove_scene("scene_intro").is_ok());
    assert_eq!(table.len(), 1);
    assert!(!table.is_empty());
    assert_ne!(table.digest_u64(), 0);
}
