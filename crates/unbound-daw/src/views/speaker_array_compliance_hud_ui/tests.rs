use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::speaker_array_compliance_hud_ui::{
    ComplianceLevel, MAX_SPEAKER_HUD_PRIMITIVES, MAX_VISIBLE_SPEAKER_ROWS,
    SpeakerArrayComplianceHudViewModel, SpeakerHudRowView, UI_COPY_CATALOG,
    build_speaker_array_compliance_hud_draw_list, sample_9_1_6_view_model,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese_only() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn all_four_themes_render_without_panic_and_track_theme_id() {
    for theme_id in DawThemeId::ALL {
        let vm = sample_9_1_6_view_model(theme_id);
        let (cmds, stats) = build_speaker_array_compliance_hud_draw_list(&vm, 1120.0, 760.0);
        assert!(!cmds.is_empty());
        assert_eq!(stats.primitive_count, cmds.len());
        assert_eq!(stats.theme_id, theme_id);
        assert!(stats.primitive_count <= MAX_SPEAKER_HUD_PRIMITIVES);
    }
}

#[test]
fn nine_one_six_sixteen_channels_stay_within_primitive_budget() {
    let vm = sample_9_1_6_view_model(DawThemeId::Dark);
    assert_eq!(vm.speakers.len(), 16);
    let (cmds, stats) = build_speaker_array_compliance_hud_draw_list(&vm, 1280.0, 820.0);
    assert_eq!(stats.rendered_speaker_rows, MAX_VISIBLE_SPEAKER_ROWS);
    assert_eq!(stats.primitive_count, cmds.len());
    assert!(stats.primitive_count <= MAX_SPEAKER_HUD_PRIMITIVES);
}

#[test]
fn extra_speakers_beyond_sixteen_are_capped_to_max_visible_rows() {
    let mut vm = sample_9_1_6_view_model(DawThemeId::WarmAnalog);
    for idx in 0..8 {
        vm.speakers.push(SpeakerHudRowView {
            channel_label: format!("扩展声道{idx}"),
            trim_gain_db: 0.0,
            delay_ms: 4.0,
            invert_polarity: false,
            muted: false,
            peak_dbfs: -12.0,
        });
    }
    let (cmds, stats) = build_speaker_array_compliance_hud_draw_list(&vm, 1280.0, 900.0);
    assert_eq!(stats.rendered_speaker_rows, MAX_VISIBLE_SPEAKER_ROWS);
    assert!(cmds.len() <= MAX_SPEAKER_HUD_PRIMITIVES);
}

#[test]
fn empty_speaker_list_renders_gracefully() {
    let vm = SpeakerArrayComplianceHudViewModel {
        theme_id: DawThemeId::Light,
        layout_label: "5.1".to_string(),
        integrated_lkfs: -24.0,
        target_lkfs: -24.0,
        true_peak_dbtp: -3.2,
        compliance: ComplianceLevel::Pass,
        binaural_bypassed: true,
        speakers: Vec::new(),
    };
    let (cmds, stats) = build_speaker_array_compliance_hud_draw_list(&vm, 900.0, 520.0);
    assert!(!cmds.is_empty());
    assert_eq!(stats.rendered_speaker_rows, 0);
    assert_eq!(stats.primitive_count, cmds.len());
    assert!(stats.primitive_count <= MAX_SPEAKER_HUD_PRIMITIVES);
}

#[test]
fn degenerate_and_non_finite_inputs_do_not_panic() {
    let vm = SpeakerArrayComplianceHudViewModel {
        theme_id: DawThemeId::HighContrast,
        layout_label: String::new(),
        integrated_lkfs: f32::NAN,
        target_lkfs: f32::INFINITY,
        true_peak_dbtp: f32::NEG_INFINITY,
        compliance: ComplianceLevel::Fail,
        binaural_bypassed: true,
        speakers: vec![SpeakerHudRowView {
            channel_label: String::new(),
            trim_gain_db: f32::NAN,
            delay_ms: -5.0,
            invert_polarity: true,
            muted: false,
            peak_dbfs: f32::INFINITY,
        }],
    };
    let (cmds, stats) = build_speaker_array_compliance_hud_draw_list(&vm, f32::NAN, -10.0);
    assert!(!cmds.is_empty());
    assert_eq!(stats.primitive_count, cmds.len());
    assert!(stats.primitive_count <= MAX_SPEAKER_HUD_PRIMITIVES);
}

#[test]
fn compliance_levels_and_binaural_bypass_render_distinct_outputs() {
    let mut pass_vm = sample_9_1_6_view_model(DawThemeId::Dark);
    pass_vm.compliance = ComplianceLevel::Pass;
    pass_vm.binaural_bypassed = false;

    let mut warn_vm = pass_vm.clone();
    warn_vm.compliance = ComplianceLevel::Warning;
    warn_vm.binaural_bypassed = true;

    let mut fail_vm = pass_vm.clone();
    fail_vm.compliance = ComplianceLevel::Fail;
    fail_vm.binaural_bypassed = true;

    let (pass_cmds, _) = build_speaker_array_compliance_hud_draw_list(&pass_vm, 1120.0, 760.0);
    let (warn_cmds, _) = build_speaker_array_compliance_hud_draw_list(&warn_vm, 1120.0, 760.0);
    let (fail_cmds, _) = build_speaker_array_compliance_hud_draw_list(&fail_vm, 1120.0, 760.0);

    assert_ne!(pass_cmds, warn_cmds);
    assert_ne!(warn_cmds, fail_cmds);
}

#[test]
fn all_four_themes_produce_distinct_backgrounds() {
    let mut first_fills = Vec::with_capacity(DawThemeId::ALL.len());
    for theme_id in DawThemeId::ALL {
        let vm = sample_9_1_6_view_model(theme_id);
        let (cmds, _) = build_speaker_array_compliance_hud_draw_list(&vm, 1120.0, 760.0);
        if let Some(Draw2dCommand::RoundedRect { fill, stroke, .. }) = cmds.first() {
            assert_eq!(*stroke, Draw2dColor::Token(Token::NONE));
            first_fills.push(*fill);
        } else {
            assert!(false);
        }
    }
    for i in 0..first_fills.len() {
        for j in (i + 1)..first_fills.len() {
            assert_ne!(first_fills[i], first_fills[j]);
        }
    }
}

#[test]
fn rendered_commands_use_token_none_for_transparent_strokes() {
    let vm = sample_9_1_6_view_model(DawThemeId::Dark);
    let (cmds, _) = build_speaker_array_compliance_hud_draw_list(&vm, 1120.0, 760.0);
    let token_none_strokes = cmds
        .iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::RoundedRect { stroke, .. } | Draw2dCommand::Circle { stroke, .. } => {
                *stroke == Draw2dColor::Token(Token::NONE)
            }
            _ => false,
        })
        .count();
    assert!(token_none_strokes > 0);
}

#[test]
fn source_files_satisfy_zero_redline_constraints() {
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("model.rs"),
        include_str!("render.rs"),
    ];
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
    for src in sources {
        for needle in forbidden {
            assert!(!src.contains(needle));
        }
    }
}
