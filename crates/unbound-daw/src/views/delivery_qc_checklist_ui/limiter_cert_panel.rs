use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::delivery_qc_checklist_ui::copy::{
    COPY_BTN_EXPORT, COPY_FORMAT_CSV, COPY_FORMAT_JSON, COPY_LABEL_BYPASS_OFF,
    COPY_LABEL_BYPASS_ON, COPY_LABEL_CEILING, COPY_LABEL_CHECKSUM, COPY_LABEL_FORMAT,
    COPY_LABEL_GR_METER, COPY_LABEL_LOOKAHEAD, COPY_LABEL_NORM_AB_OFF, COPY_LABEL_NORM_AB_ON,
    COPY_METRIC_INTEGRATED, COPY_METRIC_LRA, COPY_METRIC_PLR, COPY_METRIC_TRUE_PEAK,
    COPY_SECTION_EXPORT, COPY_SECTION_LIMITER, checksum_status_label, format_checksum_hex,
    format_dbtp, format_gr_db, format_lu, format_lufs, format_ms,
};
use crate::views::delivery_qc_checklist_ui::state::{
    CERT_EXPORT_MAX_PRIMITIVES, CertificateFormat, ChecksumStatus, DeliveryQcChecklistState,
    LIMITER_STRIP_MAX_PRIMITIVES,
};
use crate::views::delivery_qc_checklist_ui::theme_bridge::DeliveryQcColors;
use crate::views::studio_theme::palette::Rgba8;

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_fill: Rgba8,
    active_text: Rgba8,
    colors: &DeliveryQcColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: DeliveryQcColors::draw2d(if active { active_fill } else { colors.card_bg }),
        stroke: DeliveryQcColors::draw2d(if active {
            active_fill
        } else {
            colors.control_border
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + (rect.size.y - 14.0) * 0.5,
            (rect.size.x - 16.0).max(20.0),
            14.0,
        ),
        label,
        9.5,
        DeliveryQcColors::draw2d(if active {
            active_text
        } else {
            colors.text_primary
        }),
    ));
}

