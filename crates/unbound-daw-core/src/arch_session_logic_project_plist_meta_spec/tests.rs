use super::{
    LogicFrameRate, LogicTimeSignature, PlistValidationError, ProjectInfoPlist, ValidationSeverity,
    build_default_plist_meta_spec, compute_beat_duration_ms, compute_samples_per_frame,
    diff_project_info_meta, extract_missing_required_keys, format_time_signature,
    is_valid_time_signature, parse_frame_rate_token, parse_logic_plist_entries,
    standard_required_keys, validate_bundle_path, validate_project_info,
};
use std::collections::BTreeMap;

fn make_sample_entries() -> BTreeMap<String, String> {
    let mut entries = BTreeMap::new();
    entries.insert("SampleRate".to_string(), "48000".to_string());
    entries.insert("TimeSignatureNumerator".to_string(), "4".to_string());
    entries.insert("TimeSignatureDenominator".to_string(), "4".to_string());
    entries.insert("FrameRate".to_string(), "29.97nd".to_string());
    entries.insert("Tempo".to_string(), "120.0".to_string());
    entries.insert("BitDepth".to_string(), "24".to_string());
    entries.insert("BundlePath".to_string(), "Song.logicx".to_string());
    entries.insert("PlistVersion".to_string(), "1.0".to_string());
    entries
}

fn make_valid_info() -> ProjectInfoPlist {
    ProjectInfoPlist {
        bundle_path: "FilmCue.logicx".to_string(),
        plist_version: "1.0".to_string(),
        sample_rate_hz: 48_000,
        time_signature: LogicTimeSignature {
            numerator: 4,
            denominator: 4,
        },
        frame_rate: LogicFrameRate::Fps25,
        tempo_bpm: 120.0,
        bit_depth: 24,
        surround_format: Some("5.1".to_string()),
        required_keys_present: standard_required_keys(),
        extra_keys: BTreeMap::new(),
    }
}

#[test]
fn valid_project_info_passes_default_spec() {
    let info = make_valid_info();
    let spec = build_default_plist_meta_spec();
    let report = validate_project_info(&info, &spec);
    assert!(report.is_valid);
    assert_eq!(report.error_count, 0);
    assert_eq!(report.warning_count, 0);
    assert_eq!(report.normalized_sample_rate_hz, 48_000);
    assert_eq!(report.normalized_frame_rate_label, "25");
    assert!((report.samples_per_frame_approx - 1_920.0).abs() < 1e-6);
    assert!((report.beat_duration_ms - 500.0).abs() < 1e-6);
}

#[test]
fn parse_valid_entries_succeeds() {
    let entries = make_sample_entries();
    let parsed = parse_logic_plist_entries(&entries);
    assert!(parsed.is_ok());
    if let Ok(info) = parsed {
        assert_eq!(info.sample_rate_hz, 48_000);
        assert_eq!(info.time_signature.numerator, 4);
        assert_eq!(info.time_signature.denominator, 4);
        assert_eq!(info.frame_rate, LogicFrameRate::Fps2997NonDrop);
        assert!((info.tempo_bpm - 120.0).abs() < 1e-6);
        assert_eq!(info.bit_depth, 24);
        assert_eq!(info.bundle_path, "Song.logicx");
    }
}

#[test]
fn parse_missing_required_key_returns_chinese_error() {
    let mut entries = make_sample_entries();
    entries.remove("FrameRate");
    let err = parse_logic_plist_entries(&entries);
    assert_eq!(
        err,
        Err(PlistValidationError::MissingRequiredKey(
            "FrameRate".to_string()
        ))
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("缺少必需字段"));
    }
}

#[test]
fn parse_frame_rate_variants() {
    assert_eq!(
        parse_frame_rate_token("23.976fps"),
        Ok(LogicFrameRate::Fps23976)
    );
    assert_eq!(parse_frame_rate_token("24"), Ok(LogicFrameRate::Fps24));
    assert_eq!(parse_frame_rate_token("25.0"), Ok(LogicFrameRate::Fps25));
    assert_eq!(
        parse_frame_rate_token("29.97DF"),
        Ok(LogicFrameRate::Fps2997Drop)
    );
    assert_eq!(
        parse_frame_rate_token("29.97 NDF"),
        Ok(LogicFrameRate::Fps2997NonDrop)
    );
    assert_eq!(parse_frame_rate_token("30d"), Ok(LogicFrameRate::Fps30Drop));
    assert_eq!(
        parse_frame_rate_token("59.94_df"),
        Ok(LogicFrameRate::Fps5994Drop)
    );
    assert!(parse_frame_rate_token("120").is_err());
}

