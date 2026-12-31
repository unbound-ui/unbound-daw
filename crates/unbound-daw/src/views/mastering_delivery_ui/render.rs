use unbound_daw_core::mastering_album::{ComplianceVerdict, DeliveryMedium};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mastering_delivery_ui::copy::{
    COPY_COL_DURATION, COPY_COL_FORMAT, COPY_COL_ISRC, COPY_COL_NO, COPY_COL_PREGAP,
    COPY_COL_STATUS, COPY_COL_TITLE, COPY_COL_XFADE, COPY_KPI_CODES, COPY_KPI_DURATION,
    COPY_KPI_QUEUE, COPY_KPI_TRACKS, COPY_LABEL_BARCODE, COPY_LABEL_CHECKSUM, COPY_LABEL_CODES_OK,
    COPY_LABEL_CODES_WARN, COPY_LABEL_MISSING, COPY_LABEL_NO_JOBS, COPY_LABEL_NO_TRACKS,
    COPY_LABEL_OVER_LIMIT, COPY_LABEL_PRIMITIVES, COPY_LABEL_WITHIN_LIMIT, COPY_SECTION_CAPACITY,
    COPY_SECTION_QUEUE, COPY_SECTION_TRACKLIST, COPY_SUBTITLE, COPY_TITLE, crossfade_label_zh,
    format_checksum, format_label_zh, format_msf, format_percent, format_pregap_ms,
    job_status_label_zh, medium_label_zh, platform_label_zh, theme_label_zh, verdict_label_zh,
};
use crate::views::mastering_delivery_ui::state::{
    DeliveryJobStatus, MASTERING_DELIVERY_MAX_PRIMITIVES, MAX_VISIBLE_JOBS, MAX_VISIBLE_TRACKS,
    MasteringDeliveryLayoutMetrics, MasteringDeliveryRenderStats, MasteringDeliveryState,
};
use crate::views::studio_theme::ssot::StudioThemeTokens;

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill_token: Token,
    stroke_token: Token,
    text_token: Token,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: Draw2dColor::Token(fill_token),
        stroke: Draw2dColor::Token(stroke_token),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + (rect.size.y - 14.0) * 0.5,
            (rect.size.x - 12.0).max(16.0),
            14.0,
        ),
        label,
        9.5,
        Draw2dColor::Token(text_token),
    ));
}

fn status_tokens(status: DeliveryJobStatus) -> (Token, Token, Token) {
    match status {
        DeliveryJobStatus::Completed => (Token::SUCCESS_SOFT, Token::SUCCESS, Token::TEXT_PRIMARY),
        DeliveryJobStatus::Running => (Token::ACCENT_SOFT, Token::ACCENT, Token::TEXT_PRIMARY),
        DeliveryJobStatus::Queued => (Token::PRIMARY_SOFT, Token::PRIMARY, Token::TEXT_PRIMARY),
        DeliveryJobStatus::Failed | DeliveryJobStatus::Blocked => {
            (Token::ERROR_SOFT, Token::ERROR, Token::TEXT_PRIMARY)
        }
        DeliveryJobStatus::Cancelled => (Token::SURFACE, Token::OUTLINE, Token::TEXT_SECONDARY),
    }
}

fn verdict_tokens(verdict: ComplianceVerdict) -> (Token, Token) {
    match verdict {
        ComplianceVerdict::Pass => (Token::SUCCESS_SOFT, Token::SUCCESS),
        ComplianceVerdict::Warning => (Token::WARNING_SOFT, Token::WARNING),
        ComplianceVerdict::Fail => (Token::ERROR_SOFT, Token::ERROR),
    }
}

pub fn render_mastering_delivery(
    state: &MasteringDeliveryState,
    bounds: Rect,
) -> (Vec<Draw2dCommand>, MasteringDeliveryRenderStats) {
    let tokens = StudioThemeTokens::for_theme(state.theme_id);
    let _theme_guard = tokens.id;
    let layout = MasteringDeliveryLayoutMetrics::compute(bounds);
    let mut cmds = Vec::with_capacity(320);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_primitives = push_header_bar(state, layout.header_rect, &mut cmds);
    let summary_primitives = push_summary_strip(state, layout.summary_rect, &mut cmds);
    let tracklist_primitives = push_tracklist_panel(state, layout.tracklist_rect, &mut cmds);
    let queue_primitives = push_delivery_queue_panel(state, layout.queue_rect, &mut cmds);
    let footer_primitives = push_footer_bar(state, layout.footer_rect, &mut cmds);

    cmds.truncate(MASTERING_DELIVERY_MAX_PRIMITIVES);
    let stats = MasteringDeliveryRenderStats {
        header_primitives,
        summary_primitives,
        tracklist_primitives,
        queue_primitives,
        footer_primitives,
        total_primitives: cmds.len(),
    };
    (cmds, stats)
}

