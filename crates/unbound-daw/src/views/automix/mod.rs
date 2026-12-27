pub mod labels;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ScrollViewConfig, TextStyle,
    ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::acoustic::GateVerdictStatus;
use unbound_daw_core::automix::{
    AutoMixCandidateView, AutoMixMaskingFinding, AutoMixSessionSnapshot, AutoMixStage,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::preview::PreviewSlot;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;

use crate::views::layout::HiDpiLayoutMetrics;
use crate::views::viewmodel::WorkspaceAction;

pub use labels::{
    adjustment_scope_label, automix_stage_label, build_automix_progress_commands,
    compute_automix_confidence_pct, format_adjustment_chip, format_automix_param_value,
    masking_advice_for_band, resolve_track_label, spectral_band_label,
};

pub const KEY_AUTOMIX_ROOT: u64 = 0xD2F0_0001;
pub const KEY_AUTOMIX_START_BTN: u64 = 0xD2F0_0002;
pub const KEY_AUTOMIX_AB_BTN: u64 = 0xD2F0_0003;
pub const KEY_AUTOMIX_APPLY_BTN: u64 = 0xD2F0_0004;
pub const KEY_AUTOMIX_ROLLBACK_BTN: u64 = 0xD2F0_0005;
pub const KEY_AUTOMIX_PROGRESS_CANVAS: u64 = 0xD2F0_0006;
pub const KEY_AUTOMIX_MASKING_SCROLL: u64 = 0xD2F0_0007;
pub const KEY_AUTOMIX_CANDIDATES_SCROLL: u64 = 0xD2F0_0008;

fn build_masking_list(
    project: &Project,
    findings: &[AutoMixMaskingFinding],
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let col_desc = RawNodeDesc::container()
        .flex_grow(1.0)
        .height(Dim::percent(100.0))
        .fill(if is_dark {
            Token::SURFACE.raw()
        } else {
            Token::SURFACE_SUNKEN.raw()
        })
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(4.0);
    view.container(ui_key!("daw_am_masking_col"), col_desc, |col| {
        let head_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        col.container(ui_key!("daw_am_masking_head"), head_desc, |h| {
            h.text(
                ui_key!("daw_am_masking_title"),
                format!("频段掩蔽诊断（{} 项）", findings.len()),
                TextStyle::sized(12.5),
            );
            if findings.is_empty() {
                h.badge(
                    ui_key!("daw_am_masking_clean"),
                    BadgeDesc::label("频段分离良好"),
                );
            }
        });

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(4.0),
            ),
            ..ScrollViewConfig::vertical()
        };
        col.scroll_view(KEY_AUTOMIX_MASKING_SCROLL, scroll_cfg, |list| {
            if findings.is_empty() {
                list.text(
                    ui_key!("daw_am_masking_empty"),
                    "当前各音轨频段分布均衡，未检出显著掩蔽冲突；可直接对比候选混音方案响度与动态。",
                    TextStyle::sized(11.5),
                );
                return;
            }
            for (idx, item) in findings.iter().take(6).enumerate() {
                let seed = (idx as u64 + 1).wrapping_mul(0x4123);
                let row_desc = RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .fill(Token::SURFACE_RAISED.raw())
                    .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
                    .gap(2.0);
                list.container(ui_key!("daw_am_mask_item") ^ seed, row_desc, |card| {
                    let top_desc = RawNodeDesc::container()
                        .row()
                        .width(Dim::percent(100.0))
                        .gap(6.0);
                    card.container(ui_key!("daw_am_mask_top") ^ seed, top_desc, |r| {
                        r.badge(
                            ui_key!("daw_am_mask_band") ^ seed,
                            BadgeDesc::label(spectral_band_label(item.band)),
                        );
                        let tracks_text = format!(
                            "{} ⇄ {}",
                            resolve_track_label(project, item.track_a),
                            resolve_track_label(project, item.track_b),
                        );
                        r.text(
                            ui_key!("daw_am_mask_tracks") ^ seed,
                            tracks_text,
                            TextStyle::sized(12.0),
                        );
                        let sev_pct = (item.severity * 100.0).clamp(0.0, 100.0);
                        r.badge(
                            ui_key!("daw_am_mask_sev") ^ seed,
                            BadgeDesc::label(format!(
                                "严重度 {sev_pct:.0}% · 重叠 {:.1} dB",
                                item.overlap_db
                            )),
                        );
                    });
                    card.text(
                        ui_key!("daw_am_mask_adv") ^ seed,
                        masking_advice_for_band(item.band),
                        TextStyle::sized(11.0),
                    );
                });
            }
        });
    });
}

