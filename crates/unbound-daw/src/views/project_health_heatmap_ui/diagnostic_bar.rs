use unbound_daw_dsp::realtime_load_shedder::ShedTier;
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::bounded_rect;
use super::state::{
    DoctorHealthBadge, HeatmapSortMode, ProjectHealthHeatmapState, shed_tier_label_zh,
};

fn tier_badge_tokens(tier: ShedTier) -> (Token, Token) {
    match tier {
        ShedTier::Nominal => (Token::SUCCESS_SOFT, Token::SUCCESS),
        ShedTier::AdvisoryFreeze => (Token::WARNING_SOFT, Token::WARNING),
        ShedTier::SuspendNonAudibleAnalysis
        | ShedTier::BypassNonEssentialTails
        | ShedTier::EmergencyAutoFreezeCandidate => (Token::ERROR_SOFT, Token::ERROR),
    }
}

fn doctor_badge_tokens(badge: DoctorHealthBadge) -> (Token, Token) {
    match badge {
        DoctorHealthBadge::Healthy => (Token::SUCCESS_SOFT, Token::SUCCESS),
        DoctorHealthBadge::Advisory => (Token::WARNING_SOFT, Token::WARNING),
        DoctorHealthBadge::NeedsRepair => (Token::ERROR_SOFT, Token::ERROR),
    }
}

pub fn append_diagnostic_bar_commands(
    state: &ProjectHealthHeatmapState,
    rect: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 8.0,
            (rect.size.x * 0.44).max(180.0),
            22.0,
            rect,
        ),
        "工程健康诊断与百轨热点热力图",
        15.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let (tier_fill, tier_stroke) = tier_badge_tokens(state.shed_tier);
    let tier_w = 136.0;
    let tier_rect = bounded_rect(
        rect.origin.x + rect.size.x - tier_w - 150.0,
        rect.origin.y + 8.0,
        tier_w,
        24.0,
        rect,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: tier_rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(tier_fill),
        stroke: Draw2dColor::Token(tier_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            tier_rect.origin.x + 8.0,
            tier_rect.origin.y + 4.0,
            (tier_rect.size.x - 16.0).max(0.0),
            16.0,
            tier_rect,
        ),
        shed_tier_label_zh(state.shed_tier),
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let (doc_fill, doc_stroke) = doctor_badge_tokens(state.doctor_badge);
    let doc_rect = bounded_rect(
        rect.origin.x + rect.size.x - 140.0,
        rect.origin.y + 8.0,
        128.0,
        24.0,
        rect,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: doc_rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(doc_fill),
        stroke: Draw2dColor::Token(doc_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            doc_rect.origin.x + 8.0,
            doc_rect.origin.y + 4.0,
            (doc_rect.size.x - 16.0).max(0.0),
            16.0,
            doc_rect,
        ),
        state.doctor_badge.label_zh(),
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let frozen_count = state.tracks.iter().filter(|t| t.frozen).count();
    let summary = format!(
        "总负载 {:.1}% · 流式缓存水位 {:.1} / {:.0} 兆字节 · 总延迟补偿 {:.1} 毫秒 · 已冻结 {}/{} 轨",
        state.total_cpu_pct,
        state.stream_cache_used_mb,
        state.stream_cache_hard_mb,
        state.total_pdc_ms,
        frozen_count,
        state.tracks.len()
    );
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 36.0,
            (rect.size.x - 24.0).max(0.0),
            18.0,
            rect,
        ),
        summary,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    let pill_y = rect.origin.y + 62.0;
    let mut cursor_x = rect.origin.x + 12.0;
    for mode in HeatmapSortMode::ALL {
        let active = state.sort_mode == mode;
        let pill_w = 104.0;
        let pill = bounded_rect(cursor_x, pill_y, pill_w, 24.0, rect);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill,
            radii: [5.0; 4],
            fill: Draw2dColor::Token(if active {
                Token::ACCENT_SOFT
            } else {
                Token::SURFACE
            }),
            stroke: Draw2dColor::Token(if active {
                Token::ACCENT
            } else {
                Token::OUTLINE
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                pill.origin.x + 8.0,
                pill.origin.y + 4.0,
                pill_w - 16.0,
                16.0,
                pill,
            ),
            mode.label_zh(),
            11.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
        cursor_x += pill_w + 6.0;
    }

    let action_labels = ["冻结选中轨道", "一键冻结前五热点", "全部无损解冻"];
    let mut right_x = rect.origin.x + rect.size.x - 12.0;
    for label in action_labels.iter().rev() {
        let btn_w = 112.0;
        right_x -= btn_w;
        if right_x <= cursor_x + 4.0 {
            break;
        }
        let btn = bounded_rect(right_x, pill_y, btn_w, 24.0, rect);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [5.0; 4],
            fill: Draw2dColor::Token(Token::PRIMARY_SOFT),
            stroke: Draw2dColor::Token(Token::PRIMARY),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                btn.origin.x + 8.0,
                btn.origin.y + 4.0,
                btn_w - 16.0,
                16.0,
                btn,
            ),
            *label,
            11.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
        right_x -= 6.0;
    }
}
