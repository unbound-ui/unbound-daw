use std::fs;
use std::path::{Path, PathBuf};

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::DawThemeId;

use super::copy::{UI_COPY_CATALOG, copy_value};
use super::render::render_clinical_audiogram_oae_view;
use super::state::{
    AudiogramViewport, CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS, ClinicalAudiogramOaeViewState,
};

fn module_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("clinical_audiogram_oae_ui")
}

fn contains_ident(source: &str, ident: &str) -> bool {
    let bytes = source.as_bytes();
    let needle = ident.as_bytes();
    if needle.is_empty() || bytes.len() < needle.len() {
        return false;
    }
    for start in 0..=(bytes.len() - needle.len()) {
        if &bytes[start..start + needle.len()] != needle {
            continue;
        }
        let left_ok =
            start == 0 || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
        let end = start + needle.len();
        let right_ok =
            end == bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
        if left_ok && right_ok {
            return true;
        }
    }
    false
}

#[test]
fn four_themes_render_parity() {
    let state = ClinicalAudiogramOaeViewState::sample_showcase();
    let viewport = AudiogramViewport::default();
    let mut baseline: Option<usize> = None;
    let mut bg_colors = Vec::new();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_clinical_audiogram_oae_view(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.total_commands <= CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS);
        match baseline {
            None => baseline = Some(stats.total_commands),
            Some(expected) => assert_eq!(stats.total_commands, expected),
        }
        let first_fill = match cmds.first() {
            Some(Draw2dCommand::Rect { fill, .. }) => Some(*fill),
            _ => None,
        };
        assert!(first_fill.is_some());
        bg_colors.push(first_fill);
    }

    assert_ne!(bg_colors[0], bg_colors[1]);
    assert_ne!(bg_colors[0], bg_colors[2]);
    assert_ne!(bg_colors[0], bg_colors[3]);
}

#[test]
fn max_audiogram_budget_cap() {
    let dense = ClinicalAudiogramOaeViewState::sample_dense();
    let viewport = AudiogramViewport::default();

    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_clinical_audiogram_oae_view(&dense, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(stats.within_budget);
        assert_eq!(cmds.len(), stats.total_commands);
        assert!(stats.total_commands <= CLINICAL_AUDIOGRAM_MAX_DRAW_COMMANDS);
        assert_eq!(stats.points_rendered, dense.points.len());
    }
}

#[test]
fn empty_audiogram_zh_copy() {
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.trim().is_empty());
        for ch in value.chars() {
            assert!(!ch.is_ascii_alphabetic());
        }
    }

    let expected_empty = copy_value("empty_audiogram");
    assert!(!expected_empty.is_empty());
    let expected_dp_empty = copy_value("empty_dpgram");
    assert!(!expected_dp_empty.is_empty());

    let empty = ClinicalAudiogramOaeViewState::empty();
    let viewport = AudiogramViewport::default();
    let (cmds, stats) = render_clinical_audiogram_oae_view(&empty, viewport, DawThemeId::Dark);
    assert!(stats.within_budget);
    assert_eq!(stats.points_rendered, 0);

    let mut found_audiogram_empty = false;
    let mut found_dp_empty = false;
    for cmd in &cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            if text == expected_empty {
                found_audiogram_empty = true;
            }
            if text == expected_dp_empty {
                found_dp_empty = true;
            }
        }
    }
    assert!(found_audiogram_empty);
    assert!(found_dp_empty);
}

#[test]
fn no_rgba_token_only() {
    let dir = module_dir();
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    let rgba_ctor = ["Draw2dColor::", "Rgba"].concat();
    for name in files {
        let Ok(content) = fs::read_to_string(dir.join(name)) else {
            assert!(false);
            return;
        };
        assert!(!content.contains(&rgba_ctor));
    }

    let state = ClinicalAudiogramOaeViewState::sample_showcase();
    let (cmds, _) =
        render_clinical_audiogram_oae_view(&state, AudiogramViewport::default(), DawThemeId::Dark);
    let mut found_none = false;
    for cmd in &cmds {
        if let Draw2dCommand::Rect { stroke, .. } = cmd {
            if *stroke == Draw2dColor::Token(Token::NONE) {
                found_none = true;
            }
        }
    }
    assert!(found_none);
}

#[test]
fn source_hygiene_guard() {
    let dir = module_dir();
    let files = ["mod.rs", "copy.rs", "state.rs", "render.rs", "tests.rs"];
    let comment_sl = ["/", "/"].concat();
    let comment_blk_open = ["/", "*"].concat();
    let comment_blk_close = ["*", "/"].concat();
    let forbidden_tokens = [
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        [".un", "wrap("].concat(),
        [".ex", "pect("].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["un", "implemented!"].concat(),
        ["Draw2dColor::", "Rgba"].concat(),
    ];
    let reserved_kw = ["g", "en"].concat();

    for name in files {
        let Ok(content) = fs::read_to_string(dir.join(name)) else {
            assert!(false);
            return;
        };
        assert!(!content.contains(&comment_sl));
        assert!(!content.contains(&comment_blk_open));
        assert!(!content.contains(&comment_blk_close));
        for token in &forbidden_tokens {
            assert!(!content.contains(token));
        }
        assert!(!contains_ident(&content, &reserved_kw));
    }
}
