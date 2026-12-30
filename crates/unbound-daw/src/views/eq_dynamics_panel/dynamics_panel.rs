use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_audio::telemetry_fft::{TelemetryFftSnapshot, TrackGainReductionSnapshot};
use unbound_daw_dsp::nodes::compressor::CompressorParams;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};

use crate::views::dsp_curves::compressor_curve::{
    CompressorCurveAction, CompressorCurveState, CompressorCurveViewProps,
    build_compressor_curve_panel,
};
use crate::views::dsp_curves::gr_history::{
    GrHistoryAction, GrHistoryBuffer, GrHistoryViewProps, build_gr_history_panel,
};
use crate::views::eq_dynamics_panel::copy::{
    COPY_DYN_ACC_SECTION, COPY_DYN_BYPASS_OFF, COPY_DYN_BYPASS_ON, COPY_DYN_LIVE_GR,
    COPY_DYN_OPERATING_POINT, COPY_DYN_PEAK_GR, COPY_DYN_TITLE, COPY_DYN_TRACK_ACTIVE,
    COPY_DYN_TRACK_IDLE, format_panel_gr_label,
};
use crate::views::eq_dynamics_panel::eq_dynamics_key;
use crate::views::eq_dynamics_panel::telemetry::{
    DynamicsOperatingPoint, derive_operating_point_from_track_gr,
};

pub const KEY_EQ_DYN_DYNAMICS_ROOT: u64 = eq_dynamics_key("daw_m9_eq_dyn_dynamics_root");
pub const KEY_EQ_DYN_COMP_BYPASS_BTN: u64 = eq_dynamics_key("daw_m9_eq_dyn_comp_bypass_btn");

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DynamicsPanelAction {
    Compressor(CompressorCurveAction),
    GrHistory(GrHistoryAction),
    ToggleBypass,
    SetTargetTrackId(Option<u64>),
}

#[derive(Debug, Clone, Default)]
pub struct DynamicsPanelState {
    pub compressor: CompressorCurveState,
    pub gr_history: GrHistoryBuffer,
    pub bypassed: bool,
    pub target_track_id: Option<u64>,
    pub operating_point: DynamicsOperatingPoint,
    pub revision: u64,
}

impl DynamicsPanelState {
    pub fn from_params(params: CompressorParams, target_track_id: Option<u64>) -> Self {
        Self {
            compressor: CompressorCurveState::from_params(params),
            gr_history: GrHistoryBuffer::default(),
            bypassed: false,
            target_track_id,
            operating_point: DynamicsOperatingPoint::default(),
            revision: 0,
        }
    }

    pub fn ingest_track_gr_snapshot(
        &mut self,
        snapshot: TrackGainReductionSnapshot,
        measured_input_db: Option<f64>,
    ) {
        let effective_snapshot = if self.bypassed {
            TrackGainReductionSnapshot {
                track_id: snapshot.track_id,
                gain_reduction_db: 0.0,
                peak_hold_db: 0.0,
                active: snapshot.active,
            }
        } else {
            snapshot
        };
        let (point, sample) = derive_operating_point_from_track_gr(
            effective_snapshot,
            self.compressor.params,
            measured_input_db,
        );
        self.operating_point = point;
        let _ = self
            .compressor
            .apply_action(CompressorCurveAction::PushLiveOperatingPoint {
                input_db: point.input_db,
                output_db: point.output_db,
            });
        self.gr_history.push(sample);
        self.revision = self.revision.saturating_add(1);
    }

    pub fn ingest_telemetry_fft(
        &mut self,
        snapshot: &TelemetryFftSnapshot,
        measured_input_db: Option<f64>,
    ) -> bool {
        let track_gr = self
            .target_track_id
            .and_then(|tid| snapshot.track_gain_reduction(tid))
            .or_else(|| {
                snapshot
                    .active_track_gain_reductions()
                    .iter()
                    .copied()
                    .find(|entry| entry.active)
            });
        if let Some(entry) = track_gr {
            self.ingest_track_gr_snapshot(entry, measured_input_db);
            return true;
        }
        false
    }

