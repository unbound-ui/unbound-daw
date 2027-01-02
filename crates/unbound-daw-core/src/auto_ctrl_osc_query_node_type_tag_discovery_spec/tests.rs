use super::{
    OscAccess, OscClipMode, OscColor, OscQueryError, OscQueryNode, OscQueryTree, OscRange,
    OscTypeTag, OscValue, SubscriptionCommand, SubscriptionTable, ThrottleConfig,
    validate_osc_path,
};

#[test]
fn parse_and_export_canonical_node_tree() {
    let raw = "\
FULL_PATH=/mixer/ch1/gain;TYPE=f;ACCESS=3;RANGE=-60.0..12.0;CLIPMODE=both;VALUE=-6.0;DESCRIPTION=通道一增益
FULL_PATH=/mixer/ch1/mute;TYPE=F;ACCESS=3;VALUE=false
FULL_PATH=/mixer/ch1/color;TYPE=r;ACCESS=1;VALUE=#112233FF
FULL_PATH=/mixer/ch1/name;TYPE=s;ACCESS=3;VALUE=Lead
FULL_PATH=/mixer/ch1/pan_mode;TYPE=i;ACCESS=3;RANGE=0..3;CLIPMODE=both;VALUE=1
";
    let tree = OscQueryTree::parse_records(raw).ok();
    assert!(tree.is_some());
    let Some(tree) = tree else { return };
    assert_eq!(tree.len(), 5);
    assert_eq!(tree.discover_by_prefix("/mixer/ch1/").len(), 5);
    assert_eq!(tree.discover_readable().len(), 5);
    assert_eq!(tree.discover_writable().len(), 4);

    let exported = tree.export_records();
    let reparsed = OscQueryTree::parse_records(&exported).ok();
    assert!(reparsed.is_some());
    let Some(reparsed) = reparsed else { return };
    assert_eq!(reparsed.paths(), tree.paths());
}

#[test]
fn access_permission_codes_and_guards() {
    assert_eq!(OscAccess::from_code(0), Ok(OscAccess::None));
    assert_eq!(OscAccess::from_code(1), Ok(OscAccess::ReadOnly));
    assert_eq!(OscAccess::from_code(2), Ok(OscAccess::WriteOnly));
    assert_eq!(OscAccess::from_code(3), Ok(OscAccess::ReadWrite));
    assert_eq!(
        OscAccess::from_code(4),
        Err(OscQueryError::InvalidAccessCode(4))
    );

    assert!(!OscAccess::None.can_read());
    assert!(!OscAccess::None.can_write());
    assert!(OscAccess::ReadOnly.can_read());
    assert!(!OscAccess::ReadOnly.can_write());
    assert!(!OscAccess::WriteOnly.can_read());
    assert!(OscAccess::WriteOnly.can_write());
    assert!(OscAccess::ReadWrite.is_bidirectional());

    let raw = "\
FULL_PATH=/meter/peak;TYPE=f;ACCESS=1;VALUE=-12.0
FULL_PATH=/cmd/reset;TYPE=T;ACCESS=2;VALUE=true
FULL_PATH=/internal/secret;TYPE=i;ACCESS=0;VALUE=1
";
    let Some(mut tree) = OscQueryTree::parse_records(raw).ok() else {
        assert!(false);
        return;
    };

    assert!(matches!(
        tree.write_values("/meter/peak", vec![OscValue::Float(-3.0)]),
        Err(OscQueryError::PermissionDenied { .. })
    ));
    assert!(matches!(
        tree.read_values("/cmd/reset"),
        Err(OscQueryError::PermissionDenied { .. })
    ));
    assert!(matches!(
        tree.read_values("/internal/secret"),
        Err(OscQueryError::PermissionDenied { .. })
    ));
    assert!(matches!(
        tree.write_values("/internal/secret", vec![OscValue::Int(2)]),
        Err(OscQueryError::PermissionDenied { .. })
    ));
    assert_eq!(
        tree.write_values("/cmd/reset", vec![OscValue::False]),
        Ok(vec![OscValue::False])
    );
}

