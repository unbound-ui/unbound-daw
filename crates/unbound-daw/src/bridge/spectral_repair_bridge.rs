use thiserror::Error;
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::model::Project;
use unbound_daw_core::spectral_repair::{
    MAX_HISTORY_SNAPSHOTS, RepairOpId, SpectralRepairDocument, SpectralRepairError,
    SpectralRepairHistoryStack, SpectralRepairOpKind, SpectralRepairOperation,
    SpectralSelectionShape, active_operations, append_operation, harmonic_partial_frequencies,
    load_spectral_repair, remove_operation, save_spectral_repair, selection_bounding_box,
    set_operation_enabled, validate_selection,
};
use unbound_daw_dsp::audio_restoration_dsp::{
    AudioRestorationRack, DeClickConfig, DeClipConfig, DeHumConfig, NoiseFingerprint,
    RestorationDspError, RestorationRackTelemetry, SpectralDeNoiseConfig,
};
use unbound_daw_dsp::spectral_inpaint_dsp::{
    InpaintFftSize, InpaintMode, InpaintOverlapFactor, InpaintTelemetrySnapshot, InpaintWindowKind,
    MAX_INPAINT_BINS, SpectralInpaintConfig, SpectralInpaintEngine, SpectralInpaintError,
};

pub const COPY_INITIAL_HISTORY: &str = "初始状态";
pub const COPY_STATUS_READY: &str = "音频修复桥接已就绪";
pub const COPY_STATUS_SELECTION_APPLIED: &str = "已应用频谱擦除选区并同步掩码";
pub const COPY_STATUS_OPERATION_TOGGLED: &str = "已更新频谱修复操作启用状态";
pub const COPY_STATUS_OPERATION_REMOVED: &str = "已移除指定的频谱修复操作";
pub const COPY_STATUS_PARAMS_SYNCED: &str = "已同步去噪与去削波修复参数";
pub const COPY_STATUS_DECLIP_SYNCED: &str = "已同步去削波修复参数";
pub const COPY_STATUS_DENOISE_SYNCED: &str = "已同步频谱智能降噪参数";
pub const COPY_STATUS_DECLICK_SYNCED: &str = "已同步去咔嗒修复参数";
pub const COPY_STATUS_DEHUM_SYNCED: &str = "已同步交流哼声消除参数";
pub const COPY_STATUS_UNDONE: &str = "已撤销上一步频谱修复操作";
pub const COPY_STATUS_REDONE: &str = "已重做频谱修复操作";
pub const COPY_STATUS_HISTORY_JUMPED: &str = "已跳转至指定修复历史节点";
pub const COPY_STATUS_FINGERPRINT_LOADED: &str = "已加载噪声指纹配置";
pub const COPY_STATUS_FINGERPRINT_EXPORTED: &str = "已导出当前噪声指纹配置";
pub const COPY_STATUS_PROJECT_SAVED: &str = "已将频谱修复文档保存至工程";
pub const COPY_STATUS_PROJECT_LOADED: &str = "已从工程加载频谱修复文档";
pub const COPY_SELECTION_RECT: &str = "矩形频谱选区";
pub const COPY_SELECTION_LASSO: &str = "自由套索选区";
pub const COPY_SELECTION_HARMONIC: &str = "谐波梳状选区";
pub const COPY_OP_ATTENUATE: &str = "频谱衰减";
pub const COPY_OP_REPLACE: &str = "邻域内插替换";
pub const COPY_OP_FILL: &str = "周围纹理填补";
pub const COPY_OP_CLONE: &str = "图案克隆印章";
pub const COPY_MODULE_DE_CLICK: &str = "去咔嗒与炒豆声";
pub const COPY_MODULE_DE_CLIP: &str = "去削波修复";
pub const COPY_MODULE_DE_HUM: &str = "交流哼声消除";
pub const COPY_MODULE_DE_NOISE: &str = "频谱智能降噪";

