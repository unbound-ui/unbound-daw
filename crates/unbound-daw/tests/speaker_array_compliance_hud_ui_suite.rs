mod views {
    pub mod studio_theme {
        pub use unbound_daw::views::studio_theme::palette;
        pub use unbound_daw::views::studio_theme::ssot;
    }

    #[path = "../src/views/speaker_array_compliance_hud_ui/mod.rs"]
    pub mod speaker_array_compliance_hud_ui;
}

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::speaker_array_compliance_hud_ui::copy::{
    COPY_BINAURAL_ACTIVE, COPY_BINAURAL_BYPASSED, COPY_BINAURAL_NOTE_ACTIVE,
    COPY_BINAURAL_NOTE_BYPASSED, COPY_CHANNEL_FALLBACK, COPY_COL_CHANNEL, COPY_COL_DELAY,
    COPY_COL_MUTE, COPY_COL_PEAK, COPY_COL_POLARITY, COPY_COL_TRIM, COPY_EMPTY_SPEAKERS,
    COPY_HUD_SUBTITLE, COPY_HUD_TITLE, COPY_KPI_DELTA, COPY_KPI_INTEGRATED, COPY_KPI_TARGET,
    COPY_KPI_TRUE_PEAK, COPY_LAYOUT_FALLBACK, COPY_LEGEND_FAIL, COPY_LEGEND_PASS, COPY_LEGEND_WARN,
    COPY_POLARITY_INVERTED, COPY_POLARITY_NORMAL, COPY_STATE_ACTIVE, COPY_STATE_MUTED,
    format_db, format_dbtp, format_delay_ms, format_delta_lkfs, format_layout_badge, format_lkfs,
    format_rendered_count, format_signed_db,
};
use crate::views::speaker_array_compliance_hud_ui::model::{
    DELAY_MAX_MS, MIN_HUD_VIEWPORT_H, MIN_HUD_VIEWPORT_W, PEAK_MAX_DBFS, PEAK_MIN_DBFS,
    TRIM_MAX_DB, TRIM_MIN_DB, normalized_ratio, peak_level_compliance, sanitize_finite,
    sanitize_viewport_dim,
};
use crate::views::speaker_array_compliance_hud_ui::{
    ComplianceLevel, MAX_SPEAKER_HUD_PRIMITIVES, MAX_VISIBLE_SPEAKER_ROWS,
    SpeakerArrayComplianceHudViewModel, SpeakerHudRowView, UI_COPY_CATALOG,
    build_speaker_array_compliance_hud_draw_list, sample_9_1_6_view_model,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn collect_texts(cmds: &[Draw2dCommand]) -> Vec<String> {
    let mut texts = Vec::new();
    for cmd in cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text.clone());
        }
    }
    texts
}

fn contains_cjk(value: &str) -> bool {
    value
        .chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn assert_all_geometry_finite(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::RoundedRect {
                rect,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect.origin.x.is_finite());
                assert!(rect.origin.y.is_finite());
                assert!(rect.size.x.is_finite());
                assert!(rect.size.y.is_finite());
                assert!(rect.size.x >= 0.0);
                assert!(rect.size.y >= 0.0);
                assert!(stroke_width.is_finite());
                assert!(opacity.is_finite());
            }
            Draw2dCommand::Circle {
                center,
                radius,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(center.x.is_finite());
                assert!(center.y.is_finite());
                assert!(radius.is_finite());
                assert!(*radius >= 0.0);
                assert!(stroke_width.is_finite());
                assert!(opacity.is_finite());
            }
            Draw2dCommand::Line {
                start,
                end,
                width,
                opacity,
                ..
            } => {
                assert!(start.x.is_finite());
                assert!(start.y.is_finite());
                assert!(end.x.is_finite());
                assert!(end.y.is_finite());
                assert!(width.is_finite());
                assert!(opacity.is_finite());
            }
            Draw2dCommand::Text { text, .. } => {
                assert!(!text.contains("NaN"));
                assert!(!text.contains("inf"));
            }
            _ => {}
        }
    }
}

