pub mod biquad_response;
pub mod compressor_curve;
pub mod copy;
pub mod eq_curve;
pub mod gr_history;
pub(crate) mod theme;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppRuntime, Application, BadgeDesc, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Vec2;
use unbound_ui::theme::{ThemeKind, Token};

pub use biquad_response::*;
pub use compressor_curve::*;
pub use copy::*;
pub use eq_curve::*;
pub use gr_history::*;

pub const fn dsp_curve_key(name: &str) -> u64 {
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

pub const KEY_DSP_CURVES_WORKSPACE: u64 = dsp_curve_key("daw_dsp_curves_workspace");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DspCurvesViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub eq_canvas_size: Vec2,
    pub compressor_canvas_size: Vec2,
    pub gr_canvas_size: Vec2,
}

impl DspCurvesViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let w = if width.is_finite() {
            width.max(640.0)
        } else {
            1_280.0
        };
        let h = if height.is_finite() {
            height.max(360.0)
        } else {
            720.0
        };
        let scale = if scale_factor.is_finite() {
            scale_factor.clamp(1.0, 4.0)
        } else {
            1.0
        };
        let eq_w = (w * 0.56 - 24.0).max(280.0);
        let eq_h = (h * 0.48).clamp(180.0, 320.0);
        let comp_w = (w * 0.44 - 28.0).max(220.0);
        let comp_h = eq_h;
        let gr_w = (w - 36.0).max(320.0);
        let gr_h = (h * 0.28).clamp(110.0, 200.0);
        Self {
            viewport_width: w,
            viewport_height: h,
            scale_factor: scale,
            eq_canvas_size: Vec2::new(eq_w, eq_h),
            compressor_canvas_size: Vec2::new(comp_w, comp_h),
            gr_canvas_size: Vec2::new(gr_w, gr_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DspCurvesAction {
    Eq(EqCurveAction),
    Compressor(CompressorCurveAction),
    GrHistory(GrHistoryAction),
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone)]
pub struct DspCurvesWorkspaceState {
    pub eq: EqCurveState,
    pub compressor: CompressorCurveState,
    pub gr_history: GrHistoryBuffer,
    pub theme: ThemeKind,
    pub status_message: String,
    pub revision: u64,
}

impl Default for DspCurvesWorkspaceState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl DspCurvesWorkspaceState {
    pub fn new(theme: ThemeKind) -> Self {
        Self {
            eq: EqCurveState::default(),
            compressor: CompressorCurveState::default(),
            gr_history: GrHistoryBuffer::default(),
            theme,
            status_message: COPY_STATUS_READY.to_string(),
            revision: 0,
        }
    }

    pub fn push_compressor_sample(&mut self, input_db: f64) {
        let in_db = if input_db.is_finite() {
            input_db.clamp(COMP_MIN_DB, COMP_MAX_DB)
        } else {
            COMP_MIN_DB
        };
        let gr_db = evaluate_compressor_gain_reduction_db(
            in_db,
            self.compressor.params.threshold_db,
            self.compressor.params.ratio,
            self.compressor.params.knee_db,
        );
        let out_db = evaluate_compressor_output_db(in_db, self.compressor.params);
        let _ = self
            .compressor
            .apply_action(CompressorCurveAction::PushLiveOperatingPoint {
                input_db: in_db,
                output_db: out_db,
            });
        self.gr_history.push(GrHistorySample::sanitized(
            in_db as f32,
            out_db as f32,
            gr_db as f32,
        ));
        self.revision = self.revision.saturating_add(1);
    }

    pub fn apply_action(&mut self, action: DspCurvesAction) -> bool {
        match action {
            DspCurvesAction::Eq(eq_action) => {
                let is_reset = matches!(
                    eq_action,
                    EqCurveAction::ResetBandGain(_) | EqCurveAction::ResetAllGains
                );
                let changed = self.eq.apply_action(eq_action);
                if changed {
                    self.status_message = if is_reset {
                        COPY_STATUS_EQ_RESET.to_string()
                    } else {
                        COPY_STATUS_EQ_UPDATED.to_string()
                    };
                    self.revision = self.revision.saturating_add(1);
                }
                changed
            }
            DspCurvesAction::Compressor(comp_action) => {
                let changed = self.compressor.apply_action(comp_action);
                if changed {
                    self.status_message = COPY_STATUS_COMP_UPDATED.to_string();
                    self.revision = self.revision.saturating_add(1);
                }
                changed
            }
            DspCurvesAction::GrHistory(gr_action) => {
                match gr_action {
                    GrHistoryAction::ResetPeakHold => {
                        self.gr_history.reset_peak();
                        self.status_message = COPY_STATUS_GR_PEAK_RESET.to_string();
                    }
                    GrHistoryAction::ClearHistory => {
                        self.gr_history.clear();
                        self.status_message = COPY_STATUS_READY.to_string();
                    }
                }
                self.revision = self.revision.saturating_add(1);
                true
            }
            DspCurvesAction::SetTheme(theme) => {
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

pub fn apply_dsp_curves_action<A: Application>(
    state: &mut DspCurvesWorkspaceState,
    runtime: &mut AppRuntime<A>,
    action: DspCurvesAction,
) -> bool {
    let changed = state.apply_action(action);
    if changed {
        runtime.invalidate();
    }
    changed
}

pub fn build_dsp_curves_workspace(
    state: &DspCurvesWorkspaceState,
    spectrum_bins_db: Option<&[f32]>,
    metrics: DspCurvesViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let gr_samples = state.gr_history.ordered_samples();
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);
    view.container(KEY_DSP_CURVES_WORKSPACE, root_desc, |root| {
        let top_header = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("daw_dsp_curves_header"), top_header, |row| {
            row.text(
                ui_key!("daw_dsp_curves_title"),
                COPY_WORKSPACE_TITLE,
                TextStyle::sized(15.0),
            );
            row.badge(
                ui_key!("daw_dsp_curves_status"),
                BadgeDesc::label(state.status_message.clone()),
            );
        });

        root.text(
            ui_key!("daw_dsp_curves_subtitle"),
            COPY_WORKSPACE_SUBTITLE,
            TextStyle::sized(11.5),
        );

        let upper_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        root.container(ui_key!("daw_dsp_curves_upper_row"), upper_row, |row| {
            let eq_props = EqCurveViewProps {
                spectrum_bins_db,
                theme: state.theme,
                canvas_size: metrics.eq_canvas_size,
                scale_factor: metrics.scale_factor,
            };
            build_eq_curve_panel(&state.eq, &eq_props, row);

            let comp_props = CompressorCurveViewProps {
                theme: state.theme,
                canvas_size: metrics.compressor_canvas_size,
                scale_factor: metrics.scale_factor,
            };
            build_compressor_curve_panel(&state.compressor, comp_props, row);
        });

        let gr_props = GrHistoryViewProps {
            samples: &gr_samples,
            instant_gr_db: state.gr_history.instant_gr_db(),
            peak_gr_db: state.gr_history.peak_gr_db(),
            attack_ms: state.compressor.params.attack_ms,
            release_ms: state.compressor.params.release_ms,
            theme: state.theme,
            canvas_size: metrics.gr_canvas_size,
            scale_factor: metrics.scale_factor,
        };
        build_gr_history_panel(&gr_props, root);
        root.declare_semantic(KEY_DSP_CURVES_WORKSPACE, Role::Group, COPY_WORKSPACE_TITLE);
    });
}
