use super::{
    AaxPageTableError, ControlKind, DisplayNameEntry, DuplicateParamPolicy, PageDefinition,
    PageIndexPolicy, PageTableDefinition, ParameterSlotMapping, SurfaceKind, ValidationPolicy,
    compute_occupancy_basis_points, escape_xml_text, parse_xml_attribute_value,
    render_page_table_xml, validate_page_table, validate_page_table_collection,
    validate_xml_safe_text,
};

fn sample_slot(
    slot_index: usize,
    control_kind: ControlKind,
    param_id: Option<&str>,
    names: Vec<(usize, &str)>,
) -> ParameterSlotMapping {
    ParameterSlotMapping {
        slot_index,
        control_kind,
        param_id: param_id.map(str::to_string),
        display_names: names
            .into_iter()
            .map(|(max_chars, text)| DisplayNameEntry {
                max_chars,
                text: text.to_string(),
            })
            .collect(),
    }
}

fn sample_table() -> PageTableDefinition {
    PageTableDefinition {
        table_id: "eq_main_eucon".to_string(),
        surface_kind: SurfaceKind::Eucon,
        page_size: 4,
        section_name: "EQ Main".to_string(),
        pages: vec![PageDefinition {
            page_index: 0,
            page_name: Some("Band 1".to_string()),
            slots: vec![
                sample_slot(
                    0,
                    ControlKind::Encoder,
                    Some("band1_freq"),
                    vec![(4, "Frq1"), (8, "B1 Freq")],
                ),
                sample_slot(
                    1,
                    ControlKind::Encoder,
                    Some("band1_gain"),
                    vec![(4, "Gn1"), (8, "B1 Gain")],
                ),
                sample_slot(2, ControlKind::Empty, None, vec![]),
                sample_slot(
                    3,
                    ControlKind::Switch,
                    Some("band1_bypass"),
                    vec![(6, "Byp1")],
                ),
            ],
        }],
    }
}

#[test]
fn valid_page_table_report_and_occupancy() -> Result<(), String> {
    let table = sample_table();
    let mut policy = ValidationPolicy::default();
    policy.strict_param_registry = true;
    policy.registered_params.insert("band1_freq".to_string());
    policy.registered_params.insert("band1_gain".to_string());
    policy.registered_params.insert("band1_bypass".to_string());
    policy.registered_params.insert("master_out".to_string());

    let report = validate_page_table(&table, &policy).map_err(|e| e.to_string())?;
    assert_eq!(report.table_count, 1);
    assert_eq!(report.page_count, 1);
    assert_eq!(report.total_slot_capacity, 4);
    assert_eq!(report.mapped_slot_count, 3);
    assert_eq!(report.empty_slot_count, 1);
    assert_eq!(report.occupancy_basis_points, 7500);
    assert!(report.unmapped_registered_params.contains("master_out"));
    assert_eq!(report.per_surface_counts.get("Eucon"), Some(&1));
    assert_eq!(compute_occupancy_basis_points(0, 0), 0);
    Ok(())
}

#[test]
fn rejects_slot_out_of_bounds_and_duplicate_slot() -> Result<(), String> {
    let policy = ValidationPolicy::default();
    let mut table = sample_table();
    table.pages[0].slots[0].slot_index = 4;
    let err = validate_page_table(&table, &policy)
        .err()
        .ok_or_else(|| "期望槽位越界错误".to_string())?;
    assert!(matches!(
        err,
        AaxPageTableError::SlotIndexOutOfBounds { .. }
    ));
    assert!(err.to_string().contains("越界"));

    let mut dup = sample_table();
    dup.pages[0].slots[1].slot_index = 0;
    let err_dup = validate_page_table(&dup, &policy)
        .err()
        .ok_or_else(|| "期望重复槽位错误".to_string())?;
    assert!(matches!(
        err_dup,
        AaxPageTableError::DuplicateSlotIndex { .. }
    ));
    Ok(())
}

#[test]
fn rejects_display_name_length_and_duplicate_tier() -> Result<(), String> {
    let policy = ValidationPolicy::default();
    let mut too_long = sample_table();
    too_long.pages[0].slots[0].display_names = vec![DisplayNameEntry {
        max_chars: 4,
        text: "Freq1".to_string(),
    }];
    let err = validate_page_table(&too_long, &policy)
        .err()
        .ok_or_else(|| "期望名称超长错误".to_string())?;
    assert!(matches!(err, AaxPageTableError::DisplayNameTooLong { .. }));
    assert!(err.to_string().contains("超出档位上限"));

    let mut dup_tier = sample_table();
    dup_tier.pages[0].slots[0].display_names = vec![
        DisplayNameEntry {
            max_chars: 8,
            text: "Freq".to_string(),
        },
        DisplayNameEntry {
            max_chars: 8,
            text: "B1 Freq".to_string(),
        },
    ];
    let err_tier = validate_page_table(&dup_tier, &policy)
        .err()
        .ok_or_else(|| "期望重复档位错误".to_string())?;
    assert!(matches!(
        err_tier,
        AaxPageTableError::DuplicateDisplayNameTier { .. }
    ));
    Ok(())
}

