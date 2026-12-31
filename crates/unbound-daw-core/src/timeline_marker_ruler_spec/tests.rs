use super::{
    DEFAULT_PPQ, LoopState, MARKER_RULER_SCHEMA_VERSION_V1, MarkerCategory, MarkerColor,
    MarkerKind, MarkerRuler, MarkerRulerError, NavigationDirection, RangeRegion, TimelineMarker,
};

fn build_sample_ruler() -> Result<MarkerRuler, MarkerRulerError> {
    let mut ruler = MarkerRuler::new(DEFAULT_PPQ)?;
    ruler.add_marker(TimelineMarker::new(
        "m-chorus-1",
        "副歌 A",
        15_360,
        MarkerKind::Chorus,
        MarkerCategory::Structure,
        MarkerKind::Chorus.default_color(),
        "情绪推升\n第一轮",
    )?)?;
    ruler.add_marker(TimelineMarker::new(
        "m-intro",
        "前奏",
        0,
        MarkerKind::Intro,
        MarkerCategory::Structure,
        MarkerKind::Intro.default_color(),
        "钢琴铺底",
    )?)?;
    ruler.add_marker(TimelineMarker::new(
        "m-cue-drum",
        "鼓组切入",
        3_840,
        MarkerKind::Cue,
        MarkerCategory::CuePoint,
        MarkerColor::from_hex("#ef4444")?,
        "踩镲预拍",
    )?)?;
    ruler.add_marker(TimelineMarker::new(
        "m-verse-1",
        "主歌 A",
        7_680,
        MarkerKind::Verse,
        MarkerCategory::Lyric,
        MarkerKind::Verse.default_color(),
        "主唱进入",
    )?)?;
    ruler.add_marker(TimelineMarker::new(
        "m-chorus-2",
        "副歌 B",
        30_720,
        MarkerKind::Chorus,
        MarkerCategory::Structure,
        MarkerKind::Chorus.default_color(),
        "终段高潮",
    )?)?;

    ruler.add_region(RangeRegion::new(
        "r-chorus-a",
        "副歌循环区",
        15_360,
        23_040,
        MarkerKind::Chorus,
        MarkerCategory::Arrangement,
        MarkerColor::new(0xF5, 0x9E, 0x0B),
        true,
        "排练重复",
    )?)?;
    ruler.add_region(RangeRegion::new(
        "r-intro",
        "前奏区间",
        0,
        7_680,
        MarkerKind::Intro,
        MarkerCategory::Export,
        MarkerColor::INTRO_DEFAULT,
        false,
        "",
    )?)?;
    ruler.add_region(RangeRegion::new(
        "r-overlap",
        "叠层提示区",
        19_200,
        26_880,
        MarkerKind::Cue,
        MarkerCategory::CuePoint,
        MarkerColor::CUE_DEFAULT,
        false,
        "过渡音效",
    )?)?;
    ruler.set_active_loop_region(Some("r-chorus-a"))?;
    Ok(ruler)
}

#[test]
fn marker_kinds_and_categories_round_trip_wire_and_zh_labels() -> Result<(), MarkerRulerError> {
    for kind in MarkerKind::ALL {
        assert_eq!(MarkerKind::from_wire(kind.as_wire())?, kind);
        assert!(!kind.label_zh().is_empty());
        let hex = kind.default_color().to_hex();
        assert_eq!(MarkerColor::from_hex(&hex)?, kind.default_color());
    }
    for category in MarkerCategory::ALL {
        assert_eq!(MarkerCategory::from_wire(category.as_wire())?, category);
        assert!(!category.label_zh().is_empty());
    }
    assert!(matches!(
        MarkerKind::from_wire("bridge"),
        Err(MarkerRulerError::UnknownMarkerKind { .. })
    ));
    assert!(matches!(
        MarkerCategory::from_wire("custom"),
        Err(MarkerRulerError::UnknownMarkerCategory { .. })
    ));
    Ok(())
}

#[test]
fn marker_ruler_orders_markers_and_regions_deterministically() -> Result<(), MarkerRulerError> {
    let ruler = build_sample_ruler()?;
    let marker_ids: Vec<&str> = ruler.markers().iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        marker_ids,
        vec![
            "m-intro",
            "m-cue-drum",
            "m-verse-1",
            "m-chorus-1",
            "m-chorus-2"
        ]
    );

    let region_ids: Vec<&str> = ruler.regions().iter().map(|r| r.id.as_str()).collect();
    assert_eq!(region_ids, vec!["r-intro", "r-chorus-a", "r-overlap"]);
    assert_eq!(
        ruler.region_at_tick(16_000).map(|r| r.id.as_str()),
        Some("r-chorus-a")
    );
    assert_eq!(ruler.region_at_tick(30_000), None);

    let overlaps = ruler.overlapping_regions();
    assert_eq!(overlaps.len(), 1);
    assert_eq!(overlaps[0].0.id, "r-chorus-a");
    assert_eq!(overlaps[0].1.id, "r-overlap");
    Ok(())
}

