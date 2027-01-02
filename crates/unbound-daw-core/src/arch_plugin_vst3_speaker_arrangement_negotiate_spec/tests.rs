use super::{
    BusDescriptor, BusDirection, BusType, ChannelConversionMatrix, DownmixConfig, FallbackPolicy,
    HostBusRequest, NegotiationOutcome, PluginArrangementSpec, SpeakerBit, SpeakerSpecError,
    StandardArrangement, negotiate_plugin_arrangements,
};
use std::collections::BTreeMap;

fn make_stereo_plugin(policy: FallbackPolicy, allow_asymmetric_io: bool) -> PluginArrangementSpec {
    let mut input_buses = BTreeMap::new();
    input_buses.insert(
        0,
        BusDescriptor {
            bus_index: 0,
            name: String::from("主输入"),
            direction: BusDirection::Input,
            bus_type: BusType::Main,
            active: true,
            supported_arrangements: vec![StandardArrangement::Stereo],
            preferred_arrangement: StandardArrangement::Stereo,
        },
    );
    let mut output_buses = BTreeMap::new();
    output_buses.insert(
        0,
        BusDescriptor {
            bus_index: 0,
            name: String::from("主输出"),
            direction: BusDirection::Output,
            bus_type: BusType::Main,
            active: true,
            supported_arrangements: vec![StandardArrangement::Stereo],
            preferred_arrangement: StandardArrangement::Stereo,
        },
    );
    PluginArrangementSpec {
        plugin_id: String::from("com.unbound.vst3.compressor"),
        input_buses,
        output_buses,
        allow_asymmetric_io,
        fallback_policy: policy,
        downmix_config: DownmixConfig::itu_standard(),
    }
}

#[test]
fn standard_arrangements_roundtrip_and_counts() {
    let cases = [
        (StandardArrangement::Empty, 0, false, false),
        (StandardArrangement::Mono, 1, false, false),
        (StandardArrangement::Stereo, 2, false, false),
        (StandardArrangement::Lcr, 3, false, false),
        (StandardArrangement::Quad, 4, false, false),
        (StandardArrangement::Surround50, 5, false, false),
        (StandardArrangement::Surround51, 6, true, false),
        (StandardArrangement::Surround71, 8, true, false),
        (StandardArrangement::Atmos514, 10, true, true),
        (StandardArrangement::Atmos714, 12, true, true),
    ];
    for (layout, count, has_lfe, has_height) in cases {
        let mask = layout.to_mask();
        assert_eq!(StandardArrangement::from_mask(mask), layout);
        assert_eq!(layout.channel_count(), count);
        assert_eq!(layout.has_lfe(), has_lfe);
        assert_eq!(layout.has_height(), has_height);
        assert!(!layout.has_unknown_bits());
        assert_eq!(layout.ordered_speakers().len(), count);
    }
}

#[test]
fn exact_match_negotiation_succeeds_without_matrix() {
    let spec = make_stereo_plugin(FallbackPolicy::StrictExact, false);
    let requests = vec![
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Input,
            desired: StandardArrangement::Stereo,
            required: true,
        },
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Output,
            desired: StandardArrangement::Stereo,
            required: true,
        },
    ];
    let report = match negotiate_plugin_arrangements(&spec, &requests) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "精确匹配不应失败: {err}");
            return;
        }
    };
    assert!(!report.asymmetric_io_applied);
    assert!(report.dropped_speakers.is_empty());
    let input_res = match report.results.get(&(BusDirection::Input, 0)) {
        Some(value) => value,
        None => {
            assert!(false, "缺少输入总线结果");
            return;
        }
    };
    assert_eq!(input_res.outcome, NegotiationOutcome::ExactMatch);
    assert!(!input_res.requires_host_downmix);
    assert!(!input_res.requires_host_upmix);
    assert!(input_res.conversion_matrix.is_none());
}

