use super::*;

fn sample_valid_header() -> ArdourXmlSessionHeader {
    let version = match ArdourSessionVersion::parse("7002") {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "解析示例版本失败：{err}");
            ArdourSessionVersion {
                major: 7,
                minor: 2,
                patch: None,
                raw: "7002".to_string(),
            }
        }
    };

    let mut snap_routes = BTreeSet::new();
    snap_routes.insert(10);
    snap_routes.insert(20);

    ArdourXmlSessionHeader {
        root_element: "Session".to_string(),
        version,
        session_name: "EveningMix".to_string(),
        sample_rate: 48_000,
        timecode_format: "timecode_25".to_string(),
        id_counter: 128,
        routes: vec![
            ArdourRouteNode {
                id: 10,
                name: "Master".to_string(),
                kind: RouteKind::MasterBus,
                active: true,
                channels_in: 2,
                channels_out: 2,
            },
            ArdourRouteNode {
                id: 20,
                name: "Vocal".to_string(),
                kind: RouteKind::AudioTrack,
                active: true,
                channels_in: 1,
                channels_out: 2,
            },
        ],
        snapshots: vec![ArdourSnapshotRecord {
            name: "EveningMix".to_string(),
            kind: SnapshotKind::Primary,
            xml_version: 7002,
            sample_rate: 48_000,
            modified_epoch_sec: 1_798_900_000,
            route_ids: snap_routes,
        }],
    }
}

#[test]
fn valid_session_passes_strict_validation() {
    let header = sample_valid_header();
    let policy = ArdourValidationPolicy::default();
    let result = validate_ardour_session_strict(&header, &policy);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert!(report.valid);
        assert_eq!(report.error_count, 0);
        assert_eq!(report.warning_count, 0);
        assert_eq!(report.version_family, ArdourVersionFamily::Ardour7);
        assert_eq!(report.route_count, 2);
        assert_eq!(report.snapshot_count, 1);
        assert_eq!(report.unique_route_ids.len(), 2);
        let summary = summarize_report_zh(&report);
        assert!(summary.contains("校验通过"));
        assert!(summary.contains("Ardour 7"));
    }
}

#[test]
fn parses_numeric_and_semver_versions() {
    let numeric = ArdourSessionVersion::parse("8001");
    assert!(numeric.is_ok());
    if let Ok(v) = numeric {
        assert_eq!(v.major, 8);
        assert_eq!(v.minor, 1);
        assert_eq!(v.family(), ArdourVersionFamily::Ardour8);
        assert_eq!(v.numeric_code(), 8001);
    }

    let semver = ArdourSessionVersion::parse("9.2.4");
    assert!(semver.is_ok());
    if let Ok(v) = semver {
        assert_eq!(v.major, 9);
        assert_eq!(v.minor, 2);
        assert_eq!(v.patch, Some(4));
        assert_eq!(v.family(), ArdourVersionFamily::Ardour9);
    }

    assert!(ArdourSessionVersion::parse("").is_err());
    assert!(ArdourSessionVersion::parse("500").is_err());
    assert!(ArdourSessionVersion::parse("a.b").is_err());
}

#[test]
fn rejects_unsupported_root_and_version() {
    let mut header = sample_valid_header();
    header.root_element = "Project".to_string();
    header.version = ArdourSessionVersion {
        major: 5,
        minor: 12,
        patch: None,
        raw: "5012".to_string(),
    };
    let report = validate_ardour_session(&header, &ArdourValidationPolicy::default());
    assert!(!report.valid);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::InvalidRootElement)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::UnsupportedVersion)
    );
}

#[test]
fn detects_duplicate_route_ids_and_zero_id() {
    let mut header = sample_valid_header();
    header.routes.push(ArdourRouteNode {
        id: 20,
        name: "Guitar".to_string(),
        kind: RouteKind::AudioTrack,
        active: true,
        channels_in: 1,
        channels_out: 2,
    });
    header.routes.push(ArdourRouteNode {
        id: 0,
        name: "Broken".to_string(),
        kind: RouteKind::AudioBus,
        active: false,
        channels_in: 2,
        channels_out: 2,
    });

    let report = validate_ardour_session(&header, &ArdourValidationPolicy::default());
    assert!(!report.valid);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::DuplicateRouteId)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::InvalidRouteId)
    );
}

