use super::{
    CollisionStrategy, ExportDate, NamingTemplate, NamingTokenKind, SanitizePolicy, StemMetadata,
    StemNamingError, TemplateSegment, parse_template, render_stem_name, resolve_extension,
    resolve_stem_batch, sanitize_stem_component,
};

fn sample_date() -> ExportDate {
    ExportDate::new(2027, 1, 2).ok().unwrap_or(ExportDate {
        year: 2027,
        month: 1,
        day: 2,
    })
}

fn sample_meta(track_name: &str, bpm: f64, index: u32, ext: &str) -> StemMetadata {
    StemMetadata {
        track_name: track_name.to_string(),
        date: sample_date(),
        bpm,
        index,
        extension: ext.to_string(),
    }
}

#[test]
fn parse_template_supports_english_and_chinese_aliases() {
    let tpl = parse_template("{序号:03}_{轨名}_{bpm:1}_{date:YYYY-MM-DD}");
    assert!(tpl.is_ok());
    let Ok(tpl) = tpl else {
        return;
    };
    let used = tpl.used_kinds();
    assert_eq!(used.len(), 4);
    assert!(tpl.has_token(NamingTokenKind::Index));
    assert!(tpl.has_token(NamingTokenKind::TrackName));
    assert!(tpl.has_token(NamingTokenKind::Bpm));
    assert!(tpl.has_token(NamingTokenKind::Date));
    assert_eq!(tpl.tokens().len(), 4);
    assert_eq!(
        tpl.segments().first(),
        Some(&TemplateSegment::Token(super::TokenSpec {
            kind: NamingTokenKind::Index,
            format_arg: Some("03".to_string()),
        }))
    );
}

#[test]
fn parse_template_supports_escaped_braces() {
    let tpl = parse_template("{{mix}}_{track}_{{final}}");
    assert!(tpl.is_ok());
    let Ok(tpl) = tpl else {
        return;
    };
    let meta = sample_meta("Lead", 120.0, 1, "wav");
    let rendered = render_stem_name(&tpl, &meta, &SanitizePolicy::default());
    assert_eq!(
        rendered,
        Ok((
            "{mix}_Lead_{final}".to_string(),
            "{mix}_Lead_{final}".to_string(),
            false
        ))
    );
}

#[test]
fn parse_template_rejects_malformed_inputs() {
    assert_eq!(parse_template("   "), Err(StemNamingError::EmptyTemplate));
    assert_eq!(
        parse_template("{track"),
        Err(StemNamingError::UnclosedToken { position: 0 })
    );
    assert_eq!(
        parse_template("track}"),
        Err(StemNamingError::UnmatchedClosingBrace { position: 5 })
    );
    assert_eq!(
        parse_template("{{bad}"),
        Err(StemNamingError::UnmatchedClosingBrace { position: 5 })
    );
    assert_eq!(
        parse_template("{track{bpm}}"),
        Err(StemNamingError::NestedOpeningBrace { position: 6 })
    );
    assert_eq!(
        parse_template("{   }"),
        Err(StemNamingError::EmptyToken { position: 0 })
    );
    assert_eq!(
        parse_template("{artist}"),
        Err(StemNamingError::UnknownToken {
            name: "artist".to_string(),
            position: 0
        })
    );
    assert!(matches!(
        parse_template("{track:10}"),
        Err(StemNamingError::InvalidTokenFormat { .. })
    ));
    assert!(matches!(
        parse_template("{bpm:3}"),
        Err(StemNamingError::InvalidTokenFormat { .. })
    ));
    assert!(matches!(
        parse_template("{index:0}"),
        Err(StemNamingError::InvalidTokenFormat { .. })
    ));
    assert!(matches!(
        parse_template("{date:MM/DD/YYYY}"),
        Err(StemNamingError::InvalidTokenFormat { .. })
    ));
}

#[test]
fn export_date_validates_leap_year_and_formats() {
    assert!(ExportDate::new(2024, 2, 29).is_ok());
    assert!(ExportDate::new(2026, 2, 29).is_err());
    assert!(ExportDate::new(2000, 2, 29).is_ok());
    assert!(ExportDate::new(1900, 2, 29).is_err());
    let d = sample_date();
    assert_eq!(d.format(None), Ok("20270102".to_string()));
    assert_eq!(d.format(Some("YYYY-MM-DD")), Ok("2027-01-02".to_string()));
    assert_eq!(d.format(Some("YYYY_MM_DD")), Ok("2027_01_02".to_string()));
}

#[test]
fn sanitize_replaces_illegal_chars_and_escapes_reserved_names() {
    let policy = SanitizePolicy::default();
    let res = sanitize_stem_component("  Drum/Kit:*?\"<>|  .", &policy);
    assert_eq!(res, Ok(("Drum_Kit_".to_string(), true)));

    let reserved = sanitize_stem_component("CON.master", &policy);
    assert_eq!(reserved, Ok(("_CON.master".to_string(), true)));

    let reserved_lower = sanitize_stem_component("nul", &policy);
    assert_eq!(reserved_lower, Ok(("_nul".to_string(), true)));
}