#[test]
fn surround_51_falls_back_to_stereo_and_drops_lfe() {
    let spec = make_stereo_plugin(FallbackPolicy::AllowDownmixToStereo, false);
    let requests = vec![
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Input,
            desired: StandardArrangement::Surround51,
            required: true,
        },
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Output,
            desired: StandardArrangement::Surround51,
            required: true,
        },
    ];
    let report = match negotiate_plugin_arrangements(&spec, &requests) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "立体声降混回退不应失败: {err}");
            return;
        }
    };
    assert!(report.dropped_speakers.contains(&SpeakerBit::Lfe));
    let input_res = match report.results.get(&(BusDirection::Input, 0)) {
        Some(value) => value,
        None => {
            assert!(false, "缺少输入总线结果");
            return;
        }
    };
    assert_eq!(input_res.outcome, NegotiationOutcome::FallbackStereo);
    assert_eq!(input_res.plugin_accepted, Some(StandardArrangement::Stereo));
    assert!(input_res.requires_host_downmix);
    assert!(input_res.lfe_dropped);
    assert!(!input_res.height_dropped);
    assert!(!input_res.warnings_zh.is_empty());
    let matrix = match &input_res.conversion_matrix {
        Some(value) => value,
        None => {
            assert!(false, "降混结果必须附带转换矩阵");
            return;
        }
    };
    let mut output = [0.0_f64; 2];
    let input = [1.0_f64, 1.0, 1.0, 1.0, 1.0, 1.0];
    assert!(matrix.apply_frame(&input, &mut output).is_ok());
    assert!(output[0] <= 1.000_001);
    assert!(output[1] <= 1.000_001);
    assert!((output[0] - output[1]).abs() < 1e-12);
}

#[test]
fn stereo_falls_back_to_mono_only_plugin() {
    let mut input_buses = BTreeMap::new();
    input_buses.insert(
        0,
        BusDescriptor {
            bus_index: 0,
            name: String::from("主输入"),
            direction: BusDirection::Input,
            bus_type: BusType::Main,
            active: true,
            supported_arrangements: vec![StandardArrangement::Mono],
            preferred_arrangement: StandardArrangement::Mono,
        },
    );
    let mut output_buses = BTreeMap::new();
    output_buses.insert(
        0,
        BusDescriptor {
            bus_index: 0,
            name: String::from("主输出"),
            direction: BusDirection::Output,
            bus_type: BusType::Main,
            active: true,
            supported_arrangements: vec![StandardArrangement::Mono],
            preferred_arrangement: StandardArrangement::Mono,
        },
    );
    let spec = PluginArrangementSpec {
        plugin_id: String::from("com.unbound.vst3.vocal_rider"),
        input_buses,
        output_buses,
        allow_asymmetric_io: false,
        fallback_policy: FallbackPolicy::AllowDownmixToMono,
        downmix_config: DownmixConfig::itu_standard(),
    };
    let requests = vec![
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Input,
            desired: StandardArrangement::Stereo,
            required: true,
        },
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Output,
            desired: StandardArrangement::Stereo,
            required: true,
        },
    ];
    let report = match negotiate_plugin_arrangements(&spec, &requests) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "单声道降混回退不应失败: {err}");
            return;
        }
    };
    let input_res = match report.results.get(&(BusDirection::Input, 0)) {
        Some(value) => value,
        None => {
            assert!(false, "缺少输入总线结果");
            return;
        }
    };
    assert_eq!(input_res.outcome, NegotiationOutcome::FallbackMono);
    assert_eq!(input_res.plugin_accepted, Some(StandardArrangement::Mono));
    let matrix = match &input_res.conversion_matrix {
        Some(value) => value,
        None => {
            assert!(false, "单声道降混必须附带转换矩阵");
            return;
        }
    };
    let mut output = [0.0_f64; 1];
    assert!(matrix.apply_frame(&[0.8, 0.8], &mut output).is_ok());
    assert!((output[0] - 0.8).abs() < 1e-12);
}

#[test]
fn mono_bridges_up_to_stereo_when_bridge_policy_enabled() {
    let spec = make_stereo_plugin(FallbackPolicy::AllowMonoStereoBridge, false);
    let requests = vec![
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Input,
            desired: StandardArrangement::Mono,
            required: true,
        },
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Output,
            desired: StandardArrangement::Mono,
            required: true,
        },
    ];
    let report = match negotiate_plugin_arrangements(&spec, &requests) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "单声道桥接升混不应失败: {err}");
            return;
        }
    };
    let input_res = match report.results.get(&(BusDirection::Input, 0)) {
        Some(value) => value,
        None => {
            assert!(false, "缺少输入总线结果");
            return;
        }
    };
    assert_eq!(
        input_res.outcome,
        NegotiationOutcome::FallbackUpmixMonoToStereo
    );
    assert!(input_res.requires_host_upmix);
    let matrix = match &input_res.conversion_matrix {
        Some(value) => value,
        None => {
            assert!(false, "桥接升混必须附带转换矩阵");
            return;
        }
    };
    let mut output = [0.0_f64; 2];
    assert!(matrix.apply_frame(&[1.0], &mut output).is_ok());
    let expected = core::f64::consts::FRAC_1_SQRT_2;
    assert!((output[0] - expected).abs() < 1e-12);
    assert!((output[1] - expected).abs() < 1e-12);
}

