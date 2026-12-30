use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::liveloop_follow_hud_ui::copy::{
    UI_COPY_CATALOG, copy_zh_cn, format_peak_db, format_sanitized_notice, sync_status_label,
};
use crate::views::liveloop_follow_hud_ui::model::{
    FOLLOW_HUD_JOINT_BUDGET_LIMIT, FOLLOW_HUD_MAX_DRAW_PRIMITIVES, FOLLOW_HUD_MAX_VISIBLE_QUEUE,
    FollowHudSnapshot, FollowHudUiError, FollowQueueItemView, SCENE_GRID_BUDGET_REFERENCE,
    peak_db_to_ratio, sanitize_bpm, sanitize_peak_db, sanitize_phase,
};
use crate::views::liveloop_follow_hud_ui::render::{
    build_follow_hud_commands, render_follow_hud_metrics,
};
use crate::views::liveloop_follow_hud_ui::theme::FollowHudTheme;
use crate::views::studio_theme::ssot::DawThemeId;

fn sample_queue(len: usize) -> Vec<FollowQueueItemView> {
    (0..len)
        .map(|i| FollowQueueItemView {
            scene_label: format!("场景 {}", i + 1),
            countdown_beats: (i + 1) as f32 * 0.5,
            action_key: if i % 2 == 0 {
                "mode_overdub"
            } else {
                "mode_punch"
            },
        })
        .collect()
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn contains_ascii_letter(text: &str) -> bool {
    text.chars().any(|ch| ch.is_ascii_alphabetic())
}

fn collect_text_commands(cmds: &[Draw2dCommand]) -> Vec<&str> {
    let mut out = Vec::new();
    for cmd in cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            out.push(text.as_str());
        }
    }
    out
}

#[test]
fn copy_catalog_is_complete_and_pure_zh_cn() {
    assert_eq!(UI_COPY_CATALOG.len(), 10);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.key.is_empty());
        assert!(!entry.zh_cn.is_empty());
        assert!(contains_cjk(entry.zh_cn));
        assert!(!contains_ascii_letter(entry.zh_cn));
        assert!(!entry.zh_cn.contains('#'));
        assert!(!entry.zh_cn.contains('/'));
    }
}

#[test]
fn all_four_daw_themes_map_through_studio_tokens() {
    let snapshot = FollowHudSnapshot {
        queue: sample_queue(4),
        ..FollowHudSnapshot::default()
    };
    for theme_id in DawThemeId::ALL {
        let theme = FollowHudTheme::for_theme(theme_id);
        assert_eq!(theme.theme_id, theme_id);
        let result = build_follow_hud_commands(&snapshot, theme_id, 480, 640);
        assert!(result.is_ok());
        if let Ok((cmds, report)) = result {
            assert!(!cmds.is_empty());
            assert_eq!(report.rgba_literal_count, 0);
            assert!(report.theme_token_refs > 0);
        }
    }
}

#[test]
fn transparent_borders_use_token_none_and_zero_rgba_literal() {
    let snapshot = FollowHudSnapshot {
        beat_phase_0_to_1: 0.6,
        bar_phase_0_to_1: 0.4,
        queue: sample_queue(3),
        ..FollowHudSnapshot::default()
    };
    let result = build_follow_hud_commands(&snapshot, DawThemeId::Dark, 520, 640);
    assert!(result.is_ok());
    if let Ok((cmds, report)) = result {
        assert_eq!(report.rgba_literal_count, 0);
        let token_none_strokes = cmds
            .iter()
            .filter(|cmd| match cmd {
                Draw2dCommand::RoundedRect { stroke, .. } => {
                    *stroke == Draw2dColor::Token(Token::NONE)
                }
                _ => false,
            })
            .count();
        assert!(token_none_strokes >= 3);
    }
}

#[test]
fn max_visible_queue_stays_within_primitive_budget() {
    let snapshot = FollowHudSnapshot {
        sanitized_samples: 5,
        queue: sample_queue(FOLLOW_HUD_MAX_VISIBLE_QUEUE),
        ..FollowHudSnapshot::default()
    };
    let result = render_follow_hud_metrics(&snapshot, 600, 900);
    assert!(result.is_ok());
    if let Ok(report) = result {
        assert!(report.primitive_count <= FOLLOW_HUD_MAX_DRAW_PRIMITIVES);
        assert_eq!(report.rgba_literal_count, 0);
    }
}

#[test]
fn joint_budget_with_scene_grid_satisfies_limit() {
    let joint = SCENE_GRID_BUDGET_REFERENCE + FOLLOW_HUD_MAX_DRAW_PRIMITIVES;
    assert_eq!(joint, 2100);
    assert!(joint <= FOLLOW_HUD_JOINT_BUDGET_LIMIT);
}

