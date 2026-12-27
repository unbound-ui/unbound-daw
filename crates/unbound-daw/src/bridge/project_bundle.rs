use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use unbound_daw_core::bundle::{
    LoadedProjectBundle, ProjectBundleManifest, load_project_bundle_lenient, save_project_bundle,
};
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_dsp::{AudioAssetStore, decode_audio_asset_wav_bytes};

use crate::bridge::ShellEngineBridge;
use crate::bridge::types::BridgeError;

pub(crate) fn encode_pcm16_stereo_wav_bytes(
    sample_rate_hz: u32,
    left: &[f32],
    right: &[f32],
) -> Vec<u8> {
    let frames = left.len().min(right.len());
    let data_bytes = (frames * 4) as u32;
    let riff_size = 36_u32.saturating_add(data_bytes);
    let byte_rate = sample_rate_hz.saturating_mul(4);
    let mut out = Vec::with_capacity(44 + frames * 4);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&2_u16.to_le_bytes());
    out.extend_from_slice(&sample_rate_hz.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&4_u16.to_le_bytes());
    out.extend_from_slice(&16_u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for i in 0..frames {
        let l = (left[i].clamp(-1.0, 1.0) * 32_767.0).round() as i16;
        let r = (right[i].clamp(-1.0, 1.0) * 32_767.0).round() as i16;
        out.extend_from_slice(&l.to_le_bytes());
        out.extend_from_slice(&r.to_le_bytes());
    }
    out
}

fn normalize_bundle_save_path(path: &Path) -> PathBuf {
    if path.extension().and_then(|s| s.to_str()) == Some("udaw") || path.is_dir() {
        return path.to_path_buf();
    }
    let mut with_ext = path.as_os_str().to_os_string();
    with_ext.push(".udaw");
    PathBuf::from(with_ext)
}

impl ShellEngineBridge {
    pub(crate) fn save_project_bundle_impl(
        &mut self,
        path: &Path,
    ) -> Result<(PathBuf, ProjectBundleManifest), BridgeError> {
        let target = normalize_bundle_save_path(path);
        let project = self.host.bus().snapshot();
        let mut assets: BTreeMap<AudioAssetId, Vec<u8>> = BTreeMap::new();

        for &asset_id in project.audio_assets.keys() {
            if let Some(raw) = self.audio_asset_raw_bytes.get(&asset_id) {
                assets.insert(asset_id, raw.clone());
            } else if let Some(decoded) = self.audio_assets.get(asset_id) {
                let encoded = encode_pcm16_stereo_wav_bytes(
                    decoded.sample_rate_hz,
                    &decoded.left,
                    &decoded.right,
                );
                assets.insert(asset_id, encoded);
            } else {
                return Err(BridgeError::ExportIo(format!(
                    "工程引用了音频素材 {} 但内存缓存缺失",
                    asset_id.get()
                )));
            }
        }

        let manifest = save_project_bundle(&target, &project, &assets)
            .map_err(|err| BridgeError::ExportIo(format!("保存工程包失败：{err}")))?;
        Ok((target, manifest))
    }

    pub(crate) fn load_project_bundle_impl(
        &mut self,
        path: &Path,
    ) -> Result<LoadedProjectBundle, BridgeError> {
        let loaded = load_project_bundle_lenient(path, self.host.registry())
            .map_err(|err| BridgeError::ExportIo(format!("打开工程包失败：{err}")))?;

        let mut next_store = AudioAssetStore::new();
        let mut next_peaks = BTreeMap::new();
        let mut next_raw = BTreeMap::new();

        for (&asset_id, wav_bytes) in &loaded.assets {
            let decoded = decode_audio_asset_wav_bytes(asset_id, wav_bytes)
                .map_err(|err| BridgeError::InvalidParam(format!("解码工程音频素材失败：{err}")))?;
            next_peaks.insert(asset_id, decoded.peaks.clone());
            next_store.insert(Arc::new(decoded));
            next_raw.insert(asset_id, wav_bytes.clone());
        }

        self.audio_assets = next_store;
        self.waveform_peaks = next_peaks;
        self.audio_asset_raw_bytes = next_raw;
        self.reload_project(loaded.outcome.project.clone())?;
        Ok(loaded)
    }
}
