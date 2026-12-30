use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::disk_stream_cache::WatermarkLevel;

use super::parity_guard::verify_bounce_determinism_proof;
use super::{
    BounceDeterminismProof, BounceJobPriority, BounceJobSpec, BounceQueueError, BounceQueueMetrics,
    OfflineBounceQueuePort,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BounceJobStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BounceJobRecord {
    pub spec: BounceJobSpec,
    pub status: BounceJobStatus,
    pub progress_ratio: f32,
    pub retry_count: u16,
    pub enqueue_seq: u64,
    pub last_error: Option<String>,
    pub proof: Option<BounceDeterminismProof>,
    pub stream_cache_registered: bool,
}

#[derive(Debug, Clone)]
pub struct OfflineBounceQueue {
    next_job_id: u64,
    next_seq: u64,
    max_concurrent_jobs: usize,
    jobs: BTreeMap<u64, BounceJobRecord>,
    throttled_low_priority_count: u64,
    last_watermark: WatermarkLevel,
}

impl Default for OfflineBounceQueue {
    fn default() -> Self {
        Self::new(2)
    }
}

impl OfflineBounceQueue {
    #[must_use]
    pub fn new(max_concurrent_jobs: usize) -> Self {
        Self {
            next_job_id: 1,
            next_seq: 1,
            max_concurrent_jobs: max_concurrent_jobs.max(1),
            jobs: BTreeMap::new(),
            throttled_low_priority_count: 0,
            last_watermark: WatermarkLevel::Normal,
        }
    }

    pub fn update_progress(
        &mut self,
        job_id: u64,
        progress_ratio: f32,
    ) -> Result<(), BounceQueueError> {
        let record = self
            .jobs
            .get_mut(&job_id)
            .ok_or(BounceQueueError::JobNotFound(job_id))?;
        if record.status != BounceJobStatus::Running {
            return Err(BounceQueueError::InvalidJobState {
                job_id,
                status: record.status,
            });
        }
        let clamped = if progress_ratio.is_finite() {
            progress_ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        record.progress_ratio = clamped;
        Ok(())
    }

    pub fn fail_job(&mut self, job_id: u64, reason: String) -> Result<(), BounceQueueError> {
        let record = self
            .jobs
            .get_mut(&job_id)
            .ok_or(BounceQueueError::JobNotFound(job_id))?;
        if record.status != BounceJobStatus::Running {
            return Err(BounceQueueError::InvalidJobState {
                job_id,
                status: record.status,
            });
        }
        record.status = BounceJobStatus::Failed;
        record.last_error = Some(reason);
        Ok(())
    }

    pub fn retry_job(&mut self, job_id: u64) -> Result<(), BounceQueueError> {
        let record = self
            .jobs
            .get_mut(&job_id)
            .ok_or(BounceQueueError::JobNotFound(job_id))?;
        if !matches!(
            record.status,
            BounceJobStatus::Failed | BounceJobStatus::Cancelled
        ) {
            return Err(BounceQueueError::InvalidJobState {
                job_id,
                status: record.status,
            });
        }
        record.status = BounceJobStatus::Queued;
        record.progress_ratio = 0.0;
        record.retry_count = record.retry_count.saturating_add(1);
        record.last_error = None;
        record.enqueue_seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        Ok(())
    }

    #[must_use]
    pub fn get(&self, job_id: u64) -> Option<&BounceJobRecord> {
        self.jobs.get(&job_id)
    }

    #[must_use]
    pub fn snapshot_jobs(&self) -> Vec<BounceJobRecord> {
        let mut list: Vec<BounceJobRecord> = self.jobs.values().cloned().collect();
        list.sort_by_key(|item| {
            (
                item.spec.priority.rank(),
                item.enqueue_seq,
                item.spec.job_id,
            )
        });
        list
    }

    fn effective_concurrency_cap(&self, watermark: WatermarkLevel) -> usize {
        match watermark {
            WatermarkLevel::Normal => self.max_concurrent_jobs,
            WatermarkLevel::SoftExceeded => self.max_concurrent_jobs.min(2),
            WatermarkLevel::HardLimitReached => 1,
        }
    }

    fn running_count(&self) -> usize {
        self.jobs
            .values()
            .filter(|rec| rec.status == BounceJobStatus::Running)
            .count()
    }
}

impl OfflineBounceQueuePort for OfflineBounceQueue {
    fn enqueue(&mut self, mut spec: BounceJobSpec) -> Result<u64, BounceQueueError> {
        if !spec.control_room_offline_bypass {
            return Err(BounceQueueError::ControlRoomBypassNotVerified);
        }
        if spec.estimated_frames == 0 {
            return Err(BounceQueueError::InvalidSpec(
                "estimated_frames must be greater than zero".to_string(),
            ));
        }
        let assigned_id = self.next_job_id;
        self.next_job_id = self.next_job_id.saturating_add(1);
        spec.job_id = assigned_id;
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);

        self.jobs.insert(
            assigned_id,
            BounceJobRecord {
                spec,
                status: BounceJobStatus::Queued,
                progress_ratio: 0.0,
                retry_count: 0,
                enqueue_seq: seq,
                last_error: None,
                proof: None,
                stream_cache_registered: false,
            },
        );
        Ok(assigned_id)
    }

    fn cancel(&mut self, job_id: u64) -> bool {
        let Some(record) = self.jobs.get_mut(&job_id) else {
            return false;
        };
        if matches!(
            record.status,
            BounceJobStatus::Queued | BounceJobStatus::Running
        ) {
            record.status = BounceJobStatus::Cancelled;
            return true;
        }
        false
    }

    fn next_runnable(&mut self, watermark: WatermarkLevel) -> Option<BounceJobSpec> {
        self.last_watermark = watermark;
        if self.running_count() >= self.effective_concurrency_cap(watermark) {
            return None;
        }

        let mut best_id: Option<u64> = None;
        let mut best_key: Option<(u8, u64, u64)> = None;
        let mut throttled_any = false;

        for (&job_id, rec) in &self.jobs {
            if rec.status != BounceJobStatus::Queued {
                continue;
            }
            if watermark == WatermarkLevel::HardLimitReached
                && rec.spec.priority == BounceJobPriority::MixdownBatch
            {
                throttled_any = true;
                continue;
            }
            let key = (rec.spec.priority.rank(), rec.enqueue_seq, job_id);
            if best_key.is_none_or(|current| key < current) {
                best_key = Some(key);
                best_id = Some(job_id);
            }
        }

        if throttled_any && best_id.is_none() {
            self.throttled_low_priority_count = self.throttled_low_priority_count.saturating_add(1);
        }

        let selected_id = best_id?;
        let record = self.jobs.get_mut(&selected_id)?;
        record.status = BounceJobStatus::Running;
        record.progress_ratio = 0.0;
        Some(record.spec.clone())
    }

    fn complete_job(
        &mut self,
        job_id: u64,
        proof: BounceDeterminismProof,
    ) -> Result<(), BounceQueueError> {
        verify_bounce_determinism_proof(job_id, &proof)?;
        let record = self
            .jobs
            .get_mut(&job_id)
            .ok_or(BounceQueueError::JobNotFound(job_id))?;
        if record.status != BounceJobStatus::Running {
            return Err(BounceQueueError::InvalidJobState {
                job_id,
                status: record.status,
            });
        }
        record.status = BounceJobStatus::Completed;
        record.progress_ratio = 1.0;
        record.stream_cache_registered = record.spec.register_stream_cache;
        record.proof = Some(proof);
        Ok(())
    }

    fn metrics(&self) -> BounceQueueMetrics {
        let mut queued_count = 0;
        let mut running_count = 0;
        let mut completed_count = 0;
        let mut failed_count = 0;
        let mut cancelled_count = 0;
        let mut stream_cache_registered_count = 0;
        let mut peak_pyramid_registered_count = 0;

        for rec in self.jobs.values() {
            match rec.status {
                BounceJobStatus::Queued => queued_count += 1,
                BounceJobStatus::Running => running_count += 1,
                BounceJobStatus::Completed => completed_count += 1,
                BounceJobStatus::Failed => failed_count += 1,
                BounceJobStatus::Cancelled => cancelled_count += 1,
            }
            if rec.stream_cache_registered {
                stream_cache_registered_count += 1;
            }
            if rec
                .proof
                .as_ref()
                .is_some_and(|proof| proof.peak_pyramid_registered)
            {
                peak_pyramid_registered_count += 1;
            }
        }

        BounceQueueMetrics {
            queued_count,
            running_count,
            completed_count,
            failed_count,
            cancelled_count,
            throttled_low_priority_count: self.throttled_low_priority_count,
            last_watermark: self.last_watermark,
            stream_cache_registered_count,
            peak_pyramid_registered_count,
        }
    }
}
