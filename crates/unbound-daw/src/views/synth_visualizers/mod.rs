pub mod copy;
pub mod fm_topology_view;
pub mod granular_cloud_view;
pub mod wavetable_view;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppRuntime, Application, BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role,
    TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};

use crate::views::synth_visualizers::copy::{
    COPY_STATUS_FM_UPDATED, COPY_STATUS_GR_UPDATED, COPY_STATUS_READY, COPY_STATUS_WT_UPDATED,
    COPY_TAB_ALL, COPY_TAB_FM_TOPOLOGY, COPY_TAB_GRANULAR, COPY_TAB_WAVETABLE,
    COPY_WORKSPACE_SUBTITLE, COPY_WORKSPACE_TITLE,
};

pub use copy::{
    UI_COPY_CATALOG, granular_source_label, granular_window_label, warp_mode_label,
    wavetable_bank_label,
};
pub use fm_topology_view::{
    FM_TOPOLOGY_MAX_PRIMITIVES, FmOperatorLayoutBox, FmTopologyAction, FmTopologyViewProps,
    FmTopologyVisualizerState, KEY_FM_TOPOLOGY_CANVAS, KEY_FM_TOPOLOGY_PANEL,
    build_fm_topology_draw_commands, build_fm_topology_panel, compute_topology_layout,
};
pub use granular_cloud_view::{
    GRANULAR_CLOUD_MAX_PRIMITIVES, GRANULAR_WAVEFORM_POINTS, GRANULAR_WINDOW_PREVIEW_POINTS,
    GranularCloudAction, GranularCloudViewProps, GranularCloudVisualizerState, KEY_GRANULAR_CANVAS,
    KEY_GRANULAR_PANEL, build_granular_cloud_panel, build_granular_draw_commands,
};
pub use wavetable_view::{
    KEY_WAVETABLE_CANVAS, KEY_WAVETABLE_PANEL, WAVETABLE_2D_MAX_PRIMITIVES,
    WAVETABLE_3D_MAX_PRIMITIVES, WAVETABLE_PREVIEW_POINTS, WavetableCacheKey, WavetableDragAnchor,
    WavetableRenderMode, WavetableViewProps, WavetableVisualizerAction, WavetableVisualizerState,
    build_wavetable_draw_commands, build_wavetable_visualizer_panel,
};

const fn sv_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_SYNTH_VISUALIZERS_WORKSPACE: u64 = sv_key("daw_synth_visualizers_workspace");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SynthVisualizerTab {
    #[default]
    All,
    Wavetable,
    FmTopology,
    GranularCloud,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthVisualizersViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub wavetable_canvas_size: Vec2,
    pub fm_canvas_size: Vec2,
    pub granular_canvas_size: Vec2,
}