    pub fn apply_action(&mut self, action: DynamicsPanelAction) -> bool {
        match action {
            DynamicsPanelAction::Compressor(comp_action) => {
                let changed = self.compressor.apply_action(comp_action);
                if changed {
                    self.revision = self.revision.saturating_add(1);
                }
                changed
            }
            DynamicsPanelAction::GrHistory(gr_action) => {
                match gr_action {
                    GrHistoryAction::ResetPeakHold => {
                        self.gr_history.reset_peak();
                        self.operating_point.peak_hold_db = self.operating_point.gain_reduction_db;
                    }
                    GrHistoryAction::ClearHistory => {
                        self.gr_history.clear();
                        self.operating_point = DynamicsOperatingPoint::default();
                    }
                }
                self.revision = self.revision.saturating_add(1);
                true
            }
            DynamicsPanelAction::ToggleBypass => {
                self.bypassed = !self.bypassed;
                self.revision = self.revision.saturating_add(1);
                true
            }
            DynamicsPanelAction::SetTargetTrackId(track_id) => {
                if self.target_track_id != track_id {
                    self.target_track_id = track_id;
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DynamicsPanelViewProps {
    pub theme: ThemeKind,
    pub compressor_canvas_size: Vec2,
    pub gr_canvas_size: Vec2,
    pub scale_factor: f32,
}

pub fn build_dynamics_section_panel(
    state: &DynamicsPanelState,
    props: DynamicsPanelViewProps,
    view: &mut ViewBuilder<'_>,
) {
    let gr_samples = state.gr_history.ordered_samples();
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_SUNKEN.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);
    view.container(KEY_EQ_DYN_DYNAMICS_ROOT, root_desc, |section| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        section.container(ui_key!("daw_m9_eq_dyn_dyn_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_m9_eq_dyn_dyn_title"),
                COPY_DYN_TITLE,
                TextStyle::sized(13.0),
            );
            row.badge(
                ui_key!("daw_m9_eq_dyn_track_state"),
                BadgeDesc::label(if state.operating_point.active {
                    COPY_DYN_TRACK_ACTIVE
                } else {
                    COPY_DYN_TRACK_IDLE
                }),
            );
            row.badge(
                ui_key!("daw_m9_eq_dyn_op_badge"),
                BadgeDesc::label(format!(
                    "{COPY_DYN_OPERATING_POINT} {:.1} / {:.1} dB",
                    state.operating_point.input_db, state.operating_point.output_db
                )),
            );
            row.badge(
                ui_key!("daw_m9_eq_dyn_live_gr_badge"),
                BadgeDesc::label(format!(
                    "{COPY_DYN_LIVE_GR} {}",
                    format_panel_gr_label(state.operating_point.gain_reduction_db)
                )),
            );
            row.badge(
                ui_key!("daw_m9_eq_dyn_peak_gr_badge"),
                BadgeDesc::label(format!(
                    "{COPY_DYN_PEAK_GR} {}",
                    format_panel_gr_label(state.operating_point.peak_hold_db)
                )),
            );

            let bypass_label = if state.bypassed {
                COPY_DYN_BYPASS_ON
            } else {
                COPY_DYN_BYPASS_OFF
            };
            let bypass_btn = ButtonDesc::new(Rect::ZERO, bypass_label)
                .with_variant(if state.bypassed {
                    ButtonVariant::Subtle
                } else {
                    ButtonVariant::Primary
                })
                .compact()
                .with_accessible_name(bypass_label);
            row.button_action(
                KEY_EQ_DYN_COMP_BYPASS_BTN,
                bypass_btn,
                DynamicsPanelAction::ToggleBypass,
            );
        });

        let comp_props = CompressorCurveViewProps {
            theme: props.theme,
            canvas_size: props.compressor_canvas_size,
            scale_factor: props.scale_factor,
        };
        build_compressor_curve_panel(&state.compressor, comp_props, section);

        let gr_props = GrHistoryViewProps {
            samples: &gr_samples,
            instant_gr_db: state.gr_history.instant_gr_db(),
            peak_gr_db: state.gr_history.peak_gr_db(),
            attack_ms: state.compressor.params.attack_ms,
            release_ms: state.compressor.params.release_ms,
            theme: props.theme,
            canvas_size: props.gr_canvas_size,
            scale_factor: props.scale_factor,
        };
        build_gr_history_panel(&gr_props, section);

        section.declare_semantic(KEY_EQ_DYN_DYNAMICS_ROOT, Role::Group, COPY_DYN_ACC_SECTION);
    });
}
