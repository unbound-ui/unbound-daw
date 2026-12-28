use std::collections::BTreeMap;

use unbound_app::ViewBuilder;
use unbound_daw_core::freeze::{StemTelemetryReport, TrackFreezeState};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{Project, Track};
use unbound_daw_dsp::telemetry::{
    count_active_dsp_nodes, estimate_track_cpu_saving_ratio, recommend_track_freeze,
    sort_stem_freeze_recommendations,
};
use unbound_ui::theme::ThemeKind;

use crate::bridge::{FreezeTrackUiSnapshot, StemTelemetryUiSummary};
use crate::views::freeze_panel::badge::build_frozen_lock_banner;
use crate::views::freeze_panel::bounce_dialog::build_bounce_in_place_dialog;
use crate::views::freeze_panel::stem_telemetry::build_stem_telemetry_drawer;
use crate::views::freeze_panel::types::{
    BounceInPlaceDialogProps, FrozenLockBannerProps, StemTelemetryDrawerProps,
    StemTelemetryItemProps,
};

#[derive(Debug, Clone, Default)]
pub struct FreezeWorkspaceState {
    pub bounce_dialog: Option<BounceInPlaceDialogProps>,
    pub write_guard_track_id: Option<TrackId>,
    pub stem_reports: Vec<StemTelemetryReport>,
    pub last_freeze_snapshots: BTreeMap<TrackId, FreezeTrackUiSnapshot>,
}

impl FreezeWorkspaceState {
    pub fn freeze_snapshot_for_track(
        &self,
        track: &Track,
        sample_rate_hz: u32,
    ) -> FreezeTrackUiSnapshot {
        match &track.freeze_state {
            TrackFreezeState::Frozen(meta) => {
                let sr = meta.sample_rate.max(sample_rate_hz.max(1));
                let duration_secs = (meta.frame_count as f64 / f64::from(sr)) as f32;
                let cached_saving = self
                    .last_freeze_snapshots
                    .get(&track.id)
                    .map_or(35, |s| s.estimated_cpu_saving_pct);
                FreezeTrackUiSnapshot {
                    track_id: track.id,
                    is_frozen: true,
                    frozen_duration_secs: Some(duration_secs),
                    estimated_cpu_saving_pct: cached_saving.max(15),
                    freeze_recommended: false,
                }
            }
            TrackFreezeState::Unfrozen => {
                let active_nodes = count_active_dsp_nodes(track);
                let ratio = estimate_track_cpu_saving_ratio(track);
                let saving_pct = ((ratio * 100.0).round() as u32).min(100) as u8;
                let recommended = recommend_track_freeze(track, active_nodes, ratio);
                FreezeTrackUiSnapshot {
                    track_id: track.id,
                    is_frozen: false,
                    frozen_duration_secs: None,
                    estimated_cpu_saving_pct: saving_pct,
                    freeze_recommended: recommended,
                }
            }
        }
    }

    pub fn set_stem_reports(&mut self, mut reports: Vec<StemTelemetryReport>) {
        sort_stem_freeze_recommendations(&mut reports);
        self.stem_reports = reports;
    }

    pub fn report_for_track(&self, track_id: TrackId) -> Option<&StemTelemetryReport> {
        self.stem_reports
            .iter()
            .find(|rep| rep.track_id == track_id)
    }

    pub fn stem_telemetry_items(
        &self,
        project: &Project,
        sample_rate_hz: u32,
    ) -> Vec<StemTelemetryItemProps> {
        let mut by_id: BTreeMap<TrackId, &StemTelemetryReport> = BTreeMap::new();
        for rep in &self.stem_reports {
            by_id.insert(rep.track_id, rep);
        }

        let mut ordered_ids: Vec<TrackId> = self
            .stem_reports
            .iter()
            .map(|r| r.track_id)
            .filter(|id| project.tracks.contains_key(id))
            .collect();
        for &tid in project.tracks.keys() {
            if !ordered_ids.contains(&tid) {
                ordered_ids.push(tid);
            }
        }

        ordered_ids
            .into_iter()
            .filter_map(|tid| {
                let track = project.tracks.get(&tid)?;
                let freeze_snap = self.freeze_snapshot_for_track(track, sample_rate_hz);
                let summary = match by_id.get(&tid) {
                    Some(rep) => StemTelemetryUiSummary {
                        track_id: tid,
                        lufs_integrated: rep.lufs_integrated,
                        true_peak_dbtp: rep.true_peak_dbtp,
                        active_dsp_nodes: rep.active_dsp_nodes,
                    },
                    None => StemTelemetryUiSummary {
                        track_id: tid,
                        lufs_integrated: -96.0,
                        true_peak_dbtp: -96.0,
                        active_dsp_nodes: count_active_dsp_nodes(track),
                    },
                };
                Some(StemTelemetryItemProps {
                    track_id: tid,
                    track_name: track.name.as_str().to_string(),
                    summary,
                    freeze_snapshot: Some(freeze_snap),
                })
            })
            .collect()
    }

    pub fn build_active_freeze_overlays(
        &self,
        project: &Project,
        selected_track_id: Option<TrackId>,
        sample_rate_hz: u32,
        theme: ThemeKind,
        view: &mut ViewBuilder<'_>,
    ) {
        let banner_track_id = self.write_guard_track_id.or(selected_track_id);
        if let Some(tid) = banner_track_id
            && let Some(track) = project.tracks.get(&tid)
            && matches!(track.freeze_state, TrackFreezeState::Frozen(_))
        {
            let props = FrozenLockBannerProps {
                track_id: tid,
                track_name: track.name.as_str().to_string(),
                snapshot: self.freeze_snapshot_for_track(track, sample_rate_hz),
                write_guard_active: self.write_guard_track_id == Some(tid),
                theme,
            };
            build_frozen_lock_banner(&props, view);
        }
        if let Some(dialog) = &self.bounce_dialog {
            let mut themed = dialog.clone();
            themed.theme = theme;
            build_bounce_in_place_dialog(&themed, view);
        }
    }

    pub fn build_stem_drawer(
        &self,
        project: &Project,
        selected_track_id: Option<TrackId>,
        sample_rate_hz: u32,
        viewport_width: f32,
        theme: ThemeKind,
        view: &mut ViewBuilder<'_>,
    ) {
        let props = StemTelemetryDrawerProps {
            items: self.stem_telemetry_items(project, sample_rate_hz),
            selected_track_id,
            viewport_width,
            scale_factor: 1.0,
            theme,
        };
        build_stem_telemetry_drawer(&props, view);
    }
}
