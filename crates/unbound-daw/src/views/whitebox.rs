use serde_json::Value;
use unbound_app::prelude::{
    BadgeDesc, CardDesc, Dim, DividerDesc, RawNodeDesc, ScrollViewConfig, SliderDesc, TextStyle,
    ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::TrackId;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::app::DawAppState;
use crate::bridge::{SynthParamKey, SynthParamsSnapshot};
use crate::views::viewmodel::WorkspaceAction;
use crate::views::{
    DawAction, KEY_SYNTH_ATTACK, KEY_SYNTH_CUTOFF, KEY_SYNTH_DECAY, KEY_SYNTH_RELEASE,
    KEY_SYNTH_RESONANCE, KEY_SYNTH_SUSTAIN, KEY_WHITEBOX_CARD,
};

pub const WHITEBOX_DRAWER_PADDING_BOTTOM_PX: f32 = 16.0;
pub const WHITEBOX_MIN_BOTTOM_MARGIN_PX: f32 = 12.0;
pub const KEY_WHITEBOX_DRAWER_SCROLL: u64 = 0xD2F0_0001;

pub fn default_synth_param(key: SynthParamKey) -> f32 {
    let defaults = SynthParamsSnapshot::default();
    match key {
        SynthParamKey::CutoffHz => defaults.cutoff_hz as f32,
        SynthParamKey::Resonance => defaults.resonance as f32,
        SynthParamKey::AttackMs => defaults.attack_ms as f32,
        SynthParamKey::DecayMs => defaults.decay_ms as f32,
        SynthParamKey::Sustain => defaults.sustain as f32,
        SynthParamKey::ReleaseMs => defaults.release_ms as f32,
    }
}

pub fn step_synth_param(
    key: SynthParamKey,
    current: f32,
    wheel_steps: f32,
    fine_shift: bool,
) -> f32 {
    let (min, max) = key.range();
    let span = (max - min) as f32;
    let base_step = span * 0.02;
    let scale = if fine_shift { 0.1 } else { 1.0 };
    let delta = if wheel_steps.is_finite() {
        wheel_steps * base_step * scale
    } else {
        0.0
    };
    (current + delta).clamp(min as f32, max as f32)
}

pub fn parse_inline_param_value(key: SynthParamKey, raw: &str) -> Option<f32> {
    let cleaned = raw
        .trim()
        .trim_end_matches("Hz")
        .trim_end_matches("hz")
        .trim_end_matches("ms")
        .trim_end_matches('%')
        .trim();
    let parsed: f32 = cleaned.parse().ok()?;
    if !parsed.is_finite() {
        return None;
    }
    let normalized = if key == SynthParamKey::Sustain && raw.contains('%') {
        parsed / 100.0
    } else {
        parsed
    };
    let (min, max) = key.range();
    Some(normalized.clamp(min as f32, max as f32))
}

pub fn format_synth_param(key: SynthParamKey, value: f64) -> String {
    match key {
        SynthParamKey::CutoffHz => format!("{value:.0} Hz"),
        SynthParamKey::Resonance => format!("{value:.2}"),
        SynthParamKey::AttackMs | SynthParamKey::DecayMs | SynthParamKey::ReleaseMs => {
            format!("{value:.0} ms")
        }
        SynthParamKey::Sustain => format!("{:.0}%", value * 100.0),
    }
}

pub fn format_synth_param_compact(key: SynthParamKey, value: f64) -> String {
    match key {
        SynthParamKey::CutoffHz if value >= 1_000.0 => format!("{:.1} kHz", value / 1_000.0),
        _ => format_synth_param(key, value),
    }
}

pub fn format_param_diff_badge(key: SynthParamKey, before: f64, after: f64) -> String {
    format!(
        "{} → {}",
        format_synth_param_compact(key, before),
        format_synth_param_compact(key, after)
    )
}

pub fn synth_param_label(key: SynthParamKey) -> &'static str {
    match key {
        SynthParamKey::CutoffHz => "截止频率",
        SynthParamKey::Resonance => "滤波器共振",
        SynthParamKey::AttackMs => "起音时间",
        SynthParamKey::DecayMs => "衰减时间",
        SynthParamKey::Sustain => "持续电平",
        SynthParamKey::ReleaseMs => "释音时间",
    }
}

fn extract_json_f64(value: Option<&Value>) -> Option<f64> {
    let val = value?;
    if let Some(n) = val.as_f64() {
        return Some(n);
    }
    if let Some(obj) = val.as_object() {
        if let Some(inner) = obj.get("value").and_then(Value::as_f64) {
            return Some(inner);
        }
        if let Some(inner) = obj.get("float").and_then(Value::as_f64) {
            return Some(inner);
        }
    }
    None
}

