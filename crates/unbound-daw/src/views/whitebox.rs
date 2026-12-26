use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, CardDesc, Dim, DividerDesc, RawNodeDesc, SliderDesc, TextStyle, ui_key,
};
use unbound_ui::math::Rect;

use crate::app::DawAppState;
use crate::bridge::{SynthParamKey, SynthParamsSnapshot};
use crate::views::viewmodel::WorkspaceAction;
use crate::views::{
    DawAction, KEY_SYNTH_ATTACK, KEY_SYNTH_CUTOFF, KEY_SYNTH_DECAY, KEY_SYNTH_RELEASE,
    KEY_SYNTH_RESONANCE, KEY_SYNTH_SUSTAIN, KEY_WHITEBOX_CARD,
};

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
    let wrap_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .gap(6.0);
    view.container(ui_key!("daw_whitebox_drawer"), wrap_desc, |wrap| {
        wrap.text(
            ui_key!("daw_whitebox_drawer_title"),
            format!("白盒参数 · {track_name}（滚轮/Shift 微调 · 双击复位）"),
            TextStyle::sized(13.0),
        );
        let grid_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(12.0);
        wrap.container(ui_key!("daw_whitebox_drawer_cols"), grid_desc, |cols| {
            let left_desc = RawNodeDesc::container().flex_grow(1.0).gap(4.0);
            cols.container(ui_key!("daw_whitebox_col_l"), left_desc, |col| {
                build_workspace_param_slider(
                    col,
                    KEY_SYNTH_CUTOFF ^ 0x10,
                    params.cutoff_hz,
                    SynthParamKey::CutoffHz,
                );
                build_workspace_param_slider(
                    col,
                    KEY_SYNTH_RESONANCE ^ 0x10,
                    params.resonance,
                    SynthParamKey::Resonance,
                );
                build_workspace_param_slider(
                    col,
                    KEY_SYNTH_ATTACK ^ 0x10,
                    params.attack_ms,
                    SynthParamKey::AttackMs,
                );
            });
            let right_desc = RawNodeDesc::container().flex_grow(1.0).gap(4.0);
            cols.container(ui_key!("daw_whitebox_col_r"), right_desc, |col| {
                build_workspace_param_slider(
                    col,
                    KEY_SYNTH_DECAY ^ 0x10,
                    params.decay_ms,
                    SynthParamKey::DecayMs,
                );
                build_workspace_param_slider(
                    col,
                    KEY_SYNTH_SUSTAIN ^ 0x10,
                    params.sustain,
                    SynthParamKey::Sustain,
                );
                build_workspace_param_slider(
                    col,
                    KEY_SYNTH_RELEASE ^ 0x10,
                    params.release_ms,
                    SynthParamKey::ReleaseMs,
                );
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
) {
    let (min, max) = param_key.range();
    let label = synth_param_label(param_key);
    let readout = format_synth_param(param_key, value);
    let header_key = key ^ 0x55AA_2001;
    let label_key = key ^ 0x55AA_2002;
    let badge_key = key ^ 0x55AA_2003;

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
        WorkspaceAction::SetSynthParamFine {
            key: param_key,
            value: next,
        }
    });
}