#[test]
fn rejects_surface_tier_limit_and_control_char() -> Result<(), String> {
    let policy = ValidationPolicy::default();
    let mut table = sample_table();
    table.surface_kind = SurfaceKind::Command8;
    table.pages[0].slots[0].display_names = vec![DisplayNameEntry {
        max_chars: 12,
        text: "Freq".to_string(),
    }];
    let err = validate_page_table(&table, &policy)
        .err()
        .ok_or_else(|| "期望档位超表面上限错误".to_string())?;
    assert!(matches!(
        err,
        AaxPageTableError::InvalidDisplayNameMaxChars { .. }
    ));

    let mut ctrl = sample_table();
    ctrl.pages[0].slots[0].display_names = vec![DisplayNameEntry {
        max_chars: 8,
        text: "Frq\n1".to_string(),
    }];
    let err_ctrl = validate_page_table(&ctrl, &policy)
        .err()
        .ok_or_else(|| "期望控制字符错误".to_string())?;
    assert!(matches!(
        err_ctrl,
        AaxPageTableError::DisplayNameControlChar { .. }
    ));
    Ok(())
}

#[test]
fn enforces_duplicate_param_and_page_contiguity_policies() -> Result<(), String> {
    let mut table = sample_table();
    table.pages.push(PageDefinition {
        page_index: 2,
        page_name: Some("Band 2".to_string()),
        slots: vec![sample_slot(
            0,
            ControlKind::Encoder,
            Some("band1_freq"),
            vec![(6, "Freq1")],
        )],
    });

    let mut strict_policy = ValidationPolicy::default();
    strict_policy.duplicate_policy = DuplicateParamPolicy::UniquePerTable;
    let err_dup = validate_page_table(&table, &strict_policy)
        .err()
        .ok_or_else(|| "期望表内重复参数错误".to_string())?;
    assert!(matches!(
        err_dup,
        AaxPageTableError::DuplicateParamInTable { .. }
    ));

    let mut gap_policy = ValidationPolicy::default();
    gap_policy.duplicate_policy = DuplicateParamPolicy::AllowAcrossPages;
    gap_policy.page_index_policy = PageIndexPolicy::RequireContiguousFromZero;
    let err_gap = validate_page_table(&table, &gap_policy)
        .err()
        .ok_or_else(|| "期望页索引不连续错误".to_string())?;
    assert!(matches!(
        err_gap,
        AaxPageTableError::NonContiguousPageIndex { .. }
    ));

    gap_policy.page_index_policy = PageIndexPolicy::AllowGaps;
    let ok_report = validate_page_table(&table, &gap_policy).map_err(|e| e.to_string())?;
    assert_eq!(ok_report.page_count, 2);
    assert_eq!(ok_report.per_param_occurrences.get("band1_freq"), Some(&2));
    Ok(())
}

#[test]
fn validates_collection_duplicates_and_empty_list() -> Result<(), String> {
    let policy = ValidationPolicy::default();
    let empty_err = validate_page_table_collection(&[], &policy)
        .err()
        .ok_or_else(|| "期望空集合错误".to_string())?;
    assert!(matches!(empty_err, AaxPageTableError::EmptyTableList));

    let t1 = sample_table();
    let t2 = sample_table();
    let dup_err = validate_page_table_collection(&[t1, t2], &policy)
        .err()
        .ok_or_else(|| "期望重复页表标识错误".to_string())?;
    assert!(matches!(
        dup_err,
        AaxPageTableError::DuplicateTableId { .. }
    ));
    Ok(())
}

#[test]
fn renders_xml_and_roundtrips_attributes() -> Result<(), String> {
    let mut table = sample_table();
    table.pages[0].slots[0].display_names = vec![
        DisplayNameEntry {
            max_chars: 8,
            text: "A&B<1>".to_string(),
        },
        DisplayNameEntry {
            max_chars: 6,
            text: "A&B".to_string(),
        },
    ];
    let policy = ValidationPolicy::default();
    let xml = render_page_table_xml(&[table], &policy).map_err(|e| e.to_string())?;
    assert!(xml.contains("type=\"Eucon\""));
    assert!(xml.contains("pgsz=\"4\""));
    assert!(xml.contains("A&amp;B&lt;1&gt;"));
    assert_eq!(escape_xml_text("a\"b'c"), "a&quot;b&apos;c");

    let parsed_id =
        parse_xml_attribute_value("<PageTable id=\"eq_main_eucon\" type=\"Eucon\">", "id")
            .map_err(|e| e.to_string())?;
    assert_eq!(parsed_id, "eq_main_eucon");

    let missing_err = parse_xml_attribute_value("<PageTable id=\"x\">", "pgsz")
        .err()
        .ok_or_else(|| "期望缺少属性错误".to_string())?;
    assert!(matches!(
        missing_err,
        AaxPageTableError::MissingXmlAttribute { .. }
    ));

    let unsafe_err = validate_xml_safe_text("display_name", "Gain <dB>")
        .err()
        .ok_or_else(|| "期望不安全 XML 字符错误".to_string())?;
    assert!(matches!(
        unsafe_err,
        AaxPageTableError::UnsafeXmlCharacter { .. }
    ));
    Ok(())
}

#[test]
fn rejects_empty_slot_with_param_and_missing_param_on_control() -> Result<(), String> {
    let policy = ValidationPolicy::default();
    let mut empty_with_param = sample_table();
    empty_with_param.pages[0].slots[2].param_id = Some("unexpected".to_string());
    let err1 = validate_page_table(&empty_with_param, &policy)
        .err()
        .ok_or_else(|| "期望空槽位绑定参数错误".to_string())?;
    assert!(matches!(err1, AaxPageTableError::EmptySlotHasParam { .. }));

    let mut missing_param = sample_table();
    missing_param.pages[0].slots[0].param_id = None;
    let err2 = validate_page_table(&missing_param, &policy)
        .err()
        .ok_or_else(|| "期望控件槽位缺少参数错误".to_string())?;
    assert!(matches!(
        err2,
        AaxPageTableError::MappedSlotMissingParam { .. }
    ));
    Ok(())
}
