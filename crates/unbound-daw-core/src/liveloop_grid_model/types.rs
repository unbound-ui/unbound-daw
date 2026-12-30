use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::error::LiveLoopGridError;

pub const LIVELOOP_GRID_SCHEMA_VERSION: u32 = 1;
pub const LIVELOOP_GRID_EXTRA_FIELD_KEY: &str = "liveloop_grid_model_v1";
pub const LIVELOOP_MAX_TRACKS: usize = 16;
pub const LIVELOOP_MAX_SCENES: usize = 32;
pub const LIVELOOP_MAX_FOLLOW_CHAIN: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LoopQuantizeGrid {
    Immediate,
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    Bar1,
    Bar2,
    Bar4,
    Bar8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoopClipState {
    Empty,
    Armed,
    Recording,
    Overdubbing,
    Playing,
    QueuedPlay,
    QueuedStop,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FollowActionKind {
    None,
    Stop,
    PlayAgain,
    NextScene,
    PrevScene,
    JumpToScene,
    ToggleReverse,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FollowActionRule {
    pub trigger_after_cycles: u16,
    pub primary_action: FollowActionKind,
    pub primary_target_scene: Option<String>,
    pub secondary_action: FollowActionKind,
    pub secondary_target_scene: Option<String>,
    pub secondary_chance_pct: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoopClipSlot {
    pub clip_id: String,
    pub display_name: String,
    pub bars: u16,
    pub quantize: LoopQuantizeGrid,
    pub feedback_db: f32,
    pub reverse: bool,
    pub state: LoopClipState,
    pub choke_group: Option<String>,
    pub follow_action: Option<FollowActionRule>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoopTrackSpec {
    pub track_id: String,
    pub display_name: String,
    pub color_slot: u8,
    pub armed: bool,
    pub muted: bool,
    pub soloed: bool,
    pub monitor_through: bool,
    pub choke_group: Option<String>,
    pub gain_db: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoopSceneSpec {
    pub scene_id: String,
    pub display_name: String,
    pub index: u32,
    pub override_bpm: Option<f32>,
    pub launch_quantize: LoopQuantizeGrid,
    pub slots: BTreeMap<String, LoopClipSlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveLoopWorkstation {
    pub schema_version: u32,
    pub session_id: String,
    pub master_bpm: f32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub global_quantize: LoopQuantizeGrid,
    pub tracks: Vec<LoopTrackSpec>,
    pub scenes: Vec<LoopSceneSpec>,
    pub active_scene_id: Option<String>,
    pub tags: BTreeSet<String>,
}

impl Default for LiveLoopWorkstation {
    fn default() -> Self {
        Self {
            schema_version: LIVELOOP_GRID_SCHEMA_VERSION,
            session_id: "default-liveloop-session".to_string(),
            master_bpm: 120.0,
            time_sig_num: 4,
            time_sig_den: 4,
            global_quantize: LoopQuantizeGrid::Bar1,
            tracks: Vec::new(),
            scenes: Vec::new(),
            active_scene_id: None,
            tags: BTreeSet::new(),
        }
    }
}

fn validate_bpm(bpm: f32) -> Result<(), LiveLoopGridError> {
    if !bpm.is_finite() || !(20.0..=300.0).contains(&bpm) {
        return Err(LiveLoopGridError::InvalidBpm {
            bpm: bpm.to_string(),
        });
    }
    Ok(())
}

impl LiveLoopWorkstation {
    pub fn validate(&self) -> Result<(), LiveLoopGridError> {
        if self.schema_version != LIVELOOP_GRID_SCHEMA_VERSION {
            return Err(LiveLoopGridError::SchemaVersionMismatch {
                expected: LIVELOOP_GRID_SCHEMA_VERSION,
                actual: self.schema_version,
            });
        }

        validate_bpm(self.master_bpm)?;

        if self.time_sig_num == 0 || !matches!(self.time_sig_den, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(LiveLoopGridError::InvalidTimeSignature {
                numerator: self.time_sig_num,
                denominator: self.time_sig_den,
            });
        }

        if self.tracks.len() > LIVELOOP_MAX_TRACKS {
            return Err(LiveLoopGridError::TooManyTracks {
                count: self.tracks.len(),
                max: LIVELOOP_MAX_TRACKS,
            });
        }

        if self.scenes.len() > LIVELOOP_MAX_SCENES {
            return Err(LiveLoopGridError::TooManyScenes {
                count: self.scenes.len(),
                max: LIVELOOP_MAX_SCENES,
            });
        }

        let mut track_ids = BTreeSet::new();
        for track in &self.tracks {
            if !track_ids.insert(track.track_id.as_str()) {
                return Err(LiveLoopGridError::DuplicateTrackId {
                    track_id: track.track_id.clone(),
                });
            }
        }

        let mut scene_ids = BTreeSet::new();
        for scene in &self.scenes {
            if !scene_ids.insert(scene.scene_id.as_str()) {
                return Err(LiveLoopGridError::DuplicateSceneId {
                    scene_id: scene.scene_id.clone(),
                });
            }
        }

        if let Some(active_scene_id) = &self.active_scene_id
            && !scene_ids.contains(active_scene_id.as_str())
        {
            return Err(LiveLoopGridError::UnknownScene {
                scene_id: active_scene_id.clone(),
            });
        }

        for scene in &self.scenes {
            if let Some(override_bpm) = scene.override_bpm {
                validate_bpm(override_bpm)?;
            }

            for (track_id, slot) in &scene.slots {
                if !track_ids.contains(track_id.as_str()) {
                    return Err(LiveLoopGridError::UnknownTrack {
                        track_id: track_id.clone(),
                    });
                }

                if !(1..=64).contains(&slot.bars) {
                    return Err(LiveLoopGridError::InvalidClipBars { bars: slot.bars });
                }

                if !slot.feedback_db.is_finite() || !(-60.0..=0.0).contains(&slot.feedback_db) {
                    return Err(LiveLoopGridError::InvalidFeedbackGain {
                        feedback_db: slot.feedback_db.to_string(),
                    });
                }

                if let Some(follow_action) = &slot.follow_action {
                    if let Some(target_scene) = &follow_action.primary_target_scene
                        && !scene_ids.contains(target_scene.as_str())
                    {
                        return Err(LiveLoopGridError::UnknownScene {
                            scene_id: target_scene.clone(),
                        });
                    }
                    if let Some(target_scene) = &follow_action.secondary_target_scene
                        && !scene_ids.contains(target_scene.as_str())
                    {
                        return Err(LiveLoopGridError::UnknownScene {
                            scene_id: target_scene.clone(),
                        });
                    }
                }
            }
        }

        Ok(())
    }
}
