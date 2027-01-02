use super::{
    RemoteControlError, RemoteControlPage, RemoteControlsPolicy, RemoteControlsRegistry,
    RemoteSectionPath, invalid_param_id, slot_count, validate_page_name,
};

fn full_slots(base: u32) -> [u32; 8] {
    [
        base,
        base + 1,
        base + 2,
        base + 3,
        base + 4,
        base + 5,
        base + 6,
        base + 7,
    ]
}

fn empty_slots() -> [u32; 8] {
    [invalid_param_id(); 8]
}

#[test]
fn constants_match_clap_spec() {
    assert_eq!(slot_count(), 8);
    assert_eq!(invalid_param_id(), u32::MAX);
}

#[test]
fn section_path_parse_valid_and_parent() {
    let root = RemoteSectionPath::parse("");
    assert_eq!(root.as_ref().map(RemoteSectionPath::is_root), Ok(true));
    assert_eq!(root.as_ref().map(RemoteSectionPath::depth), Ok(0));
    assert_eq!(root.as_ref().map(RemoteSectionPath::parent), Ok(None));

    let single = RemoteSectionPath::parse("Filter");
    assert_eq!(single.as_ref().map(RemoteSectionPath::depth), Ok(1));
    assert_eq!(single.as_ref().map(RemoteSectionPath::parent), Ok(None));

    let nested = RemoteSectionPath::parse("Synth/Oscillator/Shape");
    assert_eq!(
        nested.as_ref().map(RemoteSectionPath::segments),
        Ok(&[
            "Synth".to_owned(),
            "Oscillator".to_owned(),
            "Shape".to_owned()
        ][..])
    );
    assert_eq!(
        nested.as_ref().map(RemoteSectionPath::as_str),
        Ok("Synth/Oscillator/Shape")
    );
    assert_eq!(
        nested.as_ref().map(RemoteSectionPath::parent),
        Ok(Some("Synth/Oscillator".to_owned()))
    );
}

#[test]
fn section_path_rejects_invalid_forms() {
    let leading = RemoteSectionPath::parse("/Filter");
    assert_eq!(leading, Err(RemoteControlError::SectionPathHasLeadingSlash));

    let trailing = RemoteSectionPath::parse("Filter/");
    assert_eq!(
        trailing,
        Err(RemoteControlError::SectionPathHasTrailingSlash)
    );

    let double_slash = ["Filter", "", "EQ"].join("/");
    assert_eq!(
        RemoteSectionPath::parse(&double_slash),
        Err(RemoteControlError::SectionPathHasEmptySegment)
    );

    let backslash = RemoteSectionPath::parse("Filter\\Low");
    assert_eq!(backslash, Err(RemoteControlError::SectionPathHasBackslash));

    let control = RemoteSectionPath::parse("Filter\nLow");
    assert_eq!(
        control,
        Err(RemoteControlError::SectionPathHasControlChar { ch: '\n' })
    );

    let trimmed = RemoteSectionPath::parse("Filter/ Low");
    assert_eq!(
        trimmed,
        Err(RemoteControlError::SectionSegmentHasWhitespaceEdges {
            segment: " Low".to_owned(),
        })
    );

    let reserved = RemoteSectionPath::parse("Filter/..");
    assert_eq!(
        reserved,
        Err(RemoteControlError::SectionSegmentReserved {
            segment: "..".to_owned(),
        })
    );

    let too_deep = RemoteSectionPath::parse_with_max_depth("A/B/C", 2);
    assert_eq!(
        too_deep,
        Err(RemoteControlError::SectionDepthExceeded { depth: 3, max: 2 })
    );

    let long_seg = "x".repeat(49);
    assert_eq!(
        RemoteSectionPath::parse(&long_seg),
        Err(RemoteControlError::SectionSegmentTooLong {
            segment: long_seg,
            len: 49,
            max: 48,
        })
    );

    let long_path = vec!["abcdefghij"; 19].join("/");
    assert!(matches!(
        RemoteSectionPath::parse(&long_path),
        Err(RemoteControlError::SectionPathTooLong { .. })
    ));
}

#[test]
fn page_name_validation() {
    assert_eq!(validate_page_name("Main"), Ok(()));
    assert_eq!(
        validate_page_name(""),
        Err(RemoteControlError::EmptyPageName)
    );
    assert_eq!(
        validate_page_name(" Main"),
        Err(RemoteControlError::PageNameHasWhitespaceEdges)
    );
    assert_eq!(
        validate_page_name("Main/Sub"),
        Err(RemoteControlError::PageNameContainsForbiddenChar { ch: '/' })
    );
    let long_name = "名".repeat(65);
    assert_eq!(
        validate_page_name(&long_name),
        Err(RemoteControlError::PageNameTooLong { len: 65, max: 64 })
    );
}

