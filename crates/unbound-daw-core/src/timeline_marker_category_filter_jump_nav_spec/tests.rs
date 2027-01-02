use super::*;

fn make_marker(
    id: u64,
    tick: u64,
    name: &str,
    category: MarkerCategory,
    color: MarkerColorTag,
    pinned: bool,
) -> TimelineMarker {
    TimelineMarker {
        id,
        tick,
        name: name.to_string(),
        category,
        color,
        pinned,
    }
}

fn sample_navigator() -> MarkerNavigator {
    let mut nav = MarkerNavigator::new();
    let red = MarkerColorTag::from_rgb(220, 40, 40);
    let blue = MarkerColorTag::from_rgb(30, 110, 230);
    let green = MarkerColorTag::from_rgb(40, 180, 90);

    let items = [
        make_marker(1, 480, "Intro", MarkerCategory::Section, red, true),
        make_marker(2, 960, "Cue A", MarkerCategory::Cue, blue, false),
        make_marker(3, 1440, "Tempo 128", MarkerCategory::Tempo, green, false),
        make_marker(4, 1920, "Verse 1", MarkerCategory::Section, red, false),
        make_marker(5, 2400, "Lyrics Hook", MarkerCategory::Lyrics, blue, true),
        make_marker(6, 2880, "Take 3 OK", MarkerCategory::TakeNote, green, false),
        make_marker(7, 3360, "Bridge", MarkerCategory::Custom, red, true),
    ];

    for item in items {
        let added = nav.insert_marker(item);
        assert!(added.is_ok());
    }
    nav
}

#[test]
fn category_labels_and_hex_color_work() {
    assert_eq!(MarkerCategory::Section.label_zh(), "段落");
    assert_eq!(MarkerCategory::Cue.label_zh(), "提示点");
    assert_eq!(MarkerCategory::Tempo.label_zh(), "速度");
    assert_eq!(MarkerCategory::Lyrics.label_zh(), "歌词");
    assert_eq!(MarkerCategory::TakeNote.label_zh(), "录音备注");
    assert_eq!(MarkerCategory::Custom.label_zh(), "自定义");

    let c1 = MarkerColorTag::from_rgb(220, 40, 40);
    let c2 = MarkerColorTag::from_rgb(224, 42, 38);
    assert_eq!(c1.hex_code(), "#DC2828");
    assert!(c1.matches(c2, 4));
    assert!(!c1.matches(c2, 2));
}

#[test]
fn insert_validation_and_removal_work() {
    let mut nav = MarkerNavigator::default();
    let red = MarkerColorTag::from_rgb(255, 0, 0);

    let err_empty = nav.insert_marker(make_marker(1, 0, "   ", MarkerCategory::Cue, red, false));
    assert_eq!(err_empty, Err(MarkerNavError::EmptyMarkerName(1)));
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("名称不能为空"));
    }

    assert!(
        nav.insert_marker(make_marker(1, 100, "Start", MarkerCategory::Cue, red, true))
            .is_ok()
    );
    let err_dup = nav.insert_marker(make_marker(1, 200, "Dup", MarkerCategory::Cue, red, false));
    assert_eq!(err_dup, Err(MarkerNavError::DuplicateMarkerId(1)));
    if let Err(err) = err_dup {
        assert!(err.to_string().contains("编号重复"));
    }

    assert!(nav.marker(1).is_some());
    assert!(nav.set_active_marker(1).is_ok());
    assert_eq!(nav.active_marker_id(), Some(1));
    assert_eq!(
        nav.set_active_marker(99),
        Err(MarkerNavError::MarkerNotFound(99))
    );

    let removed = nav.remove_marker(1);
    assert!(removed.is_ok());
    assert_eq!(nav.active_marker_id(), None);
    assert_eq!(nav.remove_marker(1), Err(MarkerNavError::MarkerNotFound(1)));
}