fn push_header_bar(
    state: &MasteringDeliveryState,
    rect: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::HEADER_BG),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 20.0),
        COPY_TITLE,
        14.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 29.0, 280.0, 16.0),
        COPY_SUBTITLE,
        9.5,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    let cap_ratio = state.red_book_capacity_ratio();
    let over_limit =
        state.exceeds_red_book_limit() && state.album.medium == DeliveryMedium::RedBookCd;
    let bar_w = (rect.size.x * 0.24).clamp(110.0, 210.0);
    let bar_x = rect.origin.x + rect.size.x - bar_w - 224.0;
    if bar_x > rect.origin.x + 250.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(bar_x, rect.origin.y + 10.0, bar_w, 14.0),
            format!(
                "{} · {}",
                COPY_SECTION_CAPACITY,
                if over_limit {
                    COPY_LABEL_OVER_LIMIT
                } else {
                    COPY_LABEL_WITHIN_LIMIT
                }
            ),
            9.0,
            Draw2dColor::Token(if over_limit {
                Token::ERROR
            } else {
                Token::TEXT_SECONDARY
            }),
        ));
        let track_rect = Rect::new(bar_x, rect.origin.y + 29.0, bar_w, 10.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track_rect,
            radii: [4.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let fill_w = (bar_w * cap_ratio.clamp(0.0, 1.0)).max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_rect.origin.x, track_rect.origin.y, fill_w, 10.0),
            radii: [4.0; 4],
            fill: Draw2dColor::Token(if over_limit {
                Token::ERROR
            } else if cap_ratio > 0.90 {
                Token::WARNING
            } else {
                Token::SUCCESS
            }),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let medium_pill = Rect::new(
        rect.origin.x + rect.size.x - 210.0,
        rect.origin.y + 14.0,
        96.0,
        26.0,
    );
    push_pill(
        cmds,
        medium_pill,
        medium_label_zh(state.album.medium),
        Token::PRIMARY_SOFT,
        Token::PRIMARY,
        Token::TEXT_PRIMARY,
    );

    let theme_pill = Rect::new(
        rect.origin.x + rect.size.x - 106.0,
        rect.origin.y + 14.0,
        94.0,
        26.0,
    );
    push_pill(
        cmds,
        theme_pill,
        theme_label_zh(state.theme_id),
        Token::ACCENT_SOFT,
        Token::ACCENT,
        Token::TEXT_PRIMARY,
    );

    cmds.len().saturating_sub(start)
}

fn push_summary_strip(
    state: &MasteringDeliveryState,
    rect: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    let gap = 8.0;
    let card_w = ((rect.size.x - gap * 3.0) / 4.0).max(110.0);
    let summary = state.queue_summary();
    let codes_ok = state.all_codes_valid();

    let cards = [
        (
            COPY_KPI_TRACKS,
            format!("{} 首", state.album.tracks.len()),
            Token::PRIMARY,
        ),
        (
            COPY_KPI_DURATION,
            format_msf(state.total_msf()),
            if state.exceeds_red_book_limit() {
                Token::ERROR
            } else {
                Token::ACCENT
            },
        ),
        (
            COPY_KPI_CODES,
            if codes_ok {
                COPY_LABEL_CODES_OK.to_string()
            } else {
                COPY_LABEL_CODES_WARN.to_string()
            },
            if codes_ok {
                Token::SUCCESS
            } else {
                Token::WARNING
            },
        ),
        (
            COPY_KPI_QUEUE,
            format!("{}/{} 已完成", summary.completed, summary.total),
            if summary.failed > 0 || summary.blocked > 0 {
                Token::ERROR
            } else {
                Token::SUCCESS
            },
        ),
    ];

    for (idx, (title, value, accent)) in cards.iter().enumerate() {
        let cx = rect.origin.x + idx as f32 * (card_w + gap);
        let card_rect = Rect::new(cx, rect.origin.y, card_w, rect.size.y);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: Draw2dColor::Token(Token::CARD_BG),
            stroke: Draw2dColor::Token(Token::CARD_BORDER),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx + 8.0, rect.origin.y + 8.0, 3.0, rect.size.y - 16.0),
            radii: [2.0; 4],
            fill: Draw2dColor::Token(*accent),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 18.0, rect.origin.y + 8.0, card_w - 26.0, 16.0),
            *title,
            9.5,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(cx + 18.0, rect.origin.y + 27.0, card_w - 26.0, 22.0),
            value.as_str(),
            13.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
    }

    cmds.len().saturating_sub(start)
}

