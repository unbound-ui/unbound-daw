use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::EngineStatus;
use crate::views::studio_transport::copy::{
    COPY_ACC_COMMAND_PALETTE, COPY_ACC_LOAD_CAPSULE, COPY_ACC_PERF_DETAILS, COPY_ACC_STATUS_BAR,
    COPY_BTN_COMMAND_PALETTE, COPY_BTN_COMMAND_PALETTE_NARROW, COPY_BTN_PERF_DETAILS,
    COPY_BTN_PERF_DETAILS_NARROW, COPY_LOAD_TIER_CRITICAL, COPY_LOAD_TIER_NORMAL,
    COPY_LOAD_TIER_WARNING, COPY_STATUS_READY_NOTICE, format_audio_mode_capsule,
    format_load_xrun_capsule, format_sample_rate_buffer_capsule, format_voices_history_capsule,
};
use crate::views::studio_transport::state::{
    KEY_STUDIO_STATUS_AUDIO_CAPSULE, KEY_STUDIO_STATUS_BAR, KEY_STUDIO_STATUS_CMD_PALETTE_BTN,
    KEY_STUDIO_STATUS_LOAD_CANVAS, KEY_STUDIO_STATUS_PERF_BTN, KEY_STUDIO_STATUS_SR_CAPSULE,
    KEY_STUDIO_STATUS_VOICE_CAPSULE, LOAD_CRITICAL_THRESHOLD_PERCENT,
    LOAD_WARNING_THRESHOLD_PERCENT, LoadAlertTier, STUDIO_NARROW_VIEWPORT_PX, StudioStatusBarProps,
    StudioTransportAction,
};
use crate::views::tracks::is_dark_theme;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioStatusBarLayoutSpec {
    pub narrow: bool,
    pub bar_gap_px: f32,
    pub load_capsule_width_px: f32,
    pub load_capsule_height_px: f32,
    pub show_notice_text: bool,
}

impl StudioStatusBarLayoutSpec {
    pub fn for_viewport(viewport_width: f32) -> Self {
        let narrow = viewport_width.is_finite() && viewport_width <= STUDIO_NARROW_VIEWPORT_PX;
        if narrow {
            Self {
                narrow: true,
                bar_gap_px: 5.0,
                load_capsule_width_px: 132.0,
                load_capsule_height_px: 22.0,
                show_notice_text: false,
            }
        } else {
            Self {
                narrow: false,
                bar_gap_px: 8.0,
                load_capsule_width_px: 164.0,
                load_capsule_height_px: 22.0,
                show_notice_text: true,
            }
        }
    }
}

pub fn classify_load_alert(cpu_load_percent: f32, xrun_count: u64) -> LoadAlertTier {
    if xrun_count > 0 {
        return LoadAlertTier::Critical;
    }
    let load = if cpu_load_percent.is_finite() && cpu_load_percent >= 0.0 {
        cpu_load_percent
    } else {
        0.0
    };
    if load >= LOAD_CRITICAL_THRESHOLD_PERCENT {
        LoadAlertTier::Critical
    } else if load >= LOAD_WARNING_THRESHOLD_PERCENT {
        LoadAlertTier::Warning
    } else {
        LoadAlertTier::Normal
    }
}