#[test]
fn time_signature_validation_and_format() {
    assert!(is_valid_time_signature(4, 4));
    assert!(is_valid_time_signature(7, 8));
    assert!(is_valid_time_signature(64, 64));
    assert!(!is_valid_time_signature(0, 4));
    assert!(!is_valid_time_signature(65, 4));
    assert!(!is_valid_time_signature(4, 3));
    assert!(!is_valid_time_signature(4, 128));
    let ts = LogicTimeSignature {
        numerator: 6,
        denominator: 8,
    };
    assert_eq!(format_time_signature(&ts), "6/8");
}

#[test]
fn bundle_path_checks() {
    assert!(validate_bundle_path("Mix.logicx").is_ok());
    assert!(validate_bundle_path("Mix.LOGICX").is_ok());
    assert_eq!(
        validate_bundle_path(""),
        Err(PlistValidationError::EmptyBundlePath)
    );
    assert!(matches!(
        validate_bundle_path("../Mix.logicx"),
        Err(PlistValidationError::UnsafeBundlePath(_))
    ));
    assert!(matches!(
        validate_bundle_path("Mix.als"),
        Err(PlistValidationError::InvalidBundleExtension(_))
    ));
}

#[test]
fn disallow_pull_down_and_flag_extra_keys() {
    let mut info = make_valid_info();
    info.frame_rate = LogicFrameRate::Fps2997Drop;
    info.extra_keys
        .insert("CustomTag".to_string(), "demo".to_string());
    let mut spec = build_default_plist_meta_spec();
    spec.allow_pull_down_frame_rates = false;
    let report = validate_project_info(&info, &spec);
    assert!(!report.is_valid);
    assert_eq!(report.error_count, 1);
    assert_eq!(report.warning_count, 1);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.severity == ValidationSeverity::Error && f.field == "FrameRate")
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.severity == ValidationSeverity::Warning && f.field == "CustomTag")
    );
}

#[test]
fn samples_per_frame_and_beat_duration_math() {
    let spf = compute_samples_per_frame(48_000, LogicFrameRate::Fps24);
    assert!(spf.is_ok());
    if let Ok(val) = spf {
        assert!((val - 2_000.0).abs() < 1e-6);
    }
    let spf_pd = compute_samples_per_frame(48_000, LogicFrameRate::Fps23976);
    assert!(spf_pd.is_ok());
    if let Ok(val) = spf_pd {
        assert!((val - 2_002.0).abs() < 1e-6);
    }
    assert!(compute_samples_per_frame(0, LogicFrameRate::Fps24).is_err());

    let beat = compute_beat_duration_ms(120.0, 8);
    assert!(beat.is_ok());
    if let Ok(val) = beat {
        assert!((val - 250.0).abs() < 1e-6);
    }
    assert!(compute_beat_duration_ms(f64::NAN, 4).is_err());
    assert!(compute_beat_duration_ms(120.0, 5).is_err());
}

#[test]
fn missing_keys_and_meta_diff() {
    let mut present = standard_required_keys();
    present.remove("Tempo");
    let missing = extract_missing_required_keys(&present);
    assert_eq!(missing.len(), 1);
    assert!(missing.contains("Tempo"));

    let expected = make_valid_info();
    let mut actual = expected.clone();
    actual.sample_rate_hz = 96_000;
    actual.frame_rate = LogicFrameRate::Fps30;
    let diffs = diff_project_info_meta(&expected, &actual);
    assert_eq!(diffs.len(), 2);
    assert_eq!(
        diffs.get("SampleRate"),
        Some(&("48000".to_string(), "96000".to_string()))
    );
    assert_eq!(
        diffs.get("FrameRate"),
        Some(&("25".to_string(), "30".to_string()))
    );
}