#[derive(Debug, Error)]
pub enum SpectralRepairBridgeError {
    #[error("核心频谱修复模型错误：{0}")]
    Core(#[from] SpectralRepairError),
    #[error("频谱擦除引擎错误：{0}")]
    Inpaint(#[from] SpectralInpaintError),
    #[error("音频修复机架错误：{0}")]
    Restoration(#[from] RestorationDspError),
    #[error("不支持的 FFT 窗长：{0}")]
    UnsupportedFftSize(u32),
    #[error("操作标签不能为空")]
    EmptyOperationLabel,
    #[error("历史状态缺失，无法完成桥接同步")]
    MissingCurrentDocument,
    #[error("掩码缓冲长度不足：需要 {required}，实际 {actual}")]
    MaskBufferTooSmall { required: usize, actual: usize },
    #[error("立体声缓冲长度不一致：左声道 {left}，右声道 {right}")]
    StereoLengthMismatch { left: usize, right: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestorationParamSync {
    pub de_click: DeClickConfig,
    pub de_clip: DeClipConfig,
    pub de_hum: DeHumConfig,
    pub de_noise: SpectralDeNoiseConfig,
}

impl Default for RestorationParamSync {
    fn default() -> Self {
        Self {
            de_click: DeClickConfig::default(),
            de_clip: DeClipConfig::default(),
            de_hum: DeHumConfig::default(),
            de_noise: SpectralDeNoiseConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpectralRepairHistoryItemVm {
    pub index: usize,
    pub label_zh: String,
    pub is_current: bool,
    pub operation_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectralRepairBridgeSnapshot {
    pub status_zh: &'static str,
    pub active_operation_count: usize,
    pub total_operation_count: usize,
    pub active_mask_bin_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    pub history_len: usize,
    pub history_capacity: usize,
    pub current_history_label_zh: String,
    pub de_clip_enabled: bool,
    pub de_clip_threshold_linear: f64,
    pub de_noise_enabled: bool,
    pub de_noise_reduction_db: f64,
    pub de_noise_learn_mode: bool,
    pub de_click_enabled: bool,
    pub de_hum_enabled: bool,
    pub last_inpaint_telemetry: InpaintTelemetrySnapshot,
    pub last_rack_telemetry: RestorationRackTelemetry,
}

pub fn fft_size_from_u32(fft_size: u32) -> Result<InpaintFftSize, SpectralRepairBridgeError> {
    match fft_size {
        512 => Ok(InpaintFftSize::Size512),
        1024 => Ok(InpaintFftSize::Size1024),
        2048 => Ok(InpaintFftSize::Size2048),
        4096 => Ok(InpaintFftSize::Size4096),
        other => Err(SpectralRepairBridgeError::UnsupportedFftSize(other)),
    }
}

#[must_use]
pub const fn selection_type_label_zh(selection: &SpectralSelectionShape) -> &'static str {
    match selection {
        SpectralSelectionShape::Rectangle { .. } => COPY_SELECTION_RECT,
        SpectralSelectionShape::FreeLasso { .. } => COPY_SELECTION_LASSO,
        SpectralSelectionShape::HarmonicComb { .. } => COPY_SELECTION_HARMONIC,
    }
}

#[must_use]
pub const fn op_kind_label_zh(kind: &SpectralRepairOpKind) -> &'static str {
    match kind {
        SpectralRepairOpKind::Attenuate { .. } => COPY_OP_ATTENUATE,
        SpectralRepairOpKind::ReplaceInterpolate { .. } => COPY_OP_REPLACE,
        SpectralRepairOpKind::NeighborhoodFill { .. } => COPY_OP_FILL,
        SpectralRepairOpKind::PatternCloneStamp { .. } => COPY_OP_CLONE,
    }
}

#[must_use]
pub fn map_op_kind_to_inpaint_params(kind: &SpectralRepairOpKind) -> (InpaintMode, f64, f64) {
    match kind {
        SpectralRepairOpKind::Attenuate { gain_db, .. } => {
            (InpaintMode::Attenuate, gain_db.clamp(-120.0, 0.0), 1.0)
        }
        SpectralRepairOpKind::ReplaceInterpolate { .. } => {
            (InpaintMode::ReplaceInterpolate, -36.0, 1.0)
        }
        SpectralRepairOpKind::NeighborhoodFill { blend, .. } => (
            InpaintMode::ReplaceInterpolate,
            -36.0,
            blend.clamp(0.0, 1.0),
        ),
        SpectralRepairOpKind::PatternCloneStamp { blend, .. } => {
            (InpaintMode::PatternClone, -36.0, blend.clamp(0.0, 1.0))
        }
    }
}

pub fn rasterize_selection_bin_mask(
    selection: &SpectralSelectionShape,
    sample_rate_hz: f64,
    fft_size: InpaintFftSize,
    out_mask: &mut [f32],
) -> Result<usize, SpectralRepairBridgeError> {
    validate_selection(selection)?;
    let num_bins = fft_size.num_bins();
    if out_mask.len() < num_bins {
        return Err(SpectralRepairBridgeError::MaskBufferTooSmall {
            required: num_bins,
            actual: out_mask.len(),
        });
    }
    let bin_hz = sample_rate_hz / fft_size.as_usize() as f64;
    if !bin_hz.is_finite() || bin_hz <= 0.0 {
        return Err(SpectralRepairBridgeError::Restoration(
            RestorationDspError::InvalidSampleRate(sample_rate_hz),
        ));
    }
    let mut marked = 0_usize;
    match selection {
        SpectralSelectionShape::Rectangle {
            low_hz, high_hz, ..
        } => {
            marked += mark_frequency_band(out_mask, num_bins, bin_hz, *low_hz, *high_hz);
        }
        SpectralSelectionShape::FreeLasso { .. } => {
            let (_, _, low_hz, high_hz) = selection_bounding_box(selection)?;
            marked += mark_frequency_band(out_mask, num_bins, bin_hz, low_hz, high_hz);
        }
        SpectralSelectionShape::HarmonicComb {
            fundamental_hz,
            partial_count,
            bandwidth_cents,
            ..
        } => {
            let bands =
                harmonic_partial_frequencies(*fundamental_hz, *partial_count, *bandwidth_cents)?;
            for (low_hz, high_hz) in bands {
                marked += mark_frequency_band(out_mask, num_bins, bin_hz, low_hz, high_hz);
            }
        }
    }
    Ok(marked)
}

fn mark_frequency_band(
    out_mask: &mut [f32],
    num_bins: usize,
    bin_hz: f64,
    low_hz: f64,
    high_hz: f64,
) -> usize {
    let low_bin = (low_hz / bin_hz).floor().max(0.0) as usize;
    let high_bin = (high_hz / bin_hz).ceil().max(0.0) as usize;
    let clamped_low = low_bin.min(num_bins.saturating_sub(1));
    let clamped_high = high_bin.min(num_bins.saturating_sub(1));
    let mut newly_marked = 0_usize;
    let mut bin = clamped_low;
    while bin <= clamped_high {
        if out_mask[bin] == 0.0 {
            newly_marked = newly_marked.saturating_add(1);
        }
        out_mask[bin] = 1.0;
        bin = bin.saturating_add(1);
    }
    newly_marked
}

fn count_active_bins(mask: &[f32], num_bins: usize) -> usize {
    let end = mask.len().min(num_bins);
    let mut count = 0_usize;
    for &weight in &mask[..end] {
        if weight > 0.0 {
            count = count.saturating_add(1);
        }
    }
    count
}

#[derive(Debug, Clone)]
pub struct SpectralRepairBridge {
    history: SpectralRepairHistoryStack,
    inpaint_engine: SpectralInpaintEngine,
    restoration_rack: AudioRestorationRack,
    params: RestorationParamSync,
    active_mask_bins: Vec<f32>,
    last_inpaint_telemetry: InpaintTelemetrySnapshot,
    last_rack_telemetry: RestorationRackTelemetry,
    status_zh: &'static str,
}

impl SpectralRepairBridge {
    pub fn new(
        asset_id: AudioAssetId,
        duration_ms: f64,
        sample_rate_hz: u32,
        fft_size: u32,
        hop_size: u32,
    ) -> Result<Self, SpectralRepairBridgeError> {
        let inpaint_fft = fft_size_from_u32(fft_size)?;
        let doc =
            SpectralRepairDocument::new(asset_id, duration_ms, sample_rate_hz, fft_size, hop_size);
        let history = SpectralRepairHistoryStack::new(doc)?;
        let inpaint_cfg = SpectralInpaintConfig {
            sample_rate_hz: f64::from(sample_rate_hz),
            fft_size: inpaint_fft,
            window_kind: InpaintWindowKind::RootHann,
            overlap: InpaintOverlapFactor::X4,
            mode: InpaintMode::ReplaceInterpolate,
            ..SpectralInpaintConfig::default()
        };
        let inpaint_engine = SpectralInpaintEngine::new(inpaint_cfg)?;
        let restoration_rack = AudioRestorationRack::new(f64::from(sample_rate_hz))?;
        Ok(Self {
            history,
            inpaint_engine,
            restoration_rack,
            params: RestorationParamSync::default(),
            active_mask_bins: vec![0.0_f32; MAX_INPAINT_BINS],
            last_inpaint_telemetry: InpaintTelemetrySnapshot::default(),
            last_rack_telemetry: RestorationRackTelemetry::default(),
            status_zh: COPY_STATUS_READY,
        })
    }

    #[must_use]
    pub fn status_zh(&self) -> &'static str {
        self.status_zh
    }

    #[must_use]
    pub fn current_document(&self) -> Option<&SpectralRepairDocument> {
        self.history.current()
    }

    #[must_use]
    pub fn restoration_params(&self) -> &RestorationParamSync {
        &self.params
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn commit_erase_selection(
        &mut self,
        label_zh: impl Into<String>,
        selection: SpectralSelectionShape,
        kind: SpectralRepairOpKind,
    ) -> Result<RepairOpId, SpectralRepairBridgeError> {
        let label = label_zh.into();
        if label.trim().is_empty() {
            return Err(SpectralRepairBridgeError::EmptyOperationLabel);
        }
        validate_selection(&selection)?;
        let mut next_doc = self
            .history
            .current()
            .cloned()
            .ok_or(SpectralRepairBridgeError::MissingCurrentDocument)?;
        let op_id = next_doc.allocate_op_id();
        let operation = SpectralRepairOperation {
            id: op_id,
            label: label.clone(),
            enabled: true,
            selection,
            kind,
        };
        append_operation(&mut next_doc, operation)?;
        self.history.commit(label, next_doc)?;
        self.sync_inpaint_from_current_document()?;
        self.status_zh = COPY_STATUS_SELECTION_APPLIED;
        Ok(op_id)
    }

    pub fn set_operation_enabled(
        &mut self,
        id: RepairOpId,
        enabled: bool,
    ) -> Result<(), SpectralRepairBridgeError> {
        let mut next_doc = self
            .history
            .current()
            .cloned()
            .ok_or(SpectralRepairBridgeError::MissingCurrentDocument)?;
        set_operation_enabled(&mut next_doc, id, enabled)?;
        let label = if enabled {
            "启用频谱修复操作"
        } else {
            "停用频谱修复操作"
        };
        self.history.commit(label, next_doc)?;
        self.sync_inpaint_from_current_document()?;
        self.status_zh = COPY_STATUS_OPERATION_TOGGLED;
        Ok(())
    }

    pub fn remove_operation(
        &mut self,
        id: RepairOpId,
    ) -> Result<SpectralRepairOperation, SpectralRepairBridgeError> {
        let mut next_doc = self
            .history
            .current()
            .cloned()
            .ok_or(SpectralRepairBridgeError::MissingCurrentDocument)?;
        let removed = remove_operation(&mut next_doc, id)?;
        self.history
            .commit(COPY_STATUS_OPERATION_REMOVED, next_doc)?;
        self.sync_inpaint_from_current_document()?;
        self.status_zh = COPY_STATUS_OPERATION_REMOVED;
        Ok(removed)
    }

    pub fn undo(&mut self) -> Result<bool, SpectralRepairBridgeError> {
        if self.history.undo().is_none() {
            return Ok(false);
        }
        self.sync_inpaint_from_current_document()?;
        self.status_zh = COPY_STATUS_UNDONE;
        Ok(true)
    }

    pub fn redo(&mut self) -> Result<bool, SpectralRepairBridgeError> {
        if self.history.redo().is_none() {
            return Ok(false);
        }
        self.sync_inpaint_from_current_document()?;
        self.status_zh = COPY_STATUS_REDONE;
        Ok(true)
    }

    pub fn jump_history(&mut self, index: usize) -> Result<(), SpectralRepairBridgeError> {
        let _ = self.history.jump_to(index)?;
        self.sync_inpaint_from_current_document()?;
        self.status_zh = COPY_STATUS_HISTORY_JUMPED;
        Ok(())
    }

    pub fn sync_declick_config(
        &mut self,
        config: DeClickConfig,
    ) -> Result<(), SpectralRepairBridgeError> {
        config.validate()?;
        self.restoration_rack.set_de_click(config.clone())?;
        self.params.de_click = config;
        self.status_zh = COPY_STATUS_DECLICK_SYNCED;
        Ok(())
    }

    pub fn sync_declip_config(
        &mut self,
        config: DeClipConfig,
    ) -> Result<(), SpectralRepairBridgeError> {
        config.validate()?;
        self.restoration_rack.set_de_clip(config.clone())?;
        self.params.de_clip = config;
        self.status_zh = COPY_STATUS_DECLIP_SYNCED;
        Ok(())
    }

    pub fn sync_dehum_config(
        &mut self,
        config: DeHumConfig,
    ) -> Result<(), SpectralRepairBridgeError> {
        config.validate()?;
        self.restoration_rack.set_de_hum(config.clone())?;
        self.params.de_hum = config;
        self.status_zh = COPY_STATUS_DEHUM_SYNCED;
        Ok(())
    }

    pub fn sync_denoise_config(
        &mut self,
        config: SpectralDeNoiseConfig,
    ) -> Result<(), SpectralRepairBridgeError> {
        config.validate()?;
        self.restoration_rack.set_de_noise(config.clone())?;
        self.params.de_noise = config;
        self.status_zh = COPY_STATUS_DENOISE_SYNCED;
        Ok(())
    }

    pub fn sync_restoration_params(
        &mut self,
        params: &RestorationParamSync,
    ) -> Result<(), SpectralRepairBridgeError> {
        params.de_click.validate()?;
        params.de_clip.validate()?;
        params.de_hum.validate()?;
        params.de_noise.validate()?;
        self.restoration_rack
            .set_de_click(params.de_click.clone())?;
        self.restoration_rack.set_de_clip(params.de_clip.clone())?;
        self.restoration_rack.set_de_hum(params.de_hum.clone())?;
        self.restoration_rack
            .set_de_noise(params.de_noise.clone())?;
        self.params = params.clone();
        self.status_zh = COPY_STATUS_PARAMS_SYNCED;
        Ok(())
    }

    pub fn load_noise_fingerprint(
        &mut self,
        fingerprint: &NoiseFingerprint,
    ) -> Result<(), SpectralRepairBridgeError> {
        fingerprint.validate()?;
        self.restoration_rack.load_noise_fingerprint(fingerprint)?;
        self.status_zh = COPY_STATUS_FINGERPRINT_LOADED;
        Ok(())
    }

    #[must_use]
    pub fn export_noise_fingerprint(&mut self) -> NoiseFingerprint {
        self.status_zh = COPY_STATUS_FINGERPRINT_EXPORTED;
        self.restoration_rack.export_noise_fingerprint()
    }

    pub fn sync_inpaint_from_current_document(
        &mut self,
    ) -> Result<usize, SpectralRepairBridgeError> {
        let doc = self
            .history
            .current()
            .ok_or(SpectralRepairBridgeError::MissingCurrentDocument)?;
        let fft_size = fft_size_from_u32(doc.fft_size)?;
        let num_bins = fft_size.num_bins();
        self.active_mask_bins.fill(0.0);

        let active = active_operations(doc);
        let mut latest_mode = InpaintMode::ReplaceInterpolate;
        let mut latest_attenuation_db = -36.0_f64;
        let mut latest_wet_mix = 1.0_f64;

        for op in active {
            let _ = rasterize_selection_bin_mask(
                &op.selection,
                f64::from(doc.sample_rate_hz),
                fft_size,
                &mut self.active_mask_bins,
            )?;
            let (mode, attenuation_db, wet_mix) = map_op_kind_to_inpaint_params(&op.kind);
            latest_mode = mode;
            latest_attenuation_db = attenuation_db;
            latest_wet_mix = wet_mix;
        }

        let mut next_cfg = self.inpaint_engine.config().clone();
        next_cfg.sample_rate_hz = f64::from(doc.sample_rate_hz);
        next_cfg.fft_size = fft_size;
        next_cfg.mode = latest_mode;
        next_cfg.attenuation_db = latest_attenuation_db;
        next_cfg.wet_mix = latest_wet_mix;
        self.inpaint_engine.set_config(next_cfg)?;
        self.inpaint_engine
            .set_active_bin_mask(&self.active_mask_bins[..num_bins]);
        Ok(count_active_bins(&self.active_mask_bins, num_bins))
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), SpectralRepairBridgeError> {
        if left.len() != right.len() {
            return Err(SpectralRepairBridgeError::StereoLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        self.last_inpaint_telemetry = self.inpaint_engine.process_block(left, right)?;
        self.last_rack_telemetry = self.restoration_rack.process_block(left, right)?;
        Ok(())
    }

    pub fn save_to_project(
        &mut self,
        project: &mut Project,
    ) -> Result<u64, SpectralRepairBridgeError> {
        let doc = self
            .history
            .current()
            .ok_or(SpectralRepairBridgeError::MissingCurrentDocument)?;
        let checksum = save_spectral_repair(project, doc)?;
        self.status_zh = COPY_STATUS_PROJECT_SAVED;
        Ok(checksum)
    }

    pub fn load_from_project(
        &mut self,
        project: &Project,
    ) -> Result<bool, SpectralRepairBridgeError> {
        let Some(doc) = load_spectral_repair(project)? else {
            return Ok(false);
        };
        let _ = fft_size_from_u32(doc.fft_size)?;
        self.history = SpectralRepairHistoryStack::new(doc)?;
        self.sync_inpaint_from_current_document()?;
        self.status_zh = COPY_STATUS_PROJECT_LOADED;
        Ok(true)
    }

    #[must_use]
    pub fn history_items(&self) -> Vec<SpectralRepairHistoryItemVm> {
        let entries = self.history.entries();
        let current_doc = self.history.current();
        let mut out = Vec::with_capacity(entries.len());
        for (index, entry) in entries.iter().enumerate() {
            let is_current = current_doc.is_some_and(|doc| std::ptr::eq(doc, &entry.snapshot));
            out.push(SpectralRepairHistoryItemVm {
                index,
                label_zh: entry.label_zh.clone(),
                is_current,
                operation_count: entry.snapshot.operations.len(),
            });
        }
        out
    }

    #[must_use]
    pub fn snapshot(&self) -> SpectralRepairBridgeSnapshot {
        let (active_operation_count, total_operation_count, active_mask_bin_count) =
            match self.history.current() {
                Some(doc) => {
                    let bins = fft_size_from_u32(doc.fft_size)
                        .map(|size| count_active_bins(&self.active_mask_bins, size.num_bins()))
                        .unwrap_or(0);
                    (active_operations(doc).len(), doc.operations.len(), bins)
                }
                None => (0, 0, 0),
            };
        let current_history_label_zh = self
            .history_items()
            .into_iter()
            .find(|item| item.is_current)
            .map(|item| item.label_zh)
            .unwrap_or_else(|| COPY_INITIAL_HISTORY.to_owned());

        SpectralRepairBridgeSnapshot {
            status_zh: self.status_zh,
            active_operation_count,
            total_operation_count,
            active_mask_bin_count,
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            history_len: self.history.entries().len(),
            history_capacity: MAX_HISTORY_SNAPSHOTS,
            current_history_label_zh,
            de_clip_enabled: self.params.de_clip.enabled,
            de_clip_threshold_linear: self.params.de_clip.threshold_linear,
            de_noise_enabled: self.params.de_noise.enabled,
            de_noise_reduction_db: self.params.de_noise.reduction_db,
            de_noise_learn_mode: self.params.de_noise.learn_mode,
            de_click_enabled: self.params.de_click.enabled,
            de_hum_enabled: self.params.de_hum.enabled,
            last_inpaint_telemetry: self.last_inpaint_telemetry.clone(),
            last_rack_telemetry: self.last_rack_telemetry,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::patch::NonEmptyString;
    use unbound_daw_core::spectral_repair::{InterpolationDirection, TimeFreqPoint};
    use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

    fn make_bridge() -> Result<SpectralRepairBridge, SpectralRepairBridgeError> {
        SpectralRepairBridge::new(AudioAssetId::new(1), 12_000.0, 48_000, 2048, 512)
    }

    fn make_project() -> Option<Project> {
        let name = NonEmptyString::new("频谱修复测试工程").ok()?;
        let bpm = BpmMilli::new(120_000).ok()?;
        let sig = TimeSignature::new(4, BeatUnit::Quarter).ok()?;
        Some(Project::new(name, Timebase::new(bpm, sig)))
    }

    #[test]
    fn test_bridge_initialization_defaults() -> Result<(), SpectralRepairBridgeError> {
        let bridge = make_bridge()?;
        let snap = bridge.snapshot();
        assert_eq!(snap.status_zh, COPY_STATUS_READY);
        assert_eq!(snap.active_operation_count, 0);
        assert_eq!(snap.active_mask_bin_count, 0);
        assert!(!snap.can_undo);
        assert!(!snap.can_redo);
        assert_eq!(snap.history_len, 1);
        assert_eq!(snap.history_capacity, MAX_HISTORY_SNAPSHOTS);
        assert_eq!(snap.current_history_label_zh, COPY_INITIAL_HISTORY);
        Ok(())
    }

    #[test]
    fn test_reject_unsupported_fft_size() {
        let result = SpectralRepairBridge::new(AudioAssetId::new(1), 5_000.0, 48_000, 3000, 512);
        assert!(matches!(
            result,
            Err(SpectralRepairBridgeError::UnsupportedFftSize(3000))
        ));
    }

    #[test]
    fn test_commit_rectangle_selection_updates_mask_and_mode()
    -> Result<(), SpectralRepairBridgeError> {
        let mut bridge = make_bridge()?;
        let selection = SpectralSelectionShape::Rectangle {
            start_ms: 100.0,
            end_ms: 600.0,
            low_hz: 1_000.0,
            high_hz: 2_000.0,
        };
        let kind = SpectralRepairOpKind::Attenuate {
            gain_db: -18.0,
            feather_ms: 10.0,
        };
        let op_id = bridge.commit_erase_selection("擦除高频嘶声", selection, kind)?;
        assert_eq!(op_id.0, 1);
        let snap = bridge.snapshot();
        assert_eq!(snap.status_zh, COPY_STATUS_SELECTION_APPLIED);
        assert_eq!(snap.active_operation_count, 1);
        assert!(snap.active_mask_bin_count > 0);
        assert!(snap.can_undo);
        assert!(!snap.can_redo);
        Ok(())
    }

    #[test]
    fn test_commit_lasso_and_harmonic_selections() -> Result<(), SpectralRepairBridgeError> {
        let mut bridge = make_bridge()?;
        let lasso = SpectralSelectionShape::FreeLasso {
            vertices: vec![
                TimeFreqPoint {
                    time_ms: 50.0,
                    freq_hz: 400.0,
                },
                TimeFreqPoint {
                    time_ms: 250.0,
                    freq_hz: 450.0,
                },
                TimeFreqPoint {
                    time_ms: 200.0,
                    freq_hz: 900.0,
                },
            ],
        };
        let _ = bridge.commit_erase_selection(
            "套索擦除",
            lasso,
            SpectralRepairOpKind::ReplaceInterpolate {
                direction: InterpolationDirection::Auto,
                feather_ms: 8.0,
            },
        )?;
        let first_bins = bridge.snapshot().active_mask_bin_count;
        assert!(first_bins > 0);

        let harmonic = SpectralSelectionShape::HarmonicComb {
            start_ms: 0.0,
            end_ms: 1_000.0,
            fundamental_hz: 50.0,
            partial_count: 6,
            bandwidth_cents: 40.0,
        };
        let _ = bridge.commit_erase_selection(
            "谐波哼声擦除",
            harmonic,
            SpectralRepairOpKind::NeighborhoodFill {
                radius_bins: 4,
                radius_frames: 4,
                blend: 0.8,
            },
        )?;
        let second_bins = bridge.snapshot().active_mask_bin_count;
        assert!(second_bins > first_bins);
        Ok(())
    }

    #[test]
    fn test_reject_empty_label_on_commit() -> Result<(), SpectralRepairBridgeError> {
        let mut bridge = make_bridge()?;
        let selection = SpectralSelectionShape::Rectangle {
            start_ms: 10.0,
            end_ms: 50.0,
            low_hz: 300.0,
            high_hz: 600.0,
        };
        let err = bridge.commit_erase_selection(
            "   ",
            selection,
            SpectralRepairOpKind::Attenuate {
                gain_db: -12.0,
                feather_ms: 5.0,
            },
        );
        assert!(matches!(
            err,
            Err(SpectralRepairBridgeError::EmptyOperationLabel)
        ));
        Ok(())
    }

    #[test]
    fn test_undo_redo_and_jump_resync_mask() -> Result<(), SpectralRepairBridgeError> {
        let mut bridge = make_bridge()?;
        let selection = SpectralSelectionShape::Rectangle {
            start_ms: 100.0,
            end_ms: 500.0,
            low_hz: 800.0,
            high_hz: 1_600.0,
        };
        let _ = bridge.commit_erase_selection(
            "擦除中频干扰",
            selection,
            SpectralRepairOpKind::PatternCloneStamp {
                source_time_ms: 800.0,
                source_freq_hz: 1_200.0,
                blend: 0.75,
            },
        )?;
        let bins_after_commit = bridge.snapshot().active_mask_bin_count;
        assert!(bins_after_commit > 0);

        assert!(bridge.undo()?);
        let after_undo = bridge.snapshot();
        assert_eq!(after_undo.status_zh, COPY_STATUS_UNDONE);
        assert_eq!(after_undo.active_operation_count, 0);
        assert_eq!(after_undo.active_mask_bin_count, 0);
        assert!(after_undo.can_redo);

        assert!(bridge.redo()?);
        let after_redo = bridge.snapshot();
        assert_eq!(after_redo.status_zh, COPY_STATUS_REDONE);
        assert_eq!(after_redo.active_operation_count, 1);
        assert_eq!(after_redo.active_mask_bin_count, bins_after_commit);

        bridge.jump_history(0)?;
        assert_eq!(bridge.snapshot().status_zh, COPY_STATUS_HISTORY_JUMPED);
        assert_eq!(bridge.snapshot().active_mask_bin_count, 0);
        Ok(())
    }

    #[test]
    fn test_toggle_and_remove_operation_sync() -> Result<(), SpectralRepairBridgeError> {
        let mut bridge = make_bridge()?;
        let selection = SpectralSelectionShape::Rectangle {
            start_ms: 0.0,
            end_ms: 200.0,
            low_hz: 500.0,
            high_hz: 1_500.0,
        };
        let op_id = bridge.commit_erase_selection(
            "待切换选区",
            selection,
            SpectralRepairOpKind::Attenuate {
                gain_db: -24.0,
                feather_ms: 4.0,
            },
        )?;
        assert!(bridge.snapshot().active_mask_bin_count > 0);

        bridge.set_operation_enabled(op_id, false)?;
        assert_eq!(bridge.snapshot().status_zh, COPY_STATUS_OPERATION_TOGGLED);
        assert_eq!(bridge.snapshot().active_operation_count, 0);
        assert_eq!(bridge.snapshot().active_mask_bin_count, 0);

        bridge.set_operation_enabled(op_id, true)?;
        assert_eq!(bridge.snapshot().active_operation_count, 1);
        assert!(bridge.snapshot().active_mask_bin_count > 0);

        let removed = bridge.remove_operation(op_id)?;
        assert_eq!(removed.id, op_id);
        assert_eq!(bridge.snapshot().total_operation_count, 0);
        assert_eq!(bridge.snapshot().active_mask_bin_count, 0);
        Ok(())
    }

    #[test]
    fn test_sync_denoise_and_declip_parameters() -> Result<(), SpectralRepairBridgeError> {
        let mut bridge = make_bridge()?;
        let declip = DeClipConfig {
            enabled: true,
            auto_threshold: false,
            threshold_linear: 0.85,
            flat_slope_epsilon: 0.002,
            min_run_length: 2,
            max_run_length: 64,
            makeup_headroom_db: -3.0,
        };
        bridge.sync_declip_config(declip)?;
        assert_eq!(bridge.snapshot().status_zh, COPY_STATUS_DECLIP_SYNCED);
        assert!((bridge.snapshot().de_clip_threshold_linear - 0.85).abs() < 1e-6);

        let denoise = SpectralDeNoiseConfig {
            enabled: true,
            learn_mode: true,
            reduction_db: 18.0,
            over_subtraction: 1.5,
            smoothing_alpha: 0.96,
            floor_gain: 0.02,
        };
        bridge.sync_denoise_config(denoise)?;
        let snap = bridge.snapshot();
        assert_eq!(snap.status_zh, COPY_STATUS_DENOISE_SYNCED);
        assert!(snap.de_noise_learn_mode);
        assert!((snap.de_noise_reduction_db - 18.0).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn test_sync_full_restoration_params_and_reject_invalid()
    -> Result<(), SpectralRepairBridgeError> {
        let mut bridge = make_bridge()?;
        let mut params = RestorationParamSync::default();
        params.de_click.enabled = true;
        params.de_click.sensitivity = 0.8;
        params.de_hum.enabled = true;
        params.de_hum.fundamental_hz = 60.0;
        params.de_hum.num_harmonics = 8;
        bridge.sync_restoration_params(&params)?;
        assert_eq!(bridge.snapshot().status_zh, COPY_STATUS_PARAMS_SYNCED);

        let invalid_denoise = SpectralDeNoiseConfig {
            reduction_db: 95.0,
            ..SpectralDeNoiseConfig::default()
        };
        assert!(bridge.sync_denoise_config(invalid_denoise).is_err());
        Ok(())
    }

    #[test]
    fn test_process_stereo_block_and_mismatch_guard() -> Result<(), SpectralRepairBridgeError> {
        let mut bridge = make_bridge()?;
        let mut left = [0.05_f32; 128];
        let mut right = [0.05_f32; 128];
        bridge.process_stereo_block(&mut left, &mut right)?;
        assert!(left.iter().all(|s| s.is_finite()));
        assert!(right.iter().all(|s| s.is_finite()));

        let mut short_right = [0.0_f32; 64];
        let err = bridge.process_stereo_block(&mut left, &mut short_right);
        assert!(matches!(
            err,
            Err(SpectralRepairBridgeError::StereoLengthMismatch {
                left: 128,
                right: 64
            })
        ));
        Ok(())
    }

    #[test]
    fn test_save_and_load_project_roundtrip() -> Result<(), SpectralRepairBridgeError> {
        let Some(mut project) = make_project() else {
            return Err(SpectralRepairBridgeError::EmptyOperationLabel);
        };
        let mut bridge_a = make_bridge()?;
        let _ = bridge_a.commit_erase_selection(
            "持久化选区",
            SpectralSelectionShape::Rectangle {
                start_ms: 200.0,
                end_ms: 900.0,
                low_hz: 2_000.0,
                high_hz: 4_000.0,
            },
            SpectralRepairOpKind::Attenuate {
                gain_db: -20.0,
                feather_ms: 6.0,
            },
        )?;
        let _ = bridge_a.save_to_project(&mut project)?;
        assert_eq!(bridge_a.snapshot().status_zh, COPY_STATUS_PROJECT_SAVED);

        let mut bridge_b = make_bridge()?;
        assert!(bridge_b.load_from_project(&project)?);
        let snap_b = bridge_b.snapshot();
        assert_eq!(snap_b.status_zh, COPY_STATUS_PROJECT_LOADED);
        assert_eq!(snap_b.active_operation_count, 1);
        assert!(snap_b.active_mask_bin_count > 0);
        Ok(())
    }

    #[test]
    fn test_chinese_labels_and_noise_fingerprint_roundtrip() -> Result<(), SpectralRepairBridgeError>
    {
        let mut bridge = make_bridge()?;
        assert_eq!(
            selection_type_label_zh(&SpectralSelectionShape::Rectangle {
                start_ms: 0.0,
                end_ms: 1.0,
                low_hz: 100.0,
                high_hz: 200.0,
            }),
            COPY_SELECTION_RECT
        );
        assert_eq!(
            op_kind_label_zh(&SpectralRepairOpKind::ReplaceInterpolate {
                direction: InterpolationDirection::Time,
                feather_ms: 2.0,
            }),
            COPY_OP_REPLACE
        );
        let fp = NoiseFingerprint::new(48_000.0);
        bridge.load_noise_fingerprint(&fp)?;
        assert_eq!(bridge.snapshot().status_zh, COPY_STATUS_FINGERPRINT_LOADED);
        let exported = bridge.export_noise_fingerprint();
        assert_eq!(exported.sample_rate_hz, 48_000.0);
        assert_eq!(
            bridge.snapshot().status_zh,
            COPY_STATUS_FINGERPRINT_EXPORTED
        );
        Ok(())
    }
}