fn make_speaker(
    channel_label: &str,
    trim_gain_db: f32,
    delay_ms: f32,
    invert_polarity: bool,
    muted: bool,
    peak_dbfs: f32,
) -> SpeakerHudRowView {
    SpeakerHudRowView {
        channel_label: channel_label.to_string(),
        trim_gain_db,
        delay_ms,
        invert_polarity,
        muted,
        peak_dbfs,
    }
}

#[test]
fn four_themes_match_canvas_tokens_and_differ_pairwise() {
    let mut canvas_fills = Vec::with_capacity(DawThemeId::ALL.len());
    let mut rendered_sets = Vec::with_capacity(DawThemeId::ALL.len());

    for theme_id in DawThemeId::ALL {
        let vm = sample_9_1_6_view_model(theme_id);
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let (cmds, stats) = build_speaker_array_compliance_hud_draw_list(&vm, 1280.0, 820.0);

        assert!(!cmds.is_empty());
        assert_eq!(stats.theme_id, theme_id);
        assert_eq!(stats.primitive_count, cmds.len());
        assert_eq!(stats.rendered_speaker_rows, MAX_VISIBLE_SPEAKER_ROWS);
        assert!(stats.primitive_count <= MAX_SPEAKER_HUD_PRIMITIVES);
        assert_all_geometry_finite(&cmds);

        let first_ok = match cmds.first() {
            Some(Draw2dCommand::RoundedRect { fill, stroke, .. }) => {
                assert_eq!(*fill, tokens.surface.canvas.to_draw2d());
                assert_eq!(*stroke, Draw2dColor::Token(Token::NONE));
                canvas_fills.push(*fill);
                true
            }
            _ => false,
        };
        assert!(first_ok);
        rendered_sets.push(cmds);
    }

    assert_eq!(canvas_fills.len(), 4);
    for i in 0..canvas_fills.len() {
        for j in (i + 1)..canvas_fills.len() {
            assert_ne!(canvas_fills[i], canvas_fills[j]);
            assert_ne!(rendered_sets[i], rendered_sets[j]);
        }
    }
}

#[test]
fn nine_one_six_array_stays_within_primitive_budget_across_viewports() {
    let viewports = [(1024.0, 720.0), (1280.0, 820.0), (1920.0, 1080.0)];
    for (w, h) in viewports {
        let vm = sample_9_1_6_view_model(DawThemeId::Dark);
        assert_eq!(vm.speakers.len(), 16);
        let (cmds, stats) = build_speaker_array_compliance_hud_draw_list(&vm, w, h);
        assert_eq!(stats.rendered_speaker_rows, MAX_VISIBLE_SPEAKER_ROWS);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.primitive_count <= 950);
        assert!(stats.primitive_count <= MAX_SPEAKER_HUD_PRIMITIVES);

        let texts = collect_texts(&cmds);
        let expected_footer = format_rendered_count(MAX_VISIBLE_SPEAKER_ROWS, 16);
        assert!(texts.iter().any(|t| t == &expected_footer));
    }

    let vm_compact = sample_9_1_6_view_model(DawThemeId::Light);
    let (compact_cmds, compact_stats) = build_speaker_array_compliance_hud_draw_list(
        &vm_compact,
        MIN_HUD_VIEWPORT_W,
        MIN_HUD_VIEWPORT_H,
    );
    assert!(!compact_cmds.is_empty());
    assert_eq!(compact_stats.primitive_count, compact_cmds.len());
    assert!(compact_stats.rendered_speaker_rows <= MAX_VISIBLE_SPEAKER_ROWS);
    assert!(compact_stats.primitive_count <= MAX_SPEAKER_HUD_PRIMITIVES);
}

