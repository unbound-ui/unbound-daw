use std::collections::{BTreeMap, BTreeSet};

use super::{
    CaseSensitivity, CollisionStrategy, CounterConfig, NamingTemplate, OsTarget,
    SanitizationPolicy, StemExportRequest, StemNamingError, StemNamingPolicy, TokenCategory,
    TokenDefinition, TokenRegistry,
};

fn make_values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for (k, v) in pairs {
        map.insert(String::from(*k), String::from(*v));
    }
    map
}

#[test]
fn parse_valid_template_and_escaped_braces() {
    let tpl = NamingTemplate::parse("{{mix}}_{project}_{stem}_{bpm}_{{v1}}").ok();
    assert!(tpl.is_some());
    if let Some(t) = tpl {
        let refs = t.referenced_tokens();
        assert_eq!(refs.len(), 3);
        assert!(refs.contains("project"));
        assert!(refs.contains("stem"));
        assert!(refs.contains("bpm"));
        let registry = TokenRegistry::default_daw_registry();
        let vals = make_values(&[("project", "Dawn"), ("stem", "Drums"), ("bpm", "124")]);
        let rendered = t.render(&registry, &vals).ok();
        assert_eq!(rendered.as_deref(), Some("{mix}_Dawn_Drums_124_{v1}"));
    }
}

#[test]
fn parse_rejects_malformed_templates() {
    assert!(matches!(
        NamingTemplate::parse("   "),
        Err(StemNamingError::EmptyTemplate)
    ));
    assert!(matches!(
        NamingTemplate::parse("{project}_{stem"),
        Err(StemNamingError::UnclosedToken { .. })
    ));
    assert!(matches!(
        NamingTemplate::parse("{project}}"),
        Err(StemNamingError::UnexpectedCloseBrace { .. })
    ));
    assert!(matches!(
        NamingTemplate::parse("{ }"),
        Err(StemNamingError::EmptyTokenName { .. })
    ));
    assert!(matches!(
        NamingTemplate::parse("{bad/name}"),
        Err(StemNamingError::InvalidTokenName { .. })
    ));
}

#[test]
fn registry_rejects_duplicates_and_unknown_tokens() {
    let mut registry = TokenRegistry::default_daw_registry();
    let custom =
        TokenDefinition::new("take_id", TokenCategory::Custom, true, None, "录音轨次编号").ok();
    assert!(custom.is_some());
    if let Some(def) = custom {
        assert!(registry.register(def.clone()).is_ok());
        assert!(matches!(
            registry.register(def),
            Err(StemNamingError::DuplicateTokenDefinition { .. })
        ));
    }

    let tpl = NamingTemplate::parse("{project}_{unknown_tok}").ok();
    assert!(tpl.is_some());
    if let Some(t) = tpl {
        assert!(matches!(
            t.validate(&registry),
            Err(StemNamingError::UnknownToken { .. })
        ));
    }
}

#[test]
fn sanitization_handles_forbidden_chars_and_windows_reserved() {
    let policy = SanitizationPolicy::default();
    assert_eq!(
        policy.sanitize_base_name("Lead: Guitar / Left *?. "),
        "Lead_ Guitar _ Left"
    );
    assert_eq!(policy.sanitize_base_name("CON"), "_CON");
    assert_eq!(policy.sanitize_base_name("aux.mix"), "_aux.mix");

    let posix_policy = SanitizationPolicy {
        target_os: OsTarget::Posix,
        avoid_windows_reserved: false,
        ..SanitizationPolicy::default()
    };
    assert_eq!(posix_policy.sanitize_base_name("CON"), "CON");
    assert_eq!(posix_policy.sanitize_base_name("a/b:c"), "a_b:c");
}