#[test]
fn filter_include_exclude_color_pinned_and_search() {
    let mut nav = sample_navigator();
    assert_eq!(nav.filtered_markers().len(), 7);
    assert_eq!(nav.filter().category_mode(), FilterMode::ShowAll);

    nav.filter_mut()
        .set_category_mode(FilterMode::IncludeSelected);
    assert!(nav.filter_mut().toggle_category(MarkerCategory::Section));
    assert!(nav.filter_mut().toggle_category(MarkerCategory::Custom));
    assert_eq!(nav.filter().selected_categories().len(), 2);
    assert_eq!(nav.filtered_markers().len(), 3);

    assert!(!nav.filter_mut().toggle_category(MarkerCategory::Custom));
    assert_eq!(nav.filtered_markers().len(), 2);

    nav.filter_mut()
        .set_category_mode(FilterMode::ExcludeSelected);
    assert_eq!(nav.filtered_markers().len(), 5);

    nav.filter_mut().clear_categories();
    assert_eq!(nav.filtered_markers().len(), 7);

    let tol_err = nav
        .filter_mut()
        .set_color_filter(MarkerColorTag::from_rgb(220, 40, 40), 100);
    assert_eq!(tol_err, Err(MarkerNavError::InvalidColorTolerance(100)));

    assert!(
        nav.filter_mut()
            .set_color_filter(MarkerColorTag::from_rgb(220, 40, 40), 5)
            .is_ok()
    );
    assert!(nav.filter().color_filter().is_some());
    assert_eq!(nav.filtered_markers().len(), 3);

    nav.filter_mut().set_pinned_only(true);
    assert!(nav.filter().pinned_only());
    assert_eq!(nav.filtered_markers().len(), 2);

    nav.filter_mut().set_search_query("  bridge ");
    assert_eq!(nav.filter().search_query(), "bridge");
    assert_eq!(nav.filtered_markers().len(), 1);
    assert_eq!(nav.filtered_markers()[0].id, 7);

    nav.filter_mut().clear_color_filter();
    assert!(nav.filter().color_filter().is_none());
    nav.filter_mut().reset();
    assert_eq!(nav.filtered_markers().len(), 7);
}

#[test]
fn jump_next_prev_wrap_and_no_wrap() {
    let mut nav = sample_navigator();
    assert!(nav.wrap_around());

    let r1 = nav.jump(0, JumpScope::Filtered, NavDirection::Next);
    assert!(r1.is_ok());
    if let Ok(res) = r1 {
        assert_eq!(res.target_id, 1);
        assert_eq!(res.target_tick, 480);
        assert!(!res.wrapped);
        assert_eq!(res.match_index, 0);
        assert_eq!(res.total_matches, 7);
        assert_eq!(res.category, MarkerCategory::Section);
        assert_eq!(res.color, MarkerColorTag::from_rgb(220, 40, 40));
    }

    let r_wrap_next = nav.jump(3360, JumpScope::Filtered, NavDirection::Next);
    assert!(r_wrap_next.is_ok());
    if let Ok(res) = r_wrap_next {
        assert_eq!(res.target_id, 1);
        assert!(res.wrapped);
    }

    let r_wrap_prev = nav.jump(480, JumpScope::Filtered, NavDirection::Previous);
    assert!(r_wrap_prev.is_ok());
    if let Ok(res) = r_wrap_prev {
        assert_eq!(res.target_id, 7);
        assert!(res.wrapped);
    }

    nav.set_wrap_around(false);
    assert!(!nav.wrap_around());
    let no_match_next = nav.jump(3360, JumpScope::Filtered, NavDirection::Next);
    assert_eq!(no_match_next, Err(MarkerNavError::NoMatchingMarkers));
    let no_match_prev = nav.jump(480, JumpScope::Filtered, NavDirection::Previous);
    assert_eq!(no_match_prev, Err(MarkerNavError::NoMatchingMarkers));
    assert!(!nav.history().is_empty());
}

#[test]
fn same_color_and_same_category_navigation_work() {
    let mut nav = sample_navigator();
    let no_ref = nav.jump(0, JumpScope::SameColor, NavDirection::Next);
    assert_eq!(no_ref, Err(MarkerNavError::NoReferenceMarker));
    if let Err(err) = no_ref {
        assert!(err.to_string().contains("参考标记点"));
    }

    assert!(nav.set_active_marker(1).is_ok());
    let same_colors = nav.same_color_markers(1);
    assert!(same_colors.is_ok());
    if let Ok(list) = same_colors {
        assert_eq!(list.len(), 3);
    }

    let next_color = nav.jump(480, JumpScope::SameColor, NavDirection::Next);
    assert!(next_color.is_ok());
    if let Ok(res) = next_color {
        assert_eq!(res.target_id, 4);
    }

    let same_cats = nav.same_category_markers(1);
    assert!(same_cats.is_ok());
    if let Ok(list) = same_cats {
        assert_eq!(list.len(), 2);
    }

    let prev_cat = nav.jump(1920, JumpScope::SameCategory, NavDirection::Previous);
    assert!(prev_cat.is_ok());
    if let Ok(res) = prev_cat {
        assert_eq!(res.target_id, 1);
    }

    let cat_counts = nav.category_counts();
    assert_eq!(cat_counts.get(&MarkerCategory::Section), Some(&2));
    let color_counts = nav.color_counts();
    assert_eq!(
        color_counts.get(&MarkerColorTag::from_rgb(220, 40, 40)),
        Some(&3)
    );
}