#[test]
fn type_tags_and_value_validation() {
    let sig = OscTypeTag::parse_signature("ifsTFr");
    assert_eq!(
        sig,
        Ok(vec![
            OscTypeTag::Int,
            OscTypeTag::Float,
            OscTypeTag::String,
            OscTypeTag::True,
            OscTypeTag::False,
            OscTypeTag::ColorRgba,
        ])
    );
    if let Ok(tags) = sig {
        assert_eq!(OscTypeTag::format_signature(&tags), "ifsTFr");
    }
    assert_eq!(
        OscTypeTag::parse_signature("x"),
        Err(OscQueryError::InvalidTypeTag('x'))
    );
    assert_eq!(
        OscTypeTag::parse_signature(""),
        Err(OscQueryError::EmptyTypeTags)
    );

    let color = OscColor::from_hex("#aabbccdd");
    assert_eq!(color, Ok(OscColor::new(0xAA, 0xBB, 0xCC, 0xDD)));
    if let Ok(c) = color {
        assert_eq!(c.to_hex(), "#AABBCCDD");
    }
    assert!(OscColor::from_hex("12345").is_err());

    let node = OscQueryNode::new(
        "/fx/eq".to_string(),
        vec![OscTypeTag::Float, OscTypeTag::Int],
        OscAccess::ReadWrite,
        Vec::new(),
        Vec::new(),
        vec![OscValue::Float(1000.0), OscValue::Int(2)],
    );
    assert!(node.is_ok());
    let Some(mut node) = node.ok() else { return };

    assert!(matches!(
        node.apply_write(vec![OscValue::Float(f64::NAN), OscValue::Int(2)]),
        Err(OscQueryError::NonFiniteFloat(_))
    ));
    assert!(matches!(
        node.apply_write(vec![OscValue::Int(1), OscValue::Int(2)]),
        Err(OscQueryError::ValueTypeMismatch { .. })
    ));
    assert!(matches!(
        node.apply_write(vec![OscValue::Float(500.0)]),
        Err(OscQueryError::TypeValueCountMismatch {
            expected: 2,
            actual: 1
        })
    ));
}

#[test]
fn clip_modes_none_low_high_both() {
    let range = OscRange::numeric(Some(0.0), Some(10.0), 0);
    assert!(range.is_ok());
    let Some(range) = range.ok() else { return };

    assert_eq!(
        range.apply_clip(&OscValue::Float(-5.0), OscClipMode::None, "/p"),
        Ok(OscValue::Float(-5.0))
    );
    assert_eq!(
        range.apply_clip(&OscValue::Float(15.0), OscClipMode::None, "/p"),
        Ok(OscValue::Float(15.0))
    );
    assert_eq!(
        range.apply_clip(&OscValue::Float(-5.0), OscClipMode::Low, "/p"),
        Ok(OscValue::Float(0.0))
    );
    assert_eq!(
        range.apply_clip(&OscValue::Float(15.0), OscClipMode::Low, "/p"),
        Ok(OscValue::Float(15.0))
    );
    assert_eq!(
        range.apply_clip(&OscValue::Float(-5.0), OscClipMode::High, "/p"),
        Ok(OscValue::Float(-5.0))
    );
    assert_eq!(
        range.apply_clip(&OscValue::Float(15.0), OscClipMode::High, "/p"),
        Ok(OscValue::Float(10.0))
    );
    assert_eq!(
        range.apply_clip(&OscValue::Int(-3), OscClipMode::Both, "/p"),
        Ok(OscValue::Int(0))
    );
    assert_eq!(
        range.apply_clip(&OscValue::Int(99), OscClipMode::Both, "/p"),
        Ok(OscValue::Int(10))
    );
    assert!(range.is_within(&OscValue::Int(5)));
    assert!(!range.is_within(&OscValue::Int(11)));
    assert!(OscRange::numeric(Some(5.0), Some(1.0), 0).is_err());
}