#[test]
fn overflow_speakers_are_truncated_to_max_rows_and_budget() {
    let mut vm = sample_9_1_6_view_model(DawThemeId::WarmAnalog);
    for idx in 0..16 {
        vm.speakers.push(make_speaker(
            &format!("扩展声道{idx}"),
            (idx as f32) * 0.25,
            (idx as f32) * 1.5,
            idx % 2 == 0,
            idx % 3 == 0,
            -24.0 + (idx as f32),
        ));
    }
    assert_eq!(vm.speakers.len(), 32);

    let (cmds, stats) = build_speaker_array_compliance_hud_draw_list(&vm, 1440.0, 960.0);
    assert_eq!(stats.rendered_speaker_rows, MAX_VISIBLE_SPEAKER_ROWS);
    assert_eq!(stats.primitive_count, cmds.len());
    assert!(stats.primitive_count <= 950);
    assert!(stats.primitive_count <= MAX_SPEAKER_HUD_PRIMITIVES);

    let texts = collect_texts(&cmds);
    let expected_footer = format_rendered_count(MAX_VISIBLE_SPEAKER_ROWS, 32);
    assert!(texts.iter().any(|t| t == &expected_footer));
    assert!(!texts.iter().any(|t| t == "扩展声道0"));
    assert!(!texts.iter().any(|t| t == "扩展声道15"));
}

#[test]
fn nan_and_degenerate_inputs_are_sanitized_without_non_finite_output() {
    assert_eq!(
        sanitize_viewport_dim(f32::NAN, MIN_HUD_VIEWPORT_W),
        MIN_HUD_VIEWPORT_W
    );
    assert_eq!(
        sanitize_viewport_dim(f32::INFINITY, MIN_HUD_VIEWPORT_H),
        MIN_HUD_VIEWPORT_H
    );
    assert_eq!(
        sanitize_viewport_dim(-120.0, MIN_HUD_VIEWPORT_W),
        MIN_HUD_VIEWPORT_W
    );
    assert_eq!(
        sanitize_viewport_dim(320.0, MIN_HUD_VIEWPORT_W),
        MIN_HUD_VIEWPORT_W
    );
    assert_eq!(sanitize_viewport_dim(1280.0, MIN_HUD_VIEWPORT_W), 1280.0);

    assert_eq!(sanitize_finite(f32::NAN, -24.0), -24.0);
    assert_eq!(sanitize_finite(f32::INFINITY, -24.0), -24.0);
    assert_eq!(sanitize_finite(f32::NEG_INFINITY, -24.0), -24.0);
    assert_eq!(sanitize_finite(-18.5, -24.0), -18.5);

    assert_eq!(normalized_ratio(f32::NAN, TRIM_MIN_DB, TRIM_MAX_DB), 0.0);
    assert_eq!(normalized_ratio(f32::INFINITY, 0.0, DELAY_MAX_MS), 0.0);
    assert_eq!(
        normalized_ratio(-50.0, PEAK_MIN_DBFS, PEAK_MAX_DBFS),
        normalized_ratio(-50.0, -60.0, 0.0)
    );
    assert_eq!(normalized_ratio(10.0, 10.0, 10.0), 0.0);
    assert_eq!(normalized_ratio(5.0, 10.0, 2.0), 0.0);
    assert_eq!(normalized_ratio(f32::NAN, 0.0, f32::INFINITY), 0.0);

    assert_eq!(peak_level_compliance(f32::NAN), ComplianceLevel::Pass);
    assert_eq!(
        peak_level_compliance(f32::NEG_INFINITY),
        ComplianceLevel::Pass
    );
    assert_eq!(peak_level_compliance(-6.0), ComplianceLevel::Pass);
    assert_eq!(peak_level_compliance(-5.9), ComplianceLevel::Warning);
    assert_eq!(peak_level_compliance(-1.0), ComplianceLevel::Warning);
    assert_eq!(peak_level_compliance(-0.9), ComplianceLevel::Fail);

    assert_eq!(format_lkfs(f32::NAN), "0.0 响度单位");
    assert_eq!(format_delta_lkfs(f32::NAN, f32::INFINITY), "+0.0 响度单位");
    assert_eq!(format_dbtp(f32::NEG_INFINITY), "0.0 真峰值分贝");
    assert_eq!(format_signed_db(f32::NAN), "+0.0 分贝");
    assert_eq!(format_db(f32::INFINITY), "0.0 分贝");
    assert_eq!(format_delay_ms(f32::NAN), "0.00 毫秒");
    assert_eq!(format_delay_ms(-4.25), "0.00 毫秒");

    let vm = SpeakerArrayComplianceHudViewModel {
        theme_id: DawThemeId::HighContrast,
        layout_label: "   ".to_string(),
        integrated_lkfs: f32::NAN,
        target_lkfs: f32::INFINITY,
        true_peak_dbtp: f32::NEG_INFINITY,
        compliance: ComplianceLevel::Fail,
        binaural_bypassed: true,
        speakers: vec![
            make_speaker("   ", f32::NAN, f32::NAN, true, false, f32::NAN),
            make_speaker("测试声道", f32::NEG_INFINITY, -99.0, false, true, f32::INFINITY),
        ],
    };

    let (cmds, stats) =
        build_speaker_array_compliance_hud_draw_list(&vm, f32::NAN, f32::NEG_INFINITY);
    assert!(!cmds.is_empty());
    assert_eq!(stats.primitive_count, cmds.len());
    assert_eq!(stats.rendered_speaker_rows, 2);
    assert!(stats.primitive_count <= MAX_SPEAKER_HUD_PRIMITIVES);
    assert_all_geometry_finite(&cmds);

    let texts = collect_texts(&cmds);
    let expected_layout = format_layout_badge("");
    assert!(texts.iter().any(|t| t == &expected_layout));
    assert!(texts.iter().any(|t| t.contains(COPY_LAYOUT_FALLBACK)));
    assert!(texts.iter().any(|t| t == COPY_CHANNEL_FALLBACK));
    assert!(texts.iter().any(|t| t == COPY_POLARITY_INVERTED));
    assert!(texts.iter().any(|t| t == COPY_POLARITY_NORMAL));
    assert!(texts.iter().any(|t| t == COPY_STATE_ACTIVE));
    assert!(texts.iter().any(|t| t == COPY_STATE_MUTED));
}

