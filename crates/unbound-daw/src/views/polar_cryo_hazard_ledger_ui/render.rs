use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::polar_cryo_hazard_ledger_ui::copy::copy_text;
use crate::views::polar_cryo_hazard_ledger_ui::state::{
    PolarCryoHazardLedgerViewState, PolarHazardFilter, PolarHazardLedgerViewport,
    PolarHazardRenderStats, PolarHazardRowVm,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const POLAR_LEDGER_MAX_DRAW_COMMANDS: usize = 950;
pub const CRYOACOUSTIC_COMBINED_MAX_DRAW_COMMANDS: usize = 2100;

const MAX_VISIBLE_ROWS: usize = 12;
const OUTER_PAD: f32 = 16.0;
const SECTION_GAP: f32 = 12.0;
const HEADER_HEIGHT: f32 = 68.0;
const KPI_ROW_HEIGHT: f32 = 76.0;
const FILTER_BAR_HEIGHT: f32 = 46.0;
const FOOTER_HEIGHT: f32 = 56.0;
const TABLE_HEADER_HEIGHT: f32 = 34.0;
const TABLE_ROW_HEIGHT: f32 = 34.0;

struct ChromeStyle {
    border_token: Token,
    border_width: f32,
}

struct SummaryMetrics {
    total_rows: usize,
    filtered_rows: usize,
    emergency_count: usize,
    warning_count: usize,
    watch_count: usize,
    routine_count: usize,
    min_window_min: Option<u16>,
}

fn token_color(token: Token) -> Draw2dColor {
    Draw2dColor::Token(token)
}

fn no_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn theme_badge_label(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => "深色",
        DawThemeId::Light => "浅色",
        DawThemeId::WarmAnalog => "暖模拟",
        DawThemeId::HighContrast => "高对比",
    }
}

fn severity_tokens(rank: u8, requires_evacuation: bool) -> (Token, Token, Token) {
    if requires_evacuation || rank >= 3 {
        (Token::ERROR_SOFT, Token::ERROR, Token::ERROR)
    } else if rank == 2 {
        (Token::WARNING_SOFT, Token::WARNING, Token::WARNING)
    } else if rank == 1 {
        (Token::ACCENT_SOFT, Token::ACCENT, Token::ACCENT)
    } else {
        (Token::SUCCESS_SOFT, Token::SUCCESS, Token::SUCCESS)
    }
}

fn push_card(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Token,
    border: Token,
    stroke_width: f32,
    radius: f32,
) {
    commands.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill: token_color(fill),
        stroke: token_color(border),
        stroke_width,
        opacity: 1.0,
    });
}

fn compute_summary(
    all_rows: &[PolarHazardRowVm],
    filtered: &[&PolarHazardRowVm],
) -> SummaryMetrics {
    let mut emergency_count = 0usize;
    let mut warning_count = 0usize;
    let mut watch_count = 0usize;
    let mut routine_count = 0usize;
    let mut min_window_min: Option<u16> = None;

    for row in all_rows {
        if row.requires_evacuation || row.severity_rank >= 3 {
            emergency_count += 1;
        } else if row.severity_rank == 2 {
            warning_count += 1;
        } else if row.severity_rank == 1 {
            watch_count += 1;
        } else {
            routine_count += 1;
        }
    }

    for row in filtered {
        min_window_min = match min_window_min {
            Some(prev) => Some(prev.min(row.response_window_min)),
            None => Some(row.response_window_min),
        };
    }

    SummaryMetrics {
        total_rows: all_rows.len(),
        filtered_rows: filtered.len(),
        emergency_count,
        warning_count,
        watch_count,
        routine_count,
        min_window_min,
    }
}