#[test]
fn batch_disambiguates_duplicate_stems_deterministically() {
    let tpl = NamingTemplate::parse("{project}_{stem}").ok();
    assert!(tpl.is_some());
    let Some(t) = tpl else { return };
    let policy = StemNamingPolicy::new(t).ok();
    assert!(policy.is_some());
    let Some(p) = policy else { return };

    let requests = vec![
        StemExportRequest::new(
            "s1",
            make_values(&[("project", "Song"), ("stem", "Guitar")]),
            "wav",
        ),
        StemExportRequest::new(
            "s2",
            make_values(&[("project", "Song"), ("stem", "guitar")]),
            ".WAV",
        ),
        StemExportRequest::new(
            "s3",
            make_values(&[("project", "Song"), ("stem", "Guitar")]),
            "wav",
        ),
    ];

    let plan = p.resolve_batch(&requests).ok();
    assert!(plan.is_some());
    let Some(result) = plan else { return };
    assert_eq!(result.len(), 3);
    assert_eq!(result.collision_count(), 2);
    assert_eq!(result.exports[0].final_filename, "Song_Guitar.wav");
    assert_eq!(result.exports[1].final_filename, "Song_guitar_01.wav");
    assert_eq!(result.exports[2].final_filename, "Song_Guitar_02.wav");
    assert_eq!(result.used_canonical_names.len(), 3);
}

#[test]
fn batch_skips_preexisting_numbered_names() {
    let tpl = NamingTemplate::parse("{stem}").ok();
    assert!(tpl.is_some());
    let Some(t) = tpl else { return };
    let policy = StemNamingPolicy::new(t).ok();
    assert!(policy.is_some());
    let Some(p) = policy else { return };

    let requests = vec![
        StemExportRequest::new("s1", make_values(&[("stem", "Drums_01")]), "wav"),
        StemExportRequest::new("s2", make_values(&[("stem", "Drums")]), "wav"),
        StemExportRequest::new("s3", make_values(&[("stem", "Drums")]), "wav"),
    ];

    let plan = p.resolve_batch(&requests).ok();
    assert!(plan.is_some());
    let Some(result) = plan else { return };
    assert_eq!(result.exports[0].final_filename, "Drums_01.wav");
    assert_eq!(result.exports[1].final_filename, "Drums.wav");
    assert_eq!(result.exports[2].final_filename, "Drums_02.wav");
}

#[test]
fn batch_supports_number_first_and_parentheses_and_prefix() {
    let tpl = NamingTemplate::parse("{stem}").ok();
    assert!(tpl.is_some());
    let Some(t) = tpl else { return };
    let policy = StemNamingPolicy::new(t).ok();
    assert!(policy.is_some());
    let Some(mut p) = policy else { return };
    p.counter = CounterConfig {
        start_index: 1,
        step: 1,
        pad_width: 3,
        separator: String::from("-"),
        always_number_all: false,
        number_first_collision: true,
    };
    p.strategy = CollisionStrategy::AppendIndexPrefix;

    let requests = vec![
        StemExportRequest::new("s1", make_values(&[("stem", "Vocal")]), "flac"),
        StemExportRequest::new("s2", make_values(&[("stem", "Vocal")]), "flac"),
        StemExportRequest::new("s3", make_values(&[("stem", "Bass")]), "flac"),
    ];

    let plan = p.resolve_batch(&requests).ok();
    assert!(plan.is_some());
    let Some(result) = plan else { return };
    assert_eq!(result.exports[0].final_filename, "001-Vocal.flac");
    assert_eq!(result.exports[1].final_filename, "002-Vocal.flac");
    assert_eq!(result.exports[2].final_filename, "Bass.flac");

    p.strategy = CollisionStrategy::AppendNumberInParens;
    p.counter.number_first_collision = false;
    p.counter.start_index = 2;
    let plan_parens = p.resolve_batch(&requests).ok();
    assert!(plan_parens.is_some());
    let Some(res_parens) = plan_parens else {
        return;
    };
    assert_eq!(res_parens.exports[0].final_filename, "Vocal.flac");
    assert_eq!(res_parens.exports[1].final_filename, "Vocal (2).flac");
}

#[test]
fn case_sensitive_mode_keeps_distinct_casing() {
    let tpl = NamingTemplate::parse("{stem}").ok();
    assert!(tpl.is_some());
    let Some(t) = tpl else { return };
    let policy = StemNamingPolicy::new(t).ok();
    assert!(policy.is_some());
    let Some(mut p) = policy else { return };
    p.case_sensitivity = CaseSensitivity::Sensitive;

    let requests = vec![
        StemExportRequest::new("s1", make_values(&[("stem", "Synth")]), "wav"),
        StemExportRequest::new("s2", make_values(&[("stem", "synth")]), "wav"),
    ];

    let plan = p.resolve_batch(&requests).ok();
    assert!(plan.is_some());
    let Some(result) = plan else { return };
    assert!(!result.has_collisions());
    assert_eq!(result.exports[0].final_filename, "Synth.wav");
    assert_eq!(result.exports[1].final_filename, "synth.wav");
}