fn push_tracklist_panel(
    state: &MasteringDeliveryState,
    rect: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 8.0, 200.0, 18.0),
        COPY_SECTION_TRACKLIST,
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let upc_text = state
        .album
        .metadata
        .upc_ean
        .as_deref()
        .unwrap_or(COPY_LABEL_MISSING);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 190.0,
            rect.origin.y + 8.0,
            180.0,
            18.0,
        ),
        format!("{}: {}", COPY_LABEL_BARCODE, upc_text),
        9.0,
        Draw2dColor::Token(if state.upc_valid_ok {
            Token::TEXT_SECONDARY
        } else {
            Token::WARNING
        }),
    ));

    let header_y = rect.origin.y + 30.0;
    cmds.push(Draw2dCommand::Line {
        start: unbound_ui::math::Vec2::new(rect.origin.x + 8.0, header_y + 18.0),
        end: unbound_ui::math::Vec2::new(rect.origin.x + rect.size.x - 8.0, header_y + 18.0),
        color: Draw2dColor::Token(Token::DIVIDER),
        width: 1.0,
        opacity: 1.0,
    });

    let c_no = rect.origin.x + 10.0;
    let c_title = c_no + 32.0;
    let c_pregap = rect.origin.x + rect.size.x * 0.40;
    let c_xfade = rect.origin.x + rect.size.x * 0.54;
    let c_isrc = rect.origin.x + rect.size.x * 0.70;
    let c_dur = rect.origin.x + rect.size.x - 62.0;

    let headers = [
        (c_no, 28.0, COPY_COL_NO),
        (c_title, 110.0, COPY_COL_TITLE),
        (c_pregap, 58.0, COPY_COL_PREGAP),
        (c_xfade, 68.0, COPY_COL_XFADE),
        (c_isrc, 84.0, COPY_COL_ISRC),
        (c_dur, 54.0, COPY_COL_DURATION),
    ];
    for (x, w, text) in headers {
        cmds.push(Draw2dCommand::text(
            Rect::new(x, header_y, w, 16.0),
            text,
            9.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
    }

    if state.album.tracks.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 16.0, header_y + 40.0, 240.0, 20.0),
            COPY_LABEL_NO_TRACKS,
            11.0,
            Draw2dColor::Token(Token::TEXT_DISABLED),
        ));
        return cmds.len().saturating_sub(start);
    }

    let row_h = 28.0;
    let rows_top = header_y + 24.0;
    let max_rows = ((rect.origin.y + rect.size.y - rows_top - 8.0) / (row_h + 4.0))
        .floor()
        .max(1.0) as usize;
    let visible_count = state
        .album
        .tracks
        .len()
        .min(MAX_VISIBLE_TRACKS)
        .min(max_rows);

    for idx in 0..visible_count {
        let track = &state.album.tracks[idx];
        let ry = rows_top + idx as f32 * (row_h + 4.0);
        let selected = state.selected_track_idx == Some(idx);
        let isrc_ok =
            state.isrc_valid_flags.get(idx).copied().unwrap_or(false) && state.isrc_unique_ok;

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 6.0, ry, rect.size.x - 12.0, row_h),
            radii: [4.0; 4],
            fill: Draw2dColor::Token(if selected {
                Token::SELECTION
            } else {
                Token::SURFACE
            }),
            stroke: Draw2dColor::Token(if selected {
                Token::FOCUS_RING
            } else {
                Token::OUTLINE
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(c_no, ry + 6.0, 28.0, 16.0),
            format!("{:02}", track.track_number),
            9.5,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                c_title,
                ry + 6.0,
                (c_pregap - c_title - 6.0).max(40.0),
                16.0,
            ),
            track.title.as_str(),
            10.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(c_pregap, ry + 6.0, 58.0, 16.0),
            format_pregap_ms(track.pre_gap_frames, state.album.sample_rate_hz),
            9.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(c_xfade, ry + 6.0, 68.0, 16.0),
            crossfade_label_zh(track.crossfade_curve),
            9.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(c_isrc, ry + 6.0, 84.0, 16.0),
            track.isrc.as_deref().unwrap_or(COPY_LABEL_MISSING),
            8.5,
            Draw2dColor::Token(if isrc_ok {
                Token::SUCCESS
            } else {
                Token::ERROR
            }),
        ));

        let dur_msf = state
            .layout_cache
            .as_ref()
            .and_then(|layout| layout.tracks.get(idx))
            .map(|entry| format_msf(entry.duration_msf))
            .unwrap_or_else(|| "00:00:00".to_string());
        cmds.push(Draw2dCommand::text(
            Rect::new(c_dur, ry + 6.0, 54.0, 16.0),
            dur_msf,
            9.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
    }

    cmds.len().saturating_sub(start)
}

