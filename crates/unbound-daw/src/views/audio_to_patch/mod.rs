pub mod spectrum;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ScrollViewConfig, TextStyle,
    ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::acoustic::GateVerdictStatus;
use unbound_daw_core::audio_to_patch::{
    AudioToPatchCandidateView, AudioToPatchPreviewMode, AudioToPatchSessionSnapshot,
    AudioToPatchStage, ReferenceAudioMeta,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::patch::ParamValue;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::layout::HiDpiLayoutMetrics;
use crate::views::viewmodel::WorkspaceAction;

pub use spectrum::{
    SOUND_MATCH_SPECTRUM_HEIGHT_PX, SoundMatchSubScores, build_sound_match_spectrum_commands,
    resolve_candidate_sub_scores, resolve_spectrum_band_pairs, spectrum_candidate_color,
    spectrum_reference_color,
};

pub const KEY_SOUND_MATCH_ROOT: u64 = 0xD2E0_0001;
pub const KEY_SOUND_MATCH_IMPORT_BTN: u64 = 0xD2E0_0002;
pub const KEY_SOUND_MATCH_RUN_BTN: u64 = 0xD2E0_0003;
pub const KEY_SOUND_MATCH_PROGRESS_CANVAS: u64 = 0xD2E0_0004;
pub const KEY_SOUND_MATCH_AB_BTN: u64 = 0xD2E0_0005;
pub const KEY_SOUND_MATCH_APPLY_BTN: u64 = 0xD2E0_0006;
pub const KEY_SOUND_MATCH_ROLLBACK_BTN: u64 = 0xD2E0_0007;
pub const KEY_SOUND_MATCH_SCROLL: u64 = 0xD2E0_0008;
pub const KEY_SOUND_MATCH_SPECTRUM_CANVAS: u64 = 0xD2E0_0009;

pub const fn audio_to_patch_stage_label(stage: AudioToPatchStage) -> &'static str {
    match stage {
        AudioToPatchStage::Idle => "待导入参考音",
        AudioToPatchStage::AnalyzingReference => "分析参考音中",
        AudioToPatchStage::Optimizing => "寻优匹配中",
        AudioToPatchStage::ReadyForReview => "寻优完成",
        AudioToPatchStage::PreviewingCandidate => "试听候选中",
        AudioToPatchStage::Applied => "已应用音色",
        AudioToPatchStage::RolledBack => "已回滚原音色",
        AudioToPatchStage::Failed => "匹配失败",
    }
}

pub const fn audio_to_patch_preview_label(mode: AudioToPatchPreviewMode) -> &'static str {
    match mode {
        AudioToPatchPreviewMode::OriginalPatch => "原音色 A",
        AudioToPatchPreviewMode::CandidatePatch => "候选音色 B",
        AudioToPatchPreviewMode::ReferenceAudio => "参考音频",
    }
}

pub fn format_reference_summary(meta: &ReferenceAudioMeta) -> String {
    let ch = if meta.original_channels == 1 {
        "单声道"
    } else {
        "立体声"
    };
    format!(
        "{} · {:.1}s · {} Hz · {}",
        meta.file_name, meta.duration_secs, meta.original_sample_rate_hz, ch
    )
}

pub fn compute_match_score_pct(candidate: &AudioToPatchCandidateView) -> f32 {
    if !candidate.confidence.is_finite() {
        return 0.0;
    }
    (candidate.confidence * 100.0).clamp(0.0, 100.0) as f32
}

pub fn format_param_value_display(val: &ParamValue) -> String {
    match val {
        ParamValue::Float(v) => format!("{:.2}", v.get()),
        ParamValue::Int(v) => v.to_string(),
        ParamValue::Bool(v) => {
            if *v {
                "开".to_string()
            } else {
                "关".to_string()
            }
        }
        ParamValue::Enum(s) => s.as_str().to_string(),
    }
}