#[test]
fn simplified_chinese_copy_catalog_and_rendered_strings_are_valid() {
    assert_eq!(UI_COPY_CATALOG.len(), 37);
    let mut seen = Vec::with_capacity(UI_COPY_CATALOG.len());
    for entry in UI_COPY_CATALOG {
        let trimmed = entry.trim();
        assert!(!trimmed.is_empty());
        assert!(contains_cjk(trimmed));
        assert!(!trimmed.chars().any(|ch| ch.is_ascii_alphabetic()));
        if !seen.contains(&trimmed) {
            seen.push(trimmed);
        }
    }
    assert_eq!(seen.len(), 36);
    assert_eq!(COPY_COL_MUTE, COPY_STATE_MUTED);

    let forbidden_trad = [
        '揚', '聲', '陣', '準', '監', '測', '時', '電', '調', '極', '視', '圖', '當', '響',
        '雙', '聽', '啟', '頭', '關', '傳', '遞', '驗', '綜', '標', '貝', '單', '靜', '沒',
        '顯', '數', '據', '閾', '預', '線', '繪', '製', '狀', '態',
    ];
    for entry in UI_COPY_CATALOG {
        for trad in forbidden_trad {
            assert!(!entry.contains(trad));
        }
    }

    for level in [
        ComplianceLevel::Pass,
        ComplianceLevel::Warning,
        ComplianceLevel::Fail,
    ] {
        assert!(UI_COPY_CATALOG.contains(&level.label_zh()));
    }

    let vm_active = sample_9_1_6_view_model(DawThemeId::Dark);
    let (active_cmds, _) = build_speaker_array_compliance_hud_draw_list(&vm_active, 1280.0, 820.0);
    let active_texts = collect_texts(&active_cmds);
    let required_common = [
        COPY_HUD_TITLE,
        COPY_HUD_SUBTITLE,
        COPY_KPI_INTEGRATED,
        COPY_KPI_TARGET,
        COPY_KPI_DELTA,
        COPY_KPI_TRUE_PEAK,
        COPY_COL_CHANNEL,
        COPY_COL_TRIM,
        COPY_COL_DELAY,
        COPY_COL_POLARITY,
        COPY_COL_MUTE,
        COPY_COL_PEAK,
        COPY_LEGEND_PASS,
        COPY_LEGEND_WARN,
        COPY_LEGEND_FAIL,
        COPY_BINAURAL_ACTIVE,
        COPY_BINAURAL_NOTE_ACTIVE,
    ];
    for expected in required_common {
        assert!(active_texts.iter().any(|t| t == expected));
    }

    let mut vm_bypass = vm_active;
    vm_bypass.binaural_bypassed = true;
    vm_bypass.speakers.clear();
    let (bypass_cmds, bypass_stats) =
        build_speaker_array_compliance_hud_draw_list(&vm_bypass, 1120.0, 720.0);
    assert_eq!(bypass_stats.rendered_speaker_rows, 0);
    let bypass_texts = collect_texts(&bypass_cmds);
    assert!(bypass_texts.iter().any(|t| t == COPY_BINAURAL_BYPASSED));
    assert!(bypass_texts.iter().any(|t| t == COPY_BINAURAL_NOTE_BYPASSED));
    assert!(bypass_texts.iter().any(|t| t == COPY_EMPTY_SPEAKERS));
}

