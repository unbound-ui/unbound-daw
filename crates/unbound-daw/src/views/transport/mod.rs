pub mod midi_group;

use unbound_app::Edges;
use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, SegmentedDesc, TextStyle,
    TitleBarDesc, ui_key,
};
use unbound_daw_core::audio_record::{AudioInputDeviceInfo, AudioRecordState};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::midi_record::MidiRecordingSnapshot;
use unbound_ui::icons::FluentIcon;
use unbound_ui::math::Rect;
use unbound_ui::theme::{ThemeKind, Token};

use crate::app::DawAppState;
use crate::bridge::{EngineStatus, TransportState};
use crate::views::meters::WorkspaceTelemetry;
use crate::views::project_ux::{MidiHotplugNotice, ProjectBundleUiSummary};
use crate::views::viewmodel::WorkspaceAction;
use crate::views::{
    DawAction, KEY_BPM_DOWN_BTN, KEY_BPM_UP_BTN, KEY_EXPORT_BTN, KEY_LOOP_BTN,
    KEY_OPEN_PROJECT_BTN, KEY_PLAY_BTN, KEY_REDO_BTN, KEY_SAVE_PROJECT_BTN, KEY_STOP_BTN,
    KEY_STREAMING_DELIVERY_BTN, KEY_THEME_SEGMENTED, KEY_TRANSPORT_BAR, KEY_TRANSPORT_EDIT_GROUP,
    KEY_TRANSPORT_PROJECT_GROUP, KEY_TRANSPORT_TEMPO_GROUP, KEY_UNDO_BTN,
};

pub use midi_group::{
    build_midi_and_record_group, elide_transport_port_label, format_midi_count_in_badge,
    format_midi_port_label, format_midi_pulse_badge, format_midi_record_mode_label,
};

pub const TRANSPORT_NARROW_WIDTH_PX: f32 = 1080.0;
pub const TRANSPORT_STANDARD_GAP_PX: f32 = 8.0;
pub const TRANSPORT_NARROW_GAP_PX: f32 = 4.0;
pub const TRANSPORT_GROUP_STANDARD_GAP_PX: f32 = 5.0;
pub const TRANSPORT_GROUP_NARROW_GAP_PX: f32 = 3.0;
pub const TRANSPORT_MIDI_GROUP_STANDARD_GAP_PX: f32 = 5.0;
pub const TRANSPORT_MIDI_GROUP_NARROW_GAP_PX: f32 = 3.0;
pub const TRANSPORT_PORT_STANDARD_MAX_CHARS: usize = 16;
pub const TRANSPORT_PORT_NARROW_MAX_CHARS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportBarLayoutSpec {
    pub narrow: bool,
    pub bar_gap_px: f32,
    pub group_gap_px: f32,
    pub midi_group_gap_px: f32,
    pub port_label_max_chars: usize,
}

pub fn compute_transport_bar_layout(viewport_width: f32) -> TransportBarLayoutSpec {
    let narrow = viewport_width.is_finite() && viewport_width <= TRANSPORT_NARROW_WIDTH_PX;
    if narrow {
        TransportBarLayoutSpec {
            narrow: true,
            bar_gap_px: TRANSPORT_NARROW_GAP_PX,
            group_gap_px: TRANSPORT_GROUP_NARROW_GAP_PX,
            midi_group_gap_px: TRANSPORT_MIDI_GROUP_NARROW_GAP_PX,
            port_label_max_chars: TRANSPORT_PORT_NARROW_MAX_CHARS,
        }
    } else {
        TransportBarLayoutSpec {
            narrow: false,
            bar_gap_px: TRANSPORT_STANDARD_GAP_PX,
            group_gap_px: TRANSPORT_GROUP_STANDARD_GAP_PX,
            midi_group_gap_px: TRANSPORT_MIDI_GROUP_STANDARD_GAP_PX,
            port_label_max_chars: TRANSPORT_PORT_STANDARD_MAX_CHARS,
        }
    }
}

pub struct TransportViewportOptions<'a> {
    pub viewport_width: f32,
    pub project_bundle: Option<&'a ProjectBundleUiSummary>,
    pub audio_record_state: Option<&'a AudioRecordState>,
    pub audio_input_devices: &'a [AudioInputDeviceInfo],
    pub selected_audio_input_id: Option<&'a str>,
    pub midi_hotplug: Option<&'a MidiHotplugNotice>,
}