pub fn push_limiter_strip_commands(
    state: &DeliveryQcChecklistState,
    rect: Rect,
    colors: &DeliveryQcColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: DeliveryQcColors::draw2d(colors.panel_bg),
        stroke: DeliveryQcColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 220.0, 18.0),
        COPY_SECTION_LIMITER,
        12.0,
        DeliveryQcColors::draw2d(colors.text_primary),
    ));

    let pad_x = 14.0;
    let inner_x = rect.origin.x + pad_x;
    let inner_w = (rect.size.x - pad_x * 2.0).max(280.0);

    let slider_y = rect.origin.y + 34.0;
    let slider_gap = 12.0;
    let slider_w = (inner_w - slider_gap) * 0.5;

    let ceil_norm = ((state.limiter.ceiling_dbtp - (-6.0)) / 5.9).clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, slider_y, 110.0, 14.0),
        COPY_LABEL_CEILING,
        10.0,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));
    let ceil_val = format_dbtp(state.limiter.ceiling_dbtp);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x + slider_w - 86.0, slider_y, 86.0, 14.0),
        &ceil_val,
        10.0,
        DeliveryQcColors::draw2d(colors.lcd_digits),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, slider_y + 18.0, slider_w, 8.0),
        radii: [4.0; 4],
        fill: DeliveryQcColors::draw2d(colors.meter_track),
        stroke: DeliveryQcColors::draw2d(colors.control_border),
        stroke_width: 0.7,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            inner_x,
            slider_y + 18.0,
            (slider_w * ceil_norm).max(6.0),
            8.0,
        ),
        radii: [4.0; 4],
        fill: DeliveryQcColors::draw2d(colors.accent_primary),
        stroke: DeliveryQcColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let look_x = inner_x + slider_w + slider_gap;
    let look_norm = ((state.limiter.lookahead_ms - 0.5) / 9.5).clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(look_x, slider_y, 110.0, 14.0),
        COPY_LABEL_LOOKAHEAD,
        10.0,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));
    let look_val = format_ms(state.limiter.lookahead_ms);
    cmds.push(Draw2dCommand::text(
        Rect::new(look_x + slider_w - 72.0, slider_y, 72.0, 14.0),
        &look_val,
        10.0,
        DeliveryQcColors::draw2d(colors.lcd_digits),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(look_x, slider_y + 18.0, slider_w, 8.0),
        radii: [4.0; 4],
        fill: DeliveryQcColors::draw2d(colors.meter_track),
        stroke: DeliveryQcColors::draw2d(colors.control_border),
        stroke_width: 0.7,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            look_x,
            slider_y + 18.0,
            (slider_w * look_norm).max(6.0),
            8.0,
        ),
        radii: [4.0; 4],
        fill: DeliveryQcColors::draw2d(colors.accent_soft),
        stroke: DeliveryQcColors::draw2d(colors.accent_primary),
        stroke_width: 0.6,
        opacity: 1.0,
    });

    let gr_y = rect.origin.y + 70.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, gr_y, 120.0, 14.0),
        COPY_LABEL_GR_METER,
        10.0,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));
    let gr_text = format!(
        "{} / 峰值 {}",
        format_gr_db(state.limiter.gain_reduction_db),
        format_gr_db(state.limiter.peak_gr_db)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x + inner_w - 154.0, gr_y, 154.0, 14.0),
        &gr_text,
        10.0,
        DeliveryQcColors::draw2d(colors.text_primary),
    ));

    let seg_count = 12usize;
    let seg_gap = 3.0;
    let seg_w = ((inner_w - seg_gap * (seg_count - 1) as f32) / seg_count as f32).max(8.0);
    let seg_y = gr_y + 16.0;
    let gr_norm = (state.limiter.gain_reduction_db / 12.0).clamp(0.0, 1.0);
    let peak_norm = (state.limiter.peak_gr_db / 12.0).clamp(0.0, 1.0);
    let active_segs = (gr_norm * seg_count as f32).ceil() as usize;
    let peak_seg = ((peak_norm * seg_count as f32).round() as usize).min(seg_count);

    for i in 0..seg_count {
        let sx = inner_x + i as f32 * (seg_w + seg_gap);
        let lit = i < active_segs;
        let is_peak = peak_seg > 0 && i + 1 == peak_seg;
        let fill = if lit {
            if i >= 9 {
                colors.meter_red
            } else if i >= 5 {
                colors.meter_yellow
            } else {
                colors.meter_green
            }
        } else if is_peak {
            colors.meter_peak
        } else {
            colors.meter_off
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(sx, seg_y, seg_w, 8.0),
            radii: [2.0; 4],
            fill: DeliveryQcColors::draw2d(fill),
            stroke: DeliveryQcColors::draw2d(colors.control_border),
            stroke_width: 0.4,
            opacity: 1.0,
        });
    }

    let btn_y = rect.origin.y + rect.size.y - 34.0;
    let btn_h = 24.0;
    let ab_w = (inner_w * 0.62).max(170.0);
    let bypass_w = (inner_w - ab_w - 10.0).max(96.0);
    push_pill(
        cmds,
        Rect::new(inner_x, btn_y, ab_w, btn_h),
        if state.limiter.norm_audition_enabled {
            COPY_LABEL_NORM_AB_ON
        } else {
            COPY_LABEL_NORM_AB_OFF
        },
        state.limiter.norm_audition_enabled,
        colors.accent_primary,
        colors.text_on_accent,
        colors,
    );
    push_pill(
        cmds,
        Rect::new(inner_x + ab_w + 10.0, btn_y, bypass_w, btn_h),
        if state.limiter.bypass_active {
            COPY_LABEL_BYPASS_ON
        } else {
            COPY_LABEL_BYPASS_OFF
        },
        state.limiter.bypass_active,
        colors.status_warning,
        colors.canvas_bg,
        colors,
    );

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= LIMITER_STRIP_MAX_PRIMITIVES);
    count
}