pub const fn load_tier_label(tier: LoadAlertTier) -> &'static str {
    match tier {
        LoadAlertTier::Normal => COPY_LOAD_TIER_NORMAL,
        LoadAlertTier::Warning => COPY_LOAD_TIER_WARNING,
        LoadAlertTier::Critical => COPY_LOAD_TIER_CRITICAL,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_load_capsule_commands(
    cpu_load_percent: f32,
    xrun_count: u64,
    tier: LoadAlertTier,
    narrow: bool,
    dark: bool,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let w = width.max(112.0);
    let h = height.max(20.0);
    let mut cmds = Vec::with_capacity(5);

    let (bg, border, accent, text_fg) = match (tier, dark) {
        (LoadAlertTier::Normal, true) => (
            Draw2dColor::Rgba([20, 42, 32, 255]),
            Draw2dColor::Rgba([48, 146, 98, 255]),
            Draw2dColor::Rgba([62, 206, 134, 255]),
            Draw2dColor::Rgba([208, 244, 224, 255]),
        ),
        (LoadAlertTier::Normal, false) => (
            Draw2dColor::Rgba([226, 246, 234, 255]),
            Draw2dColor::Rgba([48, 152, 98, 255]),
            Draw2dColor::Rgba([28, 148, 88, 255]),
            Draw2dColor::Rgba([18, 76, 46, 255]),
        ),
        (LoadAlertTier::Warning, true) => (
            Draw2dColor::Rgba([48, 38, 16, 255]),
            Draw2dColor::Rgba([196, 148, 42, 255]),
            Draw2dColor::Rgba([240, 182, 54, 255]),
            Draw2dColor::Rgba([252, 236, 194, 255]),
        ),
        (LoadAlertTier::Warning, false) => (
            Draw2dColor::Rgba([252, 242, 214, 255]),
            Draw2dColor::Rgba([196, 134, 20, 255]),
            Draw2dColor::Rgba([204, 132, 18, 255]),
            Draw2dColor::Rgba([102, 66, 8, 255]),
        ),
        (LoadAlertTier::Critical, true) => (
            Draw2dColor::Rgba([54, 20, 24, 255]),
            Draw2dColor::Rgba([206, 66, 66, 255]),
            Draw2dColor::Rgba([240, 82, 82, 255]),
            Draw2dColor::Rgba([255, 220, 220, 255]),
        ),
        (LoadAlertTier::Critical, false) => (
            Draw2dColor::Rgba([254, 228, 228, 255]),
            Draw2dColor::Rgba([202, 48, 48, 255]),
            Draw2dColor::Rgba([202, 42, 42, 255]),
            Draw2dColor::Rgba([120, 20, 20, 255]),
        ),
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [10.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let load_ratio = if cpu_load_percent.is_finite() {
        (cpu_load_percent / 100.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bar_w = ((w - 16.0) * load_ratio).max(0.0);
    if bar_w > 1.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(8.0, h - 4.0, bar_w, 2.2),
            radii: [1.0; 4],
            fill: accent,
            stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke_width: 0.0,
            opacity: 0.9,
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(7.0, h * 0.5 - 3.5, 6.0, 6.0),
        radii: [3.0; 4],
        fill: accent,
        stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let label =
        format_load_xrun_capsule(cpu_load_percent, xrun_count, load_tier_label(tier), narrow);
    cmds.push(Draw2dCommand::text(
        Rect::new(17.0, 3.0, (w - 22.0).max(40.0), 14.0),
        label,
        10.5,
        text_fg,
    ));

    cmds
}

pub fn build_studio_status_bar(props: &StudioStatusBarProps<'_>, view: &mut ViewBuilder<'_>) {
    let layout = StudioStatusBarLayoutSpec::for_viewport(props.viewport_width);
    let dark = is_dark_theme(props.theme);
    let audio_ready = props.engine_status == EngineStatus::Ready;
    let load_tier = classify_load_alert(props.cpu_load_percent, props.xrun_count);

    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(30.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(8.0, 3.0, 8.0, 3.0))
        .gap(layout.bar_gap_px);

    view.container(KEY_STUDIO_STATUS_BAR, bar_desc, |bar| {
        let audio_text =
            format_audio_mode_capsule(audio_ready, props.audio_device_name, layout.narrow);
        bar.badge(
            KEY_STUDIO_STATUS_AUDIO_CAPSULE,
            BadgeDesc::label(audio_text),
        );

        let sr_text = format_sample_rate_buffer_capsule(
            props.sample_rate_hz,
            props.buffer_frames,
            layout.narrow,
        );
        bar.badge(KEY_STUDIO_STATUS_SR_CAPSULE, BadgeDesc::label(sr_text));

        let load_cmds = build_load_capsule_commands(
            props.cpu_load_percent,
            props.xrun_count,
            load_tier,
            layout.narrow,
            dark,
            layout.load_capsule_width_px,
            layout.load_capsule_height_px,
        );
        bar.canvas_draw_list(
            KEY_STUDIO_STATUS_LOAD_CANVAS,
            Some(Vec2::new(
                layout.load_capsule_width_px,
                layout.load_capsule_height_px,
            )),
            load_cmds,
        );
        bar.declare_semantic(
            KEY_STUDIO_STATUS_LOAD_CANVAS,
            Role::Status,
            COPY_ACC_LOAD_CAPSULE,
        );

        let voice_history_text = format_voices_history_capsule(
            props.active_voices,
            props.undo_depth,
            props.redo_depth,
            layout.narrow,
        );
        bar.badge(
            KEY_STUDIO_STATUS_VOICE_CAPSULE,
            BadgeDesc::label(voice_history_text),
        );

        if layout.show_notice_text {
            let notice = props
                .status_notice
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(COPY_STATUS_READY_NOTICE);
            bar.text(
                ui_key!("studio_status_notice_text"),
                notice,
                TextStyle::sized(11.5),
            );
        }

        let cmd_label = if layout.narrow {
            COPY_BTN_COMMAND_PALETTE_NARROW
        } else {
            COPY_BTN_COMMAND_PALETTE
        };
        let cmd_btn = ButtonDesc::new(Rect::ZERO, cmd_label)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_COMMAND_PALETTE);
        bar.button_action(
            KEY_STUDIO_STATUS_CMD_PALETTE_BTN,
            cmd_btn,
            StudioTransportAction::OpenCommandPalette,
        );

        let perf_label = if layout.narrow {
            COPY_BTN_PERF_DETAILS_NARROW
        } else {
            COPY_BTN_PERF_DETAILS
        };
        let perf_btn = ButtonDesc::new(Rect::ZERO, perf_label)
            .with_variant(if load_tier == LoadAlertTier::Critical {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(COPY_ACC_PERF_DETAILS);
        bar.button_action(
            KEY_STUDIO_STATUS_PERF_BTN,
            perf_btn,
            StudioTransportAction::OpenPerformanceDetails,
        );
    });
    view.declare_semantic(KEY_STUDIO_STATUS_BAR, Role::Status, COPY_ACC_STATUS_BAR);
}
