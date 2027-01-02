use super::{
    AuComponentDescriptor, AuFourCc, AuParameterAddress, AuParameterSchema, AuParameterScope,
    AuParameterSpec, AuParameterStateSnapshot, AuParameterUnit, AuPlistValue, AuPresetDictionary,
    AuPresetError, parse_xml_plist,
};
use std::collections::BTreeMap;

fn make_component() -> Result<AuComponentDescriptor, AuPresetError> {
    Ok(AuComponentDescriptor::new(
        AuFourCc::from_ascii("aufx")?,
        AuFourCc::from_ascii("dely")?,
        AuFourCc::from_ascii("appl")?,
    ))
}

fn make_schema() -> Result<AuParameterSchema, AuPresetError> {
    let mut schema = AuParameterSchema::new();
    schema.insert(AuParameterSpec {
        address: AuParameterAddress::global(1),
        label: "干湿比".to_owned(),
        unit: AuParameterUnit::Percent,
        min_value: 0.0,
        max_value: 100.0,
        default_value: 35.0,
        required: true,
    })?;
    schema.insert(AuParameterSpec {
        address: AuParameterAddress::global(2),
        label: "旁路开关".to_owned(),
        unit: AuParameterUnit::Boolean,
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.0,
        required: true,
    })?;
    schema.insert(AuParameterSpec {
        address: AuParameterAddress::new(AuParameterScope::Input, 0, 3),
        label: "模式索引".to_owned(),
        unit: AuParameterUnit::Indexed,
        min_value: 0.0,
        max_value: 3.0,
        default_value: 1.0,
        required: false,
    })?;
    Ok(schema)
}

#[test]
fn xml_plist_roundtrip_and_component_match() -> Result<(), AuPresetError> {
    let comp = make_component()?;
    let mut element_names = BTreeMap::new();
    let mut input_map = BTreeMap::new();
    input_map.insert("0".to_owned(), "主输入".to_owned());
    element_names.insert("1".to_owned(), input_map);

    let preset = AuPresetDictionary {
        component: comp,
        version: 2,
        name: "温暖延迟 & 空间".to_owned(),
        data: Some(vec![0x01, 0x02, 0x03, 0xFA, 0xFB]),
        bypass: Some(false),
        render_quality: Some(96),
        element_names,
        extensions: BTreeMap::new(),
    };

    let xml = preset.to_xml_plist();
    let parsed = AuPresetDictionary::from_xml_plist(&xml, true)?;
    assert_eq!(parsed, preset);
    parsed.validate_against_component(&comp, 2)?;
    Ok(())
}

#[test]
fn strict_mode_rejects_unknown_key_and_allows_when_relaxed() -> Result<(), AuPresetError> {
    let comp = make_component()?;
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
         <plist version=\"1.0\"><dict>\
         <key>type</key><integer>{}</integer>\
         <key>subtype</key><integer>{}</integer>\
         <key>manufacturer</key><integer>{}</integer>\
         <key>version</key><integer>1</integer>\
         <key>name</key><string>测试预设</string>\
         <key>custom-ext</key><string>extra</string>\
         </dict></plist>",
        comp.component_type.as_u32(),
        comp.subtype.as_u32(),
        comp.manufacturer.as_u32(),
    );

    let strict_err = AuPresetDictionary::from_xml_plist(&xml, true);
    assert!(matches!(strict_err, Err(AuPresetError::UnknownKey { .. })));

    let relaxed = AuPresetDictionary::from_xml_plist(&xml, false)?;
    assert_eq!(
        relaxed.extensions.get("custom-ext"),
        Some(&AuPlistValue::String("extra".to_owned()))
    );
    Ok(())
}

#[test]
fn rejects_duplicate_keys_and_invalid_nesting() {
    let dup_xml = "<plist version=\"1.0\"><dict><key>a</key><integer>1</integer><key>a</key><integer>2</integer></dict></plist>";
    assert!(matches!(
        parse_xml_plist(dup_xml),
        Err(AuPresetError::XmlMalformed { .. })
    ));

    let mut deep = String::from("<plist version=\"1.0\">");
    for _ in 0..40 {
        deep.push_str("<array>");
    }
    deep.push_str("<integer>1</integer>");
    for _ in 0..40 {
        deep.push_str("</array>");
    }
    deep.push_str("</plist>");
    assert!(matches!(
        parse_xml_plist(&deep),
        Err(AuPresetError::XmlNestingTooDeep { .. })
    ));
}

#[test]
fn rejects_invalid_name_version_and_quality() -> Result<(), AuPresetError> {
    let comp = make_component()?;
    let blank_xml = format!(
        "<plist version=\"1.0\"><dict>\
         <key>type</key><integer>{}</integer>\
         <key>subtype</key><integer>{}</integer>\
         <key>manufacturer</key><integer>{}</integer>\
         <key>version</key><integer>1</integer>\
         <key>name</key><string>   </string>\
         </dict></plist>",
        comp.component_type.as_u32(),
        comp.subtype.as_u32(),
        comp.manufacturer.as_u32(),
    );
    assert!(matches!(
        AuPresetDictionary::from_xml_plist(&blank_xml, true),
        Err(AuPresetError::InvalidFieldValue { key, .. }) if key == "name"
    ));

    let bad_quality_xml = format!(
        "<plist version=\"1.0\"><dict>\
         <key>type</key><integer>{}</integer>\
         <key>subtype</key><integer>{}</integer>\
         <key>manufacturer</key><integer>{}</integer>\
         <key>version</key><integer>1</integer>\
         <key>name</key><string>有效</string>\
         <key>render-quality</key><integer>200</integer>\
         </dict></plist>",
        comp.component_type.as_u32(),
        comp.subtype.as_u32(),
        comp.manufacturer.as_u32(),
    );
    assert!(matches!(
        AuPresetDictionary::from_xml_plist(&bad_quality_xml, true),
        Err(AuPresetError::InvalidFieldValue { key, .. }) if key == "render-quality"
    ));

    let preset = AuPresetDictionary {
        component: comp,
        version: 5,
        name: "新版预设".to_owned(),
        data: None,
        bypass: None,
        render_quality: None,
        element_names: BTreeMap::new(),
        extensions: BTreeMap::new(),
    };
    assert!(matches!(
        preset.validate_against_component(&comp, 4),
        Err(AuPresetError::IncompatibleVersion {
            preset_version: 5,
            max_version: 4
        })
    ));
    Ok(())
}