pub fn sound_match_param_label(param_key: &str) -> &str {
    match param_key {
        "cutoff_hz" | "cutoff" => "截止频率",
        "resonance" | "q" => "滤波器共振",
        "attack_ms" => "起音时间",
        "decay_ms" => "衰减时间",
        "sustain" => "持续电平",
        "release_ms" => "释音时间",
        "gain_db" => "增益",
        "mix" => "干湿比",
        other => other,
    }
}

pub fn build_sound_match_progress_commands(
    snapshot: Option<&AudioToPatchSessionSnapshot>,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    build_sound_match_progress_commands_with_theme(snapshot, width, height, true)
}

pub fn build_sound_match_progress_commands_with_theme(
    snapshot: Option<&AudioToPatchSessionSnapshot>,
    width: f32,
    height: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width.clamp(120.0, 240.0);
    let h = height.max(12.0);
    let mut cmds = Vec::with_capacity(6);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: if is_dark {
            Draw2dColor::Token(Token::SURFACE_SUNKEN)
        } else {
            Draw2dColor::Rgba([234, 240, 247, 255])
        },
        stroke: if is_dark {
            Draw2dColor::Token(Token::OUTLINE)
        } else {
            Draw2dColor::Rgba([148, 163, 184, 255])
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let (ratio, fill_draw) = match snapshot {
        Some(snap) => {
            let progress_ratio = if snap.progress.max_iterations > 0 {
                (snap.progress.completed_iterations as f32 / snap.progress.max_iterations as f32)
                    .clamp(0.0, 1.0)
            } else if matches!(
                snap.stage,
                AudioToPatchStage::ReadyForReview
                    | AudioToPatchStage::PreviewingCandidate
                    | AudioToPatchStage::Applied
            ) {
                1.0
            } else {
                0.0
            };
            let fill = match snap.stage {
                AudioToPatchStage::Failed => Draw2dColor::Token(Token::ERROR),
                AudioToPatchStage::ReadyForReview
                | AudioToPatchStage::PreviewingCandidate
                | AudioToPatchStage::Applied => spectrum_candidate_color(is_dark),
                AudioToPatchStage::AnalyzingReference | AudioToPatchStage::Optimizing => {
                    spectrum_reference_color(is_dark)
                }
                AudioToPatchStage::Idle | AudioToPatchStage::RolledBack => {
                    Draw2dColor::Token(Token::OUTLINE_STRONG)
                }
            };
            (progress_ratio, fill)
        }
        None => (0.0, Draw2dColor::Token(Token::OUTLINE_STRONG)),
    };

    if ratio > 0.01 {
        let fill_w = ((w - 4.0) * ratio).max(6.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(2.0, 2.0, fill_w, (h - 4.0).max(4.0)),
            radii: [3.0; 4],
            fill: fill_draw,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.94,
        });
    }

    cmds
}

pub fn build_audio_to_patch_panel(
    track_id: Option<TrackId>,
    track_name: &str,
    snapshot: Option<&AudioToPatchSessionSnapshot>,
    view: &mut ViewBuilder<'_>,
) {
    build_audio_to_patch_panel_with_theme(track_id, track_name, snapshot, 960.0, true, view);
}