#[test]
fn validates_ascending_route_policy_and_id_counter() {
    let mut header = sample_valid_header();
    header.routes.swap(0, 1);
    header.id_counter = 15;
    let policy = ArdourValidationPolicy {
        route_order_policy: RouteOrderPolicy::AscendingStrict,
        ..ArdourValidationPolicy::default()
    };
    let report = validate_ardour_session(&header, &policy);
    assert!(!report.valid);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::RouteIdNotAscending)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::IdCounterBehindMaxRouteId)
    );
}

#[test]
fn validates_master_bus_cardinality() {
    let mut no_master = sample_valid_header();
    no_master.routes.retain(|r| r.kind != RouteKind::MasterBus);
    let r1 = validate_ardour_session(&no_master, &ArdourValidationPolicy::default());
    assert!(
        r1.findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::MissingMasterBus)
    );

    let mut two_masters = sample_valid_header();
    two_masters.routes.push(ArdourRouteNode {
        id: 30,
        name: "Master2".to_string(),
        kind: RouteKind::MasterBus,
        active: true,
        channels_in: 2,
        channels_out: 2,
    });
    let r2 = validate_ardour_session(&two_masters, &ArdourValidationPolicy::default());
    assert!(
        r2.findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::MultipleMasterBuses)
    );
}

#[test]
fn validates_sample_rate_and_timecode_rules() {
    let mut header = sample_valid_header();
    header.sample_rate = 44_100;
    header.snapshots[0].sample_rate = 44_100;
    header.timecode_format = "timecode_2997drop".to_string();
    let report = validate_ardour_session(&header, &ArdourValidationPolicy::default());
    assert!(report.valid);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::IncompatibleDropFrameRate)
    );

    header.sample_rate = 32_000;
    header.snapshots[0].sample_rate = 32_000;
    header.timecode_format = "timecode_99".to_string();
    let policy = ArdourValidationPolicy {
        allow_uncommon_sample_rate: false,
        ..ArdourValidationPolicy::default()
    };
    let report2 = validate_ardour_session(&header, &policy);
    assert!(!report2.valid);
    assert!(
        report2
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::UncommonSampleRate)
    );
    assert!(
        report2
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::InvalidTimecodeFormat)
    );
}

#[test]
fn validates_snapshots_consistency_and_names() {
    let mut header = sample_valid_header();
    header.snapshots[0].kind = SnapshotKind::NamedBackup;
    header.snapshots[0].xml_version = 6000;
    header.snapshots[0].sample_rate = 44_100;
    header.snapshots.push(ArdourSnapshotRecord {
        name: "EveningMix".to_string(),
        kind: SnapshotKind::AutoSave,
        xml_version: 7002,
        sample_rate: 48_000,
        modified_epoch_sec: 1_798_900_100,
        route_ids: BTreeSet::new(),
    });
    header.snapshots.push(ArdourSnapshotRecord {
        name: "../escape".to_string(),
        kind: SnapshotKind::Pending,
        xml_version: 7002,
        sample_rate: 48_000,
        modified_epoch_sec: 1_798_900_200,
        route_ids: BTreeSet::new(),
    });

    let report = validate_ardour_session(&header, &ArdourValidationPolicy::default());
    assert!(!report.valid);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::MissingPrimarySnapshot)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::DuplicateSnapshotName)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::SnapshotVersionMismatch)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::SnapshotSampleRateMismatch)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == ArdourRuleCode::InvalidSnapshotName)
    );
}

#[test]
fn parses_root_xml_opening_tag_attributes() {
    let xml = r#"<Session version="7002" name="LiveTake" sample-rate="48000" id-counter="256">"#;
    let parsed = parse_root_attributes(xml);
    assert!(parsed.is_ok());
    if let Ok((tag, attrs)) = parsed {
        assert_eq!(tag, "Session");
        assert_eq!(attrs.get("version").map(String::as_str), Some("7002"));
        assert_eq!(attrs.get("name").map(String::as_str), Some("LiveTake"));
        assert_eq!(attrs.get("sample-rate").map(String::as_str), Some("48000"));
        assert_eq!(attrs.get("id-counter").map(String::as_str), Some("256"));
    }

    assert!(parse_root_attributes("Session version='7002'>").is_err());
    assert!(parse_root_attributes("<Session version=7002>").is_err());
    assert!(parse_root_attributes("<Session version=\"7002>").is_err());
}
