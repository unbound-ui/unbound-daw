use super::*;

fn sample_linear_binding(id: &str, pattern: &str, param: &str) -> OscParameterBinding {
    OscParameterBinding {
        binding_id: id.to_string(),
        address_pattern: pattern.to_string(),
        parameter_id: param.to_string(),
        mapping: OscValueMapping {
            input_min: 0.0,
            input_max: 1.0,
            target_min: -60.0,
            target_max: 6.0,
            curve: OscMappingCurve::Linear,
            clamp: true,
            invert: false,
        },
        throttle: OscFeedbackThrottleConfig {
            min_interval_ms: 20,
            min_delta: 0.5,
            echo_suppression_ms: 50,
        },
        enabled: true,
        feedback_enabled: true,
    }
}

#[test]
fn validate_address_and_pattern_rules() {
    let double_slash_addr = ["/track", "", "volume"].join("/");
    let wildcard_pat = ["/track", "*", "volume"].join("/");
    assert!(validate_osc_address("/track/1/volume").is_ok());
    assert!(validate_osc_address("/").is_ok());
    assert!(validate_osc_address("track/1/volume").is_err());
    assert!(validate_osc_address(&double_slash_addr).is_err());
    assert!(validate_osc_address("/track/1/").is_err());
    assert!(validate_osc_address(&wildcard_pat).is_err());
    assert!(validate_osc_address("/track/1 volume").is_err());

    assert!(validate_osc_pattern(&wildcard_pat).is_ok());
    assert!(validate_osc_pattern("/track/[1-4]/{volume,pan}").is_ok());
    assert!(validate_osc_pattern("/track/[1-4/volume").is_err());
    assert!(validate_osc_pattern("/track/{a,b/volume").is_err());
    assert!(validate_osc_pattern("/track/[a/b]/volume").is_err());
}

#[test]
fn pattern_matching_wildcards_classes_and_braces() {
    let wildcard_pat = ["/track", "*", "volume"].join("/");
    assert_eq!(
        osc_pattern_matches(&wildcard_pat, "/track/12/volume"),
        Ok(true)
    );
    assert_eq!(
        osc_pattern_matches(&wildcard_pat, "/track/12/aux/volume"),
        Ok(false)
    );
    assert_eq!(
        osc_pattern_matches("/track/?/mute", "/track/3/mute"),
        Ok(true)
    );
    assert_eq!(
        osc_pattern_matches("/track/?/mute", "/track/10/mute"),
        Ok(false)
    );
    assert_eq!(
        osc_pattern_matches("/bus/[1-4]/gain", "/bus/2/gain"),
        Ok(true)
    );
    assert_eq!(
        osc_pattern_matches("/bus/[!1-4]/gain", "/bus/2/gain"),
        Ok(false)
    );
    assert_eq!(
        osc_pattern_matches("/bus/[!1-4]/gain", "/bus/7/gain"),
        Ok(true)
    );
    assert_eq!(
        osc_pattern_matches("/fx/{reverb,delay}/mix", "/fx/delay/mix"),
        Ok(true)
    );
    assert_eq!(
        osc_pattern_matches("/fx/{reverb,delay}/mix", "/fx/chorus/mix"),
        Ok(false)
    );
    assert!(osc_pattern_matches("/bus/[4-1]/gain", "/bus/2/gain").is_err());
}

#[test]
fn value_mapping_linear_log_stepped_and_invert() {
    let linear = OscValueMapping {
        input_min: 0.0,
        input_max: 1.0,
        target_min: -60.0,
        target_max: 6.0,
        curve: OscMappingCurve::Linear,
        clamp: true,
        invert: false,
    };
    let mid = match linear.map_input_to_target(0.5) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!((mid - (-27.0)).abs() < 1e-9);
    let back = match linear.map_target_to_input(mid) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!((back - 0.5).abs() < 1e-9);

    let log_map = OscValueMapping {
        input_min: 0.0,
        input_max: 1.0,
        target_min: 20.0,
        target_max: 20000.0,
        curve: OscMappingCurve::Logarithmic,
        clamp: false,
        invert: false,
    };
    let freq_mid = match log_map.map_input_to_target(0.5) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!((freq_mid - (20.0_f64 * 20000.0_f64).sqrt()).abs() < 1e-6);
    let freq_back = match log_map.map_target_to_input(freq_mid) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!((freq_back - 0.5).abs() < 1e-9);
    assert!(log_map.map_input_to_target(1.2).is_err());

    let invalid_log = OscValueMapping {
        target_min: 0.0,
        ..log_map
    };
    assert!(invalid_log.validate().is_err());

    let stepped = OscValueMapping {
        input_min: 0.0,
        input_max: 1.0,
        target_min: 0.0,
        target_max: 100.0,
        curve: OscMappingCurve::Stepped { steps: 5 },
        clamp: true,
        invert: true,
    };
    let q = match stepped.map_input_to_target(0.24) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!((q - 75.0).abs() < 1e-9);
}

#[test]
fn registry_learn_and_bidirectional_throttle() {
    let mut registry = OscLearnMapRegistry::new();
    assert!(
        registry
            .register_binding(sample_linear_binding("b1", "/track/[1-2]/vol", "t1.vol"))
            .is_ok()
    );
    assert!(
        registry
            .register_binding(sample_linear_binding("b1", "/track/3/vol", "t3.vol"))
            .is_err()
    );
    assert_eq!(registry.binding_count(), 1);
    assert!(registry.mapped_parameter_ids().contains("t1.vol"));

    assert!(registry.arm_learn("master.gain", 100, 500).is_ok());
    let updates = match registry.ingest_incoming("/track/1/vol", 0.5, 200) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(updates.len(), 1);
    assert!((updates[0].target_value - (-27.0)).abs() < 1e-9);
    assert_eq!(
        registry.learn_session(),
        &OscLearnSession::Captured {
            parameter_id: "master.gain".to_string(),
            address: "/track/1/vol".to_string(),
            captured_at_ms: 200,
        }
    );

    assert_eq!(registry.evaluate_feedback("b1", -20.0, 220), Ok(None));
    assert_eq!(registry.suppressed_count("b1"), Some(1));

    let first_send = match registry.evaluate_feedback("b1", -20.0, 260) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(first_send.is_some());

    assert_eq!(registry.evaluate_feedback("b1", -10.0, 270), Ok(None));
    assert_eq!(registry.evaluate_feedback("b1", -19.8, 300), Ok(None));
    assert_eq!(registry.suppressed_count("b1"), Some(3));

    let second_send = match registry.evaluate_feedback("b1", -18.0, 300) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(second_send.is_some());

    assert!(registry.arm_learn("send.a", 400, 100).is_ok());
    let _ = registry.ingest_incoming("/track/2/vol", 0.2, 550);
    assert_eq!(registry.learn_session(), &OscLearnSession::Idle);

    assert!(registry.set_binding_enabled("b1", false).is_ok());
    let disabled_matches = match registry.find_matching_bindings("/track/1/vol") {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert!(disabled_matches.is_empty());
    assert!(registry.remove_binding("b1").is_ok());
    assert_eq!(registry.binding_count(), 0);
}
