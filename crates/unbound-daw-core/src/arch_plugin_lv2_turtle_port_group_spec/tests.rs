use super::{
    Lv2PluginPortManifest, Lv2PortDesignation, Lv2PortDirection, Lv2PortGroupLayout,
    Lv2PortGroupRole, Lv2PortGroupSpec, Lv2PortGroupSpecError, Lv2PortKind, Lv2PortSpec,
    collect_cv_control_audio_summary, collect_ports_by_direction, collect_ports_by_kind,
    collect_symbol_conflicts, is_valid_lv2_symbol, render_lv2_port_turtle,
    validate_lv2_port_manifest,
};

fn build_valid_stereo_manifest() -> Lv2PluginPortManifest {
    Lv2PluginPortManifest {
        plugin_uri: "https://example.org/plugins/stereo-eq".to_string(),
        groups: vec![
            Lv2PortGroupSpec {
                uri: "https://example.org/plugins/stereo-eq#in".to_string(),
                symbol: "in_group".to_string(),
                name: "立体声输入".to_string(),
                role: Lv2PortGroupRole::InputGroup,
                layout: Lv2PortGroupLayout::Stereo,
                sub_group_of: None,
                main_group: true,
            },
            Lv2PortGroupSpec {
                uri: "https://example.org/plugins/stereo-eq#out".to_string(),
                symbol: "out_group".to_string(),
                name: "立体声输出".to_string(),
                role: Lv2PortGroupRole::OutputGroup,
                layout: Lv2PortGroupLayout::Stereo,
                sub_group_of: None,
                main_group: true,
            },
            Lv2PortGroupSpec {
                uri: "https://example.org/plugins/stereo-eq#params".to_string(),
                symbol: "params".to_string(),
                name: "调制参数".to_string(),
                role: Lv2PortGroupRole::ControlGroup,
                layout: Lv2PortGroupLayout::Custom,
                sub_group_of: None,
                main_group: false,
            },
        ],
        ports: vec![
            Lv2PortSpec {
                index: 0,
                symbol: "in_l".to_string(),
                name: "输入左".to_string(),
                direction: Lv2PortDirection::Input,
                kind: Lv2PortKind::Audio,
                group_uri: Some("https://example.org/plugins/stereo-eq#in".to_string()),
                designation: Some(Lv2PortDesignation::Left),
                is_optional: false,
                default_value: None,
                min_value: None,
                max_value: None,
            },
            Lv2PortSpec {
                index: 1,
                symbol: "in_r".to_string(),
                name: "输入右".to_string(),
                direction: Lv2PortDirection::Input,
                kind: Lv2PortKind::Audio,
                group_uri: Some("https://example.org/plugins/stereo-eq#in".to_string()),
                designation: Some(Lv2PortDesignation::Right),
                is_optional: false,
                default_value: None,
                min_value: None,
                max_value: None,
            },
            Lv2PortSpec {
                index: 2,
                symbol: "out_l".to_string(),
                name: "输出左".to_string(),
                direction: Lv2PortDirection::Output,
                kind: Lv2PortKind::Audio,
                group_uri: Some("https://example.org/plugins/stereo-eq#out".to_string()),
                designation: Some(Lv2PortDesignation::Left),
                is_optional: false,
                default_value: None,
                min_value: None,
                max_value: None,
            },
            Lv2PortSpec {
                index: 3,
                symbol: "out_r".to_string(),
                name: "输出右".to_string(),
                direction: Lv2PortDirection::Output,
                kind: Lv2PortKind::Audio,
                group_uri: Some("https://example.org/plugins/stereo-eq#out".to_string()),
                designation: Some(Lv2PortDesignation::Right),
                is_optional: false,
                default_value: None,
                min_value: None,
                max_value: None,
            },
            Lv2PortSpec {
                index: 4,
                symbol: "gain_db".to_string(),
                name: "增益".to_string(),
                direction: Lv2PortDirection::Input,
                kind: Lv2PortKind::Control,
                group_uri: Some("https://example.org/plugins/stereo-eq#params".to_string()),
                designation: None,
                is_optional: false,
                default_value: Some(0.0),
                min_value: Some(-24.0),
                max_value: Some(24.0),
            },
            Lv2PortSpec {
                index: 5,
                symbol: "cv_mod".to_string(),
                name: "CV 调制".to_string(),
                direction: Lv2PortDirection::Input,
                kind: Lv2PortKind::Cv,
                group_uri: Some("https://example.org/plugins/stereo-eq#params".to_string()),
                designation: None,
                is_optional: true,
                default_value: Some(0.0),
                min_value: Some(-1.0),
                max_value: Some(1.0),
            },
            Lv2PortSpec {
                index: 6,
                symbol: "meter_out".to_string(),
                name: "电平输出".to_string(),
                direction: Lv2PortDirection::Output,
                kind: Lv2PortKind::Control,
                group_uri: Some("https://example.org/plugins/stereo-eq#params".to_string()),
                designation: None,
                is_optional: false,
                default_value: Some(0.0),
                min_value: Some(0.0),
                max_value: Some(1.0),
            },
        ],
    }
}

