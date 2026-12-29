use crate::views::content_browser::types::{ContentBrowserError, EmittedBrowserEvent};

pub const MIN_AUDITION_VOLUME_DB: f32 = -36.0;
pub const MAX_AUDITION_VOLUME_DB: f32 = 0.0;
pub const DEFAULT_AUDITION_VOLUME_DB: f32 = -6.0;
pub const DEFAULT_AUDITION_DURATION_MS: u32 = 4000;

#[derive(Debug, Clone, PartialEq)]
pub enum AuditionStatus {
    Idle,
    Playing {
        item_id: String,
        elapsed_ms: u32,
        duration_ms: u32,
        level_meter: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditionController {
    pub auto_audition: bool,
    pub volume_db: f32,
    pub status: AuditionStatus,
}

impl Default for AuditionController {
    fn default() -> Self {
        Self {
            auto_audition: true,
            volume_db: DEFAULT_AUDITION_VOLUME_DB,
            status: AuditionStatus::Idle,
        }
    }
}

impl AuditionController {
    pub fn is_playing(&self) -> bool {
        matches!(self.status, AuditionStatus::Playing { .. })
    }

    pub fn active_item_id(&self) -> Option<&str> {
        match &self.status {
            AuditionStatus::Idle => None,
            AuditionStatus::Playing { item_id, .. } => Some(item_id.as_str()),
        }
    }

    pub fn progress_ratio(&self) -> f32 {
        match &self.status {
            AuditionStatus::Idle => 0.0,
            AuditionStatus::Playing {
                elapsed_ms,
                duration_ms,
                ..
            } => {
                if *duration_ms == 0 {
                    0.0
                } else {
                    (*elapsed_ms as f32 / *duration_ms as f32).clamp(0.0, 1.0)
                }
            }
        }
    }

    pub fn level_meter(&self) -> f32 {
        match &self.status {
            AuditionStatus::Idle => 0.0,
            AuditionStatus::Playing { level_meter, .. } => *level_meter,
        }
    }

    pub fn start(
        &mut self,
        item_id: String,
        duration_ms: u32,
        override_volume_db: Option<f32>,
    ) -> Result<Vec<EmittedBrowserEvent>, ContentBrowserError> {
        if let Some(vol) = override_volume_db {
            self.set_volume_db(vol)?;
        }
        let mut events = Vec::new();
        if let Some(stop_evt) = self.stop() {
            events.push(stop_evt);
        }
        let clamped_duration = duration_ms.max(250);
        self.status = AuditionStatus::Playing {
            item_id: item_id.clone(),
            elapsed_ms: 0,
            duration_ms: clamped_duration,
            level_meter: 0.25,
        };
        events.push(EmittedBrowserEvent::StartAudition {
            item_id,
            audition_volume_db: self.volume_db,
        });
        Ok(events)
    }

    pub fn stop(&mut self) -> Option<EmittedBrowserEvent> {
        let prev = std::mem::replace(&mut self.status, AuditionStatus::Idle);
        match prev {
            AuditionStatus::Idle => None,
            AuditionStatus::Playing { item_id, .. } => {
                Some(EmittedBrowserEvent::StopAudition { item_id })
            }
        }
    }

    pub fn set_volume_db(&mut self, volume_db: f32) -> Result<bool, ContentBrowserError> {
        if !volume_db.is_finite() {
            return Err(ContentBrowserError::NonFiniteValue);
        }
        let clamped = volume_db.clamp(MIN_AUDITION_VOLUME_DB, MAX_AUDITION_VOLUME_DB);
        let changed = (self.volume_db - clamped).abs() > f32::EPSILON;
        self.volume_db = clamped;
        Ok(changed)
    }

    pub fn tick(
        &mut self,
        delta_ms: u32,
        peak_level: f32,
    ) -> Result<Option<EmittedBrowserEvent>, ContentBrowserError> {
        if !peak_level.is_finite() {
            return Err(ContentBrowserError::NonFiniteValue);
        }
        let finished_item = match &mut self.status {
            AuditionStatus::Idle => return Ok(None),
            AuditionStatus::Playing {
                item_id,
                elapsed_ms,
                duration_ms,
                level_meter,
            } => {
                *elapsed_ms = elapsed_ms.saturating_add(delta_ms);
                let gain = db_to_linear_scale(self.volume_db);
                *level_meter = (peak_level.clamp(0.0, 1.0) * gain).clamp(0.0, 1.0);
                if *elapsed_ms >= *duration_ms {
                    Some(item_id.clone())
                } else {
                    None
                }
            }
        };
        if let Some(item_id) = finished_item {
            self.status = AuditionStatus::Idle;
            Ok(Some(EmittedBrowserEvent::StopAudition { item_id }))
        } else {
            Ok(None)
        }
    }
}

fn db_to_linear_scale(db: f32) -> f32 {
    let clamped = db.clamp(MIN_AUDITION_VOLUME_DB, MAX_AUDITION_VOLUME_DB);
    10.0_f32.powf(clamped / 20.0)
}