#[test]
fn shortcuts_registry_and_execution_work() {
    let mut nav = sample_navigator();
    let default_registry = ShortcutBindingRegistry::default();
    assert_eq!(default_registry.bindings().len(), 8);

    let key_next = ShortcutKey::new(false, false, false, "m");
    let key_prev = ShortcutKey::new(false, true, false, "m");
    let key_next_color = ShortcutKey::new(true, false, false, "m");
    let key_prev_color = ShortcutKey::new(true, true, false, "m");
    let key_next_cat = ShortcutKey::new(false, false, true, "m");
    let key_prev_cat = ShortcutKey::new(false, true, true, "m");
    let key_wrap = ShortcutKey::new(true, false, true, "l");
    let key_reset = ShortcutKey::new(true, true, true, "r");

    let r1 = nav.execute_shortcut(0, &key_next);
    assert!(matches!(r1, Ok(Some(res)) if res.target_id == 1));
    let r2 = nav.execute_shortcut(960, &key_prev);
    assert!(matches!(r2, Ok(Some(res)) if res.target_id == 1));
    let r3 = nav.execute_shortcut(480, &key_next_color);
    assert!(matches!(r3, Ok(Some(res)) if res.target_id == 4));
    let r4 = nav.execute_shortcut(1920, &key_prev_color);
    assert!(matches!(r4, Ok(Some(res)) if res.target_id == 1));
    let r5 = nav.execute_shortcut(480, &key_next_cat);
    assert!(matches!(r5, Ok(Some(res)) if res.target_id == 4));
    let r6 = nav.execute_shortcut(1920, &key_prev_cat);
    assert!(matches!(r6, Ok(Some(res)) if res.target_id == 1));

    assert!(nav.wrap_around());
    assert_eq!(nav.execute_shortcut(0, &key_wrap), Ok(None));
    assert!(!nav.wrap_around());

    nav.filter_mut().set_pinned_only(true);
    assert_eq!(nav.execute_shortcut(0, &key_reset), Ok(None));
    assert!(!nav.filter().pinned_only());

    let dup_bind = nav
        .shortcuts_mut()
        .bind(key_next.clone(), ShortcutAction::ResetFilter);
    assert!(matches!(
        dup_bind,
        Err(MarkerNavError::DuplicateShortcut(_))
    ));
    if let Err(err) = dup_bind {
        assert!(err.to_string().contains("快捷键已被占用"));
    }

    assert_eq!(
        nav.shortcuts_mut().unbind(&key_next),
        Some(ShortcutAction::JumpNextFiltered)
    );
    let unknown = nav.execute_shortcut(0, &key_next);
    assert!(matches!(unknown, Err(MarkerNavError::UnknownShortcut(_))));
    if let Err(err) = unknown {
        assert!(err.to_string().contains("未绑定"));
    }
    assert!(
        nav.shortcuts_mut()
            .bind(key_next, ShortcutAction::JumpNextFiltered)
            .is_ok()
    );
    assert_eq!(nav.shortcuts().bindings().len(), 8);
}

#[test]
fn history_is_bounded_and_error_display_is_chinese() {
    let mut nav = sample_navigator();
    let mut tick = 0;
    for _ in 0..40 {
        let jumped = nav.jump(tick, JumpScope::Filtered, NavDirection::Next);
        assert!(jumped.is_ok());
        if let Ok(res) = jumped {
            tick = res.target_tick;
        }
    }
    assert_eq!(nav.history().len(), 32);

    let errors = [
        MarkerNavError::DuplicateMarkerId(1).to_string(),
        MarkerNavError::MarkerNotFound(2).to_string(),
        MarkerNavError::EmptyMarkerName(3).to_string(),
        MarkerNavError::InvalidColorTolerance(99).to_string(),
        MarkerNavError::NoMatchingMarkers.to_string(),
        MarkerNavError::NoReferenceMarker.to_string(),
        MarkerNavError::DuplicateShortcut("M".to_string()).to_string(),
        MarkerNavError::UnknownShortcut("X".to_string()).to_string(),
    ];
    for msg in errors {
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}