pub fn find_synth_param_diff(
    overlay: &DiffOverlaySnapshot,
    track_id: Option<TrackId>,
    key: SynthParamKey,
) -> Option<(f64, f64)> {
    let target_entity = track_id.map(|id| id.get().to_string());
    for item in &overlay.param_overlays {
        if item.scope != "track_patch" {
            continue;
        }
        if let Some(ref tid) = target_entity
            && &item.entity_id != tid
        {
            continue;
        }
        if item.path == key.as_param_key() || item.path == key.dsp_param_key() {
            let before = extract_json_f64(item.before.as_ref())?;
            let after = extract_json_f64(item.after.as_ref())?;
            return Some((before, after));
        }
    }
    None
}

pub fn build_param_diff_ghost_commands(
    key: SynthParamKey,
    before: f64,
    after: f64,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(60.0);
    let h = height.max(8.0);
    let (min, max) = key.range();
    let span = (max - min).max(1e-6);
    let norm_a = ((before - min) / span).clamp(0.0, 1.0) as f32;
    let norm_b = ((after - min) / span).clamp(0.0, 1.0) as f32;
    let x_a = 4.0 + norm_a * (w - 8.0);
    let x_b = 4.0 + norm_b * (w - 8.0);
    let lo_x = x_a.min(x_b);
    let hi_x = x_a.max(x_b);
    let mid_y = h * 0.5;

    vec![
        Draw2dCommand::RoundedRect {
            rect: Rect::new(2.0, mid_y - 2.0, w - 4.0, 4.0),
            radii: [2.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 0.5,
            opacity: 0.85,
        },
        Draw2dCommand::Rect {
            rect: Rect::new(lo_x, mid_y - 2.0, (hi_x - lo_x).max(2.0), 4.0),
            fill: Draw2dColor::Token(Token::WARNING),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.72,
        },
        Draw2dCommand::Circle {
            center: Vec2::new(x_a, mid_y),
            radius: 3.5,
            fill: Draw2dColor::Token(Token::SURFACE),
            stroke: Draw2dColor::Token(Token::OUTLINE_STRONG),
            stroke_width: 1.25,
            opacity: 0.9,
        },
        Draw2dCommand::Circle {
            center: Vec2::new(x_b, mid_y),
            radius: 3.5,
            fill: Draw2dColor::Token(Token::PRIMARY),
            stroke: Draw2dColor::Token(Token::ON_PRIMARY),
            stroke_width: 1.0,
            opacity: 0.95,
        },
    ]
}

pub fn build_whitebox_panel(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    let col_desc = RawNodeDesc::container()
        .flex_grow(1.0)
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(ui_key!("daw_whitebox_col"), col_desc, |col| {
        col.card(KEY_WHITEBOX_CARD, CardDesc::default(), |card| {
            let active_name = state
                .snapshot
                .active_track()
                .map(|t| t.name.as_str())
                .unwrap_or("主合成器");
            card.text(
                ui_key!("daw_whitebox_heading"),
                format!("白盒合成器 · {active_name}"),
                TextStyle::sized(14.0),
            );
            card.divider(ui_key!("daw_whitebox_div"), DividerDesc::rule());

            let params = state.snapshot.synth_params;
            build_param_slider(
                card,
                KEY_SYNTH_CUTOFF,
                params.cutoff_hz,
                SynthParamKey::CutoffHz,
            );
            build_param_slider(
                card,
                KEY_SYNTH_RESONANCE,
                params.resonance,
                SynthParamKey::Resonance,
            );
            build_param_slider(
                card,
                KEY_SYNTH_ATTACK,
                params.attack_ms,
                SynthParamKey::AttackMs,
            );
            build_param_slider(
                card,
                KEY_SYNTH_DECAY,
                params.decay_ms,
                SynthParamKey::DecayMs,
            );
            build_param_slider(
                card,
                KEY_SYNTH_SUSTAIN,
                params.sustain,
                SynthParamKey::Sustain,
            );
            build_param_slider(
                card,
                KEY_SYNTH_RELEASE,
                params.release_ms,
                SynthParamKey::ReleaseMs,
            );
        });
    });
}

pub fn build_whitebox_drawer_panel(
    track_name: &str,
    params: SynthParamsSnapshot,
    view: &mut ViewBuilder<'_>,
) {
    build_whitebox_drawer_panel_with_diff(track_name, None, params, None, view);
}

pub fn build_whitebox_drawer_panel_with_diff(
    track_name: &str,
    track_id: Option<TrackId>,
    params: SynthParamsSnapshot,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    let wrap_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .padding(Edges::ltrb(
            8.0,
            2.0,
            8.0,
            WHITEBOX_DRAWER_PADDING_BOTTOM_PX,
        ))
        .gap(3.0);
    view.container(ui_key!("daw_whitebox_drawer"), wrap_desc, |wrap| {
        wrap.text(
            ui_key!("daw_whitebox_drawer_title"),
            format!("白盒参数 · {track_name}（滚轮/Shift 微调 · 双击复位）"),
            TextStyle::sized(12.0),
        );
        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .padding(Edges::ltrb(0.0, 0.0, 0.0, 4.0)),
            ),
            ..ScrollViewConfig::vertical()
        };
        wrap.scroll_view(KEY_WHITEBOX_DRAWER_SCROLL, scroll_cfg, |sv| {
            let grid_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(12.0);
            sv.container(ui_key!("daw_whitebox_drawer_cols"), grid_desc, |cols| {
                let left_desc = RawNodeDesc::container().flex_grow(1.0).gap(2.0);
                cols.container(ui_key!("daw_whitebox_col_l"), left_desc, |col| {
                    build_workspace_param_slider(
                        col,
                        KEY_SYNTH_CUTOFF ^ 0x10,
                        params.cutoff_hz,
                        SynthParamKey::CutoffHz,
                        diff_overlay.and_then(|d| {
                            find_synth_param_diff(d, track_id, SynthParamKey::CutoffHz)
                        }),
                    );
                    build_workspace_param_slider(
                        col,
                        KEY_SYNTH_RESONANCE ^ 0x10,
                        params.resonance,
                        SynthParamKey::Resonance,
                        diff_overlay.and_then(|d| {
                            find_synth_param_diff(d, track_id, SynthParamKey::Resonance)
                        }),
                    );
                    build_workspace_param_slider(
                        col,
                        KEY_SYNTH_ATTACK ^ 0x10,
                        params.attack_ms,
                        SynthParamKey::AttackMs,
                        diff_overlay.and_then(|d| {
                            find_synth_param_diff(d, track_id, SynthParamKey::AttackMs)
                        }),
                    );
                });
                let right_desc = RawNodeDesc::container().flex_grow(1.0).gap(2.0);
                cols.container(ui_key!("daw_whitebox_col_r"), right_desc, |col| {
                    build_workspace_param_slider(
                        col,
                        KEY_SYNTH_DECAY ^ 0x10,
                        params.decay_ms,
                        SynthParamKey::DecayMs,
                        diff_overlay.and_then(|d| {
                            find_synth_param_diff(d, track_id, SynthParamKey::DecayMs)
                        }),
                    );
                    build_workspace_param_slider(
                        col,
                        KEY_SYNTH_SUSTAIN ^ 0x10,
                        params.sustain,
                        SynthParamKey::Sustain,
                        diff_overlay.and_then(|d| {
                            find_synth_param_diff(d, track_id, SynthParamKey::Sustain)
                        }),
                    );
                    build_workspace_param_slider(
                        col,
                        KEY_SYNTH_RELEASE ^ 0x10,
                        params.release_ms,
                        SynthParamKey::ReleaseMs,
                        diff_overlay.and_then(|d| {
                            find_synth_param_diff(d, track_id, SynthParamKey::ReleaseMs)
                        }),
                    );
                });
            });
        });
    });
}

