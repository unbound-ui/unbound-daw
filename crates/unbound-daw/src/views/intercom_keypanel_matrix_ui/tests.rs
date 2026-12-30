use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    Draw2dScene, INTERCOM_KEYPANEL_UI_MAX_PRIMITIVES, IntercomKeypanelMatrixViewModel,
    KeypanelButtonVm, MatrixCellVm, UI_COPY_CATALOG, copy_text,
    render_intercom_keypanel_matrix_scene,
};

fn build_full_load_vm() -> IntercomKeypanelMatrixViewModel {
    let partyline_labels = vec![
        "导演总控".to_string(),
        "音频制作".to_string(),
        "摄像机位".to_string(),
        "舞台监督".to_string(),
    ];
    let key_buttons = (0..24)
        .map(|idx| KeypanelButtonVm {
            key_index: (idx + 1) as u8,
            label: format!("机位{}", idx + 1),
            is_partyline: idx % 5 == 0,
            talk_active: idx % 6 == 0,
            listen_active: idx % 3 == 0,
            latched: idx % 4 == 0,
            online: idx != 23,
        })
        .collect();
    let mut matrix_cells = Vec::with_capacity(64);
    for row in 0..8 {
        for col in 0..8 {
            matrix_cells.push(MatrixCellVm {
                row_idx: row,
                col_idx: col,
                active: row != col && (row + col) % 2 == 0,
                mix_minus_excluded: row == col,
                gain_norm: if row == col { 0.0 } else { 0.72 },
            });
        }
    }
    IntercomKeypanelMatrixViewModel {
        production_title: "演播室联机直播".to_string(),
        active_talk_count: 4,
        partyline_labels,
        key_buttons,
        matrix_dim: 8,
        matrix_cells,
        loop_warning: false,
        selected_key_index: Some(1),
    }
}

fn color_is_token_only(color: Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

fn assert_scene_uses_tokens_only(scene: &Draw2dScene) {
    for cmd in scene {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(color_is_token_only(*fill));
                assert!(color_is_token_only(*stroke));
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Glyph { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                assert!(color_is_token_only(*color));
            }
            _ => {}
        }
    }
}

#[test]
fn keypanel_matrix_ui_primitive_budget_and_four_themes() {
    let vm = build_full_load_vm();
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let mut scene = Draw2dScene::new();
        let stats =
            render_intercom_keypanel_matrix_scene(&mut scene, 1280.0, 800.0, theme_id, tokens, &vm);
        assert!(stats.within_budget);
        assert!(stats.primitive_count <= INTERCOM_KEYPANEL_UI_MAX_PRIMITIVES);
        assert_eq!(stats.primitive_count, scene.len());
        assert_eq!(stats.rendered_keys, 24);
        assert_eq!(stats.rendered_cells, 64);
        assert_scene_uses_tokens_only(&scene);
    }
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_and_lookup_works() {
    assert_eq!(UI_COPY_CATALOG.len(), 13);
    for &(key, text) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert_eq!(copy_text(key), text);
    }
    assert_eq!(copy_text("missing_key"), "");
}

#[test]
fn empty_vm_and_loop_warning_render_safely_within_budget() {
    let mut vm = IntercomKeypanelMatrixViewModel::default();
    vm.loop_warning = true;
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let mut scene = Draw2dScene::new();
    let stats = render_intercom_keypanel_matrix_scene(
        &mut scene,
        f32::NAN,
        -10.0,
        DawThemeId::Dark,
        tokens,
        &vm,
    );
    assert!(stats.within_budget);
    assert_eq!(stats.rendered_keys, 0);
    assert_eq!(stats.rendered_cells, 0);
    assert_scene_uses_tokens_only(&scene);
}