#[test]
fn valid_stereo_manifest_passes_audit_and_counts() {
    let manifest = build_valid_stereo_manifest();
    let report = match validate_lv2_port_manifest(&manifest) {
        Ok(value) => value,
        Err(errs) => {
            assert!(errs.is_empty(), "预期无错误，实际为：{errs:?}");
            return;
        }
    };

    assert_eq!(report.port_count, 7);
    assert_eq!(report.group_count, 3);
    assert_eq!(report.input_audio_count, 2);
    assert_eq!(report.output_audio_count, 2);
    assert_eq!(report.input_control_count, 1);
    assert_eq!(report.output_control_count, 1);
    assert_eq!(report.input_cv_count, 1);
    assert_eq!(report.output_cv_count, 0);
    assert_eq!(report.port_index_by_symbol.get("cv_mod"), Some(&5));
}

#[test]
fn symbol_validation_enforces_lv2_identifier_rules() {
    assert!(is_valid_lv2_symbol("in_l"));
    assert!(is_valid_lv2_symbol("_aux0"));
    assert!(is_valid_lv2_symbol("GainDB"));
    assert!(!is_valid_lv2_symbol(""));
    assert!(!is_valid_lv2_symbol("0_bad"));
    assert!(!is_valid_lv2_symbol("in-left"));
    assert!(!is_valid_lv2_symbol("in left"));
}

#[test]
fn duplicate_port_symbol_is_detected() {
    let mut manifest = build_valid_stereo_manifest();
    manifest.ports[1].symbol = "in_l".to_string();

    let conflicts = collect_symbol_conflicts(&manifest);
    assert_eq!(conflicts.get("in_l"), Some(&vec![0, 1]));

    let errs = validate_lv2_port_manifest(&manifest)
        .err()
        .unwrap_or_default();
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::DuplicatePortSymbol {
            symbol,
            first_index: 0,
            second_index: 1
        } if symbol == "in_l"
    )));
}

#[test]
fn direction_mismatch_against_group_role_is_rejected() {
    let mut manifest = build_valid_stereo_manifest();
    manifest.ports[0].direction = Lv2PortDirection::Output;

    let errs = validate_lv2_port_manifest(&manifest)
        .err()
        .unwrap_or_default();
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::PortDirectionMismatchGroupRole {
            port_symbol,
            direction: Lv2PortDirection::Output,
            role: Lv2PortGroupRole::InputGroup,
            ..
        } if port_symbol == "in_l"
    )));
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::MixedPortDirectionsInGroup { .. }
    )));
}

#[test]
fn cv_port_in_main_audio_group_and_invalid_layout_kind_rejected() {
    let mut manifest = build_valid_stereo_manifest();
    manifest.ports[5].group_uri = Some("https://example.org/plugins/stereo-eq#in".to_string());

    let errs = validate_lv2_port_manifest(&manifest)
        .err()
        .unwrap_or_default();
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::CvPortInMainAudioGroup { port_symbol, .. } if port_symbol == "cv_mod"
    )));
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::GroupLayoutInvalidPortKind {
            port_symbol,
            kind: Lv2PortKind::Cv,
            ..
        } if port_symbol == "cv_mod"
    )));
}

