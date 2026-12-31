use super::{
    AbiChangeLevel, CompatDecision, CompatError, MigrationAction, MigrationDirection,
    ParamIdMappingRule, ParamMigrationPlan, ParamSpec, PluginCompatEntry, PluginCompatMatrix,
    PluginParamSchema, SemVer, VersionRange, classify_abi_change, classify_abi_level,
    migrate_param_values, plan_downgrade_migration,
};
use std::collections::BTreeMap;

fn make_spec(
    param_id: u32,
    key: &str,
    default_value: f32,
    min_value: f32,
    max_value: f32,
) -> ParamSpec {
    ParamSpec {
        param_id,
        stable_key: String::from(key),
        default_value,
        min_value,
        max_value,
        deprecated: false,
    }
}

#[test]
fn semver_parse_and_ordering() -> Result<(), CompatError> {
    let v1 = SemVer::parse("1.2.3")?;
    let v1_pre_a = SemVer::parse("v1.2.3-alpha.1")?;
    let v1_pre_b = SemVer::parse("1.2.3-alpha.2+build.99")?;
    let v1_pre_10 = SemVer::parse("1.2.3-alpha.10")?;
    assert!(v1_pre_a < v1_pre_b);
    assert!(v1_pre_b < v1_pre_10);
    assert!(v1_pre_10 < v1);
    assert_eq!(v1.to_string(), "1.2.3");
    assert_eq!(v1_pre_a.to_string(), "1.2.3-alpha.1");
    assert!(SemVer::parse("01.2.3").is_err());
    assert!(SemVer::parse("1.2").is_err());
    assert!(SemVer::parse("1.2.3.4").is_err());
    Ok(())
}

#[test]
fn version_range_matching_caret_tilde_or() -> Result<(), CompatError> {
    let caret = VersionRange::parse("^1.2.3")?;
    assert!(caret.matches(&SemVer::parse("1.2.3")?));
    assert!(caret.matches(&SemVer::parse("1.9.0")?));
    assert!(!caret.matches(&SemVer::parse("2.0.0")?));
    assert!(!caret.matches(&SemVer::parse("1.2.2")?));

    let caret_zero = VersionRange::parse("^0.2.3")?;
    assert!(caret_zero.matches(&SemVer::parse("0.2.5")?));
    assert!(!caret_zero.matches(&SemVer::parse("0.3.0")?));

    let tilde = VersionRange::parse("~1.4.2")?;
    assert!(tilde.matches(&SemVer::parse("1.4.9")?));
    assert!(!tilde.matches(&SemVer::parse("1.5.0")?));

    let combined = VersionRange::parse(">=1.0.0 <1.5.0 || =2.0.0")?;
    assert!(combined.matches(&SemVer::parse("1.3.0")?));
    assert!(!combined.matches(&SemVer::parse("1.8.0")?));
    assert!(combined.matches(&SemVer::parse("2.0.0")?));

    let wild = VersionRange::parse("*")?;
    assert!(wild.matches(&SemVer::parse("9.9.9")?));
    assert!(VersionRange::parse("").is_err());
    Ok(())
}

#[test]
fn abi_change_classification() -> Result<(), CompatError> {
    let v100 = SemVer::parse("1.0.0")?;
    let v101 = SemVer::parse("1.0.1")?;
    let v110 = SemVer::parse("1.1.0")?;
    let v200 = SemVer::parse("2.0.0")?;
    let v010 = SemVer::parse("0.1.0")?;
    let v020 = SemVer::parse("0.2.0")?;

    assert_eq!(classify_abi_level(&v100, &v100), AbiChangeLevel::Identical);
    assert_eq!(
        classify_abi_level(&v100, &v101),
        AbiChangeLevel::PatchCompatible
    );
    assert_eq!(
        classify_abi_level(&v100, &v110),
        AbiChangeLevel::MinorAdditive
    );
    assert_eq!(classify_abi_level(&v100, &v200), AbiChangeLevel::Breaking);
    assert_eq!(classify_abi_level(&v010, &v020), AbiChangeLevel::Breaking);

    let report_dep = classify_abi_change(&v100, &v110, 0, 1, 1, 0);
    assert_eq!(report_dep.level, AbiChangeLevel::Deprecated);
    assert!(report_dep.allows_direct_load);
    assert!(report_dep.requires_param_migration);

    let report_break = classify_abi_change(&v100, &v110, 1, 0, 0, 0);
    assert_eq!(report_break.level, AbiChangeLevel::Breaking);
    assert!(!report_break.allows_direct_load);
    Ok(())
}

