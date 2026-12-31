use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::comping_lane_hud_ui::copy::UI_COPY_CATALOG;
use crate::views::comping_lane_hud_ui::{
    COMPING_LANE_HUD_MAX_PRIMITIVES, CompingLaneHudAction, CompingLaneHudError,
    CompingLaneHudState, CompingLaneHudView, EditGroupLockMode, MAX_COMP_SCHEMES,
    SeamCrossfadeSpec, SeamCurveKind, TimelineHudEditMode, apply_comping_hud_action,
    build_comping_lane_hud_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[test]
fn sample_state_renders_within_budget_for_all_themes() {
    let state = CompingLaneHudState::with_sample_takes();
    let rect = Rect::new(0.0, 0.0, 1280.0, 540.0);
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let mut cmds = Vec::new();
        let stats = CompingLaneHudView::render_with_stats(&mut cmds, rect, tokens, &state);
        assert!(stats.total_primitives > 0);
        assert!(stats.total_primitives <= COMPING_LANE_HUD_MAX_PRIMITIVES);
        assert_eq!(stats.total_primitives, cmds.len());
    }
}

#[test]
fn rendered_commands_use_token_none_for_borderless_shapes() {
    let state = CompingLaneHudState::with_sample_takes();
    for theme_id in DawThemeId::ALL {
        let cmds = build_comping_lane_hud_commands(&state, Vec2::new(1280.0, 540.0), theme_id);
        assert!(!cmds.is_empty());
        let mut saw_token_none = false;
        for cmd in &cmds {
            if let Draw2dCommand::Circle { stroke, .. } = cmd
                && *stroke == Draw2dColor::Token(Token::NONE)
            {
                saw_token_none = true;
            }
        }
        assert!(saw_token_none);
    }
}

#[test]
fn swipe_assign_and_undo_redo_roundtrip_is_exact() {
    let mut state = CompingLaneHudState::with_sample_takes();
    let initial_segments = state
        .active_scheme()
        .map(|scheme| scheme.segments.clone())
        .unwrap_or_default();

    let swipe_res = apply_comping_hud_action(
        &mut state,
        CompingLaneHudAction::AssignSwipeRange {
            take_lane_id: 3,
            start_tick: 1_920,
            end_tick: 7_680,
        },
    );
    assert_eq!(swipe_res, Ok(()));
    assert_eq!(state.active_take_lane_id, Some(3));
    assert_eq!(state.undo_count(), 1);
    assert!(!state.lane_segments(3).is_empty());

    assert_eq!(
        apply_comping_hud_action(&mut state, CompingLaneHudAction::Undo),
        Ok(())
    );
    let after_undo = state
        .active_scheme()
        .map(|scheme| scheme.segments.clone())
        .unwrap_or_default();
    assert_eq!(after_undo, initial_segments);

    assert_eq!(
        apply_comping_hud_action(&mut state, CompingLaneHudAction::Redo),
        Ok(())
    );
    assert!(!state.lane_segments(3).is_empty());
}

#[test]
fn protected_track_blocks_mutating_comping_actions() {
    let mut state = CompingLaneHudState::with_sample_takes();
    assert_eq!(
        apply_comping_hud_action(&mut state, CompingLaneHudAction::SetTrackProtected(true)),
        Ok(())
    );
    assert_eq!(
        apply_comping_hud_action(&mut state, CompingLaneHudAction::SelectTakeLane(1)),
        Err(CompingLaneHudError::TrackProtected)
    );
    assert_eq!(
        apply_comping_hud_action(
            &mut state,
            CompingLaneHudAction::AssignSwipeRange {
                take_lane_id: 1,
                start_tick: 0,
                end_tick: 1_920,
            }
        ),
        Err(CompingLaneHudError::TrackProtected)
    );
}

#[test]
fn seam_validation_rejects_non_finite_and_out_of_range_values() {
    let mut state = CompingLaneHudState::with_sample_takes();
    assert_eq!(
        apply_comping_hud_action(
            &mut state,
            CompingLaneHudAction::UpdateSeam(SeamCrossfadeSpec {
                duration_ms: f64::NAN,
                center_bias: 0.0,
                curve: SeamCurveKind::EqualPower,
                zero_cross_snap: true,
            })
        ),
        Err(CompingLaneHudError::NonFiniteSeamParameter)
    );
    assert_eq!(
        apply_comping_hud_action(
            &mut state,
            CompingLaneHudAction::UpdateSeam(SeamCrossfadeSpec {
                duration_ms: 80.0,
                center_bias: 0.0,
                curve: SeamCurveKind::SCurve,
                zero_cross_snap: false,
            })
        ),
        Err(CompingLaneHudError::InvalidSeamDuration)
    );
    assert_eq!(
        apply_comping_hud_action(
            &mut state,
            CompingLaneHudAction::UpdateSeam(SeamCrossfadeSpec {
                duration_ms: 16.0,
                center_bias: 0.25,
                curve: SeamCurveKind::Logarithmic,
                zero_cross_snap: false,
            })
        ),
        Ok(())
    );
    assert_eq!(state.active_seam().curve, SeamCurveKind::Logarithmic);
    assert!(!state.active_seam().zero_cross_snap);
}

#[test]
fn group_lock_mode_and_scheme_limit_guards() {
    let mut state = CompingLaneHudState::with_sample_takes();
    assert_eq!(
        apply_comping_hud_action(
            &mut state,
            CompingLaneHudAction::SetGroupLock(EditGroupLockMode::LockedGroup { group_id: 0 })
        ),
        Err(CompingLaneHudError::InvalidGroupId)
    );
    assert_eq!(
        apply_comping_hud_action(&mut state, CompingLaneHudAction::CycleGroupLock),
        Ok(())
    );
    assert_eq!(state.group_lock, EditGroupLockMode::AllUnlockedTracks);
    assert_eq!(
        apply_comping_hud_action(
            &mut state,
            CompingLaneHudAction::SelectEditMode(TimelineHudEditMode::Shuffle)
        ),
        Ok(())
    );
    for idx in 2..=MAX_COMP_SCHEMES {
        assert_eq!(
            apply_comping_hud_action(
                &mut state,
                CompingLaneHudAction::CloneActiveScheme {
                    label: format!("方案 {idx}"),
                }
            ),
            Ok(())
        );
    }
    assert_eq!(
        apply_comping_hud_action(
            &mut state,
            CompingLaneHudAction::CloneActiveScheme {
                label: "超限方案".to_string(),
            }
        ),
        Err(CompingLaneHudError::SchemeLimitReached)
    );
}

#[test]
fn ui_copy_catalog_is_non_empty_and_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for &(key, text) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!text.trim().is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

#[test]
fn empty_state_renders_gracefully() {
    let state = CompingLaneHudState::empty();
    let cmds =
        build_comping_lane_hud_commands(&state, Vec2::new(960.0, 420.0), DawThemeId::WarmAnalog);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= COMPING_LANE_HUD_MAX_PRIMITIVES);
}

#[test]
fn source_files_respect_hygiene_redlines() {
    let files = [
        ("copy.rs", include_str!("copy.rs")),
        ("state.rs", include_str!("state.rs")),
        ("render.rs", include_str!("render.rs")),
        ("mod.rs", include_str!("mod.rs")),
    ];
    let forbidden_rgba = concat!("Draw2dColor", "::", "Rgba");
    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("trans", "mute"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pan", "ic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
        concat!("unreach", "able!("),
        forbidden_rgba,
    ];
    for (name, content) in files {
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "{name} contains forbidden pattern {token}"
            );
        }
    }
}