impl Default for TransportViewportOptions<'_> {
    fn default() -> Self {
        Self {
            viewport_width: 1280.0,
            project_bundle: None,
            audio_record_state: None,
            audio_input_devices: &[],
            selected_audio_input_id: None,
            midi_hotplug: None,
        }
    }
}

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
    build_title_and_transport_full(
        state,
        time_sig_numerator,
        time_sig_denominator,
        telemetry,
        diff_overlay,
        None,
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_title_and_transport_full(
    state: &DawAppState,
    time_sig_numerator: u8,
    time_sig_denominator: u8,
    telemetry: Option<&WorkspaceTelemetry>,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    let options = TransportViewportOptions::default();
    build_title_and_transport_for_viewport(
        state,
        time_sig_numerator,
        time_sig_denominator,
        telemetry,
        diff_overlay,
        midi_recording,
        &options,
        view,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn build_title_and_transport_for_viewport(
    state: &DawAppState,
    time_sig_numerator: u8,
    time_sig_denominator: u8,
    telemetry: Option<&WorkspaceTelemetry>,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    midi_recording: Option<&MidiRecordingSnapshot>,
    options: &TransportViewportOptions<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let layout = compute_transport_bar_layout(options.viewport_width);
    let title_text = options
        .project_bundle
        .map(ProjectBundleUiSummary::title_bar_label)
        .unwrap_or_else(|| "Unbound DAW".to_string());

    let header_wrap = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(0.0, 4.0, 0.0, 2.0))
        .gap(4.0);
    view.container(ui_key!("daw_title_safe_wrap"), header_wrap, |wrap| {
        wrap.title_bar_with(TitleBarDesc::new(title_text));

        let bar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(layout.bar_gap_px);
        wrap.container(KEY_TRANSPORT_BAR, bar_desc, |bar| {
            build_project_and_playback_group(state, options.project_bundle, layout, bar);
            build_midi_and_record_group(
                midi_recording,
                options.audio_record_state,
                options.audio_input_devices,
                options.selected_audio_input_id,
                options.midi_hotplug,
                layout,
                bar,
            );
            build_tempo_and_position_group(
                state,
                time_sig_numerator,
                time_sig_denominator,
                telemetry,
                diff_overlay,
                layout,
                bar,
            );
            build_edit_and_view_group(state, layout, bar);
        });
    });
}

fn build_project_and_playback_group(
    state: &DawAppState,
    project_bundle: Option<&ProjectBundleUiSummary>,
    layout: TransportBarLayoutSpec,
    bar: &mut ViewBuilder<'_>,
) {
    let group_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(4.0, 2.0, 4.0, 2.0))
        .gap(layout.group_gap_px);
    bar.container(KEY_TRANSPORT_PROJECT_GROUP, group_desc, |group| {
        let open_label = if layout.narrow {
            "打开"
        } else {
            "打开工程"
        };
        let open_btn = ButtonDesc::new(Rect::ZERO, open_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("打开工程");
        group.button_action(
            KEY_OPEN_PROJECT_BTN,
            open_btn,
            WorkspaceAction::RequestOpenProject,
        );

        let save_label = if layout.narrow {
            "保存"
        } else {
            "保存工程"
        };
        let save_btn = ButtonDesc::new(Rect::ZERO, save_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("保存工程");
        group.button_action(
            KEY_SAVE_PROJECT_BTN,
            save_btn,
            WorkspaceAction::RequestSaveProject,
        );

        let archive_label = if layout.narrow {
            "归档"
        } else {
            "工程归档"
        };
        let archive_btn = ButtonDesc::new(Rect::ZERO, archive_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("打开工程归档与素材打包");
        group.button_action(
            crate::views::KEY_PROJECT_ARCHIVE_BTN,
            archive_btn,
            WorkspaceAction::OpenProjectArchive,
        );

        if let Some(bundle) = project_bundle {
            if let Some(unsaved) = bundle.unsaved_badge_label() {
                group.badge(
                    ui_key!("daw_project_unsaved_badge"),
                    BadgeDesc::label(unsaved),
                );
            }
            if let Some(missing) = bundle.missing_assets_badge_label(layout.narrow) {
                let missing_btn = ButtonDesc::new(Rect::ZERO, missing)
                    .with_variant(ButtonVariant::Secondary)
                    .compact()
                    .with_accessible_name("打开缺失素材智能重定位");
                group.button_action(
                    ui_key!("daw_project_missing_assets_badge"),
                    missing_btn,
                    WorkspaceAction::OpenAssetRelocator,
                );
            }
        }

        let is_playing = state.snapshot.transport == TransportState::Playing;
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
        group.button_action(KEY_PLAY_BTN, play_btn, DawAction::TogglePlay);

        let stop_btn = ButtonDesc::new(Rect::ZERO, "停止")
            .with_variant(ButtonVariant::Secondary)
            .with_shell_icon(FluentIcon::Stop)
            .compact()
            .with_accessible_name("停止");
        group.button_action(KEY_STOP_BTN, stop_btn, DawAction::Stop);

        let loop_btn = ButtonDesc::toggle_button("循环", state.snapshot.loop_enabled)
            .compact()
            .with_accessible_name("循环播放");
        group.button_action(KEY_LOOP_BTN, loop_btn, DawAction::ToggleLoop);
    });
}

fn build_tempo_and_position_group(
    state: &DawAppState,
    time_sig_numerator: u8,
    time_sig_denominator: u8,
    telemetry: Option<&WorkspaceTelemetry>,
    diff_overlay: Option<&DiffOverlaySnapshot>,
    layout: TransportBarLayoutSpec,
    bar: &mut ViewBuilder<'_>,
) {
    let group_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(4.0, 2.0, 4.0, 2.0))
        .gap(layout.group_gap_px);
    bar.container(KEY_TRANSPORT_TEMPO_GROUP, group_desc, |group| {
        let bpm_down = ButtonDesc::new(Rect::ZERO, "-5")
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("降低速度");
        group.button_action(
            KEY_BPM_DOWN_BTN,
            bpm_down,
            DawAction::AdjustBpmMilli(-5_000),
        );

        let bpm_text = format!("{:.1} BPM", state.snapshot.bpm());
        group.badge(ui_key!("daw_bpm_readout"), BadgeDesc::label(bpm_text));

        if let Some((before_milli, after_milli)) = diff_overlay.and_then(|d| d.bpm_change) {
            let diff_badge = format_bpm_diff_badge(before_milli, after_milli);
            group.badge(ui_key!("daw_bpm_diff_badge"), BadgeDesc::label(diff_badge));
        }

        let bpm_up = ButtonDesc::new(Rect::ZERO, "+5")
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("提高速度");
        group.button_action(KEY_BPM_UP_BTN, bpm_up, DawAction::AdjustBpmMilli(5_000));

        let sig_text = format!("{time_sig_numerator}/{time_sig_denominator}");
        group.badge(ui_key!("daw_time_sig_badge"), BadgeDesc::label(sig_text));

        let pos_text = state.snapshot.formatted_position();
        group.text(
            ui_key!("daw_position_readout"),
            pos_text,
            TextStyle::sized(if layout.narrow { 13.0 } else { 14.0 }),
        );

        if let Some(meta) = telemetry {
            group.badge(
                ui_key!("daw_transport_cpu_badge"),
                BadgeDesc::label(meta.formatted_cpu_xrun()),
            );
        }
    });
}

fn build_edit_and_view_group(
    state: &DawAppState,
    layout: TransportBarLayoutSpec,
    bar: &mut ViewBuilder<'_>,
) {
    let is_offline = state.snapshot.status == EngineStatus::Offline;
    let group_desc = RawNodeDesc::container()
        .row()
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(4.0, 2.0, 4.0, 2.0))
        .gap(layout.group_gap_px);
    bar.container(KEY_TRANSPORT_EDIT_GROUP, group_desc, |group| {
        let undo_btn = ButtonDesc::new(Rect::ZERO, "撤销")
            .with_variant(ButtonVariant::Secondary)
            .with_shell_icon(FluentIcon::Undo)
            .compact()
            .with_accessible_name("撤销");
        group.button_action(KEY_UNDO_BTN, undo_btn, DawAction::Undo);

        let redo_btn = ButtonDesc::new(Rect::ZERO, "重做")
            .with_variant(ButtonVariant::Secondary)
            .with_shell_icon(FluentIcon::Redo)
            .compact()
            .with_accessible_name("重做");
        group.button_action(KEY_REDO_BTN, redo_btn, DawAction::Redo);

        let hw_label = if layout.narrow {
            "硬件"
        } else {
            "硬件设置"
        };
        let hw_btn = ButtonDesc::new(Rect::ZERO, hw_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("打开硬件与音频偏好设置");
        group.button_action(
            crate::views::KEY_HARDWARE_PREFS_BTN,
            hw_btn,
            WorkspaceAction::OpenHardwarePrefs,
        );

        let export_label = if layout.narrow {
            "导出"
        } else if is_offline {
            "离线导出"
        } else {
            "成品导出"
        };
        let delivery_btn = ButtonDesc::new(Rect::ZERO, "交付")
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name("打开流媒体成品导出向导");
        group.button_action(
            KEY_STREAMING_DELIVERY_BTN,
            delivery_btn,
            WorkspaceAction::OpenStreamingDelivery,
        );
        let export_btn = ButtonDesc::new(Rect::ZERO, export_label)
            .with_variant(ButtonVariant::Secondary)
            .with_shell_icon(FluentIcon::Save)
            .compact()
            .with_accessible_name("导出 WAV 音频");
        group.button_action(KEY_EXPORT_BTN, export_btn, DawAction::ExportWav);

        let selected_theme = usize::from(state.theme == ThemeKind::Light);
        let theme_seg =
            SegmentedDesc::new(Rect::ZERO, &["深色", "浅色"]).with_selected(selected_theme);
        group.segmented_action(KEY_THEME_SEGMENTED, theme_seg, DawAction::SetThemeIndex);
        group.declare_semantic(KEY_THEME_SEGMENTED, Role::RadioGroup, "界面主题");
    });
}
