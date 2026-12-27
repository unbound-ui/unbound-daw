use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::GainDb;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, Tick, TickDuration};
use unbound_daw_dsp::decode_audio_asset_wav;

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::BridgeError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioClipImportResult {
    pub asset_id: u64,
    pub clip_id: u64,
    pub track_id: u64,
    pub name: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub duration_ticks: u64,
}

impl ShellEngineBridge {
    pub(crate) fn import_audio_clip_wav_impl(
        &mut self,
        track_id: TrackId,
        path: &Path,
        start_tick: u64,
    ) -> Result<AudioClipImportResult, BridgeError> {
        let project = self.host.bus().snapshot();
        if !project.tracks.contains_key(&track_id) {
            return Err(BridgeError::InvalidParam("目标音轨不存在".to_string()));
        }

        let mut allocator = project.id_allocator.clone();
        let asset_id = allocator
            .allocate_audio_asset()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let clip_id = allocator
            .allocate_audio_clip()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let tx_id = allocator
            .allocate_transaction()
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        let decoded = decode_audio_asset_wav(asset_id, path)
            .map_err(|err| BridgeError::InvalidParam(format!("解码音频片段失败：{err}")))?;
        let frame_count = decoded.frame_count();
        let sample_rate_hz = decoded.sample_rate_hz;
        let channels = decoded.original_channels;
        let asset_sr = SampleRate::new(sample_rate_hz)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let duration_tick = project
            .timebase
            .sample_to_tick(SampleFrame::new(frame_count), asset_sr, RoundingMode::Ceil)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let duration_ticks = duration_tick.get().max(1);
        let duration = TickDuration::new(duration_ticks)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;

        let file_stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("音频片段");
        let name = NonEmptyString::new(file_stem)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let relative_path = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("audio.wav")
            .to_string();

        let asset = AudioAssetRef {
            id: asset_id,
            name: name.clone(),
            relative_path,
            sample_rate_hz,
            channels,
            frame_count,
            content_fnv1a_64: decoded.content_fnv1a_64,
            extra_fields: BTreeMap::new(),
        };
        let clip = AudioClip {
            id: clip_id,
            asset_id,
            name: name.clone(),
            start: Tick::new(start_tick),
            duration,
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: Default::default(),
            stretch_ratio_milli: Default::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        };

        let label = NonEmptyString::new("导入音频片段")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let tx = Transaction {
            id: tx_id,
            actor: Actor::Human,
            label,
            commands: vec![
                Command::RegisterAudioAsset { asset },
                Command::AddAudioClip { track_id, clip },
            ],
        };

        let peaks = decoded.peaks.clone();
        if let Ok(raw_bytes) = std::fs::read(path) {
            self.audio_asset_raw_bytes.insert(asset_id, raw_bytes);
        }
        self.audio_assets.insert(Arc::new(decoded));
        self.waveform_peaks.insert(asset_id, peaks);

        let registry = self.host.registry().clone();
        let _ = self.host.bus_mut().dispatch(tx, &registry)?;
        self.allocator = allocator;
        self.last_actor = Some(Actor::Human);
        self.sync_after_mutation(true, true)?;

        Ok(AudioClipImportResult {
            asset_id: asset_id.get(),
            clip_id: clip_id.get(),
            track_id: track_id.get(),
            name: file_stem.to_string(),
            sample_rate_hz,
            channels,
            frame_count,
            duration_ticks,
        })
    }
}