#[test]
fn param_upgrade_remap_and_backfill() -> Result<(), CompatError> {
    let v1 = PluginParamSchema::from_vec(
        String::from("com.unbound.eq"),
        SemVer::new(1, 0, 0),
        vec![
            make_spec(1, "gain_db", 0.0, -24.0, 24.0),
            make_spec(2, "legacy_drive", 0.5, 0.0, 1.0),
            make_spec(3, "removed_flag", 0.0, 0.0, 1.0),
        ],
    )?;
    let v2 = PluginParamSchema::from_vec(
        String::from("com.unbound.eq"),
        SemVer::new(2, 0, 0),
        vec![
            make_spec(1, "gain_db", 0.0, -24.0, 24.0),
            make_spec(20, "saturation_pct", 50.0, 0.0, 100.0),
            make_spec(30, "oversample_mode", 0.25, 0.0, 1.0),
        ],
    )?;

    let rule = ParamIdMappingRule {
        source_id: 2,
        target_id: 20,
        source_min: 0.0,
        source_max: 1.0,
        target_min: 0.0,
        target_max: 100.0,
    };
    let plan = ParamMigrationPlan::new(v1.version.clone(), v2.version.clone(), vec![rule.clone()])?;

    let mut current = BTreeMap::new();
    current.insert(1, 6.0);
    current.insert(2, 0.75);
    current.insert(3, 1.0);

    let upgraded = migrate_param_values(&v1, &v2, &current, &plan)?;
    assert_eq!(upgraded.direction, MigrationDirection::Upgrade);
    assert_eq!(upgraded.retained_count, 1);
    assert_eq!(upgraded.remapped_count, 1);
    assert_eq!(upgraded.backfilled_count, 1);
    assert_eq!(upgraded.dropped_count, 1);
    assert_eq!(upgraded.values.get(&1), Some(&6.0));
    assert_eq!(upgraded.values.get(&20), Some(&75.0));
    assert_eq!(upgraded.values.get(&30), Some(&0.25));
    assert!(
        upgraded
            .actions
            .iter()
            .any(|a| matches!(a, MigrationAction::DroppedRemoved { param_id: 3, .. }))
    );

    let downgrade_plan = plan_downgrade_migration(&v2, &v1, &[rule])?;
    assert_eq!(downgrade_plan.direction, MigrationDirection::Downgrade);
    let downgraded = migrate_param_values(&v2, &v1, &upgraded.values, &downgrade_plan)?;
    assert_eq!(downgraded.values.get(&1), Some(&6.0));
    assert_eq!(downgraded.values.get(&2), Some(&0.75));
    assert_eq!(downgraded.values.get(&3), Some(&0.0));
    Ok(())
}

#[test]
fn param_migration_rejects_conflicts_and_non_finite() -> Result<(), CompatError> {
    let schema = PluginParamSchema::from_vec(
        String::from("com.unbound.comp"),
        SemVer::new(1, 0, 0),
        vec![
            make_spec(1, "threshold", -12.0, -60.0, 0.0),
            make_spec(2, "ratio", 4.0, 1.0, 20.0),
        ],
    )?;
    let dup_src = ParamMigrationPlan::new(
        SemVer::new(1, 0, 0),
        SemVer::new(1, 0, 0),
        vec![
            ParamIdMappingRule::identity_range(1, 1, -60.0, 0.0),
            ParamIdMappingRule::identity_range(1, 2, -60.0, 0.0),
        ],
    )?;
    assert!(matches!(
        dup_src.validate(&schema, &schema),
        Err(CompatError::ConflictingMapping { source_id: 1 })
    ));

    let empty_plan = ParamMigrationPlan::new(SemVer::new(1, 0, 0), SemVer::new(1, 0, 0), vec![])?;
    let mut bad_vals = BTreeMap::new();
    bad_vals.insert(1, f32::NAN);
    assert!(matches!(
        migrate_param_values(&schema, &schema, &bad_vals, &empty_plan),
        Err(CompatError::InvalidParamValue { param_id: 1 })
    ));
    Ok(())
}

#[test]
fn compat_matrix_evaluation() -> Result<(), CompatError> {
    let mut matrix = PluginCompatMatrix::new();
    matrix.insert_entry(PluginCompatEntry {
        plugin_id: String::from("com.unbound.reverb"),
        host_range: VersionRange::parse("^2.0.0")?,
        min_abi_version: SemVer::new(1, 0, 0),
        max_abi_version: SemVer::new(1, 5, 0),
        plugin_version: SemVer::new(1, 2, 0),
        safe_bypass_recommended: false,
    })?;
    matrix.insert_entry(PluginCompatEntry {
        plugin_id: String::from("com.unbound.legacy_fx"),
        host_range: VersionRange::parse("^1.0.0")?,
        min_abi_version: SemVer::new(1, 0, 0),
        max_abi_version: SemVer::new(1, 0, 0),
        plugin_version: SemVer::new(0, 9, 0),
        safe_bypass_recommended: true,
    })?;

    let ok_eval = matrix.evaluate(
        "com.unbound.reverb",
        &SemVer::new(2, 1, 0),
        &SemVer::new(1, 0, 0),
    )?;
    assert_eq!(ok_eval.decision, CompatDecision::Compatible);

    let mig_eval = matrix.evaluate(
        "com.unbound.reverb",
        &SemVer::new(2, 1, 0),
        &SemVer::new(1, 2, 0),
    )?;
    assert_eq!(mig_eval.decision, CompatDecision::CompatibleWithMigration);

    let bypass_eval = matrix.evaluate(
        "com.unbound.legacy_fx",
        &SemVer::new(2, 1, 0),
        &SemVer::new(1, 0, 0),
    )?;
    assert_eq!(bypass_eval.decision, CompatDecision::SafeBypassRequired);

    let rej_eval = matrix.evaluate(
        "com.unbound.reverb",
        &SemVer::new(3, 0, 0),
        &SemVer::new(1, 0, 0),
    )?;
    assert_eq!(rej_eval.decision, CompatDecision::Rejected);

    let all = matrix.evaluate_all(&SemVer::new(2, 1, 0), &SemVer::new(1, 0, 0))?;
    assert_eq!(all.len(), 2);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese_without_ascii_words() {
    let errors = [
        CompatError::InvalidSemVer {
            input: String::from("1.2"),
        },
        CompatError::InvalidRange {
            input: String::from(""),
        },
        CompatError::RangeTooComplex,
        CompatError::EmptyMatrix,
        CompatError::FieldTooLong,
    ];
    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        assert!(!msg.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}
