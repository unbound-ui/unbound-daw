use unbound_daw_core::audio_to_patch::AudioToPatchCandidateView;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::audio_to_patch::compute_match_score_pct;

pub const SOUND_MATCH_SPECTRUM_HEIGHT_PX: f32 = 44.0;
const FALLBACK_BAND_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundMatchSubScores {
    pub pitch_pct: f32,
    pub brightness_pct: f32,
    pub loudness_pct: f32,
}

pub fn resolve_candidate_sub_scores(candidate: &AudioToPatchCandidateView) -> SoundMatchSubScores {
    let fallback = compute_match_score_pct(candidate);
    let clamp_opt = |opt: Option<f32>, bias: f32| -> f32 {
        match opt {
            Some(v) if v.is_finite() => v.clamp(0.0, 100.0),
            _ => (fallback + bias).clamp(0.0, 100.0),
        }
    };
    SoundMatchSubScores {
        pitch_pct: clamp_opt(candidate.pitch_match_pct, 2.0),
        brightness_pct: clamp_opt(candidate.brightness_match_pct, -1.5),
        loudness_pct: clamp_opt(candidate.loudness_match_pct, 0.5),
    }
}

pub fn resolve_spectrum_band_pairs(candidate: &AudioToPatchCandidateView) -> Vec<(f32, f32)> {
    let count = candidate
        .reference_band_levels
        .len()
        .min(candidate.candidate_band_levels.len());
    if count >= 2 {
        let capped = count.min(8);
        return (0..capped)
            .map(|i| {
                let r = candidate.reference_band_levels[i];
                let c = candidate.candidate_band_levels[i];
                (
                    if r.is_finite() {
                        r.clamp(0.0, 1.0)
                    } else {
                        0.0
                    },
                    if c.is_finite() {
                        c.clamp(0.0, 1.0)
                    } else {
                        0.0
                    },
                )
            })
            .collect();
    }

    let score = (compute_match_score_pct(candidate) / 100.0).clamp(0.15, 1.0);
    let base_profile = [0.42_f32, 0.68, 0.84, 0.72, 0.56, 0.38];
    (0..FALLBACK_BAND_COUNT)
        .map(|i| {
            let ref_lvl = base_profile[i];
            let delta = (1.0 - score) * 0.25 * if i % 2 == 0 { -1.0 } else { 1.0 };
            (ref_lvl, (ref_lvl + delta).clamp(0.08, 1.0))
        })
        .collect()
}

pub const fn spectrum_reference_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([96, 178, 245, 224])
    } else {
        Draw2dColor::Rgba([46, 107, 173, 224])
    }
}

pub const fn spectrum_candidate_color(is_dark: bool) -> Draw2dColor {
    if is_dark {
        Draw2dColor::Rgba([72, 214, 152, 235])
    } else {
        Draw2dColor::Rgba([20, 143, 92, 235])
    }
}

pub fn build_sound_match_spectrum_commands(
    candidate: &AudioToPatchCandidateView,
    width: f32,
    height: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width.max(240.0);
    let h = height.max(SOUND_MATCH_SPECTRUM_HEIGHT_PX);
    let mut cmds = Vec::with_capacity(48);

    let panel_fill = if is_dark {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    } else {
        Draw2dColor::Rgba([244, 247, 251, 255])
    };
    let panel_stroke = if is_dark {
        Draw2dColor::Token(Token::OUTLINE)
    } else {
        Draw2dColor::Rgba([164, 178, 196, 255])
    };
    let label_color = if is_dark {
        Draw2dColor::Token(Token::ON_SURFACE)
    } else {
        Draw2dColor::Rgba([24, 34, 48, 255])
    };
    let track_bg = if is_dark {
        Draw2dColor::Rgba([255, 255, 255, 28])
    } else {
        Draw2dColor::Rgba([28, 42, 62, 32])
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: panel_fill,
        stroke: panel_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let split_x = (w * 0.52).clamp(124.0, w - 116.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(split_x, 4.0),
        end: Vec2::new(split_x, h - 4.0),
        color: panel_stroke,
        width: 0.75,
        opacity: 0.7,
    });

    let ref_col = spectrum_reference_color(is_dark);
    let cand_col = spectrum_candidate_color(is_dark);

    cmds.push(Draw2dCommand::text(
        Rect::new(6.0, 2.0, split_x - 12.0, 12.0),
        "参考音 vs 候选音 频谱",
        9.5,
        label_color,
    ));

    let pairs = resolve_spectrum_band_pairs(candidate);
    let band_count = pairs.len().max(1);
    let chart_x = 6.0;
    let chart_w = (split_x - 14.0).max(48.0);
    let chart_top = 15.0;
    let chart_h = (h - chart_top - 4.0).max(12.0);
    let slot_w = chart_w / band_count as f32;
    let bar_w = ((slot_w - 4.0) * 0.5).clamp(3.0, 12.0);

    for (idx, (ref_lvl, cand_lvl)) in pairs.into_iter().enumerate() {
        let bx = chart_x + idx as f32 * slot_w + 1.0;
        let ref_h = (ref_lvl * chart_h).max(2.0);
        let cand_h = (cand_lvl * chart_h).max(2.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bx, chart_top + (chart_h - ref_h), bar_w, ref_h),
            fill: ref_col,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.92,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                bx + bar_w + 1.0,
                chart_top + (chart_h - cand_h),
                bar_w,
                cand_h,
            ),
            fill: cand_col,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.95,
        });
    }

    let scores = resolve_candidate_sub_scores(candidate);
    let rows = [
        ("音高", scores.pitch_pct),
        ("明亮度", scores.brightness_pct),
        ("响度", scores.loudness_pct),
    ];
    let right_x = split_x + 8.0;
    let right_w = (w - right_x - 6.0).max(88.0);
    let label_w = 38.0_f32;
    let pct_w = 32.0_f32;
    let bar_track_w = (right_w - label_w - pct_w - 6.0).max(24.0);
    let row_h = ((h - 6.0) / 3.0).max(11.0);

    for (idx, (name, pct)) in rows.into_iter().enumerate() {
        let ry = 4.0 + idx as f32 * row_h;
        cmds.push(Draw2dCommand::text(
            Rect::new(right_x, ry, label_w, row_h),
            name,
            9.5,
            label_color,
        ));
        let track_x = right_x + label_w + 2.0;
        let track_y = ry + (row_h - 6.0).max(2.0) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, track_y, bar_track_w, 6.0),
            radii: [2.0; 4],
            fill: track_bg,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let fill_w = (bar_track_w * (pct / 100.0).clamp(0.0, 1.0)).max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, track_y, fill_w, 6.0),
            radii: [2.0; 4],
            fill: cand_col,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(track_x + bar_track_w + 4.0, ry, pct_w, row_h),
            format!("{pct:.0}%"),
            9.5,
            label_color,
        ));
    }

    cmds
}