pub fn push_export_panel_commands(
    state: &DeliveryQcChecklistState,
    rect: Rect,
    colors: &DeliveryQcColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: DeliveryQcColors::draw2d(colors.panel_bg),
        stroke: DeliveryQcColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 200.0, 18.0),
        COPY_SECTION_EXPORT,
        12.0,
        DeliveryQcColors::draw2d(colors.text_primary),
    ));

    let pad_x = 14.0;
    let inner_x = rect.origin.x + pad_x;
    let inner_w = (rect.size.x - pad_x * 2.0).max(240.0);

    let metrics = [
        (
            COPY_METRIC_INTEGRATED,
            format_lufs(state.measured_integrated_lufs),
        ),
        (
            COPY_METRIC_TRUE_PEAK,
            format_dbtp(state.measured_true_peak_dbtp),
        ),
        (COPY_METRIC_LRA, format_lu(state.measured_lra_lu)),
        (COPY_METRIC_PLR, format_lu(state.measured_plr_lu)),
    ];
    let chip_gap = 6.0;
    let chip_w = (inner_w - chip_gap * 3.0) / 4.0;
    let chip_y = rect.origin.y + 30.0;
    for (idx, (label, value)) in metrics.iter().enumerate() {
        let cx = inner_x + idx as f32 * (chip_w + chip_gap);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx, chip_y, chip_w, 34.0),
            radii: [5.0; 4],
            fill: DeliveryQcColors::draw2d(colors.lcd_bg),
            stroke: DeliveryQcColors::draw2d(colors.lcd_border),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 6.0, chip_y + 3.0, chip_w - 12.0, 12.0),
            *label,
            8.5,
            DeliveryQcColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 6.0, chip_y + 17.0, chip_w - 12.0, 14.0),
            value,
            9.5,
            DeliveryQcColors::draw2d(colors.lcd_digits),
        ));
    }

    let fmt_y = rect.origin.y + 72.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, fmt_y + 4.0, 62.0, 14.0),
        COPY_LABEL_FORMAT,
        9.5,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));
    let fmt_w = ((inner_w - 68.0 - 8.0) * 0.5).max(90.0);
    push_pill(
        cmds,
        Rect::new(inner_x + 64.0, fmt_y, fmt_w, 22.0),
        COPY_FORMAT_JSON,
        state.certificate.format == CertificateFormat::Json,
        colors.accent_primary,
        colors.text_on_accent,
        colors,
    );
    push_pill(
        cmds,
        Rect::new(inner_x + 64.0 + fmt_w + 8.0, fmt_y, fmt_w, 22.0),
        COPY_FORMAT_CSV,
        state.certificate.format == CertificateFormat::Csv,
        colors.accent_primary,
        colors.text_on_accent,
        colors,
    );

    let chk_y = rect.origin.y + rect.size.y - 34.0;
    let led_color = match state.certificate.checksum_status {
        ChecksumStatus::Verified => colors.status_success,
        ChecksumStatus::Pending => colors.status_warning,
        ChecksumStatus::Mismatch => colors.status_error,
    };
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(inner_x + 6.0, chk_y + 12.0),
        radius: 5.0,
        fill: DeliveryQcColors::draw2d(led_color),
        stroke: DeliveryQcColors::draw2d(led_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let chk_text = format!(
        "{} · {} · {}",
        COPY_LABEL_CHECKSUM,
        checksum_status_label(state.certificate.checksum_status),
        format_checksum_hex(state.certificate.fnv1a_checksum)
    );
    let export_btn_w = 132.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(
            inner_x + 16.0,
            chk_y + 5.0,
            (inner_w - export_btn_w - 24.0).max(110.0),
            14.0,
        ),
        &chk_text,
        9.0,
        DeliveryQcColors::draw2d(colors.text_secondary),
    ));

    push_pill(
        cmds,
        Rect::new(inner_x + inner_w - export_btn_w, chk_y, export_btn_w, 24.0),
        COPY_BTN_EXPORT,
        true,
        colors.accent_primary,
        colors.text_on_accent,
        colors,
    );

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= CERT_EXPORT_MAX_PRIMITIVES);
    count
}