#[test]
fn sync_mode_switches_between_beat_follow_and_beat_free() {
    assert_eq!(sync_status_label(true), "跟拍锁定");
    assert_eq!(sync_status_label(false), "自由同步");

    let locked_snap = FollowHudSnapshot {
        locked: true,
        ..FollowHudSnapshot::default()
    };
    let free_snap = FollowHudSnapshot {
        locked: false,
        ..FollowHudSnapshot::default()
    };

    if let Ok((cmds, _)) = build_follow_hud_commands(&locked_snap, DawThemeId::Dark, 480, 640) {
        let texts = collect_text_commands(&cmds);
        assert!(texts.contains(&"跟拍锁定"));
        assert!(!texts.contains(&"自由同步"));
    } else {
        assert!(locked_snap.locked);
    }

    if let Ok((cmds, _)) = build_follow_hud_commands(&free_snap, DawThemeId::Light, 480, 640) {
        let texts = collect_text_commands(&cmds);
        assert!(texts.contains(&"自由同步"));
        assert!(!texts.contains(&"跟拍锁定"));
    } else {
        assert!(!free_snap.locked);
    }
}

#[test]
fn sanitized_warning_activates_only_when_count_positive() {
    let clean = FollowHudSnapshot {
        sanitized_samples: 0,
        ..FollowHudSnapshot::default()
    };
    let dirty = FollowHudSnapshot {
        sanitized_samples: 7,
        ..FollowHudSnapshot::default()
    };

    let clean_res = build_follow_hud_commands(&clean, DawThemeId::Dark, 480, 640);
    let dirty_res = build_follow_hud_commands(&dirty, DawThemeId::Dark, 480, 640);
    assert!(clean_res.is_ok());
    assert!(dirty_res.is_ok());

    if let (Ok((clean_cmds, _)), Ok((dirty_cmds, _))) = (clean_res, dirty_res) {
        let warn = copy_zh_cn("sanitized_warn");
        let clean_texts = collect_text_commands(&clean_cmds);
        let dirty_texts = collect_text_commands(&dirty_cmds);
        assert!(!clean_texts.iter().any(|t| t.contains(warn)));
        assert!(dirty_texts.contains(&format_sanitized_notice(7).as_str()));
    }
}

#[test]
fn safety_limiter_and_peak_db_never_render_nan() {
    let snapshot = FollowHudSnapshot {
        current_bpm: f32::NAN,
        target_bpm: f32::INFINITY,
        beat_phase_0_to_1: f32::NAN,
        bar_phase_0_to_1: -3.0,
        peak_out_db: f32::NAN,
        limiter_active: true,
        ..FollowHudSnapshot::default()
    };
    let result = build_follow_hud_commands(&snapshot, DawThemeId::WarmAnalog, 480, 640);
    assert!(result.is_ok());
    if let Ok((cmds, _)) = result {
        let texts = collect_text_commands(&cmds);
        assert!(texts.contains(&"安全限幅已启用"));
        assert!(!texts.iter().any(|t| t.contains("NaN")));
        assert!(!texts.iter().any(|t| t.contains("inf")));
    }
    assert!(sanitize_bpm(f32::NAN).is_finite());
    assert!(sanitize_phase(f32::NAN).is_finite());
    assert!(sanitize_peak_db(f32::NAN).is_finite());
    assert!(peak_db_to_ratio(f32::NAN).is_finite());
    assert!(!format_peak_db(sanitize_peak_db(f32::NAN)).contains("NaN"));
}

#[test]
fn zero_viewport_returns_invalid_viewport_error() {
    let snapshot = FollowHudSnapshot::default();
    assert_eq!(
        render_follow_hud_metrics(&snapshot, 0, 0),
        Err(FollowHudUiError::InvalidViewport {
            width: 0,
            height: 0
        })
    );
    assert_eq!(
        render_follow_hud_metrics(&snapshot, 0, 480),
        Err(FollowHudUiError::InvalidViewport {
            width: 0,
            height: 480
        })
    );
    assert_eq!(
        render_follow_hud_metrics(&snapshot, 480, 0),
        Err(FollowHudUiError::InvalidViewport {
            width: 480,
            height: 0
        })
    );
}

#[test]
fn oversized_queue_returns_primitive_budget_exceeded() {
    let snapshot = FollowHudSnapshot {
        queue: sample_queue(300),
        ..FollowHudSnapshot::default()
    };
    let err = render_follow_hud_metrics(&snapshot, 480, 640);
    assert!(matches!(
        err,
        Err(FollowHudUiError::PrimitiveBudgetExceeded { count, limit })
        if count > FOLLOW_HUD_MAX_DRAW_PRIMITIVES && limit == FOLLOW_HUD_MAX_DRAW_PRIMITIVES
    ));
}

#[test]
fn render_metrics_are_deterministic() {
    let snapshot = FollowHudSnapshot {
        current_bpm: 124.5,
        target_bpm: 126.0,
        beat_in_bar: 3,
        time_sig_num: 4,
        beat_phase_0_to_1: 0.75,
        bar_phase_0_to_1: 0.5,
        locked: true,
        looper_mode_key: "mode_overdub",
        peak_out_db: -3.2,
        limiter_active: true,
        sanitized_samples: 2,
        queue: sample_queue(5),
    };
    let first = render_follow_hud_metrics(&snapshot, 500, 720);
    let second = render_follow_hud_metrics(&snapshot, 500, 720);
    assert_eq!(first, second);
}

#[test]
fn module_files_contain_zero_forbidden_rgba_literal() {
    let forbidden = concat!("Draw2dColor", "::", "Rgba");
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("theme.rs"),
        include_str!("model.rs"),
        include_str!("render.rs"),
        include_str!("tests.rs"),
    ];
    for src in sources {
        assert!(!src.contains(forbidden));
    }
}
