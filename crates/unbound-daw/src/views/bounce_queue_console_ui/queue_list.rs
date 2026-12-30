use unbound_daw_core::offline_bounce_queue::{BounceJobPriority, BounceJobStatus};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::bounded_rect;
use super::state::{BounceQueueConsoleState, priority_label_zh, status_label_zh};

fn priority_tokens(priority: BounceJobPriority) -> (Token, Token) {
    match priority {
        BounceJobPriority::FreezeUrgent => (Token::ERROR_SOFT, Token::ERROR),
        BounceJobPriority::StemBounce => (Token::WARNING_SOFT, Token::WARNING),
        BounceJobPriority::MixdownBatch => (Token::PRIMARY_SOFT, Token::PRIMARY),
    }
}

fn status_tokens(status: BounceJobStatus) -> (Token, Token) {
    match status {
        BounceJobStatus::Completed => (Token::SUCCESS_SOFT, Token::SUCCESS),
        BounceJobStatus::Running => (Token::ACCENT_SOFT, Token::ACCENT),
        BounceJobStatus::Failed => (Token::ERROR_SOFT, Token::ERROR),
        BounceJobStatus::Queued | BounceJobStatus::Cancelled => (Token::SURFACE, Token::OUTLINE),
    }
}

pub fn append_bounce_queue_list_commands(
    state: &BounceQueueConsoleState,
    rect: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if state.jobs.is_empty() {
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                rect.origin.x + 16.0,
                rect.origin.y + 18.0,
                (rect.size.x - 32.0).max(0.0),
                20.0,
                rect,
            ),
            "当前暂无后台并轨作业，可从工程健康热力图一键发起轨道冻结",
            12.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));
        return 0;
    }

    let row_h = 56.0;
    let gap = 6.0;
    let pad = 10.0;
    let max_rows = (((rect.size.y - pad * 2.0 + gap) / (row_h + gap))
        .floor()
        .max(1.0)) as usize;
    let mut rendered = 0usize;

    for (idx, job) in state.jobs.iter().take(max_rows).enumerate() {
        let y = rect.origin.y + pad + (idx as f32) * (row_h + gap);
        let row = bounded_rect(
            rect.origin.x + pad,
            y,
            (rect.size.x - pad * 2.0).max(0.0),
            row_h,
            rect,
        );
        let selected = state.selected_job_id == Some(job.job_id);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row,
            radii: [6.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            stroke: Draw2dColor::Token(if selected {
                Token::ACCENT
            } else {
                Token::CARD_BORDER
            }),
            stroke_width: if selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        let (prio_fill, prio_stroke) = priority_tokens(job.priority);
        let prio_rect = bounded_rect(row.origin.x + 10.0, row.origin.y + 8.0, 74.0, 20.0, row);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: prio_rect,
            radii: [4.0; 4],
            fill: Draw2dColor::Token(prio_fill),
            stroke: Draw2dColor::Token(prio_stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                prio_rect.origin.x + 6.0,
                prio_rect.origin.y + 3.0,
                62.0,
                14.0,
                prio_rect,
            ),
            priority_label_zh(job.priority),
            10.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));

        cmds.push(Draw2dCommand::text(
            bounded_rect(
                row.origin.x + 92.0,
                row.origin.y + 9.0,
                (row.size.x * 0.42).max(120.0),
                18.0,
                row,
            ),
            job.title_zh.as_str(),
            12.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));

        let (st_fill, st_stroke) = status_tokens(job.status);
        let st_rect = bounded_rect(
            row.origin.x + row.size.x - 168.0,
            row.origin.y + 8.0,
            82.0,
            20.0,
            row,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: st_rect,
            radii: [4.0; 4],
            fill: Draw2dColor::Token(st_fill),
            stroke: Draw2dColor::Token(st_stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                st_rect.origin.x + 6.0,
                st_rect.origin.y + 3.0,
                70.0,
                14.0,
                st_rect,
            ),
            status_label_zh(job.status),
            10.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));

        let action_label = if matches!(
            job.status,
            BounceJobStatus::Failed | BounceJobStatus::Cancelled
        ) {
            "重试"
        } else {
            "取消"
        };
        let act_rect = bounded_rect(
            row.origin.x + row.size.x - 78.0,
            row.origin.y + 8.0,
            68.0,
            20.0,
            row,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: act_rect,
            radii: [4.0; 4],
            fill: Draw2dColor::Token(Token::PRIMARY_SOFT),
            stroke: Draw2dColor::Token(Token::PRIMARY),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                act_rect.origin.x + 18.0,
                act_rect.origin.y + 3.0,
                36.0,
                14.0,
                act_rect,
            ),
            action_label,
            10.0,
            Draw2dColor::Token(Token::TEXT_PRIMARY),
        ));

        let bar_w = (row.size.x * 0.40).max(120.0);
        let bar_bg = bounded_rect(row.origin.x + 10.0, row.origin.y + 36.0, bar_w, 10.0, row);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_bg,
            radii: [4.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        let fill_w = (bar_w * job.progress_ratio.clamp(0.0, 1.0)).max(2.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bounded_rect(bar_bg.origin.x, bar_bg.origin.y, fill_w, 10.0, bar_bg),
            radii: [4.0; 4],
            fill: Draw2dColor::Token(st_stroke),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let guard_text = if job.parity_passed() {
            "控制室旁路安全已校验 · 实时与离线一致性通过"
        } else if job.control_room_bypass_verified {
            "控制室旁路安全已校验"
        } else {
            "等待控制室旁路校验"
        };
        let extra = job.failure_reason_zh.as_deref().unwrap_or(guard_text);
        cmds.push(Draw2dCommand::text(
            bounded_rect(
                bar_bg.origin.x + bar_w + 12.0,
                row.origin.y + 33.0,
                (row.size.x - bar_w - 34.0).max(0.0),
                16.0,
                row,
            ),
            extra,
            10.0,
            Draw2dColor::Token(Token::TEXT_SECONDARY),
        ));

        rendered += 1;
    }

    rendered
}