fn build_candidates_list(
    project: &Project,
    snapshot: Option<&AutoMixSessionSnapshot>,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let candidates: &[AutoMixCandidateView] = snapshot
        .map(|s| s.candidates.as_slice())
        .unwrap_or_default();
    let best_idx = snapshot
        .and_then(|s| s.best_candidate.as_ref())
        .map(|c| c.candidate_index);

    let col_desc = RawNodeDesc::container()
        .flex_grow(1.0)
        .height(Dim::percent(100.0))
        .fill(if is_dark {
            Token::SURFACE.raw()
        } else {
            Token::SURFACE_SUNKEN.raw()
        })
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(4.0);
    view.container(ui_key!("daw_am_cands_col"), col_desc, |col| {
        let head_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        col.container(ui_key!("daw_am_cands_head"), head_desc, |h| {
            h.text(
                ui_key!("daw_am_cands_title"),
                format!("候选混音预览（{} 项）", candidates.len()),
                TextStyle::sized(12.5),
            );
            if let Some(snap) = snapshot
                && let Some(slot) = snap.active_slot
            {
                let slot_text = match slot {
                    PreviewSlot::BaselineA => "当前试听：基线 A",
                    PreviewSlot::CandidateB => "当前试听：候选 B",
                };
                h.badge(ui_key!("daw_am_slot_badge"), BadgeDesc::label(slot_text));
            }
        });

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .gap(4.0),
            ),
            ..ScrollViewConfig::vertical()
        };
        col.scroll_view(KEY_AUTOMIX_CANDIDATES_SCROLL, scroll_cfg, |list| {
            if candidates.is_empty() {
                list.text(
                    ui_key!("daw_am_cands_empty"),
                    "点击「开始智能混音」后，将自动生成多组达标候选混音供 A/B 对比试听。",
                    TextStyle::sized(11.5),
                );
                return;
            }
            for (idx, cand) in candidates.iter().take(4).enumerate() {
                let seed = (idx as u64 + 1).wrapping_mul(0x5217);
                let is_best = best_idx == Some(cand.candidate_index);
                let conf = compute_automix_confidence_pct(cand);
                let lufs = cand.report.integrated_lufs;
                let tp = cand.report.true_peak_dbtp;
                let gate_txt = if cand.gate_status == GateVerdictStatus::Pass {
                    "声学通过"
                } else {
                    "待复核"
                };
                let prefix = if is_best { "推荐方案" } else { "候选方案" };
                let btn_label = format!(
                    "{prefix} #{} · 响度 {lufs:.1} dB · 真峰值 {tp:.1} dB · 置信度 {conf:.0}% · {gate_txt}",
                    idx + 1,
                );
                let btn = ButtonDesc::toggle_button(btn_label, is_best)
                    .compact()
                    .with_accessible_name(format!("预览第 {} 个候选混音方案", idx + 1));
                list.button_action(
                    ui_key!("daw_am_cand_btn") ^ seed,
                    btn,
                    WorkspaceAction::SetAutoMixPreviewSlot {
                        slot: PreviewSlot::CandidateB,
                        candidate_index: Some(cand.candidate_index),
                    },
                );
            }

            if let Some(best) = snapshot.and_then(|s| s.best_candidate.as_ref())
                && !best.adjustments.is_empty()
            {
                let adj_row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(4.0);
                list.container(ui_key!("daw_am_adj_row"), adj_row_desc, |arow| {
                    for (idx, adj) in best.adjustments.iter().take(4).enumerate() {
                        let seed = (idx as u64 + 1).wrapping_mul(0x7331);
                        arow.badge(
                            ui_key!("daw_am_adj_chip") ^ seed,
                            BadgeDesc::label(format_adjustment_chip(project, adj)),
                        );
                    }
                });
            }
        });
    });
}