#[test]
fn group_hierarchy_cycle_and_multiple_main_groups_are_rejected() {
    let mut manifest = build_valid_stereo_manifest();
    manifest.groups[0].sub_group_of = Some(manifest.groups[1].uri.clone());
    manifest.groups[1].sub_group_of = Some(manifest.groups[0].uri.clone());
    manifest.groups[1].role = Lv2PortGroupRole::InputGroup;

    let errs = validate_lv2_port_manifest(&manifest)
        .err()
        .unwrap_or_default();
    assert!(
        errs.iter()
            .any(|err| matches!(err, Lv2PortGroupSpecError::GroupHierarchyCycle { .. }))
    );
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::MultipleMainGroups {
            role: Lv2PortGroupRole::InputGroup,
            count: 2
        }
    )));
}

#[test]
fn control_range_and_non_control_range_checks_work() {
    let mut manifest = build_valid_stereo_manifest();
    manifest.ports[0].min_value = Some(0.0);
    manifest.ports[4].default_value = Some(48.0);
    manifest.ports[6].min_value = Some(2.0);
    manifest.ports[6].max_value = Some(1.0);

    let errs = validate_lv2_port_manifest(&manifest)
        .err()
        .unwrap_or_default();
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::ControlRangeOnNonControlPort {
            port_symbol,
            kind: Lv2PortKind::Audio
        } if port_symbol == "in_l"
    )));
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::ControlDefaultOutOfRange { port_symbol, .. } if port_symbol == "gain_db"
    )));
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::InvalidControlRange { port_symbol, .. } if port_symbol == "meter_out"
    )));
}

#[test]
fn stereo_layout_requires_both_left_and_right_designations() {
    let mut manifest = build_valid_stereo_manifest();
    manifest.ports[1].designation = Some(Lv2PortDesignation::Left);

    let errs = validate_lv2_port_manifest(&manifest)
        .err()
        .unwrap_or_default();
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::DuplicateGroupDesignation {
            designation: Lv2PortDesignation::Left,
            ..
        }
    )));
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::MissingRequiredDesignation {
            designation: Lv2PortDesignation::Right,
            ..
        }
    )));
}

#[test]
fn collectors_and_turtle_renderer_produce_expected_output() {
    let manifest = build_valid_stereo_manifest();
    assert_eq!(
        collect_ports_by_direction(&manifest, Lv2PortDirection::Output),
        vec!["out_l", "out_r", "meter_out"]
    );
    assert_eq!(
        collect_ports_by_kind(&manifest, Lv2PortKind::Cv),
        vec!["cv_mod"]
    );
    let summary = collect_cv_control_audio_summary(&manifest);
    assert_eq!(summary.get("输入:音频"), Some(&2));
    assert_eq!(summary.get("输出:音频"), Some(&2));
    assert_eq!(summary.get("输入:控制"), Some(&1));
    assert_eq!(summary.get("输入:CV"), Some(&1));

    let turtle = match render_lv2_port_turtle(&manifest) {
        Ok(text) => text,
        Err(errs) => {
            assert!(errs.is_empty(), "预期渲染成功，实际错误：{errs:?}");
            return;
        }
    };
    assert!(turtle.contains("@prefix lv2:"));
    assert!(turtle.contains("@prefix pg:"));
    assert!(turtle.contains("pg:StereoGroup"));
    assert!(turtle.contains("lv2:CVPort"));
    assert!(turtle.contains("pg:mainInput"));
    assert!(turtle.contains("pg:mainOutput"));
}

#[test]
fn non_contiguous_index_and_empty_name_are_reported() {
    let mut manifest = build_valid_stereo_manifest();
    manifest.ports[6].index = 9;
    manifest.ports[6].name = "  ".to_string();

    let errs = validate_lv2_port_manifest(&manifest)
        .err()
        .unwrap_or_default();
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::NonContiguousPortIndex {
            expected: 6,
            actual: 9
        }
    )));
    assert!(errs.iter().any(|err| matches!(
        err,
        Lv2PortGroupSpecError::EmptyPortName { symbol } if symbol == "meter_out"
    )));
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let err = Lv2PortGroupSpecError::DuplicatePortSymbol {
        symbol: "in_l".to_string(),
        first_index: 0,
        second_index: 1,
    };
    let text = err.to_string();
    assert!(text.contains("端口符号重复"));
    assert!(text.contains("in_l"));
}
