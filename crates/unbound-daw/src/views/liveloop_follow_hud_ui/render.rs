use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::liveloop_follow_hud_ui::copy::{
    COPY_BAR_PHASE_LABEL, COPY_BEAT_PHASE_LABEL, COPY_BPM_LABEL, COPY_LIMITER_STANDBY,
    COPY_MODE_SECTION, COPY_PEAK_LABEL, COPY_QUEUE_EMPTY, COPY_TARGET_BPM_LABEL, copy_zh_cn,
    format_beat_indicator, format_bpm, format_countdown_beats, format_peak_db,
    format_sanitized_notice, looper_mode_label, sync_status_label,
};
use crate::views::liveloop_follow_hud_ui::model::{
    FOLLOW_HUD_MAX_DRAW_PRIMITIVES, FollowHudRenderReport, FollowHudSnapshot, FollowHudUiError,
    normalized_beat_in_bar, normalized_time_sig_num, peak_db_to_ratio, sanitize_bpm,
    sanitize_countdown_beats, sanitize_peak_db, sanitize_phase,
};
use crate::views::liveloop_follow_hud_ui::theme::FollowHudTheme;
use crate::views::studio_theme::ssot::DawThemeId;

const LOOPER_MODE_KEYS: [&str; 4] = ["mode_idle", "mode_record", "mode_overdub", "mode_punch"];

struct DrawCounters {
    rect_count: usize,
    text_count: usize,
    bar_count: usize,
    theme_token_refs: usize,
}

impl DrawCounters {
    const fn new() -> Self {
        Self {
            rect_count: 0,
            text_count: 0,
            bar_count: 0,
            theme_token_refs: 0,
        }
    }

    fn push_rect(
        &mut self,
        cmds: &mut Vec<Draw2dCommand>,
        rect: Rect,
        radius: f32,
        fill: unbound_ui::widgets::Draw2dColor,
        stroke: unbound_ui::widgets::Draw2dColor,
        stroke_width: f32,
    ) {
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [radius; 4],
            fill,
            stroke,
            stroke_width,
            opacity: 1.0,
        });
        self.rect_count += 1;
        self.theme_token_refs += 2;
    }

    fn push_bar(
        &mut self,
        cmds: &mut Vec<Draw2dCommand>,
        track: Rect,
        ratio: f32,
        track_fill: unbound_ui::widgets::Draw2dColor,
        active_fill: unbound_ui::widgets::Draw2dColor,
    ) {
        self.push_rect(
            cmds,
            track,
            3.0,
            track_fill,
            FollowHudTheme::transparent(),
            0.0,
        );
        let fill_w = (track.size.x * ratio.clamp(0.0, 1.0)).max(0.0);
        if fill_w > 0.5 {
            self.push_rect(
                cmds,
                Rect::new(track.origin.x, track.origin.y, fill_w, track.size.y),
                3.0,
                active_fill,
                FollowHudTheme::transparent(),
                0.0,
            );
        }
        self.bar_count += 1;
    }

    fn push_text(
        &mut self,
        cmds: &mut Vec<Draw2dCommand>,
        rect: Rect,
        text: impl Into<String>,
        font_size: f32,
        color: unbound_ui::widgets::Draw2dColor,
    ) {
        cmds.push(Draw2dCommand::text(rect, text.into(), font_size, color));
        self.text_count += 1;
        self.theme_token_refs += 1;
    }
}

