use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::project_archive::{
    ArchiveManifestV2, ArchiveOptions, ArchiveSourceFormat, ArchiveSummary, MissingAssetDescriptor,
    ProjectArchiveMetadata, RelocationApplyReport, RelocationResolution, RelocationScanReport,
    apply_relocations, collect_all_and_save_archive, load_archive_or_legacy,
    load_project_archive_metadata, scan_relocation_candidates,
};
use unbound_daw_dsp::{AudioAssetStore, decode_audio_asset_wav_bytes};

use crate::bridge::ShellEngineBridge;
use crate::bridge::project_bundle::encode_pcm16_stereo_wav_bytes;
use crate::bridge::types::BridgeError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeArchiveSaveResult {
    pub path: PathBuf,
    pub manifest: ArchiveManifestV2,
    pub summary: ArchiveSummary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeArchiveLoadResult {
    pub source_format: ArchiveSourceFormat,
    pub metadata: ProjectArchiveMetadata,
    pub summary: ArchiveSummary,
    pub missing_assets: Vec<MissingAssetDescriptor>,
    pub loaded_asset_count: usize,
}

fn normalize_archive_save_path(path: &Path) -> PathBuf {
    if path.extension().and_then(|s| s.to_str()) == Some("udaw") || path.is_dir() {
        return path.to_path_buf();
    }
    let mut with_ext = path.as_os_str().to_os_string();
    with_ext.push(".udaw");
    PathBuf::from(with_ext)
}

impl ShellEngineBridge {
    pub fn project_archive_metadata(&self) -> Result<ProjectArchiveMetadata, BridgeError> {
        let project = self.host.bus().snapshot();
        load_project_archive_metadata(&project)
            .map_err(|err| BridgeError::InvalidParam(format!("读取工程元数据失败：{err}")))
    }

    pub fn update_project_archive_metadata(
        &mut self,
        metadata: &ProjectArchiveMetadata,
    ) -> Result<ProjectArchiveMetadata, BridgeError> {
        let normalized = metadata.normalized();
        normalized
            .validate()
            .map_err(|err| BridgeError::InvalidParam(format!("工程元数据校验失败：{err}")))?;
        let label = NonEmptyString::new("更新工程归档元数据")
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let tx = Transaction {
            id: self
                .allocator
                .allocate_transaction()
                .map_err(|err| BridgeError::InvalidParam(err.to_string()))?,
            actor: Actor::Human,
            label,
            commands: vec![Command::SetProjectArchiveMetadata {
                metadata: Box::new(normalized),
            }],
        };
        let _ = self.dispatch_transaction_impl(tx)?;
        self.project_archive_metadata()
    }

    pub fn collect_all_and_save_archive(
        &mut self,
        path: &Path,
        options: &ArchiveOptions,
    ) -> Result<BridgeArchiveSaveResult, BridgeError> {
        let target = normalize_archive_save_path(path);
        let project = self.host.bus().snapshot();
        let mut assets: BTreeMap<AudioAssetId, Vec<u8>> = BTreeMap::new();

        for &asset_id in project.audio_assets.keys() {
            if let Some(decoded) = self.audio_assets.get(asset_id) {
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

        let (manifest, summary) = collect_all_and_save_archive(&target, &project, &assets, options)
            .map_err(|err| BridgeError::ExportIo(format!("打包归档工程失败：{err}")))?;
        Ok(BridgeArchiveSaveResult {
            path: target,
            manifest,
            summary,
        })
    }

    pub fn load_project_archive(
        &mut self,
        path: &Path,
        lenient: bool,
    ) -> Result<BridgeArchiveLoadResult, BridgeError> {
        let loaded = load_archive_or_legacy(path, self.host.registry(), lenient)
            .map_err(|err| BridgeError::ExportIo(format!("打开工程归档失败：{err}")))?;

        let mut next_store = AudioAssetStore::new();
        let mut next_peaks = Vec::new();

        for (&asset_id, wav_bytes) in &loaded.assets {
            let decoded = decode_audio_asset_wav_bytes(asset_id, wav_bytes)
                .map_err(|err| BridgeError::InvalidParam(format!("解码工程音频素材失败：{err}")))?;
            next_peaks.push((asset_id, decoded.peaks.clone()));
            next_store.insert(Arc::new(decoded));
        }

        let loaded_asset_count = next_peaks.len();
        self.audio_assets = next_store;
        self.clear_and_rebuild_waveform_peak_cache(next_peaks);
        self.reload_project(loaded.outcome.project)?;

        Ok(BridgeArchiveLoadResult {
            source_format: loaded.source_format,
            metadata: loaded.metadata,
            summary: loaded.summary,
            missing_assets: loaded.missing_assets,
            loaded_asset_count,
        })
    }

    pub fn scan_missing_asset_candidates(
        &self,
        missing: &[MissingAssetDescriptor],
        search_dirs: &[PathBuf],
    ) -> Result<RelocationScanReport, BridgeError> {
        scan_relocation_candidates(missing, search_dirs)
            .map_err(|err| BridgeError::ExportIo(format!("扫描缺失音频素材失败：{err}")))
    }

    pub fn apply_missing_asset_relocations(
        &mut self,
        missing: &[MissingAssetDescriptor],
        scan_report: Option<&RelocationScanReport>,
        resolutions: &BTreeMap<AudioAssetId, RelocationResolution>,
    ) -> Result<RelocationApplyReport, BridgeError> {
        let mut project = (*self.host.bus().snapshot()).clone();
        let mut raw_assets: BTreeMap<AudioAssetId, Vec<u8>> = BTreeMap::new();
        for &asset_id in project.audio_assets.keys() {
            if let Some(decoded) = self.audio_assets.get(asset_id) {
                raw_assets.insert(
                    asset_id,
                    encode_pcm16_stereo_wav_bytes(
                        decoded.sample_rate_hz,
                        &decoded.left,
                        &decoded.right,
                    ),
                );
            }
        }

        let report = apply_relocations(
            &mut project,
            &mut raw_assets,
            missing,
            scan_report,
            resolutions,
        )
        .map_err(|err| BridgeError::ExportIo(format!("应用素材重定位失败：{err}")))?;

        let mut next_store = AudioAssetStore::new();
        let mut next_peaks = Vec::new();
        for (&asset_id, wav_bytes) in &raw_assets {
            let decoded = decode_audio_asset_wav_bytes(asset_id, wav_bytes)
                .map_err(|err| BridgeError::InvalidParam(format!("解码重定位音频失败：{err}")))?;
            next_peaks.push((asset_id, decoded.peaks.clone()));
            next_store.insert(Arc::new(decoded));
        }

        self.audio_assets = next_store;
        self.clear_and_rebuild_waveform_peak_cache(next_peaks);
        self.reload_project(project)?;
        Ok(report)
    }
}