fn render_header(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &PolarCryoHazardLedgerViewState,
    summary: &SummaryMetrics,
    theme: DawThemeId,
    chrome: &ChromeStyle,
) {
    push_card(
        commands,
        rect,
        Token::HEADER_BG,
        chrome.border_token,
        chrome.border_width,
        10.0,
    );

    let accent_bar = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 12.0,
        4.0,
        (rect.height() - 24.0).max(8.0),
    );
    commands.push(Draw2dCommand::RoundedRect {
        rect: accent_bar,
        radii: [2.0; 4],
        fill: token_color(Token::ACCENT),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 10.0, 520.0, 24.0),
        copy_text("panel_title"),
        16.5,
        token_color(Token::TEXT_PRIMARY),
    ));

    let subtitle = format!(
        "观测季次 {} · 执行规范 {}",
        state.expedition_season_code, state.standard_label_zh
    );
    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 26.0, rect.origin.y + 39.0, 560.0, 18.0),
        subtitle,
        11.5,
        token_color(Token::TEXT_SECONDARY),
    ));

    let theme_w = 78.0;
    let alert_w = 132.0;
    let count_w = 138.0;
    let gap = 8.0;
    let right_x = rect.origin.x + rect.width() - 14.0;

    let theme_rect = Rect::new(right_x - theme_w, rect.origin.y + 19.0, theme_w, 30.0);
    push_card(
        commands,
        theme_rect,
        Token::SURFACE_RAISED,
        chrome.border_token,
        chrome.border_width,
        6.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            theme_rect.origin.x + 12.0,
            theme_rect.origin.y + 7.0,
            theme_w - 16.0,
            16.0,
        ),
        theme_badge_label(theme),
        11.5,
        token_color(Token::TEXT_SECONDARY),
    ));

    let count_rect = Rect::new(
        theme_rect.origin.x - gap - count_w,
        rect.origin.y + 19.0,
        count_w,
        30.0,
    );
    push_card(
        commands,
        count_rect,
        Token::SURFACE_RAISED,
        chrome.border_token,
        chrome.border_width,
        6.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            count_rect.origin.x + 10.0,
            count_rect.origin.y + 7.0,
            count_w - 16.0,
            16.0,
        ),
        format!("筛选 {} / 共 {}", summary.filtered_rows, summary.total_rows),
        11.5,
        token_color(Token::TEXT_PRIMARY),
    ));

    let alert_rect = Rect::new(
        count_rect.origin.x - gap - alert_w,
        rect.origin.y + 19.0,
        alert_w,
        30.0,
    );
    let (alert_fill, alert_border, alert_text) = if summary.emergency_count > 0 {
        (Token::ERROR_SOFT, Token::ERROR, Token::ERROR)
    } else if summary.warning_count > 0 {
        (Token::WARNING_SOFT, Token::WARNING, Token::WARNING)
    } else {
        (Token::SUCCESS_SOFT, Token::SUCCESS, Token::SUCCESS)
    };
    push_card(
        commands,
        alert_rect,
        alert_fill,
        alert_border,
        chrome.border_width,
        6.0,
    );
    commands.push(Draw2dCommand::Circle {
        center: Vec2::new(alert_rect.origin.x + 13.0, alert_rect.origin.y + 15.0),
        radius: 4.0,
        fill: token_color(alert_border),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    commands.push(Draw2dCommand::text(
        Rect::new(
            alert_rect.origin.x + 23.0,
            alert_rect.origin.y + 7.0,
            alert_w - 28.0,
            16.0,
        ),
        format!("紧急避险 {} 条", summary.emergency_count),
        11.5,
        token_color(alert_text),
    ));
}

fn render_kpi_row(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    summary: &SummaryMetrics,
    chrome: &ChromeStyle,
) {
    let gap = 12.0;
    let card_w = ((rect.width() - gap * 3.0) / 4.0).max(120.0);
    let min_win_text = match summary.min_window_min {
        Some(minutes) => format!("{} 分钟", minutes),
        None => String::from("无待响应"),
    };
    let cards: [(&str, String, String, Token); 4] = [
        (
            "台账记录总数",
            format!("{}", summary.total_rows),
            format!("当前视图已筛选 {} 条", summary.filtered_rows),
            Token::ACCENT,
        ),
        (
            "紧急避险事件",
            format!("{}", summary.emergency_count),
            String::from("触发冰湖溃决与极地撤离联动"),
            Token::ERROR,
        ),
        (
            "崩解预警 / 融沉关注",
            format!("{} / {}", summary.warning_count, summary.watch_count),
            format!("常规平稳观测 {} 条", summary.routine_count),
            Token::WARNING,
        ),
        (
            "最短响应时限",
            min_win_text,
            String::from("依据当前筛选结果动态更新"),
            if summary.emergency_count > 0 {
                Token::ERROR
            } else {
                Token::SUCCESS
            },
        ),
    ];

    for (idx, (label, value, sub, dot_token)) in cards.iter().enumerate() {
        let card_x = rect.origin.x + (idx as f32) * (card_w + gap);
        let card_rect = Rect::new(card_x, rect.origin.y, card_w, rect.height());
        push_card(
            commands,
            card_rect,
            Token::SURFACE_RAISED,
            chrome.border_token,
            chrome.border_width,
            8.0,
        );
        commands.push(Draw2dCommand::Circle {
            center: Vec2::new(
                card_rect.origin.x + card_w - 14.0,
                card_rect.origin.y + 16.0,
            ),
            radius: 4.0,
            fill: token_color(*dot_token),
            stroke: no_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        commands.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 12.0,
                card_rect.origin.y + 9.0,
                card_w - 34.0,
                16.0,
            ),
            *label,
            11.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        commands.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 12.0,
                card_rect.origin.y + 28.0,
                card_w - 24.0,
                24.0,
            ),
            value.as_str(),
            19.0,
            token_color(Token::TEXT_PRIMARY),
        ));
        commands.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 12.0,
                card_rect.origin.y + 54.0,
                card_w - 24.0,
                16.0,
            ),
            sub.as_str(),
            10.5,
            token_color(Token::TEXT_SECONDARY),
        ));
    }
}