fn push_delivery_queue_panel(
    state: &MasteringDeliveryState,
    rect: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, rect.origin.y + 8.0, 160.0, 18.0),
        COPY_SECTION_QUEUE,
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let header_y = rect.origin.y + 30.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 10.0, header_y, 120.0, 14.0),
        COPY_COL_FORMAT,
        9.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + rect.size.x - 82.0, header_y, 70.0, 14.0),
        COPY_COL_STATUS,
        9.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    if state.jobs.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 14.0, header_y + 32.0, 180.0, 18.0),
            COPY_LABEL_NO_JOBS,
            10.5,
            Draw2dColor::Token(Token::TEXT_DISABLED),
        ));
    } else {
        let card_h = 44.0;
        let top = header_y + 20.0;
        let reserved_for_badges = 44.0;
        let max_jobs = ((rect.origin.y + rect.size.y - top - reserved_for_badges) / (card_h + 6.0))
            .floor()
            .max(1.0) as usize;
        let count = state.jobs.len().min(MAX_VISIBLE_JOBS).min(max_jobs);

        for idx in 0..count {
            let job = &state.jobs[idx];
            let cy = top + idx as f32 * (card_h + 6.0);
            let card_rect = Rect::new(rect.origin.x + 8.0, cy, rect.size.x - 16.0, card_h);
            let selected = state.selected_job_id == Some(job.job_id);
            let (bg_tok, stroke_tok, text_tok) = status_tokens(job.status);

            cmds.push(Draw2dCommand::RoundedRect {
                rect: card_rect,
                radii: [5.0; 4],
                fill: Draw2dColor::Token(Token::SURFACE),
                stroke: Draw2dColor::Token(if selected {
                    Token::ACCENT
                } else {
                    Token::OUTLINE
                }),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    card_rect.origin.x + 8.0,
                    cy + 5.0,
                    card_rect.size.x - 86.0,
                    16.0,
                ),
                format!("{} · {}", job.label, format_label_zh(job.format)),
                9.5,
                Draw2dColor::Token(Token::TEXT_PRIMARY),
            ));
            let pill = Rect::new(
                card_rect.origin.x + card_rect.size.x - 74.0,
                cy + 5.0,
                66.0,
                18.0,
            );
            push_pill(
                cmds,
                pill,
                job_status_label_zh(job.status),
                bg_tok,
                stroke_tok,
                text_tok,
            );

            let bar_w = (card_rect.size.x - 62.0).max(40.0);
            let bar_rect = Rect::new(card_rect.origin.x + 8.0, cy + 28.0, bar_w, 6.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: bar_rect,
                radii: [3.0; 4],
                fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            let fill_w = (bar_w * job.progress.clamp(0.0, 1.0)).max(2.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bar_rect.origin.x, bar_rect.origin.y, fill_w, 6.0),
                radii: [3.0; 4],
                fill: Draw2dColor::Token(stroke_tok),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(bar_rect.origin.x + bar_w + 6.0, cy + 23.0, 42.0, 14.0),
                format_percent(job.progress),
                8.5,
                Draw2dColor::Token(Token::TEXT_SECONDARY),
            ));
        }
    }

    let badge_y = rect.origin.y + rect.size.y - 34.0;
    let badge_gap = 6.0;
    let max_badges = state.platform_verdicts.len().min(3);
    if max_badges > 0 {
        let bw = ((rect.size.x - 16.0 - badge_gap * (max_badges.saturating_sub(1) as f32))
            / max_badges as f32)
            .max(60.0);
        for (idx, (platform, verdict)) in
            state.platform_verdicts.iter().take(max_badges).enumerate()
        {
            let (fill_tok, stroke_tok) = verdict_tokens(*verdict);
            let bx = rect.origin.x + 8.0 + idx as f32 * (bw + badge_gap);
            push_pill(
                cmds,
                Rect::new(bx, badge_y, bw, 24.0),
                &format!(
                    "{}·{}",
                    platform_label_zh(*platform),
                    verdict_label_zh(*verdict)
                ),
                fill_tok,
                stroke_tok,
                Token::TEXT_PRIMARY,
            );
        }
    }

    cmds.len().saturating_sub(start)
}

fn push_footer_bar(
    state: &MasteringDeliveryState,
    rect: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let msg = state
        .last_error
        .as_deref()
        .unwrap_or(state.status_banner.as_str());
    let msg_color = if state.last_error.is_some() {
        Token::ERROR
    } else {
        Token::TEXT_SECONDARY
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 9.0,
            (rect.size.x - 280.0).max(120.0),
            16.0,
        ),
        msg,
        9.5,
        Draw2dColor::Token(msg_color),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 266.0,
            rect.origin.y + 9.0,
            256.0,
            16.0,
        ),
        format!(
            "{}: {} · {} <= {}",
            COPY_LABEL_CHECKSUM,
            format_checksum(state.checksum),
            COPY_LABEL_PRIMITIVES,
            MASTERING_DELIVERY_MAX_PRIMITIVES
        ),
        8.5,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    cmds.len().saturating_sub(start)
}