#[test]
fn navigation_and_loop_wrap_behave_predictably() -> Result<(), MarkerRulerError> {
    let ruler = build_sample_ruler()?;
    assert_eq!(
        ruler.next_marker(0).map(|m| m.id.as_str()),
        Some("m-cue-drum")
    );
    assert_eq!(
        ruler.previous_marker(15_360).map(|m| m.id.as_str()),
        Some("m-verse-1")
    );
    assert_eq!(ruler.jump_to_marker("m-verse-1")?, 7_680);

    assert_eq!(
        ruler
            .jump_by_kind(15_360, MarkerKind::Chorus, NavigationDirection::Next, false)
            .map(|m| m.id.as_str()),
        Some("m-chorus-2")
    );
    assert_eq!(
        ruler.jump_by_kind(30_720, MarkerKind::Chorus, NavigationDirection::Next, false),
        None
    );
    assert_eq!(
        ruler
            .jump_by_kind(30_720, MarkerKind::Chorus, NavigationDirection::Next, true)
            .map(|m| m.id.as_str()),
        Some("m-chorus-1")
    );
    assert_eq!(
        ruler
            .jump_by_kind(
                15_360,
                MarkerKind::Chorus,
                NavigationDirection::Previous,
                true
            )
            .map(|m| m.id.as_str()),
        Some("m-chorus-2")
    );

    assert_eq!(
        ruler.resolve_loop_state(),
        LoopState::Enabled {
            region_id: "r-chorus-a".to_owned(),
            start_ticks: 15_360,
            end_ticks: 23_040,
        }
    );
    assert_eq!(ruler.advance_playhead(22_000, 2_000), 16_320);
    assert_eq!(ruler.advance_playhead(1_000, 500), 1_500);
    Ok(())
}

#[test]
fn category_and_range_filters_work() -> Result<(), MarkerRulerError> {
    let ruler = build_sample_ruler()?;
    let structure_ids: Vec<&str> = ruler
        .markers_by_category(MarkerCategory::Structure)
        .into_iter()
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(structure_ids, vec!["m-intro", "m-chorus-1", "m-chorus-2"]);

    let export_ids: Vec<&str> = ruler
        .regions_by_category(MarkerCategory::Export)
        .into_iter()
        .map(|r| r.id.as_str())
        .collect();
    assert_eq!(export_ids, vec!["r-intro"]);

    let window_ids: Vec<&str> = ruler
        .markers_in_range(3_840, 15_360)?
        .into_iter()
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(window_ids, vec!["m-cue-drum", "m-verse-1"]);
    assert!(matches!(
        ruler.markers_in_range(5_000, 5_000),
        Err(MarkerRulerError::InvalidRange { .. })
    ));
    Ok(())
}

#[test]
fn json_round_trip_is_canonical_and_deterministic() -> Result<(), MarkerRulerError> {
    let first = build_sample_ruler()?;
    let json_a = first.to_canonical_json();
    let parsed = MarkerRuler::from_json(&json_a)?;
    assert_eq!(parsed, first);
    assert_eq!(parsed.schema_version, MARKER_RULER_SCHEMA_VERSION_V1);
    assert_eq!(parsed.to_canonical_json(), json_a);

    let mut second = MarkerRuler::new(DEFAULT_PPQ)?;
    for region in first.regions().iter().rev() {
        second.add_region(region.clone())?;
    }
    for marker in first.markers().iter().rev() {
        second.add_marker(marker.clone())?;
    }
    second.set_active_loop_region(Some("r-chorus-a"))?;
    assert_eq!(second.to_canonical_json(), json_a);
    Ok(())
}

#[test]
fn json_supports_unicode_escapes_and_surrogate_pairs() -> Result<(), MarkerRulerError> {
    let json = r##"{
        "schema_version": 1,
        "ppq": 960,
        "active_loop_region_id": null,
        "markers": [{
            "id": "m1",
            "name": "\u524d\u594f \uD83C\uDFB5",
            "position_ticks": 0,
            "kind": "intro",
            "category": "structure",
            "color": "#3b82f6",
            "notes": "引号\"与反斜杠\\"
        }],
        "regions": []
    }"##;
    let ruler = MarkerRuler::from_json(json)?;
    assert_eq!(ruler.markers()[0].name, "前奏 🎵");
    assert_eq!(ruler.markers()[0].color.to_hex(), "#3B82F6");
    assert_eq!(ruler.markers()[0].notes, "引号\"与反斜杠\\");
    Ok(())
}

#[test]
fn rejects_invalid_mutations_and_malformed_json_with_chinese_errors() -> Result<(), MarkerRulerError>
{
    let mut ruler = build_sample_ruler()?;
    let errors = [
        MarkerRuler::new(0).err(),
        ruler
            .add_marker(TimelineMarker::new(
                "m-intro",
                "重复",
                100,
                MarkerKind::Intro,
                MarkerCategory::Structure,
                MarkerColor::INTRO_DEFAULT,
                "",
            )?)
            .err(),
        ruler.set_active_loop_region(Some("r-intro")).err(),
        ruler.set_active_loop_region(Some("r-missing")).err(),
        MarkerColor::from_hex("3B82F6").err(),
        RangeRegion::new(
            "r-bad",
            "空区间",
            100,
            100,
            MarkerKind::Verse,
            MarkerCategory::Arrangement,
            MarkerColor::VERSE_DEFAULT,
            false,
            "",
        )
        .err(),
        MarkerRuler::from_json(
            r#"{"schema_version":2,"ppq":960,"active_loop_region_id":null,"markers":[],"regions":[]}"#,
        )
        .err(),
        MarkerRuler::from_json(
            r#"{"schema_version":1,"schema_version":1,"ppq":960,"active_loop_region_id":null,"markers":[],"regions":[]}"#,
        )
        .err(),
        MarkerRuler::from_json(
            r#"{"schema_version":1,"ppq":960,"extra":true,"active_loop_region_id":null,"markers":[],"regions":[]}"#,
        )
        .err(),
    ];

    for err in errors {
        let Some(err) = err else {
            panic!("预期应当返回错误");
        };
        let message = err.to_string();
        assert!(!message.is_empty());
        assert!(
            message
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
            "错误文案必须为简体中文：{message}"
        );
    }

    let removed = ruler.remove_region("r-chorus-a")?;
    assert_eq!(removed.id, "r-chorus-a");
    assert_eq!(ruler.resolve_loop_state(), LoopState::Disabled);
    Ok(())
}
