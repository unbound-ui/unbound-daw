use crate::views::ifb_tally_monitor_ui::{
    Draw2dScene, IFB_TALLY_UI_MAX_PRIMITIVES, INTERCOM_COMBINED_UI_MAX_PRIMITIVES,
    IfbMonitorCardVm, IfbTallyMonitorViewModel, TallyBadgeKind, UI_COPY_CATALOG, lookup_copy,
    render_ifb_tally_monitor_scene,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn make_full_load_vm(all_flags_active: bool) -> IfbTallyMonitorViewModel {
    let mut cards = Vec::with_capacity(16);
    for idx in 0..16 {
        let tally = match idx % 4 {
            0 => TallyBadgeKind::OffAir,
            1 => TallyBadgeKind::PreviewGreen,
            2 => TallyBadgeKind::OnAirRed,
            _ => TallyBadgeKind::RehearsalAmber,
        };
        let active_interrupter_label = if all_flags_active || idx % 2 == 0 {
            Some(format!("导播台 {}", idx + 1))
        } else {
            None
        };
        cards.push(IfbMonitorCardVm {
            channel_id: format!("IFB-{:02}", idx + 1),
            talent_name: format!("主持人 {}", idx + 1),
            studio_room: String::from("一号演播厅"),
            active_interrupter_label,
            program_level_norm: 0.25 + (idx as f32) * 0.045,
            duck_reduction_norm: if all_flags_active || idx % 3 == 0 {
                0.55
            } else {
                0.0
            },
            tally,
            speaker_muted_by_tally: all_flags_active || tally == TallyBadgeKind::OnAirRed,
            interlock_blocked: all_flags_active || idx % 5 == 0,
            feedback_guard_active: all_flags_active || idx % 4 == 2,
        });
    }
    IfbTallyMonitorViewModel {
        show_name: String::from("晚间新闻直播间"),
        on_air_count: 4,
        active_interrupt_count: if all_flags_active { 16 } else { 8 },
        alert_count: if all_flags_active { 16 } else { 4 },
        cards,
        selected_channel_id: Some(String::from("IFB-03")),
    }
}

#[test]
fn ifb_tally_ui_primitive_budget_and_combined_cap() {
    let vm = make_full_load_vm(false);
    let w4_budget_max = 1150usize;
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let mut scene = Draw2dScene::new();
        let stats =
            render_ifb_tally_monitor_scene(&mut scene, 1280.0, 760.0, theme_id, tokens, &vm);
        assert_eq!(stats.rendered_cards, 16);
        assert!(stats.primitive_count > 0);
        assert!(stats.primitive_count <= IFB_TALLY_UI_MAX_PRIMITIVES);
        assert!(stats.within_budget);
        assert_eq!(stats.primitive_count, scene.len());
        let combined = w4_budget_max + stats.primitive_count;
        assert!(combined <= 2100);
        assert!(combined <= INTERCOM_COMBINED_UI_MAX_PRIMITIVES);
    }
}

#[test]
fn ifb_tally_ui_empty_and_non_finite_values_stay_safe() {
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let empty_vm = IfbTallyMonitorViewModel::default();
    let mut empty_scene = Draw2dScene::new();
    let empty_stats = render_ifb_tally_monitor_scene(
        &mut empty_scene,
        f32::NAN,
        f32::INFINITY,
        DawThemeId::Dark,
        tokens,
        &empty_vm,
    );
    assert_eq!(empty_stats.rendered_cards, 0);
    assert!(empty_stats.within_budget);

    let bad_vm = IfbTallyMonitorViewModel {
        show_name: String::from("异常测试"),
        on_air_count: 1,
        active_interrupt_count: 1,
        alert_count: 1,
        cards: vec![IfbMonitorCardVm {
            channel_id: String::from("IFB-99"),
            talent_name: String::from("连线嘉宾"),
            studio_room: String::from("二号演播厅"),
            active_interrupter_label: Some(String::from("总控")),
            program_level_norm: f32::NAN,
            duck_reduction_norm: f32::NEG_INFINITY,
            tally: TallyBadgeKind::OnAirRed,
            speaker_muted_by_tally: true,
            interlock_blocked: true,
            feedback_guard_active: true,
        }],
        selected_channel_id: Some(String::from("IFB-99")),
    };
    let mut bad_scene = Draw2dScene::new();
    let bad_stats = render_ifb_tally_monitor_scene(
        &mut bad_scene,
        900.0,
        600.0,
        DawThemeId::HighContrast,
        StudioThemeTokens::for_theme(DawThemeId::HighContrast),
        &bad_vm,
    );
    assert_eq!(bad_stats.rendered_cards, 1);
    assert!(bad_stats.within_budget);
}

#[test]
fn ui_copy_catalog_is_complete_and_simplified_chinese() {
    assert_eq!(UI_COPY_CATALOG.len(), 14);
    for &(key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert_eq!(lookup_copy(key), value);
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
            "文案必须包含简体中文: {key}"
        );
        assert!(
            !value.chars().any(|ch| ch.is_ascii_alphabetic()),
            "文案不得包含英文字母: {key}"
        );
    }
}

#[test]
fn rendered_commands_never_contain_rgba_literal() {
    let vm = make_full_load_vm(true);
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let mut scene = Draw2dScene::new();
        let stats =
            render_ifb_tally_monitor_scene(&mut scene, 1280.0, 760.0, theme_id, tokens, &vm);
        assert!(stats.within_budget);
        for cmd in &scene.commands {
            let debug_text = format!("{cmd:?}");
            assert!(!debug_text.contains("Rgba("));
        }
    }
}

#[test]
fn tally_badge_labels_match_catalog() {
    assert_eq!(TallyBadgeKind::OffAir.label_zh(), "待机未播出");
    assert_eq!(TallyBadgeKind::PreviewGreen.label_zh(), "预监就绪");
    assert_eq!(TallyBadgeKind::OnAirRed.label_zh(), "正在直播红灯");
    assert_eq!(TallyBadgeKind::RehearsalAmber.label_zh(), "彩排模式");
}

#[test]
fn worst_case_all_badges_active_stays_within_budget() {
    let vm = make_full_load_vm(true);
    let tokens = StudioThemeTokens::for_theme(DawThemeId::WarmAnalog);
    let mut scene = Draw2dScene::new();
    let stats = render_ifb_tally_monitor_scene(
        &mut scene,
        1440.0,
        900.0,
        DawThemeId::WarmAnalog,
        tokens,
        &vm,
    );
    assert_eq!(stats.rendered_cards, 16);
    assert!(stats.primitive_count <= IFB_TALLY_UI_MAX_PRIMITIVES);
    assert!(stats.within_budget);
}