fn render_filter_bar(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &PolarCryoHazardLedgerViewState,
    summary: &SummaryMetrics,
    chrome: &ChromeStyle,
) {
    push_card(
        commands,
        rect,
        Token::SURFACE,
        chrome.border_token,
        chrome.border_width,
        8.0,
    );

    let filters = [
        PolarHazardFilter::AllEvents,
        PolarHazardFilter::WatchAndAbove,
        PolarHazardFilter::WarningAndAbove,
        PolarHazardFilter::EmergencyOnly,
    ];
    let chip_w = 132.0;
    let chip_gap = 8.0;
    for (idx, item) in filters.iter().enumerate() {
        let is_active = *item == state.filter;
        let chip_rect = Rect::new(
            rect.origin.x + 12.0 + (idx as f32) * (chip_w + chip_gap),
            rect.origin.y + 8.0,
            chip_w,
            30.0,
        );
        let (fill, border, text_tok) = if is_active {
            (Token::SELECTION, Token::ACCENT, Token::TEXT_PRIMARY)
        } else {
            (
                Token::SURFACE_RAISED,
                chrome.border_token,
                Token::TEXT_SECONDARY,
            )
        };
        push_card(commands, chip_rect, fill, border, chrome.border_width, 6.0);
        commands.push(Draw2dCommand::text(
            Rect::new(
                chip_rect.origin.x + 10.0,
                chip_rect.origin.y + 7.0,
                chip_w - 16.0,
                16.0,
            ),
            copy_text(item.copy_key()),
            11.5,
            token_color(text_tok),
        ));
    }

    let bar_w = 240.0;
    let bar_x = rect.origin.x + rect.width() - bar_w - 14.0;
    let bar_y = rect.origin.y + 18.0;
    let bar_h = 10.0;
    let bar_bg = Rect::new(bar_x, bar_y, bar_w, bar_h);
    push_card(
        commands,
        bar_bg,
        Token::SURFACE_SUNKEN,
        Token::DIVIDER,
        1.0,
        5.0,
    );

    let total = summary.total_rows.max(1) as f32;
    let segments: [(usize, Token); 4] = [
        (summary.emergency_count, Token::ERROR),
        (summary.warning_count, Token::WARNING),
        (summary.watch_count, Token::ACCENT),
        (summary.routine_count, Token::SUCCESS),
    ];
    let mut cursor_x = bar_x;
    for (count, tok) in segments {
        let seg_w = (count as f32 / total) * bar_w;
        if seg_w > 0.5 {
            commands.push(Draw2dCommand::Rect {
                rect: Rect::new(cursor_x, bar_y, seg_w, bar_h),
                fill: token_color(tok),
                stroke: no_color(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cursor_x += seg_w;
        }
    }

    commands.push(Draw2dCommand::text(
        Rect::new(bar_x - 86.0, rect.origin.y + 14.0, 78.0, 18.0),
        "分级分布占比",
        11.0,
        token_color(Token::TEXT_SECONDARY),
    ));
}

fn render_table(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &PolarCryoHazardLedgerViewState,
    filtered: &[&PolarHazardRowVm],
    chrome: &ChromeStyle,
) -> usize {
    push_card(
        commands,
        rect,
        Token::SURFACE,
        chrome.border_token,
        chrome.border_width,
        8.0,
    );

    let header_rect = Rect::new(
        rect.origin.x + 1.0,
        rect.origin.y + 1.0,
        (rect.width() - 2.0).max(1.0),
        TABLE_HEADER_HEIGHT,
    );
    commands.push(Draw2dCommand::Rect {
        rect: header_rect,
        fill: token_color(Token::SURFACE_RAISED),
        stroke: token_color(Token::DIVIDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let inner_w = (rect.width() - 24.0).max(400.0);
    let col_x = [
        rect.origin.x + 12.0,
        rect.origin.x + 12.0 + inner_w * 0.21,
        rect.origin.x + 12.0 + inner_w * 0.42,
        rect.origin.x + 12.0 + inner_w * 0.56,
        rect.origin.x + 12.0 + inner_w * 0.70,
        rect.origin.x + 12.0 + inner_w * 0.83,
    ];
    let col_w = [
        inner_w * 0.20,
        inner_w * 0.20,
        inner_w * 0.13,
        inner_w * 0.13,
        inner_w * 0.12,
        inner_w * 0.16,
    ];
    let headers = [
        copy_text("col_station"),
        copy_text("col_category"),
        copy_text("col_freq"),
        copy_text("col_duration"),
        copy_text("col_window"),
        "预警等级",
    ];
    for idx in 0..6 {
        commands.push(Draw2dCommand::text(
            Rect::new(col_x[idx], header_rect.origin.y + 9.0, col_w[idx], 16.0),
            headers[idx],
            11.5,
            token_color(Token::TEXT_SECONDARY),
        ));
    }

    if filtered.is_empty() {
        let empty_y = rect.origin.y + TABLE_HEADER_HEIGHT + 44.0;
        let empty_card = Rect::new(
            rect.origin.x + rect.width() * 0.22,
            empty_y,
            rect.width() * 0.56,
            64.0,
        );
        push_card(
            commands,
            empty_card,
            Token::SURFACE_SUNKEN,
            chrome.border_token,
            chrome.border_width,
            8.0,
        );
        commands.push(Draw2dCommand::text(
            Rect::new(
                empty_card.origin.x + 20.0,
                empty_card.origin.y + 22.0,
                empty_card.width() - 40.0,
                20.0,
            ),
            copy_text("empty_rows"),
            13.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        return 0;
    }

    let avail_h = (rect.height() - TABLE_HEADER_HEIGHT - 8.0).max(TABLE_ROW_HEIGHT);
    let max_fit = (avail_h / TABLE_ROW_HEIGHT).floor().max(1.0) as usize;
    let visible_count = filtered.len().min(MAX_VISIBLE_ROWS).min(max_fit);

    for (idx, row) in filtered.iter().take(visible_count).enumerate() {
        let row_y = rect.origin.y + TABLE_HEADER_HEIGHT + 2.0 + (idx as f32) * TABLE_ROW_HEIGHT;
        let row_rect = Rect::new(
            rect.origin.x + 2.0,
            row_y,
            (rect.width() - 4.0).max(1.0),
            TABLE_ROW_HEIGHT - 1.0,
        );
        let is_selected = state.selected_event_id == Some(row.event_id);
        let row_fill = if is_selected {
            Token::SELECTION
        } else if idx % 2 == 0 {
            Token::SURFACE
        } else {
            Token::SURFACE_SUNKEN
        };
        let row_stroke = if is_selected {
            Token::ACCENT
        } else {
            Token::DIVIDER
        };
        commands.push(Draw2dCommand::Rect {
            rect: row_rect,
            fill: token_color(row_fill),
            stroke: token_color(row_stroke),
            stroke_width: if is_selected {
                chrome.border_width
            } else {
                0.5
            },
            opacity: 1.0,
        });

        let freq = sanitize_finite(row.dominant_freq_hz, 0.0).max(0.0);
        let dur = sanitize_finite(row.duration_s, 0.0).max(0.0);
        let (sev_fill, sev_border, sev_text) =
            severity_tokens(row.severity_rank, row.requires_evacuation);

        commands.push(Draw2dCommand::text(
            Rect::new(col_x[0], row_y + 8.0, col_w[0], 18.0),
            row.station_label_zh.as_str(),
            12.0,
            token_color(Token::TEXT_PRIMARY),
        ));
        commands.push(Draw2dCommand::text(
            Rect::new(col_x[1], row_y + 8.0, col_w[1], 18.0),
            row.category_label_zh.as_str(),
            12.0,
            token_color(Token::TEXT_PRIMARY),
        ));
        commands.push(Draw2dCommand::text(
            Rect::new(col_x[2], row_y + 8.0, col_w[2], 18.0),
            format!("{:.1} 赫兹", freq),
            12.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        commands.push(Draw2dCommand::text(
            Rect::new(col_x[3], row_y + 8.0, col_w[3], 18.0),
            format!("{:.1} 秒", dur),
            12.0,
            token_color(Token::TEXT_SECONDARY),
        ));
        commands.push(Draw2dCommand::text(
            Rect::new(col_x[4], row_y + 8.0, col_w[4], 18.0),
            format!("{} 分钟", row.response_window_min),
            12.0,
            token_color(sev_text),
        ));

        let badge_rect = Rect::new(col_x[5], row_y + 6.0, col_w[5].min(126.0), 22.0);
        push_card(commands, badge_rect, sev_fill, sev_border, 1.0, 6.0);
        let badge_label = if row.requires_evacuation {
            format!("{} · 撤离", row.severity_label_zh)
        } else {
            row.severity_label_zh.clone()
        };
        commands.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 8.0,
                badge_rect.origin.y + 3.0,
                badge_rect.width() - 12.0,
                16.0,
            ),
            badge_label,
            11.0,
            token_color(sev_text),
        ));
    }

    visible_count
}

fn render_footer(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &PolarCryoHazardLedgerViewState,
    chrome: &ChromeStyle,
) {
    push_card(
        commands,
        rect,
        Token::SURFACE,
        chrome.border_token,
        chrome.border_width,
        8.0,
    );

    commands.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 19.0, 108.0, 18.0),
        copy_text("label_checksum"),
        11.5,
        token_color(Token::TEXT_SECONDARY),
    ));

    let digest_rect = Rect::new(rect.origin.x + 124.0, rect.origin.y + 13.0, 236.0, 30.0);
    push_card(
        commands,
        digest_rect,
        Token::SURFACE_SUNKEN,
        Token::DIVIDER,
        1.0,
        6.0,
    );
    commands.push(Draw2dCommand::text(
        Rect::new(
            digest_rect.origin.x + 10.0,
            digest_rect.origin.y + 7.0,
            digest_rect.width() - 16.0,
            16.0,
        ),
        state.checksum_hex.as_str(),
        11.5,
        token_color(Token::ACCENT),
    ));

    let btn_w = 124.0;
    let btn_gap = 10.0;
    let right_x = rect.origin.x + rect.width() - 14.0;
    let actions: [(&str, Token, Token, Token); 3] = [
        (
            "action_export_csv",
            Token::ACCENT_SOFT,
            Token::ACCENT,
            Token::ACCENT,
        ),
        (
            "action_dismiss",
            Token::SURFACE_RAISED,
            chrome.border_token,
            Token::TEXT_PRIMARY,
        ),
        (
            "action_confirm",
            Token::PRIMARY,
            Token::ACCENT,
            Token::ON_PRIMARY,
        ),
    ];

    for (idx, (key, fill, border, text_tok)) in actions.iter().enumerate() {
        let btn_x = right_x - btn_w - (idx as f32) * (btn_w + btn_gap);
        let btn_rect = Rect::new(btn_x, rect.origin.y + 12.0, btn_w, 32.0);
        push_card(commands, btn_rect, *fill, *border, chrome.border_width, 6.0);
        commands.push(Draw2dCommand::text(
            Rect::new(
                btn_rect.origin.x + 12.0,
                btn_rect.origin.y + 8.0,
                btn_w - 20.0,
                16.0,
            ),
            copy_text(key),
            11.5,
            token_color(*text_tok),
        ));
    }
}

pub fn render_polar_cryo_hazard_ledger_view(
    state: &PolarCryoHazardLedgerViewState,
    viewport: PolarHazardLedgerViewport,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, PolarHazardRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let _palette_anchor = tokens.surface.canvas;
    let chrome = ChromeStyle {
        border_token: match theme {
            DawThemeId::HighContrast => Token::OUTLINE_STRONG,
            DawThemeId::Dark | DawThemeId::Light | DawThemeId::WarmAnalog => Token::CARD_BORDER,
        },
        border_width: match theme {
            DawThemeId::HighContrast => 1.5,
            DawThemeId::Dark | DawThemeId::Light | DawThemeId::WarmAnalog => 1.0,
        },
    };

    let vp = viewport.normalized();
    let mut commands = Vec::with_capacity(256);

    commands.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, vp.width, vp.height),
        fill: token_color(Token::SURFACE_SUNKEN),
        stroke: no_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let filtered = state.filtered_rows();
    let summary = compute_summary(&state.rows, &filtered);

    let content_w = (vp.width - OUTER_PAD * 2.0).max(320.0);
    let mut y = OUTER_PAD;

    let header_rect = Rect::new(OUTER_PAD, y, content_w, HEADER_HEIGHT);
    render_header(&mut commands, header_rect, state, &summary, theme, &chrome);
    y += HEADER_HEIGHT + SECTION_GAP;

    let kpi_rect = Rect::new(OUTER_PAD, y, content_w, KPI_ROW_HEIGHT);
    render_kpi_row(&mut commands, kpi_rect, &summary, &chrome);
    y += KPI_ROW_HEIGHT + SECTION_GAP;

    let filter_rect = Rect::new(OUTER_PAD, y, content_w, FILTER_BAR_HEIGHT);
    render_filter_bar(&mut commands, filter_rect, state, &summary, &chrome);
    y += FILTER_BAR_HEIGHT + SECTION_GAP;

    let footer_y = (vp.height - OUTER_PAD - FOOTER_HEIGHT).max(y + 120.0);
    let table_h = (footer_y - SECTION_GAP - y).max(110.0);
    let table_rect = Rect::new(OUTER_PAD, y, content_w, table_h);
    let rows_rendered = render_table(&mut commands, table_rect, state, &filtered, &chrome);

    let footer_rect = Rect::new(OUTER_PAD, footer_y, content_w, FOOTER_HEIGHT);
    render_footer(&mut commands, footer_rect, state, &chrome);

    let total_commands = commands.len();
    let stats = PolarHazardRenderStats {
        total_commands,
        rows_rendered,
        within_budget: total_commands <= POLAR_LEDGER_MAX_DRAW_COMMANDS,
    };
    (commands, stats)
}
