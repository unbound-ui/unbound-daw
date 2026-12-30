use serde::{Deserialize, Serialize};

use crate::id::TrackId;

use super::ProjectLoadStage;

pub const FAST_LOAD_L0_BUDGET_MS: u32 = 120;
pub const FAST_LOAD_L1_BUDGET_MS: u32 = 250;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FastLoadTrackDescriptor {
    pub track_id: TrackId,
    pub track_index: u16,
    pub visible_in_viewport: bool,
    pub is_frozen: bool,
    pub has_peak_pyramid: bool,
    pub estimated_stream_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FastLoadBatchItem {
    pub stage: ProjectLoadStage,
    pub track_id: TrackId,
    pub visible_in_viewport: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FastLoadStageMetrics {
    pub stage: ProjectLoadStage,
    pub total_tracks: usize,
    pub l0_completed: usize,
    pub l1_completed: usize,
    pub l2_completed: usize,
    pub l0_elapsed_ms: u32,
    pub l1_elapsed_ms: u32,
    pub l2_elapsed_ms: u32,
    pub l0_within_budget: bool,
    pub l1_within_budget: bool,
}

#[derive(Debug, Clone)]
pub struct ProjectFastLoadScheduler {
    tracks: Vec<FastLoadTrackDescriptor>,
    stage: ProjectLoadStage,
    l0_cursor: usize,
    l1_cursor: usize,
    l2_cursor: usize,
    l0_elapsed_ms: u32,
    l1_elapsed_ms: u32,
    l2_elapsed_ms: u32,
}

impl ProjectFastLoadScheduler {
    #[must_use]
    pub fn new(mut tracks: Vec<FastLoadTrackDescriptor>) -> Self {
        tracks.sort_by_key(|t| {
            (
                u8::from(!t.visible_in_viewport),
                u8::from(!t.is_frozen),
                t.track_index,
                t.track_id.get(),
            )
        });
        let stage = if tracks.is_empty() {
            ProjectLoadStage::ReadyInteractive
        } else {
            ProjectLoadStage::L0SkeletonMetadata
        };
        Self {
            tracks,
            stage,
            l0_cursor: 0,
            l1_cursor: 0,
            l2_cursor: 0,
            l0_elapsed_ms: 0,
            l1_elapsed_ms: 0,
            l2_elapsed_ms: 0,
        }
    }

    #[must_use]
    pub const fn current_stage(&self) -> ProjectLoadStage {
        self.stage
    }

    pub fn next_batch(&mut self, max_items: usize, step_elapsed_ms: u32) -> Vec<FastLoadBatchItem> {
        let cap = max_items.max(1);
        let mut out = Vec::new();
        match self.stage {
            ProjectLoadStage::L0SkeletonMetadata => {
                let end = (self.l0_cursor + cap).min(self.tracks.len());
                for track in &self.tracks[self.l0_cursor..end] {
                    out.push(FastLoadBatchItem {
                        stage: ProjectLoadStage::L0SkeletonMetadata,
                        track_id: track.track_id,
                        visible_in_viewport: track.visible_in_viewport,
                    });
                }
                self.l0_cursor = end;
                self.l0_elapsed_ms = self.l0_elapsed_ms.saturating_add(step_elapsed_ms);
                if self.l0_cursor >= self.tracks.len() {
                    self.stage = ProjectLoadStage::L1ViewportPeakPyramids;
                }
            }
            ProjectLoadStage::L1ViewportPeakPyramids => {
                let end = (self.l1_cursor + cap).min(self.tracks.len());
                for track in &self.tracks[self.l1_cursor..end] {
                    out.push(FastLoadBatchItem {
                        stage: ProjectLoadStage::L1ViewportPeakPyramids,
                        track_id: track.track_id,
                        visible_in_viewport: track.visible_in_viewport,
                    });
                }
                self.l1_cursor = end;
                self.l1_elapsed_ms = self.l1_elapsed_ms.saturating_add(step_elapsed_ms);
                if self.l1_cursor >= self.tracks.len() {
                    self.stage = ProjectLoadStage::L2BackgroundStreamPrefetch;
                }
            }
            ProjectLoadStage::L2BackgroundStreamPrefetch => {
                let end = (self.l2_cursor + cap).min(self.tracks.len());
                for track in &self.tracks[self.l2_cursor..end] {
                    out.push(FastLoadBatchItem {
                        stage: ProjectLoadStage::L2BackgroundStreamPrefetch,
                        track_id: track.track_id,
                        visible_in_viewport: track.visible_in_viewport,
                    });
                }
                self.l2_cursor = end;
                self.l2_elapsed_ms = self.l2_elapsed_ms.saturating_add(step_elapsed_ms);
                if self.l2_cursor >= self.tracks.len() {
                    self.stage = ProjectLoadStage::ReadyInteractive;
                }
            }
            ProjectLoadStage::ReadyInteractive => {}
        }
        out
    }

    #[must_use]
    pub fn metrics(&self) -> FastLoadStageMetrics {
        FastLoadStageMetrics {
            stage: self.stage,
            total_tracks: self.tracks.len(),
            l0_completed: self.l0_cursor,
            l1_completed: self.l1_cursor,
            l2_completed: self.l2_cursor,
            l0_elapsed_ms: self.l0_elapsed_ms,
            l1_elapsed_ms: self.l1_elapsed_ms,
            l2_elapsed_ms: self.l2_elapsed_ms,
            l0_within_budget: self.l0_elapsed_ms <= FAST_LOAD_L0_BUDGET_MS,
            l1_within_budget: self.l1_elapsed_ms <= FAST_LOAD_L1_BUDGET_MS,
        }
    }
}
