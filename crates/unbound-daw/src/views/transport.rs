use unbound_app::Edges;
use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle,
    TitleBarDesc, ui_key,
};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_ui::icons::FluentIcon;
use unbound_ui::math::Rect;
use unbound_ui::theme::{ThemeKind, Token};

use crate::app::DawAppState;
use crate::bridge::{EngineStatus, TransportState};
use crate::views::meters::WorkspaceTelemetry;
use crate::views::{
    DawAction, KEY_BPM_DOWN_BTN, KEY_BPM_UP_BTN, KEY_EXPORT_BTN, KEY_LOOP_BTN, KEY_PLAY_BTN,
    KEY_REDO_BTN, KEY_STOP_BTN, KEY_THEME_SEGMENTED, KEY_TRANSPORT_BAR, KEY_UNDO_BTN,
};

pub fn format_bpm_diff_badge(before_milli: u32, after_milli: u32) -> String {
    let format_one = |milli: u32| -> String {
        if milli.is_multiple_of(1_000) {
            format!("{}", milli / 1_000)
        } else {
            format!("{:.1}", f64::from(milli) / 1_000.0)
        }
    };
    format!(
        "{} → {} BPM",
        format_one(before_milli),
        format_one(after_milli)
    )
}

pub fn build_title_and_transport(state: &DawAppState, view: &mut ViewBuilder<'_>) {
    build_title_and_transport_with_meta(state, 4, 4, None, view);
}

pub fn build_title_and_transport_with_meta(
    state: &DawAppState,
    time_sig_numerator: u8,
    time_sig_denominator: u8,
    telemetry: Option<&WorkspaceTelemetry>,
    view: &mut ViewBuilder<'_>,
) {
    build_title_and_transport_with_diff(
        state,
        time_sig_numerator,
        time_sig_denominator,
        telemetry,
        None,
        view,
    );
}

pub fn build_title_and_transport_with_diff(
    state: &DawAppState,
    time_sig_numerator: u8,
    time_sig_denominator: u8,
    telemetry: Option<&WorkspaceTelemetry>,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    let header_wrap = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(0.0, 4.0, 0.0, 2.0))
        .gap(4.0);
    view.container(ui_key!("daw_title_safe_wrap"), header_wrap, |wrap| {
        wrap.title_bar_with(TitleBarDesc::new("Unbound DAW"));

        let bar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        wrap.container(KEY_TRANSPORT_BAR, bar_desc, |bar| {
            let is_playing = state.snapshot.transport == TransportState::Playing;
            let is_offline = state.snapshot.status == EngineStatus::Offline;

            let play_label = if is_playing { "暂停" } else { "播放" };
            let play_icon = if is_playing {
                FluentIcon::Pause
            } else {
                FluentIcon::Play
            };
            let play_btn = ButtonDesc::new(Rect::ZERO, play_label)
                .with_variant(ButtonVariant::Primary)
                .with_shell_icon(play_icon)
                .compact()
                .with_accessible_name(play_label);
            bar.button_action(KEY_PLAY_BTN, play_btn, DawAction::TogglePlay);

            let stop_btn = ButtonDesc::new(Rect::ZERO, "停止")
                .with_variant(ButtonVariant::Secondary)
                .with_shell_icon(FluentIcon::Stop)
                .compact()
                .with_accessible_name("停止");
            bar.button_action(KEY_STOP_BTN, stop_btn, DawAction::Stop);

            let loop_btn = ButtonDesc::toggle_button("循环", state.snapshot.loop_enabled)
                .compact()
                .with_accessible_name("循环播放");
            bar.button_action(KEY_LOOP_BTN, loop_btn, DawAction::ToggleLoop);

            let bpm_down = ButtonDesc::new(Rect::ZERO, "-5")
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name("降低速度");
            bar.button_action(
                KEY_BPM_DOWN_BTN,
                bpm_down,
                DawAction::AdjustBpmMilli(-5_000),
            );

            let bpm_text = format!("{:.1} BPM", state.snapshot.bpm());
            bar.badge(ui_key!("daw_bpm_readout"), BadgeDesc::label(bpm_text));

            if let Some((before_milli, after_milli)) = diff_overlay.and_then(|d| d.bpm_change) {
                let diff_badge = format_bpm_diff_badge(before_milli, after_milli);
                bar.badge(ui_key!("daw_bpm_diff_badge"), BadgeDesc::label(diff_badge));
            }

            let bpm_up = ButtonDesc::new(Rect::ZERO, "+5")
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name("提高速度");
            bar.button_action(KEY_BPM_UP_BTN, bpm_up, DawAction::AdjustBpmMilli(5_000));

            let sig_text = format!("{time_sig_numerator}/{time_sig_denominator}");
            bar.badge(ui_key!("daw_time_sig_badge"), BadgeDesc::label(sig_text));

            let pos_text = state.snapshot.formatted_position();
            bar.text(
                ui_key!("daw_position_readout"),
                pos_text,
                TextStyle::sized(14.0),
            );

            if let Some(meta) = telemetry {
                bar.badge(
                    ui_key!("daw_transport_cpu_badge"),
                    BadgeDesc::label(meta.formatted_cpu_xrun()),
                );
            }

            let undo_btn = ButtonDesc::new(Rect::ZERO, "撤销")
                .with_variant(ButtonVariant::Secondary)
                .with_shell_icon(FluentIcon::Undo)
                .compact()
                .with_accessible_name("撤销");
            bar.button_action(KEY_UNDO_BTN, undo_btn, DawAction::Undo);

            let redo_btn = ButtonDesc::new(Rect::ZERO, "重做")
                .with_variant(ButtonVariant::Secondary)
                .with_shell_icon(FluentIcon::Redo)
                .compact()
                .with_accessible_name("重做");
            bar.button_action(KEY_REDO_BTN, redo_btn, DawAction::Redo);

            let export_label = if is_offline {
                "离线导出"
            } else {
                "导出 WAV"
            };
            let export_btn = ButtonDesc::new(Rect::ZERO, export_label)
                .with_variant(ButtonVariant::Secondary)
                .with_shell_icon(FluentIcon::Save)
                .compact()
                .with_accessible_name("导出 WAV");
            bar.button_action(KEY_EXPORT_BTN, export_btn, DawAction::ExportWav);

            let selected_theme = usize::from(state.theme == ThemeKind::Light);
            let theme_seg =
                SegmentedDesc::new(Rect::ZERO, &["深色", "浅色"]).with_selected(selected_theme);
            bar.segmented_action(KEY_THEME_SEGMENTED, theme_seg, DawAction::SetThemeIndex);
            bar.declare_semantic(KEY_THEME_SEGMENTED, Role::RadioGroup, "界面主题");
        });
    });
}
