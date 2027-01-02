use super::{
    CurveKind, EmitReason, FeedbackDecision, NormSpec, OscAddress, OscBinding, OscBindingRegistry,
    OscFeedbackThrottler, OscPattern, OscSpecError, SuppressReason, ThrottlePolicy,
};
use std::collections::BTreeMap;

#[test]
fn address_parsing_and_validation() -> Result<(), OscSpecError> {
    let root = OscAddress::parse("/")?;
    assert_eq!(root.segments().len(), 0);
    let fader = OscAddress::parse("/track/1/volume")?;
    assert_eq!(fader.segments(), &["track", "1", "volume"]);
    assert_eq!(OscAddress::parse(""), Err(OscSpecError::EmptyAddress));
    assert_eq!(
        OscAddress::parse("track/1"),
        Err(OscSpecError::MissingLeadingSlash)
    );
    let empty_seg_addr = format!("/track/{}/volume", "");
    assert_eq!(
        OscAddress::parse(&empty_seg_addr),
        Err(OscSpecError::EmptySegment)
    );
    let star_addr = format!("/track/{}/volume", '*');
    assert_eq!(
        OscAddress::parse(&star_addr),
        Err(OscSpecError::InvalidCharacter('*'))
    );
    assert_eq!(
        OscAddress::parse("/track/1/vol ume"),
        Err(OscSpecError::InvalidCharacter(' '))
    );
    Ok(())
}

#[test]
fn pattern_wildcard_matching() -> Result<(), OscSpecError> {
    let star_pat = format!("/track/{}/volume", '*');
    let p_star = OscPattern::parse(&star_pat)?;
    assert!(p_star.matches(&OscAddress::parse("/track/1/volume")?));
    assert!(p_star.matches(&OscAddress::parse("/track/main/volume")?));
    assert!(!p_star.matches(&OscAddress::parse("/track/1/pan")?));
    assert!(!p_star.matches(&OscAddress::parse("/track/1/fx/volume")?));

    let p_q = OscPattern::parse("/ch/0?/gain")?;
    assert!(p_q.matches(&OscAddress::parse("/ch/01/gain")?));
    assert!(!p_q.matches(&OscAddress::parse("/ch/1/gain")?));
    assert!(!p_q.matches(&OscAddress::parse("/ch/012/gain")?));

    let p_bracket = OscPattern::parse("/bus/[1-4]/mute")?;
    assert!(p_bracket.matches(&OscAddress::parse("/bus/1/mute")?));
    assert!(p_bracket.matches(&OscAddress::parse("/bus/4/mute")?));
    assert!(!p_bracket.matches(&OscAddress::parse("/bus/5/mute")?));

    let p_neg = OscPattern::parse("/bus/[!1-2]/mute")?;
    assert!(!p_neg.matches(&OscAddress::parse("/bus/1/mute")?));
    assert!(p_neg.matches(&OscAddress::parse("/bus/3/mute")?));

    let p_brace = OscPattern::parse("/mixer/{main,drums,vocal}/{fader,pan}")?;
    assert!(p_brace.matches(&OscAddress::parse("/mixer/drums/pan")?));
    assert!(!p_brace.matches(&OscAddress::parse("/mixer/synth/pan")?));
    assert!(!p_brace.matches(&OscAddress::parse("/mixer/main/send")?));
    Ok(())
}

#[test]
fn pattern_syntax_errors() {
    assert_eq!(
        OscPattern::parse("/track/[abc/vol"),
        Err(OscSpecError::UnclosedBracket)
    );
    assert_eq!(
        OscPattern::parse("/track/[]/vol"),
        Err(OscSpecError::EmptyBracketSet)
    );
    assert_eq!(
        OscPattern::parse("/track/[z-a]/vol"),
        Err(OscSpecError::InvalidCharRange('z', 'a'))
    );
    assert_eq!(
        OscPattern::parse("/track/{a,b/vol"),
        Err(OscSpecError::UnclosedBrace)
    );
    assert_eq!(
        OscPattern::parse("/track/{a,}/vol"),
        Err(OscSpecError::EmptyBraceGroup)
    );
}

#[test]
fn float_normalization_curves_and_roundtrip() -> Result<(), OscSpecError> {
    let lin = NormSpec::linear(-60.0, 12.0);
    assert!((lin.normalize(-60.0)? - 0.0).abs() < 1e-9);
    assert!((lin.normalize(12.0)? - 1.0).abs() < 1e-9);
    assert!((lin.normalize(-24.0)? - 0.5).abs() < 1e-9);
    assert!((lin.denormalize(0.5)? - (-24.0)).abs() < 1e-9);
    assert_eq!(lin.normalize(f64::NAN), Err(OscSpecError::NonFiniteValue));

    let log_spec = NormSpec {
        min: 20.0,
        max: 20000.0,
        curve: CurveKind::Logarithmic,
        clamp_input: true,
        invert: false,
        deadband: 0.0,
        quantize_steps: None,
    };
    let mid_norm = log_spec.normalize(632.4555320336759)?;
    assert!((mid_norm - 0.5).abs() < 1e-6);
    assert!((log_spec.denormalize(mid_norm)? - 632.4555320336759).abs() < 1e-4);

    let inv_q = NormSpec {
        min: 0.0,
        max: 100.0,
        curve: CurveKind::Linear,
        clamp_input: true,
        invert: true,
        deadband: 0.05,
        quantize_steps: Some(5),
    };
    assert!((inv_q.normalize(0.0)? - 1.0).abs() < 1e-9);
    assert!((inv_q.normalize(100.0)? - 0.0).abs() < 1e-9);
    assert!((inv_q.normalize(50.0)? - 0.5).abs() < 1e-9);

    let bad_log = NormSpec {
        min: 0.0,
        max: 10.0,
        curve: CurveKind::Logarithmic,
        clamp_input: true,
        invert: false,
        deadband: 0.0,
        quantize_steps: None,
    };
    assert_eq!(bad_log.validate(), Err(OscSpecError::UnsupportedCurve));

    let sym = NormSpec {
        min: -1.0,
        max: 1.0,
        curve: CurveKind::SymmetricPower(2.0),
        clamp_input: true,
        invert: false,
        deadband: 0.0,
        quantize_steps: None,
    };
    let s = sym.normalize(0.25)?;
    assert!((sym.denormalize(s)? - 0.25).abs() < 1e-9);
    Ok(())
}