#[test]
fn component_mismatch_reports_chinese_error() -> Result<(), AuPresetError> {
    let comp_a = make_component()?;
    let comp_b = AuComponentDescriptor::new(
        AuFourCc::from_ascii("aufx")?,
        AuFourCc::from_ascii("rvrb")?,
        AuFourCc::from_ascii("appl")?,
    );
    let preset = AuPresetDictionary {
        component: comp_a,
        version: 1,
        name: "延迟预设".to_owned(),
        data: None,
        bypass: None,
        render_quality: None,
        element_names: BTreeMap::new(),
        extensions: BTreeMap::new(),
    };
    let err = preset.validate_against_component(&comp_b, 2);
    match err {
        Err(msg) => assert!(msg.to_string().contains("不匹配")),
        Ok(()) => {
            return Err(AuPresetError::InvalidFieldValue {
                key: "subtype".to_owned(),
                detail: "应当检测到不匹配".to_owned(),
            });
        }
    }
    Ok(())
}

#[test]
fn parameter_schema_validation_and_normalization() -> Result<(), AuPresetError> {
    let schema = make_schema()?;
    let mut snapshot = AuParameterStateSnapshot::new();
    snapshot.set(AuParameterAddress::global(1), 50.0);
    snapshot.set(AuParameterAddress::global(2), 1.0);
    snapshot.set(AuParameterAddress::new(AuParameterScope::Input, 0, 3), 2.0);

    let report = schema.validate_snapshot(&snapshot, true)?;
    assert_eq!(report.validated_count, 3);
    assert!(report.warnings.is_empty());

    let mut bad_bool = snapshot.clone();
    bad_bool.set(AuParameterAddress::global(2), 0.5);
    assert!(matches!(
        schema.validate_snapshot(&bad_bool, true),
        Err(AuPresetError::ParameterInvalidBoolean { .. })
    ));

    let mut bad_idx = snapshot.clone();
    bad_idx.set(AuParameterAddress::new(AuParameterScope::Input, 0, 3), 1.5);
    assert!(matches!(
        schema.validate_snapshot(&bad_idx, true),
        Err(AuPresetError::ParameterInvalidIndexed { .. })
    ));

    let mut missing = AuParameterStateSnapshot::new();
    missing.set(AuParameterAddress::global(1), 150.0);
    assert!(matches!(
        schema.validate_snapshot(&missing, true),
        Err(AuPresetError::MissingRequiredParameter { .. })
    ));

    let normalized = schema.normalize_snapshot(&missing);
    assert_eq!(normalized.get(&AuParameterAddress::global(1)), Some(100.0));
    assert_eq!(normalized.get(&AuParameterAddress::global(2)), Some(0.0));
    assert_eq!(
        normalized.get(&AuParameterAddress::new(AuParameterScope::Input, 0, 3)),
        Some(1.0)
    );
    Ok(())
}

#[test]
fn parameter_snapshot_digest_and_diff() {
    let mut base = AuParameterStateSnapshot::new();
    base.set(AuParameterAddress::global(1), 0.0);
    base.set(AuParameterAddress::global(2), 10.0);

    let mut neg_zero = AuParameterStateSnapshot::new();
    neg_zero.set(AuParameterAddress::global(1), -0.0);
    neg_zero.set(AuParameterAddress::global(2), 10.0);
    assert_eq!(base.digest_fnv1a64(), neg_zero.digest_fnv1a64());

    let mut target = AuParameterStateSnapshot::new();
    target.set(AuParameterAddress::global(1), 0.0);
    target.set(AuParameterAddress::global(2), 20.0);
    target.set(AuParameterAddress::global(3), 5.0);

    let diff = base.diff(&target, 0.001);
    assert!(!diff.is_empty());
    assert!(diff.added.contains(&AuParameterAddress::global(3)));
    assert!(diff.removed.is_empty());
    assert_eq!(
        diff.changed.get(&AuParameterAddress::global(2)),
        Some(&(10.0, 20.0))
    );
}

#[test]
fn invalid_base64_and_fourcc_are_rejected() {
    let bad_b64 = "<plist version=\"1.0\"><dict><key>data</key><data>abc</data></dict></plist>";
    assert!(matches!(
        parse_xml_plist(bad_b64),
        Err(AuPresetError::InvalidBase64 { .. })
    ));

    assert!(matches!(
        AuFourCc::from_ascii("abc"),
        Err(AuPresetError::InvalidFieldValue { .. })
    ));
    assert!(matches!(
        AuFourCc::from_u32(0x00_41_42_43),
        Err(AuPresetError::InvalidFourCc { .. })
    ));
}