#[test]
fn compliance_levels_and_binaural_states_produce_distinct_draw_lists() {
    let mut pass_vm = sample_9_1_6_view_model(DawThemeId::Dark);
    pass_vm.compliance = ComplianceLevel::Pass;
    pass_vm.binaural_bypassed = false;

    let mut warn_vm = pass_vm.clone();
    warn_vm.compliance = ComplianceLevel::Warning;

    let mut fail_vm = pass_vm.clone();
    fail_vm.compliance = ComplianceLevel::Fail;

    let mut bypass_vm = pass_vm.clone();
    bypass_vm.binaural_bypassed = true;

    let (pass_cmds, _) = build_speaker_array_compliance_hud_draw_list(&pass_vm, 1280.0, 820.0);
    let (warn_cmds, _) = build_speaker_array_compliance_hud_draw_list(&warn_vm, 1280.0, 820.0);
    let (fail_cmds, _) = build_speaker_array_compliance_hud_draw_list(&fail_vm, 1280.0, 820.0);
    let (bypass_cmds, _) = build_speaker_array_compliance_hud_draw_list(&bypass_vm, 1280.0, 820.0);

    assert_ne!(pass_cmds, warn_cmds);
    assert_ne!(warn_cmds, fail_cmds);
    assert_ne!(pass_cmds, fail_cmds);
    assert_ne!(pass_cmds, bypass_cmds);
}

#[test]
fn transparent_strokes_use_token_none_and_zero_redlines() {
    let vm = sample_9_1_6_view_model(DawThemeId::Dark);
    let (cmds, _) = build_speaker_array_compliance_hud_draw_list(&vm, 1280.0, 820.0);
    let token_none_count = cmds
        .iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::RoundedRect { stroke, .. } | Draw2dCommand::Circle { stroke, .. } => {
                *stroke == Draw2dColor::Token(Token::NONE)
            }
            _ => false,
        })
        .count();
    assert!(token_none_count > 0);

    let self_src = include_str!("speaker_array_compliance_hud_ui_suite.rs");
    let forbidden = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Draw2dColor::", "Rgba"),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];
    for needle in forbidden {
        assert!(!self_src.contains(needle));
    }
}
