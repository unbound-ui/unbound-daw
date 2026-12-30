use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;
use std::sync::Arc;

use serde_json::json;
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::bus::{Actor, Command};
use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_core::model::GainDb;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{Tick, TickDuration};
use unbound_daw_dsp::{DecodedAudioAsset, DspNodeRegistry};

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::{BridgeError, EngineSnapshot};
use crate::views::piano_roll_expr::{PianoRollExprAction, PianoRollExprState};
use crate::views::timeline_elastic::{
    EXTRA_FIELD_FADE_IN_CURVATURE, EXTRA_FIELD_FADE_OUT_CURVATURE, EXTRA_FIELD_TRANSIENTS_TICKS,
    EXTRA_FIELD_WARP_ANCHORS, ElasticClipOverlayModel, TimelineElasticAction, TimelineElasticState,
    WarpAnchorPoint,
};
use crate::views::viewmodel::FrameInvalidationTracker;

impl ShellEngineBridge {
    pub(crate) fn execute_piano_roll_expr_action_impl(
        &mut self,
        expr_state: &mut PianoRollExprState,
        track_id: TrackId,
        clip_id: ClipId,
        selected_notes: &mut BTreeSet<NoteId>,
        action: PianoRollExprAction,
    ) -> Result<bool, BridgeError> {
        let registry = DspNodeRegistry::new();
        let changed = expr_state
            .execute_action_on_bus(
                self.host.bus_mut(),
                &registry,
                track_id,
                clip_id,
                selected_notes,
                &action,
            )
            .map_err(BridgeError::Bus)?;
        if changed {
            self.last_actor = Some(Actor::Human);
            self.sync_after_mutation(true, false)?;
        }
        Ok(changed)
    }

    pub(crate) fn execute_timeline_elastic_action_impl(
        &mut self,
        elastic_state: &mut TimelineElasticState,
        model: &ElasticClipOverlayModel,
        action: TimelineElasticAction,
        invalidation: &mut FrameInvalidationTracker,
    ) -> Result<bool, BridgeError> {
        let registry = DspNodeRegistry::new();
        let changed = elastic_state
            .execute_action_on_bus(self.host.bus_mut(), &registry, model, action, invalidation)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        if changed {
            self.last_actor = Some(Actor::Human);
            self.sync_after_mutation(true, false)?;
        }
        Ok(changed)
    }

    pub(crate) fn seed_elastic_demo_clip_impl(
        &mut self,
        track_id: TrackId,
        actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        let sr = self.sample_rate.get();
        let frame_count = (sr as usize) * 2;
        let mut left = Vec::with_capacity(frame_count);
        let mut right = Vec::with_capacity(frame_count);
        let beat_frames = (sr as usize / 2).max(1);
        for i in 0..frame_count {
            let t = i as f32 / sr as f32;
            let phase_in_beat = (i % beat_frames) as f32 / beat_frames as f32;
            let env = (-phase_in_beat * 7.5).exp();
            let base = (TAU * 220.0 * t).sin() * 0.42 + (TAU * 440.0 * t).sin() * 0.18;
            let harmonic = (TAU * 330.0 * t).sin() * 0.22;
            left.push((base * env).clamp(-0.95, 0.95));
            right.push(((base * 0.85 + harmonic) * env).clamp(-0.95, 0.95));
        }

        let asset_id = self
            .allocator
            .allocate_audio_asset()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let clip_id = self
            .allocator
            .allocate_audio_clip()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        let decoded = DecodedAudioAsset::from_stereo_samples(
            asset_id,
            sr,
            2,
            left,
            right,
            0x004D_3245_4C41_5354,
        );
        let peaks = decoded.peaks.clone();
        self.audio_assets.insert(Arc::new(decoded));
        self.insert_waveform_peaks_lru(asset_id, peaks);

        let asset_ref = AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("弹性节奏采样")
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            relative_path: "builtin/elastic-demo-loop.wav".to_string(),
            sample_rate_hz: sr,
            channels: 2,
            frame_count: frame_count as u64,
            content_fnv1a_64: 0x004D_3245_4C41_5354,
            extra_fields: BTreeMap::new(),
        };

        let mut extra_fields = BTreeMap::new();
        extra_fields.insert(EXTRA_FIELD_FADE_IN_CURVATURE.to_string(), json!(0.25));
        extra_fields.insert(EXTRA_FIELD_FADE_OUT_CURVATURE.to_string(), json!(-0.2));
        extra_fields.insert(
            EXTRA_FIELD_TRANSIENTS_TICKS.to_string(),
            json!([480u64, 960u64, 1440u64]),
        );
        let anchors = vec![
            WarpAnchorPoint {
                id: 1,
                source_tick: 480,
                target_tick: 520,
                locked: true,
            },
            WarpAnchorPoint {
                id: 2,
                source_tick: 960,
                target_tick: 1040,
                locked: false,
            },
            WarpAnchorPoint {
                id: 3,
                source_tick: 1440,
                target_tick: 1500,
                locked: false,
            },
        ];
        if let Ok(val) = serde_json::to_value(&anchors) {
            extra_fields.insert(EXTRA_FIELD_WARP_ANCHORS.to_string(), val);
        }

        let clip = AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new("弹性节奏片段")
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            start: Tick::new(0),
            duration: TickDuration::new(1920)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            source_offset_frames: 0,
            gain_db: GainDb::new(-3.0).map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            fade_in_ticks: 240,
            fade_out_ticks: 240,
            fade_curve: AudioFadeCurve::EqualPower,
            muted: false,
            stretch_mode: AudioStretchMode::Wsola,
            stretch_ratio_milli: StretchRatioMilli::new(1050)
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            source_bpm_milli: None,
            extra_fields,
        };

        self.dispatch_single_command(
            actor,
            "注册弹性音频素材",
            Command::RegisterAudioAsset { asset: asset_ref },
        )?;
        self.dispatch_single_command(
            actor,
            "添加弹性音频片段",
            Command::AddAudioClip { track_id, clip },
        )?;
        self.sync_after_mutation(true, false)?;
        Ok(self.build_snapshot())
    }
}
