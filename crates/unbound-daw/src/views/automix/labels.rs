use unbound_daw_core::automix::{
    AutoMixAdjustmentScope, AutoMixCandidateView, AutoMixSessionSnapshot, AutoMixStage,
    AutoMixTrackAdjustment, SpectralBandKind,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::ParamValue;
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

pub const fn automix_stage_label(stage: AutoMixStage) -> &'static str {
    match stage {
        AutoMixStage::Idle => "待启动",
        AutoMixStage::AnalyzingStems => "分析分轨中",
        AutoMixStage::Optimizing => "多轨寻优中",
        AutoMixStage::ReadyForReview => "待对比",
        AutoMixStage::PreviewingCandidate => "试听候选中",
        AutoMixStage::Applied => "已应用",
        AutoMixStage::RolledBack => "已回滚",
        AutoMixStage::Failed => "异常",
    }
}

pub const fn spectral_band_label(band: SpectralBandKind) -> &'static str {
    match band {
        SpectralBandKind::SubBass => "超低频",
        SpectralBandKind::Bass => "低频",
        SpectralBandKind::LowMid => "中低频",
        SpectralBandKind::HighMid => "中高频",
        SpectralBandKind::Presence => "临场感",
        SpectralBandKind::Brilliance => "高频空气感",
    }
}

pub const fn masking_advice_for_band(band: SpectralBandKind) -> &'static str {
    match band {
        SpectralBandKind::SubBass => "建议高通避让并收敛次要轨超低频",
        SpectralBandKind::Bass => "建议错开低频主能区或衰减次要轨增益",
        SpectralBandKind::LowMid => "建议微调声像分离并适度削减浑浊频段",
        SpectralBandKind::HighMid => "建议为领奏轨让出中高频清晰度",
        SpectralBandKind::Presence => "建议收敛伴奏轨临场频段突出主线条",
        SpectralBandKind::Brilliance => "建议柔化高频重叠避免齿音堆积",
    }
}

pub const fn adjustment_scope_label(scope: AutoMixAdjustmentScope) -> &'static str {
    match scope {
        AutoMixAdjustmentScope::TrackGain => "轨增益",
        AutoMixAdjustmentScope::TrackPan => "声像",
        AutoMixAdjustmentScope::TrackEqParam => "轨均衡",
        AutoMixAdjustmentScope::TrackSendGain => "发送量",
        AutoMixAdjustmentScope::BusGain => "总线增益",
        AutoMixAdjustmentScope::BusFxParam => "总线效果",
        AutoMixAdjustmentScope::MasterFxParam => "母带处理",
    }
}

pub fn format_automix_param_value(val: &ParamValue) -> String {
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

pub fn resolve_track_label(project: &Project, track_id: TrackId) -> String {
    project
        .tracks
        .get(&track_id)
        .map(|t| t.name.as_str().to_string())
        .unwrap_or_else(|| format!("音轨 #{}", track_id.get()))
}

pub fn compute_automix_confidence_pct(candidate: &AutoMixCandidateView) -> f32 {
    if !candidate.confidence.is_finite() {
        return 0.0;
    }
    (candidate.confidence * 100.0).clamp(0.0, 100.0) as f32
}

pub fn format_adjustment_chip(project: &Project, adj: &AutoMixTrackAdjustment) -> String {
    let target = adj
        .track_id
        .map(|tid| resolve_track_label(project, tid))
        .unwrap_or_else(|| "主总线".to_string());
    format!(
        "{} · {}: {} → {}",
        target,
        adjustment_scope_label(adj.scope),
        format_automix_param_value(&adj.before),
        format_automix_param_value(&adj.after),
    )
}

pub fn build_automix_progress_commands(
    snapshot: Option<&AutoMixSessionSnapshot>,
    width: f32,
    height: f32,
    is_dark: bool,
) -> Vec<Draw2dCommand> {
    let w = width.clamp(120.0, 220.0);
    let h = height.max(12.0);
    let mut cmds = Vec::with_capacity(4);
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
            let r = if snap.progress.max_iterations > 0 {
                (snap.progress.completed_iterations as f32 / snap.progress.max_iterations as f32)
                    .clamp(0.0, 1.0)
            } else if matches!(
                snap.stage,
                AutoMixStage::ReadyForReview
                    | AutoMixStage::PreviewingCandidate
                    | AutoMixStage::Applied
            ) {
                1.0
            } else {
                0.0
            };
            let fill = match snap.stage {
                AutoMixStage::Failed => Draw2dColor::Token(Token::ERROR),
                AutoMixStage::ReadyForReview
                | AutoMixStage::PreviewingCandidate
                | AutoMixStage::Applied => {
                    if is_dark {
                        Draw2dColor::Rgba([56, 189, 248, 255])
                    } else {
                        Draw2dColor::Rgba([2, 132, 199, 255])
                    }
                }
                AutoMixStage::AnalyzingStems | AutoMixStage::Optimizing => {
                    if is_dark {
                        Draw2dColor::Rgba([251, 191, 36, 255])
                    } else {
                        Draw2dColor::Rgba([217, 119, 6, 255])
                    }
                }
                AutoMixStage::Idle | AutoMixStage::RolledBack => {
                    Draw2dColor::Token(Token::OUTLINE_STRONG)
                }
            };
            (r, fill)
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