#[test]
fn enumerated_range_and_path_validation() {
    let range = OscRange::enumerated(vec![
        OscValue::String("off".to_string()),
        OscValue::String("fast".to_string()),
        OscValue::String("slow".to_string()),
    ]);
    assert!(range.is_within(&OscValue::String("fast".to_string())));
    assert!(!range.is_within(&OscValue::String("turbo".to_string())));
    assert_eq!(range.to_compact_string(), "[off|fast|slow]");

    let wildcard_path = format!("/mixer/{}/volume", '*');
    let double_slash_path = format!("/mixer/{0}{0}volume", '/');

    assert!(validate_osc_path("/").is_ok());
    assert!(validate_osc_path("/mixer/master/volume").is_ok());
    assert!(validate_osc_path("").is_err());
    assert!(validate_osc_path("mixer/master").is_err());
    assert!(validate_osc_path(&wildcard_path).is_err());
    assert!(validate_osc_path(&double_slash_path).is_err());
}

#[test]
fn subscription_listen_ignore_and_throttle_debounce() {
    let raw = "\
FULL_PATH=/mixer/ch1/gain;TYPE=f;ACCESS=3;RANGE=-60.0..12.0;CLIPMODE=both;VALUE=-10.0
FULL_PATH=/mixer/ch1/pan;TYPE=f;ACCESS=3;RANGE=-1.0..1.0;CLIPMODE=both;VALUE=0.0
FULL_PATH=/cmd/ping;TYPE=T;ACCESS=2;VALUE=true
";
    let Some(mut tree) = OscQueryTree::parse_records(raw).ok() else {
        assert!(false);
        return;
    };
    let mut table = SubscriptionTable::new(ThrottleConfig::new(100, 40));

    assert!(matches!(
        table.apply_command(SubscriptionCommand::Listen, "/cmd/ping", &tree),
        Err(OscQueryError::PermissionDenied { .. })
    ));
    assert_eq!(
        table.apply_command(SubscriptionCommand::Listen, "/mixer/ch1/gain", &tree),
        Ok(true)
    );
    assert_eq!(
        table.apply_command(SubscriptionCommand::Listen, "/mixer/ch1/gain", &tree),
        Ok(false)
    );
    assert!(table.is_listening("/mixer/ch1/gain"));

    let e0 = table.record_update(
        &mut tree,
        "/mixer/ch1/gain",
        vec![OscValue::Float(-6.0)],
        10,
    );
    assert_eq!(e0, Ok(None));
    assert_eq!(table.pending_count(), 1);

    let e1 = table.record_update(
        &mut tree,
        "/mixer/ch1/gain",
        vec![OscValue::Float(20.0)],
        30,
    );
    assert_eq!(e1, Ok(None));
    assert!(table.flush_due(60).is_empty());

    let flushed = table.flush_due(70);
    assert_eq!(flushed.len(), 1);
    assert_eq!(flushed[0].previous, vec![OscValue::Float(-10.0)]);
    assert_eq!(flushed[0].current, vec![OscValue::Float(12.0)]);
    assert_eq!(flushed[0].revision, 1);

    let e_revert = table.record_update(
        &mut tree,
        "/mixer/ch1/gain",
        vec![OscValue::Float(10.0)],
        80,
    );
    assert_eq!(e_revert, Ok(None));
    let e_back = table.record_update(
        &mut tree,
        "/mixer/ch1/gain",
        vec![OscValue::Float(12.0)],
        90,
    );
    assert_eq!(e_back, Ok(None));
    assert_eq!(table.pending_count(), 0);
    assert!(table.flush_all(200).is_empty());

    assert_eq!(
        table.apply_command(SubscriptionCommand::Listen, "/mixer/ch1/pan", &tree),
        Ok(true)
    );
    assert!(
        table
            .set_path_throttle("/mixer/ch1/pan", ThrottleConfig::immediate())
            .is_ok()
    );
    let immediate_ev =
        table.record_update(&mut tree, "/mixer/ch1/pan", vec![OscValue::Float(0.5)], 210);
    assert!(matches!(immediate_ev, Ok(Some(_))));

    assert_eq!(
        table.apply_command(SubscriptionCommand::Ignore, "/mixer/ch1/gain", &tree),
        Ok(true)
    );
    assert!(!table.is_listening("/mixer/ch1/gain"));
    assert!(table.is_ignored("/mixer/ch1/gain"));
    assert_eq!(
        table.record_update(
            &mut tree,
            "/mixer/ch1/gain",
            vec![OscValue::Float(-20.0)],
            300
        ),
        Ok(None)
    );
}
