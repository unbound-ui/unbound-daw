use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;
const CHECKPOINT_SCHEMA_VERSION: u32 = 1;
const LEDGER_HEADER_PREFIX: &str = "CHECKPOINT_LEDGER_V1";
const LEDGER_FOOTER_PREFIX: &str = "LEDGER_CHECKSUM";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExportAudioFormat {
    Wav,
    Flac,
    Ogg,
    Mp3,
}

impl ExportAudioFormat {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Wav => "WAV",
            Self::Flac => "FLAC",
            Self::Ogg => "OGG",
            Self::Mp3 => "MP3",
        }
    }

    pub fn from_tag(tag: &str) -> Result<Self, RenderSpecError> {
        match tag {
            "WAV" => Ok(Self::Wav),
            "FLAC" => Ok(Self::Flac),
            "OGG" => Ok(Self::Ogg),
            "MP3" => Ok(Self::Mp3),
            _ => Err(RenderSpecError::InvalidConfiguration(
                "不支持的导出音频格式标识".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DitherMode {
    None,
    Triangular,
    NoiseShaped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderStageKind {
    SourceTrackDecode,
    BusMixdown,
    LoudnessNormalize,
    ResampleAndDither,
    MultiFormatEncode(ExportAudioFormat),
}

impl RenderStageKind {
    pub fn stage_rank(self) -> u8 {
        match self {
            Self::SourceTrackDecode => 1,
            Self::BusMixdown => 2,
            Self::LoudnessNormalize => 3,
            Self::ResampleAndDither => 4,
            Self::MultiFormatEncode(_) => 5,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::SourceTrackDecode => "SOURCE_DECODE",
            Self::BusMixdown => "BUS_MIXDOWN",
            Self::LoudnessNormalize => "LOUDNESS_NORMALIZE",
            Self::ResampleAndDither => "RESAMPLE_DITHER",
            Self::MultiFormatEncode(ExportAudioFormat::Wav) => "ENCODE_WAV",
            Self::MultiFormatEncode(ExportAudioFormat::Flac) => "ENCODE_FLAC",
            Self::MultiFormatEncode(ExportAudioFormat::Ogg) => "ENCODE_OGG",
            Self::MultiFormatEncode(ExportAudioFormat::Mp3) => "ENCODE_MP3",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoudnessTarget {
    pub target_lufs_milli: i32,
    pub true_peak_ceiling_milli_db: i32,
    pub max_lra_milli_lu: u32,
}

impl LoudnessTarget {
    pub fn validate(&self) -> Result<(), RenderSpecError> {
        if self.target_lufs_milli < -40_000 || self.target_lufs_milli > -5_000 {
            return Err(RenderSpecError::InvalidConfiguration(
                "目标响度超出有效范围".to_string(),
            ));
        }
        if self.true_peak_ceiling_milli_db > 0 || self.true_peak_ceiling_milli_db < -12_000 {
            return Err(RenderSpecError::InvalidConfiguration(
                "真峰值上限超出有效范围".to_string(),
            ));
        }
        if self.max_lra_milli_lu == 0 {
            return Err(RenderSpecError::InvalidConfiguration(
                "响度动态范围上限必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResampleSpec {
    pub source_sample_rate_hz: u32,
    pub target_sample_rate_hz: u32,
    pub target_bit_depth: u8,
    pub dither: DitherMode,
}

impl ResampleSpec {
    pub fn validate(&self) -> Result<(), RenderSpecError> {
        if self.source_sample_rate_hz == 0 || self.target_sample_rate_hz == 0 {
            return Err(RenderSpecError::InvalidConfiguration(
                "采样率必须大于零".to_string(),
            ));
        }
        let valid_depth = matches!(self.target_bit_depth, 16 | 24 | 32);
        if !valid_depth {
            return Err(RenderSpecError::InvalidConfiguration(
                "目标位深度仅支持十六位、二十四位或三十二位".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatExportSpec {
    pub format: ExportAudioFormat,
    pub sample_rate_hz: u32,
    pub bit_depth: u8,
    pub channels: u8,
    pub bitrate_kbps: Option<u32>,
    pub compression_level: u8,
    pub output_path: String,
    pub temp_part_path: String,
}

impl FormatExportSpec {
    pub fn validate(&self) -> Result<(), RenderSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(RenderSpecError::InvalidConfiguration(
                "导出格式采样率必须大于零".to_string(),
            ));
        }
        if self.channels == 0 || self.channels > 16 {
            return Err(RenderSpecError::InvalidConfiguration(
                "导出声道数必须在单声道至十六声道之间".to_string(),
            ));
        }
        if !matches!(self.bit_depth, 16 | 24 | 32) {
            return Err(RenderSpecError::InvalidConfiguration(
                "导出位深度无效".to_string(),
            ));
        }
        if self.output_path.trim().is_empty() || self.temp_part_path.trim().is_empty() {
            return Err(RenderSpecError::InvalidConfiguration(
                "导出目标路径与临时路径均不能为空".to_string(),
            ));
        }
        if self.output_path == self.temp_part_path {
            return Err(RenderSpecError::InvalidConfiguration(
                "导出目标路径不能与临时暂存路径相同".to_string(),
            ));
        }
        match self.format {
            ExportAudioFormat::Ogg | ExportAudioFormat::Mp3 => match self.bitrate_kbps {
                Some(rate) if (32..=512).contains(&rate) => {}
                _ => {
                    return Err(RenderSpecError::InvalidConfiguration(
                        "有损压缩格式必须指定有效比特率".to_string(),
                    ));
                }
            },
            ExportAudioFormat::Flac => {
                if self.compression_level > 8 {
                    return Err(RenderSpecError::InvalidConfiguration(
                        "无损压缩等级超出零至八的有效范围".to_string(),
                    ));
                }
            }
            ExportAudioFormat::Wav => {}
        }
        Ok(())
    }

    pub fn estimate_bytes(&self, duration_ms: u64) -> u64 {
        if duration_ms == 0 {
            return 0;
        }
        let header_overhead: u64 = 4096;
        match self.format {
            ExportAudioFormat::Wav => {
                let bytes_per_sample = u64::from(self.bit_depth / 8);
                let frames = duration_ms
                    .saturating_mul(u64::from(self.sample_rate_hz))
                    .div_ceil(1000);
                frames
                    .saturating_mul(u64::from(self.channels))
                    .saturating_mul(bytes_per_sample)
                    .saturating_add(header_overhead)
            }
            ExportAudioFormat::Flac => {
                let bytes_per_sample = u64::from(self.bit_depth / 8);
                let frames = duration_ms
                    .saturating_mul(u64::from(self.sample_rate_hz))
                    .div_ceil(1000);
                let raw_pcm = frames
                    .saturating_mul(u64::from(self.channels))
                    .saturating_mul(bytes_per_sample);
                let ratio_percent: u64 = match self.compression_level {
                    0..=2 => 75,
                    3..=5 => 68,
                    _ => 62,
                };
                raw_pcm
                    .saturating_mul(ratio_percent)
                    .div_ceil(100)
                    .saturating_add(header_overhead)
            }
            ExportAudioFormat::Ogg | ExportAudioFormat::Mp3 => {
                let kbps = match self.bitrate_kbps {
                    Some(v) => u64::from(v),
                    None => 192,
                };
                duration_ms
                    .saturating_mul(kbps)
                    .div_ceil(8)
                    .saturating_add(header_overhead)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineWindow {
    pub start_frame: u64,
    pub end_frame: u64,
    pub sample_rate_hz: u32,
    pub chunk_frames: u64,
    pub overlap_frames: u64,
}

impl TimelineWindow {
    pub fn validate(&self) -> Result<(), RenderSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(RenderSpecError::InvalidConfiguration(
                "时间轴采样率必须大于零".to_string(),
            ));
        }
        if self.end_frame <= self.start_frame {
            return Err(RenderSpecError::InvalidConfiguration(
                "渲染结束采样帧必须大于起始采样帧".to_string(),
            ));
        }
        if self.chunk_frames == 0 {
            return Err(RenderSpecError::InvalidConfiguration(
                "分段采样帧长度必须大于零".to_string(),
            ));
        }
        if self.overlap_frames >= self.chunk_frames {
            return Err(RenderSpecError::InvalidConfiguration(
                "分段重叠帧数必须小于分段长度".to_string(),
            ));
        }
        Ok(())
    }

    pub fn total_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn duration_ms(&self) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        self.total_frames()
            .saturating_mul(1000)
            .div_ceil(u64::from(self.sample_rate_hz))
    }

    pub fn partition_chunks(&self) -> Result<Vec<RenderChunkSpec>, RenderSpecError> {
        self.validate()?;
        let mut chunks = Vec::new();
        let mut cursor = self.start_frame;
        let mut idx: u32 = 0;
        while cursor < self.end_frame {
            let next_end = cursor.saturating_add(self.chunk_frames).min(self.end_frame);
            let pad_pre = if cursor > self.start_frame {
                self.overlap_frames
                    .min(cursor.saturating_sub(self.start_frame))
            } else {
                0
            };
            let pad_post = if next_end < self.end_frame {
                self.overlap_frames
                    .min(self.end_frame.saturating_sub(next_end))
            } else {
                0
            };
            chunks.push(RenderChunkSpec {
                chunk_index: idx,
                start_frame: cursor,
                end_frame: next_end,
                pad_pre_frames: pad_pre,
                pad_post_frames: pad_post,
            });
            cursor = next_end;
            idx = idx.saturating_add(1);
        }
        Ok(chunks)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderChunkSpec {
    pub chunk_index: u32,
    pub start_frame: u64,
    pub end_frame: u64,
    pub pad_pre_frames: u64,
    pub pad_post_frames: u64,
}

impl RenderChunkSpec {
    pub fn core_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderStageNode {
    pub stage_id: String,
    pub kind: RenderStageKind,
    pub dependencies: BTreeSet<String>,
    pub estimated_cpu_units: u32,
    pub max_retries: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryPolicy {
    pub default_max_retries: u32,
    pub base_backoff_ms: u64,
    pub max_backoff_ms: u64,
}

impl RetryPolicy {
    pub fn validate(&self) -> Result<(), RenderSpecError> {
        if self.base_backoff_ms == 0 || self.max_backoff_ms < self.base_backoff_ms {
            return Err(RenderSpecError::InvalidConfiguration(
                "重试退避时间配置无效".to_string(),
            ));
        }
        Ok(())
    }

    pub fn backoff_for_attempt_ms(&self, attempt: u32) -> u64 {
        let shift = attempt.saturating_sub(1).min(20);
        let factor = 1u64 << shift;
        self.base_backoff_ms
            .saturating_mul(factor)
            .min(self.max_backoff_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderJobSpec {
    pub job_id: String,
    pub timeline: TimelineWindow,
    pub loudness: LoudnessTarget,
    pub resample: ResampleSpec,
    pub exports: Vec<FormatExportSpec>,
    pub stages: Vec<RenderStageNode>,
    pub worker_concurrency: usize,
    pub layer_cpu_budget: u32,
    pub safety_margin_percent: u8,
    pub retry_policy: RetryPolicy,
}

impl RenderJobSpec {
    pub fn validate(&self) -> Result<(), RenderSpecError> {
        if self.job_id.trim().is_empty() {
            return Err(RenderSpecError::InvalidConfiguration(
                "离线渲染任务编号不能为空".to_string(),
            ));
        }
        if self.worker_concurrency == 0 {
            return Err(RenderSpecError::InvalidConfiguration(
                "工作线程并行度必须大于零".to_string(),
            ));
        }
        if self.layer_cpu_budget == 0 {
            return Err(RenderSpecError::InvalidConfiguration(
                "单层算力预算必须大于零".to_string(),
            ));
        }
        if self.safety_margin_percent > 100 {
            return Err(RenderSpecError::InvalidConfiguration(
                "磁盘安全冗余比例不能超过百分百".to_string(),
            ));
        }
        self.timeline.validate()?;
        self.loudness.validate()?;
        self.resample.validate()?;
        self.retry_policy.validate()?;
        if self.exports.is_empty() {
            return Err(RenderSpecError::InvalidConfiguration(
                "多格式导出清单不能为空".to_string(),
            ));
        }
        let mut seen_outputs = BTreeSet::new();
        let mut export_formats = BTreeSet::new();
        for exp in &self.exports {
            exp.validate()?;
            if !seen_outputs.insert(exp.output_path.clone()) {
                return Err(RenderSpecError::InvalidConfiguration(
                    "存在重复的导出目标文件路径".to_string(),
                ));
            }
            export_formats.insert(exp.format);
        }
        if self.stages.is_empty() {
            return Err(RenderSpecError::InvalidConfiguration(
                "渲染有向无环图阶段列表不能为空".to_string(),
            ));
        }
        let mut stage_map: BTreeMap<&str, &RenderStageNode> = BTreeMap::new();
        for node in &self.stages {
            if node.stage_id.trim().is_empty() {
                return Err(RenderSpecError::InvalidConfiguration(
                    "渲染阶段编号不能为空".to_string(),
                ));
            }
            if node.estimated_cpu_units == 0 {
                return Err(RenderSpecError::InvalidConfiguration(
                    "渲染阶段算力估值必须大于零".to_string(),
                ));
            }
            if stage_map.insert(node.stage_id.as_str(), node).is_some() {
                return Err(RenderSpecError::DuplicateStage(node.stage_id.clone()));
            }
        }
        let mut encoded_formats = BTreeSet::new();
        for node in &self.stages {
            if let RenderStageKind::MultiFormatEncode(fmt_kind) = node.kind {
                encoded_formats.insert(fmt_kind);
            }
            for dep in &node.dependencies {
                if dep == &node.stage_id {
                    return Err(RenderSpecError::CycleDetected {
                        cycle_nodes: vec![node.stage_id.clone()],
                    });
                }
                let dep_node = match stage_map.get(dep.as_str()) {
                    Some(found) => *found,
                    None => {
                        return Err(RenderSpecError::MissingDependency {
                            stage_id: node.stage_id.clone(),
                            dependency_id: dep.clone(),
                        });
                    }
                };
                if dep_node.kind.stage_rank() > node.kind.stage_rank() {
                    return Err(RenderSpecError::InvalidStageOrder {
                        stage_id: node.stage_id.clone(),
                        dependency_id: dep.clone(),
                    });
                }
            }
        }
        for fmt_kind in &export_formats {
            if !encoded_formats.contains(fmt_kind) {
                return Err(RenderSpecError::InvalidConfiguration(
                    "存在缺少对应编码阶段的导出格式".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub fn dag_fingerprint(&self) -> u64 {
        let mut hasher = Fnv64::new();
        hasher.write_str(&self.job_id);
        hasher.write_u64(self.timeline.start_frame);
        hasher.write_u64(self.timeline.end_frame);
        hasher.write_u32(self.timeline.sample_rate_hz);
        hasher.write_u64(self.timeline.chunk_frames);
        hasher.write_u64(self.timeline.overlap_frames);
        hasher.write_i32(self.loudness.target_lufs_milli);
        hasher.write_i32(self.loudness.true_peak_ceiling_milli_db);
        hasher.write_u32(self.resample.target_sample_rate_hz);
        hasher.write_u8(self.resample.target_bit_depth);
        let mut sorted_stages: BTreeMap<&str, &RenderStageNode> = BTreeMap::new();
        for node in &self.stages {
            sorted_stages.insert(node.stage_id.as_str(), node);
        }
        for (stage_id, node) in sorted_stages {
            hasher.write_str(stage_id);
            hasher.write_str(node.kind.tag());
            for dep in &node.dependencies {
                hasher.write_str(dep);
            }
        }
        hasher.finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionLayer {
    pub layer_index: usize,
    pub stage_ids: Vec<String>,
    pub total_cpu_units: u32,
    pub effective_parallelism: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderDagSchedule {
    pub dag_fingerprint: u64,
    pub layers: Vec<ExecutionLayer>,
    pub topological_order: Vec<String>,
    pub downstream_map: BTreeMap<String, BTreeSet<String>>,
}

impl RenderDagSchedule {
    pub fn build(spec: &RenderJobSpec) -> Result<Self, RenderSpecError> {
        spec.validate()?;

        let mut nodes_by_id: BTreeMap<String, &RenderStageNode> = BTreeMap::new();
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        let mut dependents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for node in &spec.stages {
            nodes_by_id.insert(node.stage_id.clone(), node);
            indegree.insert(node.stage_id.clone(), node.dependencies.len());
            dependents.entry(node.stage_id.clone()).or_default();
        }
        for node in &spec.stages {
            for dep in &node.dependencies {
                dependents
                    .entry(dep.clone())
                    .or_default()
                    .insert(node.stage_id.clone());
            }
        }

        let mut current_ready: Vec<String> = indegree
            .iter()
            .filter_map(|(id, deg)| if *deg == 0 { Some(id.clone()) } else { None })
            .collect();
        current_ready.sort();

        let mut layers = Vec::new();
        let mut topological_order = Vec::new();

        while !current_ready.is_empty() {
            let mut next_ready_set = BTreeSet::new();
            let mut total_cpu: u32 = 0;

            for stage_id in &current_ready {
                topological_order.push(stage_id.clone());
                if let Some(node) = nodes_by_id.get(stage_id) {
                    total_cpu = total_cpu.saturating_add(node.estimated_cpu_units);
                }
                if let Some(children) = dependents.get(stage_id) {
                    for child in children {
                        if let Some(deg) = indegree.get_mut(child) {
                            *deg = deg.saturating_sub(1);
                            if *deg == 0 {
                                next_ready_set.insert(child.clone());
                            }
                        }
                    }
                }
            }

            let cpu_parallel_cap = if total_cpu > spec.layer_cpu_budget {
                let min_node_cpu = current_ready
                    .iter()
                    .filter_map(|id| nodes_by_id.get(id).map(|n| n.estimated_cpu_units))
                    .min()
                    .map_or(1, |v| v.max(1));
                usize::try_from((spec.layer_cpu_budget / min_node_cpu).max(1)).map_or(1, |v| v)
            } else {
                current_ready.len()
            };

            let effective_parallelism = current_ready
                .len()
                .min(spec.worker_concurrency)
                .min(cpu_parallel_cap)
                .max(1);

            layers.push(ExecutionLayer {
                layer_index: layers.len(),
                stage_ids: current_ready,
                total_cpu_units: total_cpu,
                effective_parallelism,
            });

            current_ready = next_ready_set.into_iter().collect();
        }

        if topological_order.len() != spec.stages.len() {
            let cycle_nodes: Vec<String> = indegree
                .into_iter()
                .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
                .collect();
            return Err(RenderSpecError::CycleDetected { cycle_nodes });
        }

        Ok(Self {
            dag_fingerprint: spec.dag_fingerprint(),
            layers,
            topological_order,
            downstream_map: dependents,
        })
    }

    pub fn transitive_dependents(&self, stage_id: &str) -> BTreeSet<String> {
        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(stage_id.to_string());
        while let Some(curr) = queue.pop_front() {
            if let Some(children) = self.downstream_map.get(&curr) {
                for child in children {
                    if visited.insert(child.clone()) {
                        queue.push_back(child.clone());
                    }
                }
            }
        }
        visited
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskQuotaEstimate {
    pub per_format_bytes: BTreeMap<ExportAudioFormat, u64>,
    pub staging_intermediate_bytes: u64,
    pub checkpoint_metadata_bytes: u64,
    pub safety_margin_bytes: u64,
    pub total_required_bytes: u64,
}

impl DiskQuotaEstimate {
    pub fn compute(spec: &RenderJobSpec) -> Result<Self, RenderSpecError> {
        spec.validate()?;
        let duration_ms = spec.timeline.duration_ms();
        let chunks = spec.timeline.partition_chunks()?;

        let mut per_format_bytes: BTreeMap<ExportAudioFormat, u64> = BTreeMap::new();
        let mut export_sum: u64 = 0;
        for exp in &spec.exports {
            let bytes = exp.estimate_bytes(duration_ms);
            let entry = per_format_bytes.entry(exp.format).or_insert(0u64);
            *entry = (*entry).saturating_add(bytes);
            export_sum = export_sum.saturating_add(bytes);
        }

        let total_frames = spec.timeline.total_frames();
        let staging_intermediate_bytes = total_frames
            .saturating_mul(2)
            .saturating_mul(4)
            .saturating_add(65_536);

        let total_units =
            u64::try_from(spec.stages.len().saturating_mul(chunks.len())).map_or(0, |v| v);
        let checkpoint_metadata_bytes = total_units.saturating_mul(256).saturating_add(4096);

        let base_total = export_sum
            .saturating_add(staging_intermediate_bytes)
            .saturating_add(checkpoint_metadata_bytes);
        let safety_margin_bytes = base_total
            .saturating_mul(u64::from(spec.safety_margin_percent))
            .div_ceil(100);
        let total_required_bytes = base_total.saturating_add(safety_margin_bytes);

        Ok(Self {
            per_format_bytes,
            staging_intermediate_bytes,
            checkpoint_metadata_bytes,
            safety_margin_bytes,
            total_required_bytes,
        })
    }

    pub fn verify_available_space(&self, available_bytes: u64) -> Result<(), RenderSpecError> {
        if available_bytes < self.total_required_bytes {
            return Err(RenderSpecError::InsufficientDiskSpace {
                required_bytes: self.total_required_bytes,
                available_bytes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct WorkUnitKey {
    pub stage_id: String,
    pub chunk_index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkCheckpointRecord {
    pub stage_id: String,
    pub chunk_index: u32,
    pub completed_frames: u64,
    pub written_bytes: u64,
    pub artifact_checksum: u64,
    pub attempt: u32,
    pub elapsed_ms: u64,
    pub record_checksum: u64,
}

impl ChunkCheckpointRecord {
    pub fn create(
        job_id: &str,
        dag_fingerprint: u64,
        stage_id: String,
        chunk_index: u32,
        completed_frames: u64,
        written_bytes: u64,
        artifact_checksum: u64,
        attempt: u32,
        elapsed_ms: u64,
    ) -> Self {
        let record_checksum = Self::compute_checksum(
            job_id,
            dag_fingerprint,
            &stage_id,
            chunk_index,
            completed_frames,
            written_bytes,
            artifact_checksum,
            attempt,
            elapsed_ms,
        );
        Self {
            stage_id,
            chunk_index,
            completed_frames,
            written_bytes,
            artifact_checksum,
            attempt,
            elapsed_ms,
            record_checksum,
        }
    }

    pub fn compute_checksum(
        job_id: &str,
        dag_fingerprint: u64,
        stage_id: &str,
        chunk_index: u32,
        completed_frames: u64,
        written_bytes: u64,
        artifact_checksum: u64,
        attempt: u32,
        elapsed_ms: u64,
    ) -> u64 {
        let mut hasher = Fnv64::new();
        hasher.write_u32(CHECKPOINT_SCHEMA_VERSION);
        hasher.write_str(job_id);
        hasher.write_u64(dag_fingerprint);
        hasher.write_str(stage_id);
        hasher.write_u32(chunk_index);
        hasher.write_u64(completed_frames);
        hasher.write_u64(written_bytes);
        hasher.write_u64(artifact_checksum);
        hasher.write_u32(attempt);
        hasher.write_u64(elapsed_ms);
        hasher.finish()
    }

    pub fn verify(&self, job_id: &str, dag_fingerprint: u64) -> bool {
        let want = Self::compute_checksum(
            job_id,
            dag_fingerprint,
            &self.stage_id,
            self.chunk_index,
            self.completed_frames,
            self.written_bytes,
            self.artifact_checksum,
            self.attempt,
            self.elapsed_ms,
        );
        self.record_checksum == want
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointLedger {
    pub schema_version: u32,
    pub job_id: String,
    pub dag_fingerprint: u64,
    pub chunk_count: u32,
    pub records: BTreeMap<WorkUnitKey, ChunkCheckpointRecord>,
}

impl CheckpointLedger {
    pub fn new(job_id: String, dag_fingerprint: u64, chunk_count: u32) -> Self {
        Self {
            schema_version: CHECKPOINT_SCHEMA_VERSION,
            job_id,
            dag_fingerprint,
            chunk_count,
            records: BTreeMap::new(),
        }
    }

    pub fn upsert(&mut self, record: ChunkCheckpointRecord) {
        let key = WorkUnitKey {
            stage_id: record.stage_id.clone(),
            chunk_index: record.chunk_index,
        };
        self.records.insert(key, record);
    }

    pub fn compute_ledger_checksum(&self) -> u64 {
        let mut hasher = Fnv64::new();
        hasher.write_u32(self.schema_version);
        hasher.write_str(&self.job_id);
        hasher.write_u64(self.dag_fingerprint);
        hasher.write_u32(self.chunk_count);
        for (key, rec) in &self.records {
            hasher.write_str(&key.stage_id);
            hasher.write_u32(key.chunk_index);
            hasher.write_u64(rec.record_checksum);
        }
        hasher.finish()
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        out.push_str(LEDGER_HEADER_PREFIX);
        out.push('|');
        out.push_str(&self.job_id);
        out.push('|');
        out.push_str(&format!("{:016x}", self.dag_fingerprint));
        out.push('|');
        out.push_str(&self.chunk_count.to_string());
        out.push('\n');

        for rec in self.records.values() {
            out.push_str(&format!(
                "REC|{}|{}|{}|{}|{:016x}|{}|{}|{:016x}\n",
                rec.stage_id,
                rec.chunk_index,
                rec.completed_frames,
                rec.written_bytes,
                rec.artifact_checksum,
                rec.attempt,
                rec.elapsed_ms,
                rec.record_checksum
            ));
        }

        let ledger_sum = self.compute_ledger_checksum();
        out.push_str(&format!("{LEDGER_FOOTER_PREFIX}|{:016x}\n", ledger_sum));
        out
    }

    pub fn deserialize(raw: &str) -> Result<Self, RenderSpecError> {
        let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
        if lines.len() < 2 {
            return Err(RenderSpecError::CheckpointCorrupted(
                "检查点账本内容不完整".to_string(),
            ));
        }

        let header_parts: Vec<&str> = lines[0].split('|').collect();
        if header_parts.len() != 4 || header_parts[0] != LEDGER_HEADER_PREFIX {
            return Err(RenderSpecError::CheckpointCorrupted(
                "检查点账本头格式错误".to_string(),
            ));
        }
        let job_id = header_parts[1].to_string();
        let dag_fingerprint = u64::from_str_radix(header_parts[2], 16).map_err(|_| {
            RenderSpecError::CheckpointCorrupted("检查点有向无环图指纹解析失败".to_string())
        })?;
        let chunk_count = header_parts[3].parse::<u32>().map_err(|_| {
            RenderSpecError::CheckpointCorrupted("检查点分段总数解析失败".to_string())
        })?;

        let footer_parts: Vec<&str> = lines[lines.len() - 1].split('|').collect();
        if footer_parts.len() != 2 || footer_parts[0] != LEDGER_FOOTER_PREFIX {
            return Err(RenderSpecError::CheckpointCorrupted(
                "检查点账本尾校验行缺失或格式错误".to_string(),
            ));
        }
        let footer_checksum = u64::from_str_radix(footer_parts[1], 16).map_err(|_| {
            RenderSpecError::CheckpointCorrupted("检查点账本总校验和解析失败".to_string())
        })?;

        let mut ledger = Self::new(job_id, dag_fingerprint, chunk_count);
        for line in &lines[1..lines.len() - 1] {
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() != 9 || parts[0] != "REC" {
                return Err(RenderSpecError::CheckpointCorrupted(
                    "检查点记录行字段数量异常".to_string(),
                ));
            }
            let stage_id = parts[1].to_string();
            let chunk_index = parts[2].parse::<u32>().map_err(|_| {
                RenderSpecError::CheckpointCorrupted("检查点分段序号解析失败".to_string())
            })?;
            let completed_frames = parts[3].parse::<u64>().map_err(|_| {
                RenderSpecError::CheckpointCorrupted("检查点完成帧数解析失败".to_string())
            })?;
            let written_bytes = parts[4].parse::<u64>().map_err(|_| {
                RenderSpecError::CheckpointCorrupted("检查点写入字节数解析失败".to_string())
            })?;
            let artifact_checksum = u64::from_str_radix(parts[5], 16).map_err(|_| {
                RenderSpecError::CheckpointCorrupted("检查点产物校验和解析失败".to_string())
            })?;
            let attempt = parts[6].parse::<u32>().map_err(|_| {
                RenderSpecError::CheckpointCorrupted("检查点尝试次数解析失败".to_string())
            })?;
            let elapsed_ms = parts[7].parse::<u64>().map_err(|_| {
                RenderSpecError::CheckpointCorrupted("检查点耗时字段解析失败".to_string())
            })?;
            let record_checksum = u64::from_str_radix(parts[8], 16).map_err(|_| {
                RenderSpecError::CheckpointCorrupted("检查点记录校验和解析失败".to_string())
            })?;

            let record = ChunkCheckpointRecord {
                stage_id,
                chunk_index,
                completed_frames,
                written_bytes,
                artifact_checksum,
                attempt,
                elapsed_ms,
                record_checksum,
            };
            if !record.verify(&ledger.job_id, ledger.dag_fingerprint) {
                return Err(RenderSpecError::CheckpointCorrupted(
                    "单条检查点记录校验和不匹配".to_string(),
                ));
            }
            ledger.upsert(record);
        }

        if ledger.compute_ledger_checksum() != footer_checksum {
            return Err(RenderSpecError::CheckpointCorrupted(
                "检查点账本整体校验和不匹配".to_string(),
            ));
        }

        Ok(ledger)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumePlan {
    pub skipped_verified: BTreeSet<WorkUnitKey>,
    pub pending_execution: BTreeSet<WorkUnitKey>,
    pub invalidated_downstream: BTreeSet<WorkUnitKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitExecutionState {
    Pending,
    Running,
    Succeeded,
    FailedRetryable,
    FailedTerminal,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkUnitStatus {
    pub state: UnitExecutionState,
    pub attempts: u32,
    pub max_retries: u32,
    pub next_backoff_ms: u64,
    pub elapsed_ms: u64,
    pub written_bytes: u64,
    pub resumed_from_checkpoint: bool,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempArtifactEntry {
    pub temp_path: String,
    pub final_path: Option<String>,
    pub stage_id: String,
    pub chunk_index: u32,
    pub bytes: u64,
    pub committed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanupManifest {
    pub removed_temp_paths: Vec<String>,
    pub preserved_checkpoint_paths: Vec<String>,
    pub reclaimed_bytes: u64,
    pub preserve_checkpoints_for_resume: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageTelemetry {
    pub stage_id: String,
    pub total_units: usize,
    pub completed_units: usize,
    pub failed_attempts: u32,
    pub total_elapsed_ms: u64,
    pub avg_unit_ms: u64,
    pub bytes_written: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderJobTelemetry {
    pub job_id: String,
    pub total_units: usize,
    pub completed_units: usize,
    pub skipped_from_checkpoint_units: usize,
    pub running_units: usize,
    pub failed_units: usize,
    pub cancelled_units: usize,
    pub progress_basis_points: u32,
    pub total_elapsed_ms: u64,
    pub estimated_remaining_ms: u64,
    pub per_stage: BTreeMap<String, StageTelemetry>,
}

#[derive(Debug, Clone)]
pub struct OfflineRenderCoordinator {
    spec: RenderJobSpec,
    schedule: RenderDagSchedule,
    chunks: Vec<RenderChunkSpec>,
    ledger: CheckpointLedger,
    units: BTreeMap<WorkUnitKey, WorkUnitStatus>,
    temp_artifacts: BTreeMap<String, TempArtifactEntry>,
    checkpoint_paths: BTreeSet<String>,
    cancelled: bool,
    committed: bool,
}

impl OfflineRenderCoordinator {
    pub fn initialize(
        spec: RenderJobSpec,
        available_disk_bytes: u64,
    ) -> Result<(Self, DiskQuotaEstimate), RenderSpecError> {
        let schedule = RenderDagSchedule::build(&spec)?;
        let estimate = DiskQuotaEstimate::compute(&spec)?;
        estimate.verify_available_space(available_disk_bytes)?;
        let chunks = spec.timeline.partition_chunks()?;
        let chunk_count = u32::try_from(chunks.len()).map_err(|_| {
            RenderSpecError::InvalidConfiguration("渲染分段总数超出允许上限".to_string())
        })?;

        let mut units = BTreeMap::new();
        for node in &spec.stages {
            let retries = if node.max_retries > 0 {
                node.max_retries
            } else {
                spec.retry_policy.default_max_retries
            };
            for chunk in &chunks {
                let key = WorkUnitKey {
                    stage_id: node.stage_id.clone(),
                    chunk_index: chunk.chunk_index,
                };
                units.insert(
                    key,
                    WorkUnitStatus {
                        state: UnitExecutionState::Pending,
                        attempts: 0,
                        max_retries: retries,
                        next_backoff_ms: 0,
                        elapsed_ms: 0,
                        written_bytes: 0,
                        resumed_from_checkpoint: false,
                        last_error: None,
                    },
                );
            }
        }

        let ledger =
            CheckpointLedger::new(spec.job_id.clone(), schedule.dag_fingerprint, chunk_count);

        let coordinator = Self {
            spec,
            schedule,
            chunks,
            ledger,
            units,
            temp_artifacts: BTreeMap::new(),
            checkpoint_paths: BTreeSet::new(),
            cancelled: false,
            committed: false,
        };
        Ok((coordinator, estimate))
    }

    pub fn schedule(&self) -> &RenderDagSchedule {
        &self.schedule
    }

    pub fn chunks(&self) -> &[RenderChunkSpec] {
        &self.chunks
    }

    pub fn ledger(&self) -> &CheckpointLedger {
        &self.ledger
    }

    pub fn unit_status(&self, stage_id: &str, chunk_index: u32) -> Option<&WorkUnitStatus> {
        let key = WorkUnitKey {
            stage_id: stage_id.to_string(),
            chunk_index,
        };
        self.units.get(&key)
    }

    pub fn register_checkpoint_path(&mut self, path: String) {
        if !path.trim().is_empty() {
            self.checkpoint_paths.insert(path);
        }
    }

    pub fn register_temp_artifact(&mut self, entry: TempArtifactEntry) {
        self.temp_artifacts.insert(entry.temp_path.clone(), entry);
    }

    pub fn plan_and_apply_resume(
        &mut self,
        persisted: &CheckpointLedger,
    ) -> Result<ResumePlan, RenderSpecError> {
        if persisted.job_id != self.spec.job_id {
            return Err(RenderSpecError::ResumeMismatch(
                "检查点任务编号与当前任务不一致".to_string(),
            ));
        }
        if persisted.dag_fingerprint != self.schedule.dag_fingerprint {
            return Err(RenderSpecError::ResumeMismatch(
                "检查点有向无环图指纹与当前管线配置不一致".to_string(),
            ));
        }
        let chunk_count = u32::try_from(self.chunks.len()).map_or(0, |v| v);
        if persisted.chunk_count != chunk_count {
            return Err(RenderSpecError::ResumeMismatch(
                "检查点分段总数与当前时间轴分段不一致".to_string(),
            ));
        }

        let mut verified_keys = BTreeSet::new();
        let mut missing_or_corrupt_keys = BTreeSet::new();

        for (key, _) in &self.units {
            match persisted.records.get(key) {
                Some(rec) if rec.verify(&self.spec.job_id, self.schedule.dag_fingerprint) => {
                    verified_keys.insert(key.clone());
                }
                _ => {
                    missing_or_corrupt_keys.insert(key.clone());
                }
            }
        }

        let mut invalidated_downstream = BTreeSet::new();
        for missing_key in &missing_or_corrupt_keys {
            let downstream_stages = self.schedule.transitive_dependents(&missing_key.stage_id);
            for ds_stage in downstream_stages {
                let ds_key = WorkUnitKey {
                    stage_id: ds_stage,
                    chunk_index: missing_key.chunk_index,
                };
                if verified_keys.remove(&ds_key) {
                    invalidated_downstream.insert(ds_key);
                }
            }
        }

        let mut pending_execution = BTreeSet::new();
        self.ledger = CheckpointLedger::new(
            self.spec.job_id.clone(),
            self.schedule.dag_fingerprint,
            chunk_count,
        );

        for (key, status) in &mut self.units {
            if verified_keys.contains(key) {
                if let Some(rec) = persisted.records.get(key) {
                    status.state = UnitExecutionState::Succeeded;
                    status.attempts = rec.attempt;
                    status.elapsed_ms = rec.elapsed_ms;
                    status.written_bytes = rec.written_bytes;
                    status.resumed_from_checkpoint = true;
                    status.next_backoff_ms = 0;
                    status.last_error = None;
                    self.ledger.upsert(rec.clone());
                }
            } else {
                status.state = UnitExecutionState::Pending;
                status.resumed_from_checkpoint = false;
                pending_execution.insert(key.clone());
            }
        }

        Ok(ResumePlan {
            skipped_verified: verified_keys,
            pending_execution,
            invalidated_downstream,
        })
    }

    pub fn start_unit(&mut self, stage_id: &str, chunk_index: u32) -> Result<u32, RenderSpecError> {
        if self.cancelled {
            return Err(RenderSpecError::JobCancelled(
                "离线渲染任务已取消，禁止启动新工作单元".to_string(),
            ));
        }
        let key = WorkUnitKey {
            stage_id: stage_id.to_string(),
            chunk_index,
        };
        let status = match self.units.get_mut(&key) {
            Some(s) => s,
            None => {
                return Err(RenderSpecError::UnknownWorkUnit {
                    stage_id: stage_id.to_string(),
                    chunk_index,
                });
            }
        };
        match status.state {
            UnitExecutionState::Pending | UnitExecutionState::FailedRetryable => {
                status.attempts = status.attempts.saturating_add(1);
                status.state = UnitExecutionState::Running;
                status.next_backoff_ms = 0;
                Ok(status.attempts)
            }
            _ => Err(RenderSpecError::InvalidStateTransition(
                "当前工作单元状态不允许启动执行".to_string(),
            )),
        }
    }

    pub fn record_unit_success(
        &mut self,
        stage_id: &str,
        chunk_index: u32,
        completed_frames: u64,
        written_bytes: u64,
        artifact_checksum: u64,
        elapsed_ms: u64,
    ) -> Result<ChunkCheckpointRecord, RenderSpecError> {
        let key = WorkUnitKey {
            stage_id: stage_id.to_string(),
            chunk_index,
        };
        let status = match self.units.get_mut(&key) {
            Some(s) => s,
            None => {
                return Err(RenderSpecError::UnknownWorkUnit {
                    stage_id: stage_id.to_string(),
                    chunk_index,
                });
            }
        };
        if status.state != UnitExecutionState::Running {
            return Err(RenderSpecError::InvalidStateTransition(
                "仅运行中的工作单元可以记录成功完成".to_string(),
            ));
        }
        status.state = UnitExecutionState::Succeeded;
        status.elapsed_ms = status.elapsed_ms.saturating_add(elapsed_ms);
        status.written_bytes = written_bytes;
        status.last_error = None;

        let record = ChunkCheckpointRecord::create(
            &self.spec.job_id,
            self.schedule.dag_fingerprint,
            stage_id.to_string(),
            chunk_index,
            completed_frames,
            written_bytes,
            artifact_checksum,
            status.attempts,
            status.elapsed_ms,
        );
        self.ledger.upsert(record.clone());
        Ok(record)
    }

    pub fn record_unit_failure(
        &mut self,
        stage_id: &str,
        chunk_index: u32,
        elapsed_ms: u64,
        reason_zh: String,
    ) -> Result<UnitExecutionState, RenderSpecError> {
        let key = WorkUnitKey {
            stage_id: stage_id.to_string(),
            chunk_index,
        };
        let status = match self.units.get_mut(&key) {
            Some(s) => s,
            None => {
                return Err(RenderSpecError::UnknownWorkUnit {
                    stage_id: stage_id.to_string(),
                    chunk_index,
                });
            }
        };
        if status.state != UnitExecutionState::Running {
            return Err(RenderSpecError::InvalidStateTransition(
                "仅运行中的工作单元可以记录失败状态".to_string(),
            ));
        }
        status.elapsed_ms = status.elapsed_ms.saturating_add(elapsed_ms);
        status.last_error = Some(reason_zh);

        let max_attempts = status.max_retries.saturating_add(1);
        if status.attempts < max_attempts {
            status.state = UnitExecutionState::FailedRetryable;
            status.next_backoff_ms = self
                .spec
                .retry_policy
                .backoff_for_attempt_ms(status.attempts);
        } else {
            status.state = UnitExecutionState::FailedTerminal;
            status.next_backoff_ms = 0;
        }
        Ok(status.state)
    }

    pub fn commit_all_outputs(&mut self) -> Result<Vec<String>, RenderSpecError> {
        if self.cancelled {
            return Err(RenderSpecError::JobCancelled(
                "已取消的离线渲染任务禁止提交输出产物".to_string(),
            ));
        }
        let all_done = self
            .units
            .values()
            .all(|s| s.state == UnitExecutionState::Succeeded);
        if !all_done {
            return Err(RenderSpecError::InvalidStateTransition(
                "尚有未完成的工作单元，禁止提交最终产物".to_string(),
            ));
        }
        let mut committed_paths = Vec::new();
        for entry in self.temp_artifacts.values_mut() {
            entry.committed = true;
            if let Some(final_p) = &entry.final_path {
                committed_paths.push(final_p.clone());
            }
        }
        committed_paths.sort();
        self.committed = true;
        Ok(committed_paths)
    }

    pub fn cancel_and_cleanup(
        &mut self,
        preserve_checkpoints_for_resume: bool,
    ) -> Result<CleanupManifest, RenderSpecError> {
        if self.committed {
            return Err(RenderSpecError::InvalidStateTransition(
                "任务已提交最终产物，无法执行取消清理".to_string(),
            ));
        }
        self.cancelled = true;
        for status in self.units.values_mut() {
            if matches!(
                status.state,
                UnitExecutionState::Pending
                    | UnitExecutionState::Running
                    | UnitExecutionState::FailedRetryable
            ) {
                status.state = UnitExecutionState::Cancelled;
            }
        }

        let mut removed_temp_paths = Vec::new();
        let mut reclaimed_bytes: u64 = 0;
        let mut remaining_temp = BTreeMap::new();

        for (path, entry) in &self.temp_artifacts {
            if !entry.committed {
                removed_temp_paths.push(path.clone());
                reclaimed_bytes = reclaimed_bytes.saturating_add(entry.bytes);
            } else {
                remaining_temp.insert(path.clone(), entry.clone());
            }
        }
        self.temp_artifacts = remaining_temp;

        let preserved_checkpoint_paths = if preserve_checkpoints_for_resume {
            self.checkpoint_paths.iter().cloned().collect()
        } else {
            for cp in &self.checkpoint_paths {
                removed_temp_paths.push(cp.clone());
            }
            self.checkpoint_paths.clear();
            self.ledger.records.clear();
            Vec::new()
        };
        removed_temp_paths.sort();

        Ok(CleanupManifest {
            removed_temp_paths,
            preserved_checkpoint_paths,
            reclaimed_bytes,
            preserve_checkpoints_for_resume,
        })
    }

    pub fn telemetry(&self) -> RenderJobTelemetry {
        let total_units = self.units.len();
        let mut completed_units: usize = 0;
        let mut skipped_from_checkpoint_units: usize = 0;
        let mut running_units: usize = 0;
        let mut failed_units: usize = 0;
        let mut cancelled_units: usize = 0;
        let mut total_elapsed_ms: u64 = 0;
        let mut freshly_completed: usize = 0;
        let mut freshly_elapsed_ms: u64 = 0;

        let mut per_stage: BTreeMap<String, StageTelemetry> = BTreeMap::new();

        for (key, status) in &self.units {
            let stage_entry =
                per_stage
                    .entry(key.stage_id.clone())
                    .or_insert_with(|| StageTelemetry {
                        stage_id: key.stage_id.clone(),
                        total_units: 0,
                        completed_units: 0,
                        failed_attempts: 0,
                        total_elapsed_ms: 0,
                        avg_unit_ms: 0,
                        bytes_written: 0,
                    });
            stage_entry.total_units = stage_entry.total_units.saturating_add(1);
            stage_entry.total_elapsed_ms = stage_entry
                .total_elapsed_ms
                .saturating_add(status.elapsed_ms);
            stage_entry.bytes_written = stage_entry
                .bytes_written
                .saturating_add(status.written_bytes);
            total_elapsed_ms = total_elapsed_ms.saturating_add(status.elapsed_ms);

            match status.state {
                UnitExecutionState::Succeeded => {
                    completed_units = completed_units.saturating_add(1);
                    stage_entry.completed_units = stage_entry.completed_units.saturating_add(1);
                    if status.resumed_from_checkpoint {
                        skipped_from_checkpoint_units =
                            skipped_from_checkpoint_units.saturating_add(1);
                    } else {
                        freshly_completed = freshly_completed.saturating_add(1);
                        freshly_elapsed_ms = freshly_elapsed_ms.saturating_add(status.elapsed_ms);
                    }
                    if status.attempts > 1 {
                        stage_entry.failed_attempts = stage_entry
                            .failed_attempts
                            .saturating_add(status.attempts.saturating_sub(1));
                    }
                }
                UnitExecutionState::Running => {
                    running_units = running_units.saturating_add(1);
                }
                UnitExecutionState::FailedRetryable | UnitExecutionState::FailedTerminal => {
                    failed_units = failed_units.saturating_add(1);
                    stage_entry.failed_attempts =
                        stage_entry.failed_attempts.saturating_add(status.attempts);
                }
                UnitExecutionState::Cancelled => {
                    cancelled_units = cancelled_units.saturating_add(1);
                }
                UnitExecutionState::Pending => {}
            }
        }

        for stage_entry in per_stage.values_mut() {
            if stage_entry.completed_units > 0 {
                let denom = u64::try_from(stage_entry.completed_units).map_or(1, |v| v.max(1));
                stage_entry.avg_unit_ms = stage_entry.total_elapsed_ms / denom;
            }
        }

        let progress_basis_points = if total_units == 0 {
            0
        } else {
            let num = u64::try_from(completed_units)
                .map_or(0, |v| v)
                .saturating_mul(10_000);
            let den = u64::try_from(total_units).map_or(1, |v| v.max(1));
            u32::try_from(num / den).map_or(10_000, |v| v)
        };

        let remaining_units = total_units
            .saturating_sub(completed_units)
            .saturating_sub(cancelled_units);
        let estimated_remaining_ms = if remaining_units == 0 {
            0
        } else if freshly_completed > 0 {
            let avg = freshly_elapsed_ms / u64::try_from(freshly_completed).map_or(1, |v| v.max(1));
            let rem = u64::try_from(remaining_units).map_or(0, |v| v);
            let par = u64::try_from(self.spec.worker_concurrency).map_or(1, |v| v.max(1));
            avg.saturating_mul(rem).div_ceil(par)
        } else if completed_units > 0 {
            let avg = total_elapsed_ms / u64::try_from(completed_units).map_or(1, |v| v.max(1));
            let rem = u64::try_from(remaining_units).map_or(0, |v| v);
            let par = u64::try_from(self.spec.worker_concurrency).map_or(1, |v| v.max(1));
            avg.saturating_mul(rem).div_ceil(par)
        } else {
            0
        };

        RenderJobTelemetry {
            job_id: self.spec.job_id.clone(),
            total_units,
            completed_units,
            skipped_from_checkpoint_units,
            running_units,
            failed_units,
            cancelled_units,
            progress_basis_points,
            total_elapsed_ms,
            estimated_remaining_ms,
            per_stage,
        }
    }
}

pub fn fnv1a64_bytes(data: &[u8]) -> u64 {
    let mut hasher = Fnv64::new();
    hasher.write_bytes(data);
    hasher.finish()
}

struct Fnv64 {
    state: u64,
}

impl Fnv64 {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.state ^= u64::from(*byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_str(&mut self, text: &str) {
        self.write_bytes(text.as_bytes());
        self.write_bytes(&[0xff]);
    }

    fn write_u8(&mut self, val: u8) {
        self.write_bytes(&[val]);
    }

    fn write_u32(&mut self, val: u32) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_i32(&mut self, val: i32) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn write_u64(&mut self, val: u64) {
        self.write_bytes(&val.to_le_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderSpecError {
    InvalidConfiguration(String),
    DuplicateStage(String),
    MissingDependency {
        stage_id: String,
        dependency_id: String,
    },
    InvalidStageOrder {
        stage_id: String,
        dependency_id: String,
    },
    CycleDetected {
        cycle_nodes: Vec<String>,
    },
    InsufficientDiskSpace {
        required_bytes: u64,
        available_bytes: u64,
    },
    CheckpointCorrupted(String),
    ResumeMismatch(String),
    UnknownWorkUnit {
        stage_id: String,
        chunk_index: u32,
    },
    InvalidStateTransition(String),
    JobCancelled(String),
}

impl fmt::Display for RenderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfiguration(msg) => write!(f, "离线渲染配置无效：{msg}"),
            Self::DuplicateStage(stage_id) => write!(f, "渲染有向无环图存在重复阶段：{stage_id}"),
            Self::MissingDependency {
                stage_id,
                dependency_id,
            } => write!(
                f,
                "渲染阶段依赖缺失：阶段 {stage_id} 引用了不存在的前置阶段 {dependency_id}"
            ),
            Self::InvalidStageOrder {
                stage_id,
                dependency_id,
            } => write!(
                f,
                "渲染阶段顺序非法：阶段 {stage_id} 不能依赖下游阶段 {dependency_id}"
            ),
            Self::CycleDetected { cycle_nodes } => {
                write!(
                    f,
                    "检测到渲染有向无环图存在环路，涉及节点数：{}",
                    cycle_nodes.len()
                )
            }
            Self::InsufficientDiskSpace {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "磁盘可用空间不足：预计需要 {required_bytes} 字节，当前可用 {available_bytes} 字节"
            ),
            Self::CheckpointCorrupted(msg) => write!(f, "检查点数据已损坏：{msg}"),
            Self::ResumeMismatch(msg) => write!(f, "断点续传校验不匹配：{msg}"),
            Self::UnknownWorkUnit {
                stage_id,
                chunk_index,
            } => write!(
                f,
                "未找到指定渲染工作单元：阶段 {stage_id}，分段 {chunk_index}"
            ),
            Self::InvalidStateTransition(msg) => write!(f, "非法的状态流转操作：{msg}"),
            Self::JobCancelled(msg) => write!(f, "任务已处于取消状态：{msg}"),
        }
    }
}

impl std::error::Error for RenderSpecError {}
