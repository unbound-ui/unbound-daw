pub mod copy;
pub mod dynamics_panel;
pub mod eq_canvas;
pub mod telemetry;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppRuntime, Application, BadgeDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_audio::telemetry_fft::{TelemetryFftSnapshot, TrackGainReductionSnapshot};
use unbound_ui::math::Vec2;
use unbound_ui::theme::{ThemeKind, Token};

pub use copy::*;
pub use dynamics_panel::*;
pub use eq_canvas::*;
pub use telemetry::*;

pub const fn eq_dynamics_key(name: &str) -> u64 {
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

pub const KEY_EQ_DYNAMICS_PANEL_ROOT: u64 = eq_dynamics_key("daw_m9_eq_dynamics_panel_root");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqDynamicsViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub eq_canvas_size: Vec2,
    pub compressor_canvas_size: Vec2,
    pub gr_canvas_size: Vec2,
    pub compact_stacked: bool,
}

impl EqDynamicsViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let w = if width.is_finite() {
            width.max(640.0)
        } else {
            1_280.0
        };
        let h = if height.is_finite() {
            height.max(360.0)
        } else {
            800.0
        };
        let scale = if scale_factor.is_finite() {
            scale_factor.clamp(1.0, 4.0)
        } else {
            1.0
        };
        let compact_stacked = w < 960.0;
        let eq_w = if compact_stacked {
            (w - 36.0).max(280.0)
        } else {
            (w * 0.56 - 24.0).max(320.0)
        };
        let eq_h = (h * 0.44).clamp(180.0, 320.0);
        let comp_w = if compact_stacked {
            (w - 36.0).max(260.0)
        } else {
            (w * 0.44 - 28.0).max(240.0)
        };
        let comp_h = (h * 0.30).clamp(160.0, 240.0);
        let gr_w = if compact_stacked {
            (w - 36.0).max(260.0)
        } else {
            comp_w
        };
        let gr_h = (h * 0.22).clamp(100.0, 160.0);

        Self {
            viewport_width: w,
            viewport_height: h,
            scale_factor: scale,
            eq_canvas_size: Vec2::new(eq_w, eq_h),
            compressor_canvas_size: Vec2::new(comp_w, comp_h),
            gr_canvas_size: Vec2::new(gr_w, gr_h),
            compact_stacked,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EqDynamicsPanelAction {
    Eq(InteractiveEqAction),
    Dynamics(DynamicsPanelAction),
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone)]
pub struct EqDynamicsPanelState {
    pub eq: InteractiveEqState,
    pub dynamics: DynamicsPanelState,
    pub theme: ThemeKind,
    pub status_message: String,
    pub revision: u64,
}

impl Default for EqDynamicsPanelState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl EqDynamicsPanelState {
    pub fn new(theme: ThemeKind) -> Self {
        Self {
            eq: InteractiveEqState::default(),
            dynamics: DynamicsPanelState::default(),
            theme,
            status_message: COPY_STATUS_READY.to_string(),
            revision: 0,
        }
    }

    pub fn ingest_telemetry_snapshot(
        &mut self,
        pre_snapshot: &TelemetryFftSnapshot,
        post_snapshot: Option<&TelemetryFftSnapshot>,
        measured_comp_input_db: Option<f64>,
    ) {
        if let Some(post) = post_snapshot {
            self.eq.spectrum.ingest_pre_and_post(pre_snapshot, post);
        } else {
            let audition_bands = self.eq.effective_audition_bands();
            self.eq.spectrum.ingest_pre_with_eq_projection(
                pre_snapshot,
                &audition_bands,
                self.eq.sample_rate_hz,
            );
        }
        let gr_source = post_snapshot.unwrap_or(pre_snapshot);
        let _ = self
            .dynamics
            .ingest_telemetry_fft(gr_source, measured_comp_input_db);
        self.revision = self.revision.saturating_add(1);
    }

    pub fn ingest_track_gain_reduction(
        &mut self,
        snapshot: TrackGainReductionSnapshot,
        measured_input_db: Option<f64>,
    ) {
        self.dynamics
            .ingest_track_gr_snapshot(snapshot, measured_input_db);
        self.revision = self.revision.saturating_add(1);
    }

