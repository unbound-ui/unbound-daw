use unbound_daw_core::disk_stream_cache::WatermarkLevel;
use unbound_daw_core::offline_bounce_queue::ProjectLoadStage;
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::bounded_rect;
use super::state::{BounceQueueConsoleState, watermark_label_zh};

fn watermark_tokens(level: WatermarkLevel) -> (Token, Token) {
    match level {
        WatermarkLevel::Normal => (Token::SUCCESS_SOFT, Token::SUCCESS),
        WatermarkLevel::SoftExceeded => (Token::WARNING_SOFT, Token::WARNING),
        WatermarkLevel::HardLimitReached => (Token::ERROR_SOFT, Token::ERROR),
    }
}

fn stage_reached(current: ProjectLoadStage, target: ProjectLoadStage) -> bool {
    current >= target
}

pub fn append_load_stage_strip_commands(
    state: &BounceQueueConsoleState,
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
            (rect.size.x * 0.52).max(200.0),
            20.0,
            rect,
        ),
        "后台离线并轨队列与百轨极速加载诊断",
        15.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let (wm_fill, wm_stroke) = watermark_tokens(state.watermark);
    let badge_w = 210.0;
    let badge_rect = bounded_rect(
        rect.origin.x + rect.size.x - badge_w - 12.0,
        rect.origin.y + 8.0,
        badge_w,
        24.0,
        rect,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(wm_fill),
        stroke: Draw2dColor::Token(wm_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 4.0,
            (badge_rect.size.x - 16.0).max(0.0),
            16.0,
            badge_rect,
        ),
        watermark_label_zh(state.watermark),
        11.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    let stages = [
        (
            ProjectLoadStage::L0SkeletonMetadata,
            format!("第一阶段：工程骨架与轨道（{} 毫秒）", state.l0_elapsed_ms),
        ),
        (
            ProjectLoadStage::L1ViewportPeakPyramids,
            format!("第二阶段：视口波形金字塔（{} 毫秒）", state.l1_elapsed_ms),
        ),
        (
            ProjectLoadStage::L2BackgroundStreamPrefetch,
            format!("第三阶段：后台流式预读（{} 毫秒）", state.l2_elapsed_ms),
        ),
    ];

    let card_y = rect.origin.y + 40.0;
    let gap = 8.0;
    let inner_w = (rect.size.x - 24.0 - gap * 2.0).max(120.0);
    let card_w = inner_w / 3.0;

    for (idx, (stage_id, label)) in stages.iter().enumerate() {
        let x = rect.origin.x + 12.0 + (idx as f32) * (card_w + gap);
        let card = bounded_rect(x, card_y, card_w, 34.0, rect);
        let done = stage_reached(state.load_stage, *stage_id);
        let active = state.load_stage == *stage_id;
        let fill = if active {
            Token::ACCENT_SOFT
        } else if done {
            Token::SUCCESS_SOFT
        } else {
            Token::SURFACE
        };
        let stroke = if active {
            Token::ACCENT
        } else if done {
            Token::SUCCESS
        } else {
            Token::OUTLINE
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [6.0; 4],
            fill: Draw2dColor::Token(fill),
            stroke: Draw2dColor::Token(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                card.origin.x + 8.0,
                card.origin.y + 9.0,
                (card.size.x - 16.0).max(0.0),
                16.0,
                card,
            ),
            label.as_str(),
            11.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));
    }

    let mem_summary = format!(
        "总轨数 {} · 流式缓存占用 {:.1} / {:.0} 兆字节 · 加载状态：{}",
        state.total_tracks,
        state.stream_cache_used_mb,
        state.stream_cache_hard_mb,
        if state.load_stage == ProjectLoadStage::ReadyInteractive {
            "已进入可交互就绪"
        } else {
            "分级流式预热进行中"
        }
    );
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            rect.origin.x + 12.0,
            rect.origin.y + 82.0,
            (rect.size.x - 24.0).max(0.0),
            18.0,
            rect,
        ),
        mem_summary,
        11.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
}