#[test]
fn sanitize_truncates_utf8_safely_within_byte_limit() {
    let policy = SanitizePolicy {
        max_stem_bytes: 10,
        ..SanitizePolicy::default()
    };
    let res = sanitize_stem_component("主唱人声干轨导出", &policy);
    assert!(res.is_ok());
    let Ok((sanitized, modified)) = res else {
        return;
    };
    assert!(modified);
    assert!(sanitized.len() <= 10);
    assert_eq!(sanitized, "主唱人");
}

#[test]
fn sanitize_rejects_empty_and_invalid_policy() {
    let policy = SanitizePolicy::default();
    assert_eq!(
        sanitize_stem_component("   ...  ", &policy),
        Err(StemNamingError::EmptyResolvedStem)
    );
    let bad_policy = SanitizePolicy {
        replacement_char: '/',
        ..SanitizePolicy::default()
    };
    assert!(matches!(
        sanitize_stem_component("Kick", &bad_policy),
        Err(StemNamingError::InvalidPolicy { .. })
    ));
}

#[test]
fn render_stem_name_handles_bpm_decimals_and_chinese_error() {
    let tpl = NamingTemplate::parse("{index:02}_{track}_{bpm:1}_{date}");
    assert!(tpl.is_ok());
    let Ok(tpl) = tpl else {
        return;
    };
    let meta = sample_meta("Bass/Sub", 128.5, 3, ".WAV");
    let rendered = render_stem_name(&tpl, &meta, &SanitizePolicy::default());
    assert_eq!(
        rendered,
        Ok((
            "03_Bass/Sub_128.5bpm_20270102".to_string(),
            "03_Bass_Sub_128.5bpm_20270102".to_string(),
            true
        ))
    );

    let bad_meta = sample_meta("Bass", -10.0, 1, "wav");
    let err = render_stem_name(&tpl, &bad_meta, &SanitizePolicy::default());
    assert!(matches!(err, Err(StemNamingError::InvalidBpm { .. })));
    if let Err(e) = err {
        assert!(e.to_string().contains("BPM"));
    }
}

#[test]
fn resolve_extension_normalizes_and_validates() {
    assert_eq!(resolve_extension(".FLAC"), Ok("flac".to_string()));
    assert_eq!(resolve_extension("  wav "), Ok("wav".to_string()));
    assert!(matches!(
        resolve_extension("."),
        Err(StemNamingError::InvalidExtension { .. })
    ));
    assert!(matches!(
        resolve_extension("tar.gz"),
        Err(StemNamingError::InvalidExtension { .. })
    ));
    assert!(matches!(
        resolve_extension("wa/v"),
        Err(StemNamingError::InvalidExtension { .. })
    ));
}

#[test]
fn batch_deduplicates_case_insensitive_collisions_with_counter() {
    let tpl = NamingTemplate::parse("{track}");
    assert!(tpl.is_ok());
    let Ok(tpl) = tpl else {
        return;
    };
    let items = vec![
        sample_meta("Guitar", 120.0, 1, "wav"),
        sample_meta("guitar", 120.0, 2, "WAV"),
        sample_meta("Guitar_01", 120.0, 3, "wav"),
        sample_meta("Guitar", 120.0, 4, "wav"),
    ];
    let report = resolve_stem_batch(
        &tpl,
        &items,
        &SanitizePolicy::default(),
        CollisionStrategy::AppendCounter,
    );
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    let names: Vec<&str> = report
        .entries
        .iter()
        .map(|entry| entry.final_filename.as_str())
        .collect();
    assert_eq!(
        names,
        vec![
            "Guitar.wav",
            "guitar_01.wav",
            "Guitar_01_01.wav",
            "Guitar_02.wav"
        ]
    );
    assert_eq!(report.deduplicated_count, 3);
    assert_eq!(report.collision_groups.get("guitar.wav"), Some(&3));
}

#[test]
fn batch_supports_track_index_and_fail_on_conflict_strategies() {
    let tpl = NamingTemplate::parse("{track}");
    assert!(tpl.is_ok());
    let Ok(tpl) = tpl else {
        return;
    };
    let items = vec![
        sample_meta("Synth", 124.0, 1, "wav"),
        sample_meta("Synth", 124.0, 7, "wav"),
        sample_meta("Synth", 124.0, 7, "wav"),
    ];
    let report = resolve_stem_batch(
        &tpl,
        &items,
        &SanitizePolicy::default(),
        CollisionStrategy::AppendTrackIndex,
    );
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    let names: Vec<&str> = report
        .entries
        .iter()
        .map(|entry| entry.final_filename.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["Synth.wav", "Synth_idx07.wav", "Synth_idx07_01.wav"]
    );

    let fail_res = resolve_stem_batch(
        &tpl,
        &items,
        &SanitizePolicy::default(),
        CollisionStrategy::FailOnConflict,
    );
    assert_eq!(
        fail_res,
        Err(StemNamingError::FilenameCollision {
            filename: "Synth.wav".to_string()
        })
    );
}