pub fn build_follow_hud_commands(
    snapshot: &FollowHudSnapshot,
    theme_id: DawThemeId,
    viewport_w: u32,
    viewport_h: u32,
) -> Result<(Vec<Draw2dCommand>, FollowHudRenderReport), FollowHudUiError> {
    if viewport_w == 0 || viewport_h == 0 {
        return Err(FollowHudUiError::InvalidViewport {
            width: viewport_w,
            height: viewport_h,
        });
    }

    let theme = FollowHudTheme::for_theme(theme_id);
    let w = viewport_w as f32;
    let h = viewport_h as f32;
    let pad = 12.0;
    let inner_w = (w - pad * 2.0).max(160.0);

    let mut cmds = Vec::with_capacity(128);
    let mut c = DrawCounters::new();

    c.push_rect(
        &mut cmds,
        Rect::new(0.0, 0.0, w, h),
        8.0,
        FollowHudTheme::draw2d(theme.panel_bg),
        FollowHudTheme::draw2d(theme.border_subtle),
        1.0,
    );

    let header_h = 44.0;
    c.push_rect(
        &mut cmds,
        Rect::new(pad, pad, inner_w, header_h),
        6.0,
        FollowHudTheme::draw2d(theme.card_bg),
        FollowHudTheme::draw2d(theme.border_subtle),
        1.0,
    );
    c.push_text(
        &mut cmds,
        Rect::new(pad + 10.0, pad + 11.0, (inner_w - 130.0).max(80.0), 22.0),
        copy_zh_cn("hud_title"),
        14.0,
        FollowHudTheme::draw2d(theme.text_primary),
    );

    let badge_w = 104.0;
    let badge_bg = if snapshot.locked {
        theme.status_success_soft
    } else {
        theme.status_warning_soft
    };
    let badge_fg = if snapshot.locked {
        theme.status_success
    } else {
        theme.status_warning
    };
    let badge_x = pad + inner_w - badge_w - 8.0;
    c.push_rect(
        &mut cmds,
        Rect::new(badge_x, pad + 9.0, badge_w, 26.0),
        5.0,
        FollowHudTheme::draw2d(badge_bg),
        FollowHudTheme::draw2d(badge_fg),
        1.0,
    );
    c.push_text(
        &mut cmds,
        Rect::new(badge_x + 8.0, pad + 14.0, badge_w - 16.0, 16.0),
        sync_status_label(snapshot.locked),
        11.0,
        FollowHudTheme::draw2d(badge_fg),
    );

    let tempo_y = pad + header_h + 10.0;
    let tempo_h = 92.0;
    c.push_rect(
        &mut cmds,
        Rect::new(pad, tempo_y, inner_w, tempo_h),
        6.0,
        FollowHudTheme::draw2d(theme.lcd_bg),
        FollowHudTheme::draw2d(theme.border_strong),
        1.0,
    );

    let current_bpm = sanitize_bpm(snapshot.current_bpm);
    let target_bpm = sanitize_bpm(snapshot.target_bpm);
    let time_sig_num = normalized_time_sig_num(snapshot.time_sig_num);
    let beat_in_bar = normalized_beat_in_bar(snapshot.beat_in_bar, time_sig_num);
    let beat_phase = sanitize_phase(snapshot.beat_phase_0_to_1);
    let bar_phase = sanitize_phase(snapshot.bar_phase_0_to_1);

    let half_w = (inner_w - 30.0) * 0.5;
    c.push_text(
        &mut cmds,
        Rect::new(pad + 10.0, tempo_y + 8.0, half_w, 16.0),
        format!("{COPY_BPM_LABEL}: {}", format_bpm(current_bpm)),
        12.0,
        FollowHudTheme::draw2d(theme.lcd_digits),
    );
    c.push_text(
        &mut cmds,
        Rect::new(pad + 20.0 + half_w, tempo_y + 8.0, half_w, 16.0),
        format!("{COPY_TARGET_BPM_LABEL}: {}", format_bpm(target_bpm)),
        11.0,
        FollowHudTheme::draw2d(theme.text_secondary),
    );
    c.push_text(
        &mut cmds,
        Rect::new(pad + 10.0, tempo_y + 28.0, half_w, 16.0),
        format_beat_indicator(beat_in_bar, time_sig_num),
        11.0,
        FollowHudTheme::draw2d(theme.text_primary),
    );

    let bar_track_x = pad + 88.0;
    let bar_track_w = (inner_w - 102.0).max(40.0);
    c.push_text(
        &mut cmds,
        Rect::new(pad + 10.0, tempo_y + 49.0, 72.0, 14.0),
        COPY_BEAT_PHASE_LABEL,
        10.0,
        FollowHudTheme::draw2d(theme.text_secondary),
    );
    c.push_bar(
        &mut cmds,
        Rect::new(bar_track_x, tempo_y + 51.0, bar_track_w, 10.0),
        beat_phase,
        FollowHudTheme::draw2d(theme.meter_track),
        FollowHudTheme::draw2d(theme.accent_primary),
    );
    c.push_text(
        &mut cmds,
        Rect::new(pad + 10.0, tempo_y + 69.0, 72.0, 14.0),
        COPY_BAR_PHASE_LABEL,
        10.0,
        FollowHudTheme::draw2d(theme.text_secondary),
    );
    c.push_bar(
        &mut cmds,
        Rect::new(bar_track_x, tempo_y + 71.0, bar_track_w, 10.0),
        bar_phase,
        FollowHudTheme::draw2d(theme.meter_track),
        FollowHudTheme::draw2d(theme.status_success),
    );

    let mode_y = tempo_y + tempo_h + 10.0;
    let mode_h = 46.0;
    c.push_rect(
        &mut cmds,
        Rect::new(pad, mode_y, inner_w, mode_h),
        6.0,
        FollowHudTheme::draw2d(theme.card_bg),
        FollowHudTheme::draw2d(theme.border_subtle),
        1.0,
    );
    c.push_text(
        &mut cmds,
        Rect::new(pad + 10.0, mode_y + 14.0, 74.0, 18.0),
        COPY_MODE_SECTION,
        11.0,
        FollowHudTheme::draw2d(theme.text_secondary),
    );

    let pill_area_x = pad + 90.0;
    let pill_gap = 6.0;
    let pill_w = ((inner_w - 100.0 - pill_gap * 3.0) / 4.0).max(40.0);
    for (idx, key) in LOOPER_MODE_KEYS.iter().enumerate() {
        let active = snapshot.looper_mode_key == *key;
        let fill = if active {
            FollowHudTheme::draw2d(theme.accent_primary)
        } else {
            FollowHudTheme::draw2d(theme.overlay_bg)
        };
        let stroke = if active {
            FollowHudTheme::draw2d(theme.border_strong)
        } else {
            FollowHudTheme::transparent()
        };
        let fg = if active {
            FollowHudTheme::draw2d(theme.text_on_accent)
        } else {
            FollowHudTheme::draw2d(theme.text_secondary)
        };
        let px = pill_area_x + idx as f32 * (pill_w + pill_gap);
        c.push_rect(
            &mut cmds,
            Rect::new(px, mode_y + 10.0, pill_w, 26.0),
            5.0,
            fill,
            stroke,
            1.0,
        );
        c.push_text(
            &mut cmds,
            Rect::new(px + 4.0, mode_y + 15.0, (pill_w - 8.0).max(16.0), 16.0),
            looper_mode_label(key),
            10.0,
            fg,
        );
    }

    let safety_y = mode_y + mode_h + 10.0;
    let safety_h = if snapshot.sanitized_samples > 0 {
        76.0
    } else {
        52.0
    };
    c.push_rect(
        &mut cmds,
        Rect::new(pad, safety_y, inner_w, safety_h),
        6.0,
        FollowHudTheme::draw2d(theme.card_bg),
        FollowHudTheme::draw2d(theme.border_subtle),
        1.0,
    );

    let peak_db = sanitize_peak_db(snapshot.peak_out_db);
    let peak_ratio = peak_db_to_ratio(peak_db);
    let peak_color = if peak_db >= -0.5 {
        theme.meter_red
    } else if peak_db >= -6.0 {
        theme.meter_yellow
    } else {
        theme.meter_green
    };
    let limiter_text = if snapshot.limiter_active {
        copy_zh_cn("safety_limiter")
    } else {
        COPY_LIMITER_STANDBY
    };
    let limiter_color = if snapshot.limiter_active {
        theme.status_success
    } else {
        theme.text_secondary
    };

    c.push_text(
        &mut cmds,
        Rect::new(pad + 10.0, safety_y + 8.0, half_w, 16.0),
        limiter_text,
        11.0,
        FollowHudTheme::draw2d(limiter_color),
    );
    c.push_text(
        &mut cmds,
        Rect::new(pad + 20.0 + half_w, safety_y + 8.0, half_w, 16.0),
        format!("{COPY_PEAK_LABEL}: {}", format_peak_db(peak_db)),
        11.0,
        FollowHudTheme::draw2d(peak_color),
    );
    c.push_bar(
        &mut cmds,
        Rect::new(pad + 10.0, safety_y + 30.0, inner_w - 20.0, 12.0),
        peak_ratio,
        FollowHudTheme::draw2d(theme.meter_track),
        FollowHudTheme::draw2d(peak_color),
    );

    if snapshot.sanitized_samples > 0 {
        c.push_rect(
            &mut cmds,
            Rect::new(pad + 10.0, safety_y + 48.0, inner_w - 20.0, 20.0),
            4.0,
            FollowHudTheme::draw2d(theme.status_error_soft),
            FollowHudTheme::draw2d(theme.status_error),
            1.0,
        );
        c.push_text(
            &mut cmds,
            Rect::new(pad + 18.0, safety_y + 51.0, inner_w - 36.0, 14.0),
            format_sanitized_notice(snapshot.sanitized_samples),
            10.0,
            FollowHudTheme::draw2d(theme.status_error),
        );
    }

    let queue_y = safety_y + safety_h + 10.0;
    let queue_row_h = 26.0;
    let queue_header_h = 28.0;
    let queue_rows = snapshot.queue.len().max(1);
    let queue_h = queue_header_h + queue_rows as f32 * queue_row_h + 8.0;

    c.push_rect(
        &mut cmds,
        Rect::new(pad, queue_y, inner_w, queue_h),
        6.0,
        FollowHudTheme::draw2d(theme.card_bg),
        FollowHudTheme::draw2d(theme.border_subtle),
        1.0,
    );
    c.push_text(
        &mut cmds,
        Rect::new(pad + 10.0, queue_y + 7.0, inner_w - 20.0, 16.0),
        copy_zh_cn("follow_queue"),
        12.0,
        FollowHudTheme::draw2d(theme.text_primary),
    );

    if snapshot.queue.is_empty() {
        c.push_text(
            &mut cmds,
            Rect::new(
                pad + 10.0,
                queue_y + queue_header_h + 5.0,
                inner_w - 20.0,
                16.0,
            ),
            COPY_QUEUE_EMPTY,
            10.0,
            FollowHudTheme::draw2d(theme.text_secondary),
        );
    } else {
        for (idx, item) in snapshot.queue.iter().enumerate() {
            let ry = queue_y + queue_header_h + idx as f32 * queue_row_h;
            let row_fill = if idx % 2 == 0 {
                FollowHudTheme::draw2d(theme.overlay_bg)
            } else {
                FollowHudTheme::draw2d(theme.panel_bg)
            };
            c.push_rect(
                &mut cmds,
                Rect::new(pad + 8.0, ry, inner_w - 16.0, queue_row_h - 3.0),
                4.0,
                row_fill,
                FollowHudTheme::transparent(),
                0.0,
            );
            let scene_w = (inner_w - 180.0).max(60.0);
            c.push_text(
                &mut cmds,
                Rect::new(pad + 14.0, ry + 4.0, scene_w, 15.0),
                item.scene_label.as_str(),
                10.0,
                FollowHudTheme::draw2d(theme.text_primary),
            );
            c.push_text(
                &mut cmds,
                Rect::new(pad + 14.0 + scene_w, ry + 4.0, 74.0, 15.0),
                looper_mode_label(item.action_key),
                10.0,
                FollowHudTheme::draw2d(theme.accent_primary),
            );
            let beats = sanitize_countdown_beats(item.countdown_beats);
            c.push_text(
                &mut cmds,
                Rect::new(pad + inner_w - 92.0, ry + 4.0, 78.0, 15.0),
                format_countdown_beats(beats),
                10.0,
                FollowHudTheme::draw2d(theme.text_secondary),
            );
            if cmds.len() > FOLLOW_HUD_MAX_DRAW_PRIMITIVES {
                return Err(FollowHudUiError::PrimitiveBudgetExceeded {
                    count: cmds.len(),
                    limit: FOLLOW_HUD_MAX_DRAW_PRIMITIVES,
                });
            }
        }
    }

    let primitive_count = cmds.len();
    if primitive_count > FOLLOW_HUD_MAX_DRAW_PRIMITIVES {
        return Err(FollowHudUiError::PrimitiveBudgetExceeded {
            count: primitive_count,
            limit: FOLLOW_HUD_MAX_DRAW_PRIMITIVES,
        });
    }

    let report = FollowHudRenderReport {
        primitive_count,
        rect_count: c.rect_count,
        text_count: c.text_count,
        bar_count: c.bar_count,
        theme_token_refs: c.theme_token_refs,
        rgba_literal_count: 0,
    };
    Ok((cmds, report))
}

pub fn render_follow_hud_metrics(
    snapshot: &FollowHudSnapshot,
    viewport_w: u32,
    viewport_h: u32,
) -> Result<FollowHudRenderReport, FollowHudUiError> {
    let (_, report) =
        build_follow_hud_commands(snapshot, DawThemeId::Dark, viewport_w, viewport_h)?;
    Ok(report)
}