#[test]
fn page_validation_checks_ids_slots_and_duplicates() {
    let policy = RemoteControlsPolicy::default();

    let bad_id = RemoteControlPage::new(invalid_param_id(), "", "Main", full_slots(1), false);
    assert_eq!(
        bad_id.validate(&policy),
        Err(RemoteControlError::InvalidPageId {
            page_id: invalid_param_id(),
        })
    );

    let empty = RemoteControlPage::new(1, "", "Empty", empty_slots(), false);
    assert_eq!(
        empty.validate(&policy),
        Err(RemoteControlError::EmptyPageNotAllowed { page_id: 1 })
    );

    let allow_empty_policy = RemoteControlsPolicy {
        allow_empty_pages: true,
        ..RemoteControlsPolicy::default()
    };
    assert!(empty.validate(&allow_empty_policy).is_ok());

    let mut dup_slots = empty_slots();
    dup_slots[0] = 42;
    dup_slots[3] = 42;
    let dup = RemoteControlPage::new(2, "Mix", "Dup", dup_slots, false);
    assert_eq!(
        dup.validate(&policy),
        Err(RemoteControlError::DuplicateParamInPage {
            page_id: 2,
            param_id: 42,
        })
    );

    assert_eq!(dup.active_count(), 2);
    assert_eq!(dup.empty_count(), 6);
    assert!(dup.contains_param(42));
    assert!(!dup.contains_param(invalid_param_id()));
}

#[test]
fn registry_indexes_queries_ordering_and_audit() {
    let mut registry = RemoteControlsRegistry::new(RemoteControlsPolicy {
        require_known_params: true,
        allow_duplicate_params_across_pages: false,
        ..RemoteControlsPolicy::default()
    });
    registry.register_known_params(1..=12);

    let mut s1 = empty_slots();
    s1[0] = 1;
    s1[1] = 2;
    let p1 = RemoteControlPage::new(10, "Filter/LowPass", "Cutoff", s1, false);

    let mut s2 = empty_slots();
    s2[0] = 3;
    s2[1] = 4;
    s2[2] = 5;
    let p2 = RemoteControlPage::new(20, "Filter", "Main", s2, true);

    assert_eq!(registry.insert_page(p1), Ok(()));
    assert_eq!(registry.insert_page(p2), Ok(()));
    assert_eq!(registry.page_count(), 2);

    assert_eq!(registry.ordered_page_ids(), vec![20, 10]);
    assert_eq!(registry.pages_in_section("Filter").len(), 1);
    assert_eq!(registry.pages_under_prefix("Filter").len(), 2);
    assert_eq!(registry.pages_under_prefix("").len(), 2);
    assert_eq!(registry.find_pages_for_param(3), vec![20]);
    assert_eq!(
        registry.find_pages_for_param(invalid_param_id()),
        Vec::<u32>::new()
    );
    assert_eq!(registry.preset_pages().len(), 1);
    assert_eq!(registry.plugin_pages().len(), 1);
    assert_eq!(registry.validate_all(), Ok(()));

    let dup_across = RemoteControlPage::new(
        30,
        "Amp",
        "Drive",
        [
            2,
            9,
            10,
            11,
            12,
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
        ],
        false,
    );
    assert_eq!(
        registry.insert_page(dup_across),
        Err(RemoteControlError::DuplicateParamAcrossPages {
            param_id: 2,
            first_page_id: 10,
            second_page_id: 30,
        })
    );

    let unknown = RemoteControlPage::new(
        40,
        "Amp",
        "Unknown",
        [
            99,
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
        ],
        false,
    );
    assert_eq!(
        registry.insert_page(unknown),
        Err(RemoteControlError::UnknownParamId {
            page_id: 40,
            slot: 0,
            param_id: 99,
        })
    );

    let dup_identity = RemoteControlPage::new(
        50,
        "Filter",
        "Main",
        [
            6,
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
            invalid_param_id(),
        ],
        true,
    );
    assert_eq!(
        registry.insert_page(dup_identity),
        Err(RemoteControlError::DuplicatePageIdentity {
            section_name: "Filter".to_owned(),
            page_name: "Main".to_owned(),
            is_for_preset: true,
            existing_page_id: 20,
        })
    );

    let audit = registry.audit();
    assert_eq!(audit.total_pages, 2);
    assert_eq!(audit.preset_pages, 1);
    assert_eq!(audit.plugin_pages, 1);
    assert_eq!(audit.total_active_slots, 5);
    assert_eq!(audit.total_empty_slots, 11);
    assert_eq!(audit.distinct_sections, 2);
    assert_eq!(audit.distinct_mapped_params, 5);
    assert_eq!(audit.unmapped_known_params, 7);
    assert_eq!(audit.max_depth_seen, 2);

    assert!(registry.remove_page(10).is_some());
    assert_eq!(registry.get_page(10), None);
    assert_eq!(registry.pages_in_section("Filter/LowPass").len(), 0);
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = RemoteControlError::SectionPathHasEmptySegment;
    let text = err.to_string();
    assert!(text.contains("层级路径"));
    let dup_err = RemoteControlError::DuplicateParamAcrossPages {
        param_id: 7,
        first_page_id: 1,
        second_page_id: 2,
    };
    let dup_text = dup_err.to_string();
    assert!(dup_text.contains("参数标识"));
    assert!(dup_text.contains("重复映射"));
}
