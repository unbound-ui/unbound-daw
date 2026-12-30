use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;

pub const ADAPTIVE_GRAPH_UI_MAX_PRIMITIVES: usize = 1350;
pub const ADAPTIVE_GRAPH_CANVAS_MAX_PRIMITIVES: usize = 620;
pub const ADAPTIVE_TRANSITION_PREVIEW_MAX_PRIMITIVES: usize = 640;
pub const MAX_VISIBLE_VERTICAL_LAYERS: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentNodeVm {
    pub segment_id: u32,
    pub name_zh: String,
    pub bpm_label: String,
    pub pos_norm: [f32; 2],
    pub is_active: bool,
    pub is_pending_dest: bool,
    pub is_selected: bool,
    pub has_diagnostic_warning: bool,
    pub play_progress_norm: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionEdgeVm {
    pub rule_id: u32,
    pub from_segment_id: u32,
    pub to_segment_id: u32,
    pub sync_label_zh: String,
    pub has_bridge_segment: bool,
    pub is_active_transition: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerticalLayerMeterVm {
    pub layer_id: u32,
    pub name_zh: String,
    pub rms_norm: f32,
    pub effective_gain_db: f32,
    pub muted: bool,
    pub soloed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveMusicGraphUiState {
    pub theme_id: DawThemeId,
    pub nodes: Vec<SegmentNodeVm>,
    pub edges: Vec<TransitionEdgeVm>,
    pub layers: Vec<VerticalLayerMeterVm>,
    pub preview_entry_cue_norm: f32,
    pub preview_exit_cue_norm: f32,
    pub preview_playhead_norm: f32,
    pub preview_crossfade_norm: Option<f32>,
    pub selected_segment_id: Option<u32>,
    pub selected_rule_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdaptiveMusicGraphAction {
    SelectSegment(u32),
    SelectTransitionRule(u32),
    TriggerAuditionSegment(u32),
    DragCueMarker { is_exit_cue: bool, norm_pos: f32 },
    ToggleVerticalLayerMute(u32),
    ToggleVerticalLayerSolo(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveMusicGraphRenderStats {
    pub chrome_primitives: usize,
    pub graph_primitives: usize,
    pub preview_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveMusicGraphLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub graph_panel_rect: Rect,
    pub graph_plot_rect: Rect,
    pub preview_panel_rect: Rect,
    pub timeline_rect: Rect,
    pub meters_rect: Rect,
    pub node_size: Vec2,
}

impl AdaptiveMusicGraphLayout {
    #[must_use]
    pub fn compute(viewport: Vec2) -> Self {
        let width = if viewport.x.is_finite() {
            viewport.x.max(640.0)
        } else {
            1280.0
        };
        let height = if viewport.y.is_finite() {
            viewport.y.max(480.0)
        } else {
            800.0
        };

        let pad = 12.0;
        let gap = 10.0;
        let header_h = 44.0;
        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_rect = Rect::new(pad, pad, width - pad * 2.0, header_h);

        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = (height - body_y - pad).max(360.0);
        let graph_h = (body_h * 0.50).floor().max(210.0);
        let preview_h = (body_h - graph_h - gap).max(180.0);

        let graph_panel_rect = Rect::new(pad, body_y, width - pad * 2.0, graph_h);
        let graph_plot_rect = Rect::new(
            graph_panel_rect.origin.x + 10.0,
            graph_panel_rect.origin.y + 32.0,
            (graph_panel_rect.size.x - 20.0).max(200.0),
            (graph_panel_rect.size.y - 42.0).max(120.0),
        );

        let preview_y = graph_panel_rect.origin.y + graph_panel_rect.size.y + gap;
        let preview_panel_rect = Rect::new(pad, preview_y, width - pad * 2.0, preview_h);
        let inner_x = preview_panel_rect.origin.x + 12.0;
        let inner_w = (preview_panel_rect.size.x - 24.0).max(240.0);
        let inner_y = preview_panel_rect.origin.y + 32.0;
        let inner_h = (preview_panel_rect.size.y - 42.0).max(140.0);

        let timeline_h = (inner_h * 0.44).floor().max(84.0);
        let meters_y = inner_y + timeline_h + 10.0;
        let meters_h = (inner_y + inner_h - meters_y).max(76.0);

        let timeline_rect = Rect::new(inner_x, inner_y, inner_w, timeline_h);
        let meters_rect = Rect::new(inner_x, meters_y, inner_w, meters_h);

        let node_w = if width >= 1180.0 { 168.0 } else { 148.0 };
        let node_h = if height >= 760.0 { 74.0 } else { 66.0 };

        Self {
            root_rect,
            header_rect,
            graph_panel_rect,
            graph_plot_rect,
            preview_panel_rect,
            timeline_rect,
            meters_rect,
            node_size: Vec2::new(node_w, node_h),
        }
    }

    #[must_use]
    pub fn node_rect(&self, pos_norm: [f32; 2]) -> Rect {
        let nx = if pos_norm[0].is_finite() {
            pos_norm[0].clamp(0.0, 1.0)
        } else {
            0.5
        };
        let ny = if pos_norm[1].is_finite() {
            pos_norm[1].clamp(0.0, 1.0)
        } else {
            0.5
        };
        let margin_x = 16.0;
        let margin_y = 14.0;
        let avail_w = (self.graph_plot_rect.size.x - self.node_size.x - margin_x * 2.0).max(0.0);
        let avail_h = (self.graph_plot_rect.size.y - self.node_size.y - margin_y * 2.0).max(0.0);
        let x = self.graph_plot_rect.origin.x + margin_x + nx * avail_w;
        let y = self.graph_plot_rect.origin.y + margin_y + ny * avail_h;
        Rect::new(x, y, self.node_size.x, self.node_size.y)
    }

    #[must_use]
    pub fn timeline_track_rect(&self) -> Rect {
        let label_w = if self.timeline_rect.size.x >= 1080.0 {
            86.0
        } else {
            76.0
        };
        Rect::new(
            self.timeline_rect.origin.x + label_w,
            self.timeline_rect.origin.y + 18.0,
            (self.timeline_rect.size.x - label_w - 8.0).max(120.0),
            (self.timeline_rect.size.y - 24.0).max(52.0),
        )
    }

    #[must_use]
    pub fn layer_row_rect(&self, visible_idx: usize) -> Rect {
        let cols = 2usize;
        let rows = 4usize;
        let col = visible_idx / rows;
        let row = visible_idx % rows;
        let gap_x = 14.0;
        let gap_y = 5.0;
        let top_offset = 22.0;
        let col_w = (self.meters_rect.size.x - gap_x * (cols as f32 - 1.0)) / cols as f32;
        let avail_h = (self.meters_rect.size.y - top_offset).max(48.0);
        let row_h = ((avail_h - gap_y * (rows as f32 - 1.0)) / rows as f32).max(16.0);
        let x = self.meters_rect.origin.x + col as f32 * (col_w + gap_x);
        let y = self.meters_rect.origin.y + top_offset + row as f32 * (row_h + gap_y);
        Rect::new(x, y, col_w, row_h)
    }

    #[must_use]
    pub fn layer_mute_rect(&self, row_rect: Rect) -> Rect {
        let btn_size = (row_rect.size.y - 4.0).clamp(14.0, 20.0);
        Rect::new(
            row_rect.origin.x + row_rect.size.x - 62.0 - btn_size * 2.0 - 4.0,
            row_rect.origin.y + (row_rect.size.y - btn_size) * 0.5,
            btn_size,
            btn_size,
        )
    }

    #[must_use]
    pub fn layer_solo_rect(&self, row_rect: Rect) -> Rect {
        let btn_size = (row_rect.size.y - 4.0).clamp(14.0, 20.0);
        Rect::new(
            row_rect.origin.x + row_rect.size.x - 62.0 - btn_size,
            row_rect.origin.y + (row_rect.size.y - btn_size) * 0.5,
            btn_size,
            btn_size,
        )
    }
}

impl AdaptiveMusicGraphUiState {
    #[must_use]
    pub fn demo_showcase(theme_id: DawThemeId) -> Self {
        let nodes = vec![
            SegmentNodeVm {
                segment_id: 1,
                name_zh: "序幕探索".to_string(),
                bpm_label: "96 BPM · 4/4".to_string(),
                pos_norm: [0.02, 0.16],
                is_active: false,
                is_pending_dest: false,
                is_selected: false,
                has_diagnostic_warning: false,
                play_progress_norm: 0.0,
            },
            SegmentNodeVm {
                segment_id: 2,
                name_zh: "潜行警戒".to_string(),
                bpm_label: "108 BPM · 4/4".to_string(),
                pos_norm: [0.34, 0.04],
                is_active: false,
                is_pending_dest: false,
                is_selected: false,
                has_diagnostic_warning: false,
                play_progress_norm: 0.0,
            },
            SegmentNodeVm {
                segment_id: 3,
                name_zh: "正面交锋".to_string(),
                bpm_label: "132 BPM · 4/4".to_string(),
                pos_norm: [0.36, 0.72],
                is_active: true,
                is_pending_dest: false,
                is_selected: true,
                has_diagnostic_warning: false,
                play_progress_norm: 0.64,
            },
            SegmentNodeVm {
                segment_id: 4,
                name_zh: "首领决战".to_string(),
                bpm_label: "148 BPM · 7/8".to_string(),
                pos_norm: [0.70, 0.14],
                is_active: false,
                is_pending_dest: true,
                is_selected: false,
                has_diagnostic_warning: false,
                play_progress_norm: 0.0,
            },
            SegmentNodeVm {
                segment_id: 5,
                name_zh: "凯旋终章".to_string(),
                bpm_label: "100 BPM · 3/4".to_string(),
                pos_norm: [0.96, 0.42],
                is_active: false,
                is_pending_dest: false,
                is_selected: false,
                has_diagnostic_warning: false,
                play_progress_norm: 0.0,
            },
            SegmentNodeVm {
                segment_id: 6,
                name_zh: "秘境彩蛋".to_string(),
                bpm_label: "84 BPM · 6/8".to_string(),
                pos_norm: [0.74, 0.88],
                is_active: false,
                is_pending_dest: false,
                is_selected: false,
                has_diagnostic_warning: true,
                play_progress_norm: 0.0,
            },
        ];

        let edges = vec![
            TransitionEdgeVm {
                rule_id: 101,
                from_segment_id: 1,
                to_segment_id: 2,
                sync_label_zh: "下一小节".to_string(),
                has_bridge_segment: false,
                is_active_transition: false,
            },
            TransitionEdgeVm {
                rule_id: 102,
                from_segment_id: 1,
                to_segment_id: 3,
                sync_label_zh: "下一拍".to_string(),
                has_bridge_segment: true,
                is_active_transition: false,
            },
            TransitionEdgeVm {
                rule_id: 103,
                from_segment_id: 2,
                to_segment_id: 3,
                sync_label_zh: "立即切换".to_string(),
                has_bridge_segment: false,
                is_active_transition: false,
            },
            TransitionEdgeVm {
                rule_id: 104,
                from_segment_id: 2,
                to_segment_id: 1,
                sync_label_zh: "退出标记".to_string(),
                has_bridge_segment: false,
                is_active_transition: false,
            },
            TransitionEdgeVm {
                rule_id: 105,
                from_segment_id: 3,
                to_segment_id: 4,
                sync_label_zh: "退出标记".to_string(),
                has_bridge_segment: true,
                is_active_transition: true,
            },
            TransitionEdgeVm {
                rule_id: 106,
                from_segment_id: 4,
                to_segment_id: 5,
                sync_label_zh: "下一小节".to_string(),
                has_bridge_segment: true,
                is_active_transition: false,
            },
            TransitionEdgeVm {
                rule_id: 107,
                from_segment_id: 3,
                to_segment_id: 5,
                sync_label_zh: "自定义标记".to_string(),
                has_bridge_segment: false,
                is_active_transition: false,
            },
            TransitionEdgeVm {
                rule_id: 108,
                from_segment_id: 5,
                to_segment_id: 1,
                sync_label_zh: "退出标记".to_string(),
                has_bridge_segment: false,
                is_active_transition: false,
            },
        ];

        let layers = vec![
            VerticalLayerMeterVm {
                layer_id: 1,
                name_zh: "底层律动打击".to_string(),
                rms_norm: 0.84,
                effective_gain_db: 0.0,
                muted: false,
                soloed: false,
            },
            VerticalLayerMeterVm {
                layer_id: 2,
                name_zh: "低音脉冲合成".to_string(),
                rms_norm: 0.72,
                effective_gain_db: -1.8,
                muted: false,
                soloed: false,
            },
            VerticalLayerMeterVm {
                layer_id: 3,
                name_zh: "弦乐群奏铺底".to_string(),
                rms_norm: 0.66,
                effective_gain_db: -2.5,
                muted: false,
                soloed: true,
            },
            VerticalLayerMeterVm {
                layer_id: 4,
                name_zh: "铜管重音推进".to_string(),
                rms_norm: 0.91,
                effective_gain_db: 1.5,
                muted: false,
                soloed: false,
            },
            VerticalLayerMeterVm {
                layer_id: 5,
                name_zh: "木管主旋律线".to_string(),
                rms_norm: 0.48,
                effective_gain_db: -4.2,
                muted: false,
                soloed: false,
            },
            VerticalLayerMeterVm {
                layer_id: 6,
                name_zh: "氛围粒子纹理".to_string(),
                rms_norm: 0.36,
                effective_gain_db: -6.8,
                muted: false,
                soloed: false,
            },
            VerticalLayerMeterVm {
                layer_id: 7,
                name_zh: "史诗合唱声部".to_string(),
                rms_norm: 0.14,
                effective_gain_db: -12.0,
                muted: true,
                soloed: false,
            },
            VerticalLayerMeterVm {
                layer_id: 8,
                name_zh: "高频金属加花".to_string(),
                rms_norm: 0.58,
                effective_gain_db: -3.1,
                muted: false,
                soloed: false,
            },
        ];

        Self {
            theme_id,
            nodes,
            edges,
            layers,
            preview_entry_cue_norm: 0.16,
            preview_exit_cue_norm: 0.68,
            preview_playhead_norm: 0.62,
            preview_crossfade_norm: Some(0.58),
            selected_segment_id: Some(3),
            selected_rule_id: Some(105),
        }
    }

    #[must_use]
    pub fn warning_count(&self) -> usize {
        self.nodes
            .iter()
            .filter(|n| n.has_diagnostic_warning)
            .count()
    }
}

pub fn apply_graph_action(
    state: &mut AdaptiveMusicGraphUiState,
    action: &AdaptiveMusicGraphAction,
) {
    match action {
        AdaptiveMusicGraphAction::SelectSegment(seg_id) => {
            state.selected_segment_id = Some(*seg_id);
            for node in &mut state.nodes {
                node.is_selected = node.segment_id == *seg_id;
            }
        }
        AdaptiveMusicGraphAction::SelectTransitionRule(rule_id) => {
            state.selected_rule_id = Some(*rule_id);
        }
        AdaptiveMusicGraphAction::TriggerAuditionSegment(seg_id) => {
            state.selected_segment_id = Some(*seg_id);
            for node in &mut state.nodes {
                node.is_active = node.segment_id == *seg_id;
                node.is_selected = node.segment_id == *seg_id;
                if node.is_active {
                    node.play_progress_norm = 0.0;
                }
            }
        }
        AdaptiveMusicGraphAction::DragCueMarker {
            is_exit_cue,
            norm_pos,
        } => {
            let safe = if norm_pos.is_finite() {
                norm_pos.clamp(0.05, 0.95)
            } else {
                0.5
            };
            if *is_exit_cue {
                let min_exit = (state.preview_entry_cue_norm + 0.08).min(0.95);
                state.preview_exit_cue_norm = safe.max(min_exit);
            } else {
                let max_entry = (state.preview_exit_cue_norm - 0.08).max(0.05);
                state.preview_entry_cue_norm = safe.min(max_entry);
            }
        }
        AdaptiveMusicGraphAction::ToggleVerticalLayerMute(layer_id) => {
            if let Some(layer) = state.layers.iter_mut().find(|l| l.layer_id == *layer_id) {
                layer.muted = !layer.muted;
            }
        }
        AdaptiveMusicGraphAction::ToggleVerticalLayerSolo(layer_id) => {
            if let Some(layer) = state.layers.iter_mut().find(|l| l.layer_id == *layer_id) {
                layer.soloed = !layer.soloed;
            }
        }
    }
}