pub fn build_audio_to_patch_panel_with_theme(
    track_id: Option<TrackId>,
    track_name: &str,
    snapshot: Option<&AudioToPatchSessionSnapshot>,
    available_width_px: f32,
    is_dark: bool,
    view: &mut ViewBuilder<'_>,
) {
    let hidpi = HiDpiLayoutMetrics::for_scale(1.0);
    let progress_w = hidpi.effective_progress_width(available_width_px);
    let spectrum_w = (available_width_px - 32.0).clamp(260.0, 440.0);

    let root_desc = RawNodeDesc::container()
        .width(Dim::percent(100.0))
        .height(Dim::percent(100.0))
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 12.0))
        .gap(6.0);
    view.container(KEY_SOUND_MATCH_ROOT, root_desc, |root| {
        let stage = snapshot.map(|s| s.stage).unwrap_or(AudioToPatchStage::Idle);
        let is_running = matches!(
            stage,
            AudioToPatchStage::AnalyzingReference | AudioToPatchStage::Optimizing
        );

        let top_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        root.container(ui_key!("daw_sm_top_bar"), top_desc, |bar| {
            let import_btn = ButtonDesc::new(Rect::ZERO, "导入参考音")
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name("导入参考音频文件");
            bar.button_action(
                KEY_SOUND_MATCH_IMPORT_BTN,
                import_btn,
                WorkspaceAction::ImportReferenceAudio,
            );

            bar.badge(
                ui_key!("daw_sm_track_badge"),
                BadgeDesc::label(format!("目标音轨 · {track_name}")),
            );
            bar.badge(
                ui_key!("daw_sm_stage_badge"),
                BadgeDesc::label(audio_to_patch_stage_label(stage)),
            );

            if is_running {
                let stop_btn = ButtonDesc::new(Rect::ZERO, "停止匹配")
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name("停止音色寻优匹配");
                bar.button_action(
                    KEY_SOUND_MATCH_RUN_BTN,
                    stop_btn,
                    WorkspaceAction::StopAudioToPatch,
                );
            } else if let Some(tid) = track_id {
                let run_btn = ButtonDesc::new(Rect::ZERO, "开始匹配")
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name("开始自动音色匹配");
                bar.button_action(
                    KEY_SOUND_MATCH_RUN_BTN,
                    run_btn,
                    WorkspaceAction::StartAudioToPatch { track_id: tid },
                );
            }
        });

        let prog_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("daw_sm_prog_row"), prog_desc, |row| {
            let bar_cmds =
                build_sound_match_progress_commands_with_theme(snapshot, progress_w, 14.0, is_dark);
            row.canvas_draw_list(
                KEY_SOUND_MATCH_PROGRESS_CANVAS,
                Some(Vec2::new(progress_w, 14.0)),
                bar_cmds,
            );
            row.declare_semantic(
                KEY_SOUND_MATCH_PROGRESS_CANVAS,
                Role::Meter,
                "音色匹配寻优进度",
            );

            if let Some(snap) = snapshot {
                let iter_text = format!(
                    "迭代 {}/{}",
                    snap.progress.completed_iterations, snap.progress.max_iterations
                );
                row.badge(ui_key!("daw_sm_iter_badge"), BadgeDesc::label(iter_text));

                if let Some(best) = snap.progress.best_distance {
                    row.badge(
                        ui_key!("daw_sm_res_badge"),
                        BadgeDesc::label(format!("残差 {best:.3}")),
                    );
                }

                if let Some(best_cand) = &snap.best_candidate {
                    let score = compute_match_score_pct(best_cand);
                    row.badge(
                        ui_key!("daw_sm_score_badge"),
                        BadgeDesc::label(format!("匹配度 {score:.0}%")),
                    );
                    if best_cand.gate_status == GateVerdictStatus::Pass {
                        row.badge(
                            ui_key!("daw_sm_gate_badge"),
                            BadgeDesc::label("声学检测通过"),
                        );
                    }
                }
            } else {
                row.text(
                    ui_key!("daw_sm_idle_hint"),
                    "导入参考音频后即可自动匹配最接近的合成器音色参数",
                    TextStyle::sized(12.0),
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
        root.scroll_view(KEY_SOUND_MATCH_SCROLL, scroll_cfg, |body| {
            let Some(snap) = snapshot else {
                return;
            };

            if let Some(best_cand) = &snap.best_candidate {
                let spec_cmds = build_sound_match_spectrum_commands(
                    best_cand,
                    spectrum_w,
                    SOUND_MATCH_SPECTRUM_HEIGHT_PX,
                    is_dark,
                );
                body.canvas_draw_list(
                    KEY_SOUND_MATCH_SPECTRUM_CANVAS,
                    Some(Vec2::new(spectrum_w, SOUND_MATCH_SPECTRUM_HEIGHT_PX)),
                    spec_cmds,
                );
                body.declare_semantic(
                    KEY_SOUND_MATCH_SPECTRUM_CANVAS,
                    Role::Canvas,
                    "参考音与候选音频谱及分项匹配对比",
                );
            }

            if let Some(ref_meta) = &snap.reference {
                body.badge(
                    ui_key!("daw_sm_ref_meta"),
                    BadgeDesc::label(format!("参考音 · {}", format_reference_summary(ref_meta))),
                );
            }

            if let Some(err) = &snap.error_message {
                body.badge(ui_key!("daw_sm_err_badge"), BadgeDesc::label(err.clone()));
            }

            let action_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(6.0);
            body.container(ui_key!("daw_sm_actions"), action_desc, |row| {
                let next_preview = match snap.preview_mode {
                    AudioToPatchPreviewMode::CandidatePatch => {
                        AudioToPatchPreviewMode::OriginalPatch
                    }
                    AudioToPatchPreviewMode::OriginalPatch
                    | AudioToPatchPreviewMode::ReferenceAudio => {
                        AudioToPatchPreviewMode::CandidatePatch
                    }
                };
                let ab_active = snap.preview_mode == AudioToPatchPreviewMode::CandidatePatch;
                let ab_btn = ButtonDesc::toggle_button(
                    format!(
                        "A/B 试听 · {}",
                        audio_to_patch_preview_label(snap.preview_mode)
                    ),
                    ab_active,
                )
                .compact()
                .with_accessible_name("切换原音色与候选音色试听");
                row.button_action(
                    KEY_SOUND_MATCH_AB_BTN,
                    ab_btn,
                    WorkspaceAction::SetAudioToPatchPreviewMode(next_preview),
                );

                if let Some(best_cand) = &snap.best_candidate {
                    let apply_btn = ButtonDesc::new(Rect::ZERO, "一键应用")
                        .with_variant(ButtonVariant::Primary)
                        .compact()
                        .with_accessible_name("应用当前最优候选音色");
                    row.button_action(
                        KEY_SOUND_MATCH_APPLY_BTN,
                        apply_btn,
                        WorkspaceAction::ApplyAudioToPatchCandidate {
                            candidate_index: best_cand.candidate_index,
                        },
                    );
                }

                if snap.applied_revision.is_some()
                    || stage == AudioToPatchStage::Applied
                    || stage == AudioToPatchStage::PreviewingCandidate
                {
                    let rb_btn = ButtonDesc::new(Rect::ZERO, "一键回滚")
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name("回滚到匹配前的原始音色");
                    row.button_action(
                        KEY_SOUND_MATCH_ROLLBACK_BTN,
                        rb_btn,
                        WorkspaceAction::RollbackAudioToPatch,
                    );
                }
            });

            if !snap.candidates.is_empty() {
                let cand_row_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(4.0);
                body.container(ui_key!("daw_sm_cands"), cand_row_desc, |crow| {
                    for (idx, cand) in snap.candidates.iter().take(4).enumerate() {
                        let seed = (idx as u64 + 1).wrapping_mul(0x3133);
                        let score = compute_match_score_pct(cand);
                        let label = format!("候选 #{} · {:.0}%", idx + 1, score);
                        let btn = ButtonDesc::new(Rect::ZERO, label)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format!("选择第 {} 个候选音色", idx + 1));
                        crow.button_action(
                            ui_key!("daw_sm_cand_btn") ^ seed,
                            btn,
                            WorkspaceAction::SelectAudioToPatchCandidate {
                                candidate_index: cand.candidate_index,
                            },
                        );
                    }
                });
            }

            if let Some(best_cand) = &snap.best_candidate
                && !best_cand.param_changes.is_empty()
            {
                let delta_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(6.0);
                body.container(ui_key!("daw_sm_deltas"), delta_desc, |drow| {
                    for (idx, delta) in best_cand.param_changes.iter().take(5).enumerate() {
                        let seed = (idx as u64 + 1).wrapping_mul(0x7071);
                        let text = format!(
                            "{}: {} → {}",
                            sound_match_param_label(&delta.param_key),
                            format_param_value_display(&delta.before),
                            format_param_value_display(&delta.after),
                        );
                        drow.badge(ui_key!("daw_sm_delta_b") ^ seed, BadgeDesc::label(text));
                    }
                });
            }
        });
    });
}