    pub fn apply_action(&mut self, action: EqDynamicsPanelAction) -> bool {
        match action {
            EqDynamicsPanelAction::Eq(eq_action) => {
                let changed = self.eq.apply_action(eq_action);
                if changed {
                    self.status_message = match eq_action {
                        InteractiveEqAction::ResetBand(_)
                        | InteractiveEqAction::PointerDoubleClick { .. } => {
                            COPY_STATUS_BAND_RESET.to_string()
                        }
                        InteractiveEqAction::ResetAllBands => COPY_STATUS_ALL_RESET.to_string(),
                        InteractiveEqAction::ToggleBandBypass(_) => {
                            COPY_STATUS_BAND_BYPASS_TOGGLED.to_string()
                        }
                        InteractiveEqAction::ToggleBandSolo(_) => {
                            if self.eq.solo_band_id.is_some() {
                                COPY_STATUS_BAND_SOLO_ON.to_string()
                            } else {
                                COPY_STATUS_BAND_SOLO_OFF.to_string()
                            }
                        }
                        InteractiveEqAction::ClearBandSolo => COPY_STATUS_BAND_SOLO_OFF.to_string(),
                        InteractiveEqAction::SetSpectrumMode(_)
                        | InteractiveEqAction::CycleSpectrumMode
                        | InteractiveEqAction::TogglePeakHold => {
                            COPY_STATUS_SPECTRUM_MODE_CHANGED.to_string()
                        }
                        InteractiveEqAction::ResetPeakHold => {
                            COPY_STATUS_PEAK_HOLD_RESET.to_string()
                        }
                        _ => COPY_STATUS_BAND_UPDATED.to_string(),
                    };
                    self.revision = self.revision.saturating_add(1);
                }
                changed
            }
            EqDynamicsPanelAction::Dynamics(dyn_action) => {
                let changed = self.dynamics.apply_action(dyn_action);
                if changed {
                    self.status_message = match dyn_action {
                        DynamicsPanelAction::GrHistory(_) => COPY_STATUS_GR_RESET.to_string(),
                        _ => COPY_STATUS_DYNAMICS_UPDATED.to_string(),
                    };
                    self.revision = self.revision.saturating_add(1);
                }
                changed
            }
            EqDynamicsPanelAction::SetTheme(theme) => {
                if self.theme != theme {
                    self.theme = theme;
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
        }
    }
}

pub fn apply_eq_dynamics_panel_action<A: Application>(
    state: &mut EqDynamicsPanelState,
    runtime: &mut AppRuntime<A>,
    action: EqDynamicsPanelAction,
) -> bool {
    let changed = state.apply_action(action);
    if changed {
        runtime.invalidate();
    }
    changed
}

pub fn build_eq_dynamics_panel(
    state: &EqDynamicsPanelState,
    metrics: EqDynamicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);
    view.container(KEY_EQ_DYNAMICS_PANEL_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("daw_m9_eq_dyn_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_m9_eq_dyn_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(15.0),
            );
            row.badge(
                ui_key!("daw_m9_eq_dyn_status"),
                BadgeDesc::label(state.status_message.clone()),
            );
        });

        root.text(
            ui_key!("daw_m9_eq_dyn_subtitle"),
            COPY_PANEL_SUBTITLE,
            TextStyle::sized(11.5),
        );

        let body_desc = if metrics.compact_stacked {
            RawNodeDesc::container()
                .column()
                .width(Dim::percent(100.0))
                .gap(8.0)
        } else {
            RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(8.0)
        };
        root.container(ui_key!("daw_m9_eq_dyn_body"), body_desc, |body| {
            let eq_props = InteractiveEqViewProps {
                theme: state.theme,
                canvas_size: metrics.eq_canvas_size,
                scale_factor: metrics.scale_factor,
            };
            build_interactive_eq_panel(&state.eq, eq_props, body);

            let dyn_props = DynamicsPanelViewProps {
                theme: state.theme,
                compressor_canvas_size: metrics.compressor_canvas_size,
                gr_canvas_size: metrics.gr_canvas_size,
                scale_factor: metrics.scale_factor,
            };
            build_dynamics_section_panel(&state.dynamics, dyn_props, body);
        });

        root.declare_semantic(KEY_EQ_DYNAMICS_PANEL_ROOT, Role::Group, COPY_PANEL_TITLE);
    });
}