pub fn build_automix_panel_with_theme(
    project: &Project,
    snapshot: Option<&AutoMixSessionSnapshot>,
    available_width_px: f32,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let hidpi = HiDpiLayoutMetrics::for_scale(1.0);
    let progress_w = hidpi
        .effective_progress_width(available_width_px)
        .min(200.0);

    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 10.0))
        .gap(6.0);
    view.container(KEY_AUTOMIX_ROOT, root_desc, |root| {
        let stage = snapshot.map(|s| s.stage).unwrap_or(AutoMixStage::Idle);
        let active_slot = snapshot.and_then(|s| s.active_slot);
        let ab_candidate = active_slot == Some(PreviewSlot::CandidateB);

        let top_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        root.container(ui_key!("daw_am_top_bar"), top_desc, |bar| {
            let start_btn = ButtonDesc::new(Rect::ZERO, "开始智能混音")
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name("启动多轨智能混音分析与寻优");
            bar.button_action(
                KEY_AUTOMIX_START_BTN,
                start_btn,
                WorkspaceAction::StartAutoMix,
            );

            bar.badge(
                ui_key!("daw_am_stage_badge"),
                BadgeDesc::label(format!("状态 · {}", automix_stage_label(stage))),
            );

            if let Some(snap) = snapshot {
                bar.badge(
                    ui_key!("daw_am_target_badge"),
                    BadgeDesc::label(format!(
                        "目标 {:.1} dB · 真峰值 ≤ {:.1} dB",
                        snap.target.target_integrated_lufs, snap.target.max_true_peak_dbtp
                    )),
                );
                bar.badge(
                    ui_key!("daw_am_iter_badge"),
                    BadgeDesc::label(format!(
                        "迭代 {}/{}",
                        snap.progress.completed_iterations, snap.progress.max_iterations
                    )),
                );
            }

            let prog_cmds = build_automix_progress_commands(snapshot, progress_w, 14.0, is_dark);
            bar.canvas_draw_list(
                KEY_AUTOMIX_PROGRESS_CANVAS,
                Some(Vec2::new(progress_w, 14.0)),
                prog_cmds,
            );
            bar.declare_semantic(KEY_AUTOMIX_PROGRESS_CANVAS, Role::Meter, "智能混音寻优进度");

            let next_slot = if ab_candidate {
                PreviewSlot::BaselineA
            } else {
                PreviewSlot::CandidateB
            };
            let ab_label = if ab_candidate {
                "A/B 对比 · 候选 B"
            } else {
                "A/B 对比 · 基线 A"
            };
            let ab_btn = ButtonDesc::toggle_button(ab_label, ab_candidate)
                .compact()
                .with_accessible_name("切换智能混音基线 A 与候选 B 试听");
            bar.button_action(
                KEY_AUTOMIX_AB_BTN,
                ab_btn,
                WorkspaceAction::SetAutoMixPreviewSlot {
                    slot: next_slot,
                    candidate_index: None,
                },
            );

            if let Some(best) = snapshot.and_then(|s| s.best_candidate.as_ref()) {
                let apply_btn = ButtonDesc::new(Rect::ZERO, "一键应用")
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name("一键应用最优智能混音方案");
                bar.button_action(
                    KEY_AUTOMIX_APPLY_BTN,
                    apply_btn,
                    WorkspaceAction::ApplyAutoMixCandidate {
                        candidate_index: Some(best.candidate_index),
                    },
                );
            }

            if snapshot.is_some() && stage != AutoMixStage::Idle {
                let rb_btn = ButtonDesc::new(Rect::ZERO, "一键回滚")
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("一键回滚智能混音变更");
                bar.button_action(
                    KEY_AUTOMIX_ROLLBACK_BTN,
                    rb_btn,
                    WorkspaceAction::RollbackAutoMix,
                );
            }
        });

        let findings: &[AutoMixMaskingFinding] = snapshot
            .map(|s| {
                if let Some(best) = &s.best_candidate
                    && !best.masking_findings.is_empty()
                {
                    return best.masking_findings.as_slice();
                }
                s.baseline_masking_findings.as_slice()
            })
            .unwrap_or_default();

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(8.0);
        root.container(ui_key!("daw_am_body_row"), body_desc, |body| {
            build_masking_list(project, findings, is_dark, body);
            build_candidates_list(project, snapshot, is_dark, body);
        });
    });
}