#[test]
fn asymmetric_io_forbidden_and_allowed_cases() {
    let mut spec = make_stereo_plugin(FallbackPolicy::StrictExact, false);
    if let Some(in_bus) = spec.input_buses.get_mut(&0) {
        in_bus
            .supported_arrangements
            .push(StandardArrangement::Mono);
    }
    let requests = vec![
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Input,
            desired: StandardArrangement::Mono,
            required: true,
        },
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Output,
            desired: StandardArrangement::Stereo,
            required: true,
        },
    ];
    let err = negotiate_plugin_arrangements(&spec, &requests);
    assert!(matches!(
        err,
        Err(SpeakerSpecError::AsymmetricIoForbidden { .. })
    ));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("禁止非对称"));
    }

    spec.allow_asymmetric_io = true;
    let ok_report = match negotiate_plugin_arrangements(&spec, &requests) {
        Ok(value) => value,
        Err(detail) => {
            assert!(false, "允许非对称后不应报错: {detail}");
            return;
        }
    };
    assert!(ok_report.asymmetric_io_applied);
}

#[test]
fn error_messages_are_chinese_and_validate_inputs() {
    let mut spec = make_stereo_plugin(FallbackPolicy::StrictExact, false);
    spec.downmix_config.center_gain = f64::NAN;
    let err = negotiate_plugin_arrangements(&spec, &[]);
    assert!(matches!(err, Err(SpeakerSpecError::InvalidGain { .. })));
    if let Err(detail) = err {
        assert!(detail.to_string().contains("中置增益"));
    }

    let matrix_res = ChannelConversionMatrix::build(
        StandardArrangement::Atmos714,
        StandardArrangement::Stereo,
        &DownmixConfig::itu_standard(),
    );
    let matrix = match matrix_res {
        Ok(value) => value,
        Err(detail) => {
            assert!(false, "全景声降混立体声矩阵构造失败: {detail}");
            return;
        }
    };
    assert!(matrix.dropped_speakers.contains(&SpeakerBit::Lfe));
    let mut out = [0.0_f64; 2];
    let mismatch = matrix.apply_frame(&[0.0; 2], &mut out);
    assert!(matches!(
        mismatch,
        Err(SpeakerSpecError::ChannelCountMismatch { .. })
    ));
    let nan_err = matrix.apply_frame(&[f64::NAN; 12], &mut out);
    assert!(matches!(nan_err, Err(SpeakerSpecError::NonFiniteSample)));
    if let Err(detail) = nan_err {
        assert!(detail.to_string().contains("非有限数值"));
    }
}

#[test]
fn optional_missing_bus_skipped_and_fingerprint_deterministic() {
    let spec = make_stereo_plugin(FallbackPolicy::AllowDownmixToStereo, false);
    let requests = vec![
        HostBusRequest {
            bus_index: 0,
            direction: BusDirection::Input,
            desired: StandardArrangement::Atmos514,
            required: true,
        },
        HostBusRequest {
            bus_index: 1,
            direction: BusDirection::Input,
            desired: StandardArrangement::Stereo,
            required: false,
        },
    ];
    let r1 = match negotiate_plugin_arrangements(&spec, &requests) {
        Ok(value) => value,
        Err(detail) => {
            assert!(false, "首次协商不应失败: {detail}");
            return;
        }
    };
    let r2 = match negotiate_plugin_arrangements(&spec, &requests) {
        Ok(value) => value,
        Err(detail) => {
            assert!(false, "二次协商不应失败: {detail}");
            return;
        }
    };
    assert_eq!(r1.audit_fingerprint, r2.audit_fingerprint);
    assert!(r1.results.contains_key(&(BusDirection::Input, 0)));
    assert!(!r1.results.contains_key(&(BusDirection::Input, 1)));
    let input_res = match r1.results.get(&(BusDirection::Input, 0)) {
        Some(value) => value,
        None => {
            assert!(false, "缺少输入总线结果");
            return;
        }
    };
    assert!(input_res.height_dropped);
    assert!(input_res.lfe_dropped);
}