#[test]
fn fail_on_collision_rejects_duplicate_batch() {
    let tpl = NamingTemplate::parse("{stem}").ok();
    assert!(tpl.is_some());
    let Some(t) = tpl else { return };
    let policy = StemNamingPolicy::new(t).ok();
    assert!(policy.is_some());
    let Some(mut p) = policy else { return };
    p.strategy = CollisionStrategy::FailOnCollision;

    let requests = vec![
        StemExportRequest::new("s1", make_values(&[("stem", "Kick")]), "wav"),
        StemExportRequest::new("s2", make_values(&[("stem", "Kick")]), "wav"),
    ];

    assert!(matches!(
        p.resolve_batch(&requests),
        Err(StemNamingError::CollisionRejected { .. })
    ));
}

#[test]
fn truncation_respects_unicode_and_max_length_budget() {
    let tpl = NamingTemplate::parse("{stem}").ok();
    assert!(tpl.is_some());
    let Some(t) = tpl else { return };
    let policy = StemNamingPolicy::new(t).ok();
    assert!(policy.is_some());
    let Some(mut p) = policy else { return };
    p.sanitization.max_filename_chars = 14;

    let requests = vec![
        StemExportRequest::new(
            "s1",
            make_values(&[("stem", "人声主唱和声叠加轨道最终混音版")]),
            "wav",
        ),
        StemExportRequest::new(
            "s2",
            make_values(&[("stem", "人声主唱和声叠加轨道最终混音版")]),
            "wav",
        ),
    ];

    let plan = p.resolve_batch(&requests).ok();
    assert!(plan.is_some());
    let Some(result) = plan else { return };
    assert!(result.exports[0].was_truncated);
    assert!(result.exports[1].was_truncated);
    assert!(result.exports[0].final_filename.chars().count() <= 14);
    assert!(result.exports[1].final_filename.chars().count() <= 14);
    assert_ne!(
        result.exports[0].final_filename,
        result.exports[1].final_filename
    );
}

#[test]
fn resolve_single_avoids_existing_canonical_names() {
    let tpl = NamingTemplate::parse("{stem}").ok();
    assert!(tpl.is_some());
    let Some(t) = tpl else { return };
    let policy = StemNamingPolicy::new(t).ok();
    assert!(policy.is_some());
    let Some(p) = policy else { return };

    let mut existing = BTreeSet::new();
    existing.insert(String::from("piano.wav"));
    existing.insert(String::from("piano_01.wav"));

    let req = StemExportRequest::new("s1", make_values(&[("stem", "Piano")]), "wav");
    let resolved = p.resolve_single(&req, &existing).ok();
    assert!(resolved.is_some());
    let Some(item) = resolved else { return };
    assert_eq!(item.final_filename, "Piano_02.wav");
    assert!(item.was_disambiguated);
    assert_eq!(item.assigned_counter, Some(2));
}

#[test]
fn chinese_error_messages_and_config_validation() {
    let err = StemNamingError::EmptyBatch;
    assert!(err.to_string().contains("批次不能为空"));

    let bad_counter = CounterConfig {
        start_index: 0,
        ..CounterConfig::default()
    };
    assert!(matches!(
        bad_counter.validate(),
        Err(StemNamingError::InvalidCounterConfig)
    ));

    let bad_sep = CounterConfig {
        separator: String::from("/"),
        ..CounterConfig::default()
    };
    assert!(matches!(
        bad_sep.validate(),
        Err(StemNamingError::InvalidSeparator { .. })
    ));

    let bad_len = SanitizationPolicy {
        max_filename_chars: 4,
        ..SanitizationPolicy::default()
    };
    assert!(matches!(
        bad_len.validate(),
        Err(StemNamingError::InvalidMaxLength { .. })
    ));
}
