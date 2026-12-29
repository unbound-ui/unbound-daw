use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use unbound_daw::views::layout::{compute_toast_max_chars, elide_middle_preserving_extension};
use unbound_daw::views::mixer::{
    MIXER_STRIP_BOTTOM_PADDING_PX, MIXER_STRIP_WIDTH_PX, compute_mixer_fader_canvas_height,
    format_compact_pan_label, format_compact_send_label,
};
use unbound_daw::views::viewmodel::{
    PAD_CYAN_COLOR_INDEX, PAD_CYAN_DARK_RGBA, PAD_CYAN_DARK_TOP_RGBA, PAD_CYAN_LIGHT_RGBA,
    PAD_CYAN_LIGHT_TOP_RGBA, track_accent_bar_draw, track_color_draw,
};
use unbound_daw::views::whitebox::{
    WHITEBOX_DRAWER_PADDING_BOTTOM_PX, WHITEBOX_MIN_BOTTOM_MARGIN_PX,
};
use unbound_ui::widgets::Draw2dColor;

#[test]
fn judge_j1_j2_j3_j4_layout_and_color_invariants() {
    let default_export = "导出完成：unbound-daw-mixdown.wav";
    let win_budget = compute_toast_max_chars(460.0);
    assert!(win_budget >= default_export.chars().count());
    assert_eq!(
        elide_middle_preserving_extension(default_export, win_budget),
        default_export
    );

    let long_mid = "导出完成：extremely-long-orchestral-arrangement-session-final-take.mid";
    let elided_mid = elide_middle_preserving_extension(long_mid, 28);
    assert!(elided_mid.ends_with(".mid"));
    assert!(elided_mid.chars().count() <= 28);

    const { assert!(MIXER_STRIP_WIDTH_PX >= 138.0) };
    const { assert!(MIXER_STRIP_BOTTOM_PADDING_PX >= 8.0) };
    assert_eq!(format_compact_pan_label(0.0), "像 C");
    assert_eq!(format_compact_pan_label(-0.2), "像 L20");
    assert_eq!(format_compact_pan_label(0.35), "像 R35");
    assert_eq!(format_compact_send_label(Some(-10.0), true), "送 -10");
    assert_eq!(format_compact_send_label(Some(-10.0), false), "送 关");
    assert_eq!(format_compact_send_label(None, false), "送 -∞");
    assert_eq!(compute_mixer_fader_canvas_height(0), 88.0);
    assert_eq!(compute_mixer_fader_canvas_height(1), 72.0);
    assert_eq!(compute_mixer_fader_canvas_height(2), 72.0);
    assert_eq!(compute_mixer_fader_canvas_height(3), 60.0);
    assert_eq!(compute_mixer_fader_canvas_height(4), 60.0);

    const { assert!(WHITEBOX_DRAWER_PADDING_BOTTOM_PX >= 16.0) };
    const { assert!(WHITEBOX_DRAWER_PADDING_BOTTOM_PX >= WHITEBOX_MIN_BOTTOM_MARGIN_PX) };

    assert_eq!(
        track_color_draw(PAD_CYAN_COLOR_INDEX, true),
        Draw2dColor::Rgba(PAD_CYAN_DARK_RGBA)
    );
    assert_eq!(
        track_accent_bar_draw(PAD_CYAN_COLOR_INDEX, true),
        Draw2dColor::Rgba(PAD_CYAN_DARK_TOP_RGBA)
    );
    assert_eq!(
        track_color_draw(PAD_CYAN_COLOR_INDEX, false),
        Draw2dColor::Rgba(PAD_CYAN_LIGHT_RGBA)
    );
    assert_eq!(
        track_accent_bar_draw(PAD_CYAN_COLOR_INDEX, false),
        Draw2dColor::Rgba(PAD_CYAN_LIGHT_TOP_RGBA)
    );
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs")
            && path.file_name().and_then(|s| s.to_str()) != Some("tests.rs")
        {
            out.push(path);
        }
    }
}

fn strip_format_placeholders(literal: &str) -> String {
    let mut out = String::with_capacity(literal.len());
    let mut depth = 0usize;
    for ch in literal.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

fn strip_cfg_test_tail(source: &str) -> &str {
    match source.find("#[cfg(test)]") {
        Some(idx) => &source[..idx],
        None => source,
    }
}

fn extract_quoted_literals(source: &str) -> Vec<String> {
    let mut result = Vec::new();
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            let start = i;
            let mut escaped = false;
            while i < bytes.len() {
                if escaped {
                    escaped = false;
                } else if bytes[i] == b'\\' {
                    escaped = true;
                } else if bytes[i] == b'"' {
                    result.push(source[start..i].to_string());
                    i += 1;
                    break;
                }
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    result
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let gate_toml =
        fs::read_to_string(repo_root.join(".pengj-templates/gate.toml")).expect("gate.toml");

    let forbidden_line = gate_toml
        .lines()
        .find(|line| line.trim_start().starts_with("ui_copy.extra_forbidden"))
        .expect("extra_forbidden line");
    let forbidden_terms = extract_quoted_literals(forbidden_line);
    assert!(!forbidden_terms.is_empty());

    let mut rs_files = Vec::new();
    collect_rs_files(&manifest_dir.join("src/views"), &mut rs_files);
    assert!(!rs_files.is_empty());

    let mut violations = BTreeMap::new();
    for file in rs_files {
        let content = fs::read_to_string(&file).expect("read rs");
        let prod_content = strip_cfg_test_tail(&content);
        for literal in extract_quoted_literals(prod_content) {
            if literal.starts_with("daw_") {
                continue;
            }
            let visible = strip_format_placeholders(&literal);
            for term in &forbidden_terms {
                if visible.contains(term.as_str()) {
                    violations
                        .entry(file.display().to_string())
                        .or_insert_with(Vec::new)
                        .push(format!("{term} in \"{literal}\""));
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "ui_copy forbidden terms detected: {violations:?}"
    );
}
