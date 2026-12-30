use super::error::LiveLoopGridError;
use super::types::{
    LIVELOOP_GRID_EXTRA_FIELD_KEY, LiveLoopWorkstation, LoopClipSlot, LoopSceneSpec, LoopTrackSpec,
};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

fn normalize_f32(value: f32) -> f32 {
    if value == 0.0 { 0.0 } else { value }
}

fn normalize_slot(slot: &LoopClipSlot) -> LoopClipSlot {
    LoopClipSlot {
        clip_id: slot.clip_id.clone(),
        display_name: slot.display_name.clone(),
        bars: slot.bars,
        quantize: slot.quantize,
        feedback_db: normalize_f32(slot.feedback_db),
        reverse: slot.reverse,
        state: slot.state,
        choke_group: slot.choke_group.clone(),
        follow_action: slot.follow_action.clone(),
    }
}

fn normalize_track(track: &LoopTrackSpec) -> LoopTrackSpec {
    LoopTrackSpec {
        track_id: track.track_id.clone(),
        display_name: track.display_name.clone(),
        color_slot: track.color_slot,
        armed: track.armed,
        muted: track.muted,
        soloed: track.soloed,
        monitor_through: track.monitor_through,
        choke_group: track.choke_group.clone(),
        gain_db: normalize_f32(track.gain_db),
    }
}

fn normalize_scene(scene: &LoopSceneSpec) -> LoopSceneSpec {
    let slots = scene
        .slots
        .iter()
        .map(|(track_id, slot)| (track_id.clone(), normalize_slot(slot)))
        .collect();

    LoopSceneSpec {
        scene_id: scene.scene_id.clone(),
        display_name: scene.display_name.clone(),
        index: scene.index,
        override_bpm: scene.override_bpm.map(normalize_f32),
        launch_quantize: scene.launch_quantize,
        slots,
    }
}

fn normalize_workstation(workstation: &LiveLoopWorkstation) -> LiveLoopWorkstation {
    LiveLoopWorkstation {
        schema_version: workstation.schema_version,
        session_id: workstation.session_id.clone(),
        master_bpm: normalize_f32(workstation.master_bpm),
        time_sig_num: workstation.time_sig_num,
        time_sig_den: workstation.time_sig_den,
        global_quantize: workstation.global_quantize,
        tracks: workstation.tracks.iter().map(normalize_track).collect(),
        scenes: workstation.scenes.iter().map(normalize_scene).collect(),
        active_scene_id: workstation.active_scene_id.clone(),
        tags: workstation.tags.clone(),
    }
}

impl LiveLoopWorkstation {
    pub fn to_canonical_json(&self) -> Result<String, LiveLoopGridError> {
        self.validate()?;
        let normalized = normalize_workstation(self);
        serde_json::to_string(&normalized).map_err(|err| LiveLoopGridError::CodecFailure {
            reason: err.to_string(),
        })
    }

    pub fn from_canonical_json(input: &str) -> Result<Self, LiveLoopGridError> {
        let workstation: Self =
            serde_json::from_str(input).map_err(|err| LiveLoopGridError::CodecFailure {
                reason: err.to_string(),
            })?;
        workstation.validate()?;
        Ok(workstation)
    }

    pub fn fnv1a_digest(&self) -> Result<u64, LiveLoopGridError> {
        let canonical = self.to_canonical_json()?;
        let mut hash = FNV1A_OFFSET_BASIS;
        for byte in canonical.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        Ok(hash)
    }

    pub fn extract_extra_fields_json(&self) -> Result<(String, String), LiveLoopGridError> {
        let canonical = self.to_canonical_json()?;
        Ok((LIVELOOP_GRID_EXTRA_FIELD_KEY.to_string(), canonical))
    }
}