#[test]
fn registry_dispatch_priority_and_specificity() -> Result<(), OscSpecError> {
    let mut reg = OscBindingRegistry::new();
    let wild_gain = format!("/track/{}/gain", '*');
    reg.register(OscBinding {
        binding_id: "b_wild".to_string(),
        pattern: OscPattern::parse(&wild_gain)?,
        target_param: "track.any.gain".to_string(),
        norm: NormSpec::linear(0.0, 1.0),
        priority: 0,
        enabled: true,
    })?;
    reg.register(OscBinding {
        binding_id: "b_exact".to_string(),
        pattern: OscPattern::parse("/track/1/gain")?,
        target_param: "track.1.gain".to_string(),
        norm: NormSpec::linear(0.0, 1.0),
        priority: 0,
        enabled: true,
    })?;
    reg.register(OscBinding {
        binding_id: "b_prio".to_string(),
        pattern: OscPattern::parse("/track/?/gain")?,
        target_param: "track.override.gain".to_string(),
        norm: NormSpec::linear(0.0, 2.0),
        priority: 10,
        enabled: true,
    })?;
    reg.register(OscBinding {
        binding_id: "b_disabled".to_string(),
        pattern: OscPattern::parse("/track/1/gain")?,
        target_param: "track.disabled.gain".to_string(),
        norm: NormSpec::linear(0.0, 1.0),
        priority: 99,
        enabled: false,
    })?;

    assert_eq!(reg.len(), 4);
    let hits = reg.dispatch(&OscAddress::parse("/track/1/gain")?, 0.5)?;
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].binding_id, "b_prio");
    assert!((hits[0].normalized_value - 0.25).abs() < 1e-9);
    assert_eq!(hits[1].binding_id, "b_exact");
    assert_eq!(hits[2].binding_id, "b_wild");
    Ok(())
}

#[test]
fn throttler_interval_epsilon_burst_heartbeat_and_flush() -> Result<(), OscSpecError> {
    let policy = ThrottlePolicy {
        min_interval_ms: 20,
        epsilon: 0.01,
        max_silence_ms: 500,
        burst_limit: 2,
    };
    let mut th = OscFeedbackThrottler::new(policy)?;
    let d0 = th.submit("ch1", "/track/1/volume", 0.5, 1000)?;
    assert_eq!(
        d0,
        FeedbackDecision::Emit {
            binding_id: "ch1".to_string(),
            address: "/track/1/volume".to_string(),
            value: 0.5,
            reason: EmitReason::Initial,
        }
    );

    let d1 = th.submit("ch1", "/track/1/volume", 0.7, 1010)?;
    assert_eq!(
        d1,
        FeedbackDecision::Suppress {
            binding_id: "ch1".to_string(),
            reason: SuppressReason::WithinInterval,
        }
    );

    let d2 = th.submit("ch1", "/track/1/volume", 0.505, 1030)?;
    assert_eq!(
        d2,
        FeedbackDecision::Suppress {
            binding_id: "ch1".to_string(),
            reason: SuppressReason::WithinEpsilon,
        }
    );

    let d3 = th.submit("ch1", "/track/1/volume", 0.8, 1040)?;
    assert_eq!(
        d3,
        FeedbackDecision::Emit {
            binding_id: "ch1".to_string(),
            address: "/track/1/volume".to_string(),
            value: 0.8,
            reason: EmitReason::DeltaExceeded,
        }
    );

    let d4 = th.submit("ch1", "/track/1/volume", 0.9, 1080)?;
    assert_eq!(
        d4,
        FeedbackDecision::Suppress {
            binding_id: "ch1".to_string(),
            reason: SuppressReason::BurstLimited,
        }
    );

    let mut addr_map = BTreeMap::new();
    addr_map.insert("ch1".to_string(), "/track/1/volume".to_string());
    let flushed = th.flush_due(&addr_map, 2100);
    assert_eq!(flushed.len(), 1);
    assert_eq!(
        flushed[0],
        FeedbackDecision::Emit {
            binding_id: "ch1".to_string(),
            address: "/track/1/volume".to_string(),
            value: 0.9,
            reason: EmitReason::Flushed,
        }
    );

    let hb = th.submit("ch1", "/track/1/volume", 0.9, 2650)?;
    assert_eq!(
        hb,
        FeedbackDecision::Emit {
            binding_id: "ch1".to_string(),
            address: "/track/1/volume".to_string(),
            value: 0.9,
            reason: EmitReason::Heartbeat,
        }
    );
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let msgs = [
        OscSpecError::EmptyAddress.to_string(),
        OscSpecError::MissingLeadingSlash.to_string(),
        OscSpecError::InvalidNormalizationRange.to_string(),
        OscSpecError::InvalidThrottleConfig.to_string(),
        OscSpecError::DuplicateBinding("b1".to_string()).to_string(),
    ];
    for msg in msgs {
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