fn build_param_slider(view: &mut ViewBuilder<'_>, key: u64, value: f64, param_key: SynthParamKey) {
    let (min, max) = param_key.range();
    let label = synth_param_label(param_key);
    let readout = format_synth_param(param_key, value);
    let header_key = key ^ 0x55AA_1001;
    let label_key = key ^ 0x55AA_1002;
    let badge_key = key ^ 0x55AA_1003;

    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(8.0);
    view.container(header_key, row_desc, |row| {
        row.text(label_key, label, TextStyle::sized(12.0));
        row.badge(badge_key, BadgeDesc::label(readout));
    });

    let mut slider_desc = SliderDesc::new(Rect::ZERO, "", value as f32, min as f32, max as f32);
    slider_desc.accessible_name = Some(label.to_string());
    view.slider_action_sized(key, slider_desc, 220.0, move |next| {
        DawAction::SetSynthParam {
            key: param_key,
            value: next,
        }
    });
}

fn build_workspace_param_slider(
    view: &mut ViewBuilder<'_>,
    key: u64,
    value: f64,
    param_key: SynthParamKey,
    diff_pair: Option<(f64, f64)>,
) {
    let (min, max) = param_key.range();
    let label = synth_param_label(param_key);
    let readout = format_synth_param(param_key, value);
    let header_key = key ^ 0x55AA_2001;
    let label_key = key ^ 0x55AA_2002;
    let badge_key = key ^ 0x55AA_2003;
    let diff_badge_key = key ^ 0x55AA_2004;
    let diff_ghost_key = key ^ 0x55AA_2005;

    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    view.container(header_key, row_desc, |row| {
        row.text(label_key, label, TextStyle::sized(12.0));
        row.badge(badge_key, BadgeDesc::label(readout));
        if let Some((before, after)) = diff_pair {
            row.badge(
                diff_badge_key,
                BadgeDesc::label(format_param_diff_badge(param_key, before, after)),
            );
        }
    });

    let mut slider_desc = SliderDesc::new(Rect::ZERO, "", value as f32, min as f32, max as f32);
    slider_desc.accessible_name = Some(label.to_string());
    view.slider_action_sized(key, slider_desc, 220.0, move |next| {
        WorkspaceAction::SetSynthParamFine {
            key: param_key,
            value: next,
        }
    });

    if let Some((before, after)) = diff_pair {
        let ghost_cmds = build_param_diff_ghost_commands(param_key, before, after, 220.0, 10.0);
        view.canvas_draw_list(diff_ghost_key, Some(Vec2::new(220.0, 10.0)), ghost_cmds);
    }
}