impl SynthVisualizersViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let w = if width.is_finite() {
            width.max(640.0)
        } else {
            1_280.0
        };
        let h = if height.is_finite() {
            height.max(420.0)
        } else {
            800.0
        };
        let scale = if scale_factor.is_finite() {
            scale_factor.clamp(1.0, 4.0)
        } else {
            1.0
        };
        let wt_w = (w * 0.50 - 32.0).max(260.0);
        let wt_h = (h * 0.36).clamp(150.0, 280.0);
        let fm_w = (w * 0.50 - 32.0).max(260.0);
        let fm_h = wt_h;
        let gr_w = (w - 40.0).max(320.0);
        let gr_h = (h * 0.24).clamp(120.0, 200.0);
        Self {
            viewport_width: w,
            viewport_height: h,
            scale_factor: scale,
            wavetable_canvas_size: Vec2::new(wt_w, wt_h),
            fm_canvas_size: Vec2::new(fm_w, fm_h),
            granular_canvas_size: Vec2::new(gr_w, gr_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SynthVisualizersAction {
    Wavetable(WavetableVisualizerAction),
    Fm(FmTopologyAction),
    Granular(GranularCloudAction),
    SelectTab(SynthVisualizerTab),
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone)]
pub struct SynthVisualizersWorkspaceState {
    pub active_tab: SynthVisualizerTab,
    pub wavetable: WavetableVisualizerState,
    pub fm: FmTopologyVisualizerState,
    pub granular: GranularCloudVisualizerState,
    pub theme: ThemeKind,
    pub status_message: String,
    pub revision: u64,
}

impl Default for SynthVisualizersWorkspaceState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl SynthVisualizersWorkspaceState {
    pub fn new(theme: ThemeKind) -> Self {
        Self {
            active_tab: SynthVisualizerTab::All,
            wavetable: WavetableVisualizerState::default(),
            fm: FmTopologyVisualizerState::default(),
            granular: GranularCloudVisualizerState::default(),
            theme,
            status_message: COPY_STATUS_READY.to_string(),
            revision: 0,
        }
    }

    pub fn apply_action(&mut self, action: SynthVisualizersAction) -> bool {
        match action {
            SynthVisualizersAction::Wavetable(wt_action) => {
                let changed = self.wavetable.apply_action(wt_action);
                if changed {
                    self.status_message = COPY_STATUS_WT_UPDATED.to_string();
                    self.revision = self.revision.saturating_add(1);
                }
                changed
            }
            SynthVisualizersAction::Fm(fm_action) => {
                let changed = self.fm.apply_action(fm_action);
                if changed {
                    self.status_message = COPY_STATUS_FM_UPDATED.to_string();
                    self.revision = self.revision.saturating_add(1);
                }
                changed
            }
            SynthVisualizersAction::Granular(gr_action) => {
                let changed = self.granular.apply_action(gr_action);
                if changed {
                    self.status_message = COPY_STATUS_GR_UPDATED.to_string();
                    self.revision = self.revision.saturating_add(1);
                }
                changed
            }
            SynthVisualizersAction::SelectTab(tab) => {
                if self.active_tab == tab {
                    return false;
                }
                self.active_tab = tab;
                self.revision = self.revision.saturating_add(1);
                true
            }
            SynthVisualizersAction::SetTheme(theme) => {
                if self.theme == theme {
                    return false;
                }
                self.theme = theme;
                self.revision = self.revision.saturating_add(1);
                true
            }
        }
    }
}

pub fn apply_synth_visualizers_action<A: Application>(
    state: &mut SynthVisualizersWorkspaceState,
    runtime: &mut AppRuntime<A>,
    action: SynthVisualizersAction,
) -> bool {
    let changed = state.apply_action(action);
    if changed {
        runtime.invalidate();
    }
    changed
}

pub fn build_synth_visualizers_workspace(
    state: &SynthVisualizersWorkspaceState,
    metrics: SynthVisualizersViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_SYNTH_VISUALIZERS_WORKSPACE, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("daw_synth_viz_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_synth_viz_title"),
                COPY_WORKSPACE_TITLE,
                TextStyle::sized(15.0),
            );
            row.badge(
                ui_key!("daw_synth_viz_status"),
                BadgeDesc::label(state.status_message.clone()),
            );

            let tabs = [
                (SynthVisualizerTab::All, COPY_TAB_ALL, 1_u64),
                (SynthVisualizerTab::Wavetable, COPY_TAB_WAVETABLE, 2_u64),
                (SynthVisualizerTab::FmTopology, COPY_TAB_FM_TOPOLOGY, 3_u64),
                (SynthVisualizerTab::GranularCloud, COPY_TAB_GRANULAR, 4_u64),
            ];
            for (tab, label, salt) in tabs {
                let active = state.active_tab == tab;
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("切换视图至{label}"));
                row.button_action(
                    ui_key!("daw_synth_viz_tab_btn") ^ salt,
                    btn,
                    SynthVisualizersAction::SelectTab(tab),
                );
            }
        });

        root.text(
            ui_key!("daw_synth_viz_subtitle"),
            COPY_WORKSPACE_SUBTITLE,
            TextStyle::sized(11.0),
        );

        match state.active_tab {
            SynthVisualizerTab::All => {
                let upper_desc = RawNodeDesc::container()
                    .row()
                    .width(Dim::percent(100.0))
                    .gap(8.0);
                root.container(ui_key!("daw_synth_viz_upper_row"), upper_desc, |row| {
                    build_wavetable_visualizer_panel(
                        &state.wavetable,
                        WavetableViewProps {
                            theme: state.theme,
                            canvas_size: metrics.wavetable_canvas_size,
                            scale_factor: metrics.scale_factor,
                        },
                        row,
                    );
                    build_fm_topology_panel(
                        &state.fm,
                        FmTopologyViewProps {
                            theme: state.theme,
                            canvas_size: metrics.fm_canvas_size,
                            scale_factor: metrics.scale_factor,
                        },
                        row,
                    );
                });
                build_granular_cloud_panel(
                    &state.granular,
                    GranularCloudViewProps {
                        theme: state.theme,
                        canvas_size: metrics.granular_canvas_size,
                        scale_factor: metrics.scale_factor,
                    },
                    root,
                );
            }
            SynthVisualizerTab::Wavetable => {
                build_wavetable_visualizer_panel(
                    &state.wavetable,
                    WavetableViewProps {
                        theme: state.theme,
                        canvas_size: Vec2::new(
                            (metrics.viewport_width - 40.0).max(320.0),
                            (metrics.viewport_height * 0.56).clamp(220.0, 420.0),
                        ),
                        scale_factor: metrics.scale_factor,
                    },
                    root,
                );
            }
            SynthVisualizerTab::FmTopology => {
                build_fm_topology_panel(
                    &state.fm,
                    FmTopologyViewProps {
                        theme: state.theme,
                        canvas_size: Vec2::new(
                            (metrics.viewport_width - 40.0).max(320.0),
                            (metrics.viewport_height * 0.56).clamp(220.0, 420.0),
                        ),
                        scale_factor: metrics.scale_factor,
                    },
                    root,
                );
            }
            SynthVisualizerTab::GranularCloud => {
                build_granular_cloud_panel(
                    &state.granular,
                    GranularCloudViewProps {
                        theme: state.theme,
                        canvas_size: Vec2::new(
                            (metrics.viewport_width - 40.0).max(320.0),
                            (metrics.viewport_height * 0.56).clamp(220.0, 420.0),
                        ),
                        scale_factor: metrics.scale_factor,
                    },
                    root,
                );
            }
        }

        root.declare_semantic(
            KEY_SYNTH_VISUALIZERS_WORKSPACE,
            Role::Group,
            COPY_WORKSPACE_TITLE,
        );
    });
}
