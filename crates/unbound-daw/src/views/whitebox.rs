use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, CardDesc, DividerDesc, RawNodeDesc, SliderDesc, TextStyle, ui_key,
};
use unbound_ui::math::Rect;

use crate::app::DawAppState;
use crate::bridge::SynthParamKey;
use crate::views::{
    DawAction, KEY_SYNTH_ATTACK, KEY_SYNTH_CUTOFF, KEY_SYNTH_DECAY, KEY_SYNTH_RELEASE,
    KEY_SYNTH_RESONANCE, KEY_SYNTH_SUSTAIN, KEY_WHITEBOX_CARD,
};

pub fn build_whitebox_panel(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    let col_desc = RawNodeDesc::container().flex_grow(1.0).gap(8.0);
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
                TextStyle::sized(15.0),
            );
            card.divider(ui_key!("daw_whitebox_div"), DividerDesc::rule());

            let params = state.snapshot.synth_params;
            build_param_slider(
                card,
                KEY_SYNTH_CUTOFF,
                "截止频率",
                format!("{:.0} Hz", params.cutoff_hz),
                params.cutoff_hz as f32,
                SynthParamKey::CutoffHz,
            );
            build_param_slider(
                card,
                KEY_SYNTH_RESONANCE,
                "滤波器共振",
                format!("{:.2}", params.resonance),
                params.resonance as f32,
                SynthParamKey::Resonance,
            );
            build_param_slider(
                card,
                KEY_SYNTH_ATTACK,
                "起音时间",
                format!("{:.0} ms", params.attack_ms),
                params.attack_ms as f32,
                SynthParamKey::AttackMs,
            );
            build_param_slider(
                card,
                KEY_SYNTH_DECAY,
                "衰减时间",
                format!("{:.0} ms", params.decay_ms),
                params.decay_ms as f32,
                SynthParamKey::DecayMs,
            );
            build_param_slider(
                card,
                KEY_SYNTH_SUSTAIN,
                "持续电平",
                format!("{:.0}%", params.sustain * 100.0),
                params.sustain as f32,
                SynthParamKey::Sustain,
            );
            build_param_slider(
                card,
                KEY_SYNTH_RELEASE,
                "释音时间",
                format!("{:.0} ms", params.release_ms),
                params.release_ms as f32,
                SynthParamKey::ReleaseMs,
            );
        });
    });
}

fn build_param_slider(
    view: &mut ViewBuilder<'_>,
    key: u64,
    label: &str,
    readout: String,
    value: f32,
    param_key: SynthParamKey,
) {
    let (min, max) = param_key.range();
    let header_key = key ^ 0x55AA_1001;
    let label_key = key ^ 0x55AA_1002;
    let badge_key = key ^ 0x55AA_1003;

    view.row(header_key, |row| {
        row.text(label_key, label, TextStyle::sized(13.0));
        row.badge(badge_key, BadgeDesc::label(readout));
    });

    let slider_desc = SliderDesc::new(Rect::ZERO, label, value, min as f32, max as f32);
    view.slider_action_sized(key, slider_desc, 260.0, move |next| {
        DawAction::SetSynthParam {
            key: param_key,
            value: next,
        }
    });
}
