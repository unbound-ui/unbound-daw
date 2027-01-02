use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemTapMode {
    DryTrack,
    WetWithSends,
    GroupBus,
    MasterMix,
}

impl StemTapMode {
    pub fn token(self) -> &'static str {
        match self {
            Self::DryTrack => "dry",
            Self::WetWithSends => "wet",
            Self::GroupBus => "bus",
            Self::MasterMix => "master",
        }
    }

    pub fn uses_tail_extension(self) -> bool {
        !matches!(self, Self::DryTrack)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioExportFormat {
    WavPcm {
        bit_depth: u16,
    },
    WavFloat32,
    Flac {
        bit_depth: u16,
        compression_level: u8,
    },
    Mp3Cbr {
        bitrate_kbps: u32,
    },
    OggVorbis {
        bitrate_kbps: u32,
    },
}

impl AudioExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::WavPcm { .. } | Self::WavFloat32 => "wav",
            Self::Flac { .. } => "flac",
            Self::Mp3Cbr { .. } => "mp3",
            Self::OggVorbis { .. } => "ogg",
        }
    }

    pub fn token(self) -> &'static str {
        match self {
            Self::WavPcm { bit_depth: 16 } => "wav16",
            Self::WavPcm { bit_depth: 24 } => "wav24",
            Self::WavPcm { .. } => "wav32",
            Self::WavFloat32 => "wav32f",
            Self::Flac { bit_depth: 16, .. } => "flac16",
            Self::Flac { .. } => "flac24",
            Self::Mp3Cbr { .. } => "mp3",
            Self::OggVorbis { .. } => "ogg",
        }
    }

    pub fn validate(self) -> Result<(), BatchExportError> {
        match self {
            Self::WavPcm { bit_depth } => {
                if matches!(bit_depth, 16 | 24 | 32) {
                    Ok(())
                } else {
                    Err(BatchExportError::InvalidFormatConfig {
                        detail: format!("WAV PCM 位深不受支持：{bit_depth}，仅允许 16/24/32"),
                    })
                }
            }
            Self::WavFloat32 => Ok(()),
            Self::Flac {
                bit_depth,
                compression_level,
            } => {
                if !matches!(bit_depth, 16 | 24) {
                    return Err(BatchExportError::InvalidFormatConfig {
                        detail: format!("FLAC 位深不受支持：{bit_depth}，仅允许 16/24"),
                    });
                }
                if compression_level > 8 {
                    return Err(BatchExportError::InvalidFormatConfig {
                        detail: format!("FLAC 压缩等级越界：{compression_level}，允许范围 0..=8"),
                    });
                }
                Ok(())
            }
            Self::Mp3Cbr { bitrate_kbps } => {
                if (64..=320).contains(&bitrate_kbps) {
                    Ok(())
                } else {
                    Err(BatchExportError::InvalidFormatConfig {
                        detail: format!("MP3 码率越界：{bitrate_kbps} kbps，允许范围 64..=320"),
                    })
                }
            }
            Self::OggVorbis { bitrate_kbps } => {
                if (48..=500).contains(&bitrate_kbps) {
                    Ok(())
                } else {
                    Err(BatchExportError::InvalidFormatConfig {
                        detail: format!(
                            "Ogg Vorbis 码率越界：{bitrate_kbps} kbps，允许范围 48..=500"
                        ),
                    })
                }
            }
        }
    }

    pub fn estimate_file_bytes(
        self,
        sample_rate_hz: u32,
        channel_count: u8,
        duration_ms: u64,
    ) -> u64 {
        let total_frames = ((sample_rate_hz as u128) * (duration_ms as u128)).div_ceil(1000);
        let channels = u128::from(channel_count.max(1));
        match self {
            Self::WavPcm { bit_depth } => {
                let bytes_per_sample = u128::from(bit_depth / 8);
                let payload = total_frames * channels * bytes_per_sample;
                (payload + 128) as u64
            }
            Self::WavFloat32 => {
                let payload = total_frames * channels * 4;
                (payload + 128) as u64
            }
            Self::Flac {
                bit_depth,
                compression_level,
            } => {
                let raw_bytes = total_frames * channels * u128::from(bit_depth / 8);
                let ratio_percent = match compression_level {
                    0..=2 => 80u128,
                    3..=5 => 72u128,
                    _ => 65u128,
                };
                let compressed = (raw_bytes * ratio_percent).div_ceil(100);
                (compressed + 4096) as u64
            }
            Self::Mp3Cbr { bitrate_kbps } => {
                let bits = u128::from(bitrate_kbps) * 1000 * u128::from(duration_ms);
                let payload = bits.div_ceil(8000);
                (payload + 4096) as u64
            }
            Self::OggVorbis { bitrate_kbps } => {
                let bits = u128::from(bitrate_kbps) * 1000 * u128::from(duration_ms);
                let payload = bits.div_ceil(8000);
                (payload + 8192) as u64
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderNodeKind {
    TrackSource,
    SendReturnBus,
    GroupBusMix,
    MasterBusMix,
    StemEncodeSink,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailSilencePolicy {
    pub threshold_dbfs: f32,
    pub hold_silence_ms: u64,
    pub max_tail_ms: u64,
    pub fade_out_ms: u64,
}

impl TailSilencePolicy {
    pub fn validate(&self) -> Result<(), BatchExportError> {
        if !self.threshold_dbfs.is_finite()
            || self.threshold_dbfs > -20.0
            || self.threshold_dbfs < -144.0
        {
            return Err(BatchExportError::InvalidTailPolicy {
                detail: format!(
                    "尾音静音阈值无效：{} dBFS，必须位于 [-144.0, -20.0]",
                    self.threshold_dbfs
                ),
            });
        }
        if self.hold_silence_ms == 0 && self.max_tail_ms > 0 {
            return Err(BatchExportError::InvalidTailPolicy {
                detail: String::from("启用尾音延长时，静音持续判定时长必须大于 0 毫秒"),
            });
        }
        if self.hold_silence_ms > self.max_tail_ms && self.max_tail_ms > 0 {
            return Err(BatchExportError::InvalidTailPolicy {
                detail: format!(
                    "静音持续判定时长（{} ms）不得大于最大尾音上限（{} ms）",
                    self.hold_silence_ms, self.max_tail_ms
                ),
            });
        }
        if self.fade_out_ms > self.max_tail_ms {
            return Err(BatchExportError::InvalidTailPolicy {
                detail: format!(
                    "尾音淡出时长（{} ms）不得大于最大尾音上限（{} ms）",
                    self.fade_out_ms, self.max_tail_ms
                ),
            });
        }
        Ok(())
    }

    pub fn effective_tail_ms(&self, tap_mode: StemTapMode, has_explicit_override: bool) -> u64 {
        if tap_mode.uses_tail_extension() || has_explicit_override {
            self.max_tail_ms
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageQuotaPolicy {
    pub available_bytes: u64,
    pub safety_reserve_bytes: u64,
    pub include_temp_cache_bytes: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderGraphNode {
    pub node_id: String,
    pub kind: RenderNodeKind,
    pub upstream_ids: BTreeSet<String>,
    pub channel_count: u8,
    pub estimated_cost_units: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemExportRequest {
    pub stem_id: String,
    pub source_node_id: String,
    pub track_name: String,
    pub bus_group: String,
    pub tap_mode: StemTapMode,
    pub formats: Vec<AudioExportFormat>,
    pub tail_policy_override: Option<TailSilencePolicy>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchStemExportSpec {
    pub project_name: String,
    pub sample_rate_hz: u32,
    pub timeline_duration_ms: u64,
    pub filename_template: String,
    pub max_filename_bytes: usize,
    pub max_parallel_workers: usize,
    pub default_tail_policy: TailSilencePolicy,
    pub target_storage: StorageQuotaPolicy,
    pub routing_nodes: Vec<RenderGraphNode>,
    pub stem_requests: Vec<StemExportRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledNode {
    pub node_id: String,
    pub kind: RenderNodeKind,
    pub wave_index: usize,
    pub upstream_ids: BTreeSet<String>,
    pub consumer_ids: BTreeSet<String>,
    pub ref_count: usize,
    pub reused_across_consumers: bool,
    pub release_after_wave: usize,
    pub channel_count: u8,
    pub estimated_cost_units: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderWave {
    pub wave_index: usize,
    pub node_ids: Vec<String>,
    pub worker_batches: Vec<Vec<String>>,
    pub total_cost_units: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpstreamReuseSummary {
    pub total_logical_references: usize,
    pub unique_upstream_nodes: usize,
    pub deduplicated_renders_saved: usize,
    pub pruned_unused_nodes: Vec<String>,
    pub shared_node_ids: Vec<String>,
    pub peak_retained_buffers: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedOutputFile {
    pub sink_node_id: String,
    pub stem_id: String,
    pub format: AudioExportFormat,
    pub raw_expanded_stem: String,
    pub sanitized_filename: String,
    pub disambiguated_index: Option<usize>,
    pub effective_duration_ms: u64,
    pub effective_tail_ms: u64,
    pub estimated_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilenameCollisionRecord {
    pub canonical_key: String,
    pub original_filename: String,
    pub resolved_filename: String,
    pub assigned_suffix_index: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageEstimateReport {
    pub total_output_bytes: u64,
    pub temp_cache_peak_bytes: u64,
    pub safety_reserve_bytes: u64,
    pub required_bytes: u64,
    pub available_bytes: u64,
    pub remaining_headroom_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchStemExportPlan {
    pub waves: Vec<RenderWave>,
    pub scheduled_nodes: BTreeMap<String, ScheduledNode>,
    pub reuse_summary: UpstreamReuseSummary,
    pub output_files: Vec<ResolvedOutputFile>,
    pub filename_collisions: Vec<FilenameCollisionRecord>,
    pub storage_report: StorageEstimateReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BatchExportError {
    InvalidSpec {
        detail: String,
    },
    InvalidFormatConfig {
        detail: String,
    },
    InvalidTailPolicy {
        detail: String,
    },
    DuplicateNodeId {
        node_id: String,
    },
    DuplicateStemId {
        stem_id: String,
    },
    MissingUpstreamNode {
        node_id: String,
        missing_upstream: String,
    },
    MissingStemSourceNode {
        stem_id: String,
        source_node_id: String,
    },
    CyclicDependency {
        cycle_nodes: Vec<String>,
    },
    InsufficientDiskSpace {
        required_bytes: u64,
        available_bytes: u64,
        shortfall_bytes: u64,
    },
}

impl fmt::Display for BatchExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpec { detail } => write!(f, "批量分轨导出规范无效：{detail}"),
            Self::InvalidFormatConfig { detail } => write!(f, "导出音频格式配置无效：{detail}"),
            Self::InvalidTailPolicy { detail } => write!(f, "尾音静音截止策略无效：{detail}"),
            Self::DuplicateNodeId { node_id } => {
                write!(f, "渲染图中存在重复节点标识：{node_id}")
            }
            Self::DuplicateStemId { stem_id } => {
                write!(f, "分轨导出请求中存在重复分轨标识：{stem_id}")
            }
            Self::MissingUpstreamNode {
                node_id,
                missing_upstream,
            } => write!(
                f,
                "渲染节点 {node_id} 引用了不存在的上游节点：{missing_upstream}"
            ),
            Self::MissingStemSourceNode {
                stem_id,
                source_node_id,
            } => write!(f, "分轨 {stem_id} 指定的源渲染节点不存在：{source_node_id}"),
            Self::CyclicDependency { cycle_nodes } => write!(
                f,
                "渲染图存在循环依赖，无法拓扑调度，涉及节点：{}",
                cycle_nodes.join(" -> ")
            ),
            Self::InsufficientDiskSpace {
                required_bytes,
                available_bytes,
                shortfall_bytes,
            } => write!(
                f,
                "目标磁盘空间不足：预计需要 {required_bytes} 字节，当前可用 {available_bytes} 字节，缺少 {shortfall_bytes} 字节"
            ),
        }
    }
}

impl std::error::Error for BatchExportError {}

const RESERVED_WINDOWS_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

pub fn sanitize_filename_component(raw: &str) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    let mut last_was_underscore = false;

    for ch in raw.chars() {
        let forbidden = matches!(
            ch,
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\0'..='\u{1F}' | '\u{7F}'
        );
        if forbidden {
            if !last_was_underscore {
                cleaned.push('_');
                last_was_underscore = true;
            }
        } else {
            cleaned.push(ch);
            last_was_underscore = ch == '_';
        }
    }

    let trimmed = cleaned.trim_matches(|c: char| c.is_whitespace() || c == '.');
    let mut normalized = trimmed.trim_matches('_').to_string();
    if normalized.is_empty() {
        normalized = String::from("unnamed_stem");
    }

    let lower = normalized.to_ascii_lowercase();
    if RESERVED_WINDOWS_NAMES.contains(&lower.as_str()) {
        normalized = format!("stem_{normalized}");
    }

    normalized
}

fn truncate_utf8_bytes(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_string();
    }
    let mut end = 0usize;
    for (idx, ch) in input.char_indices() {
        let next = idx + ch.len_utf8();
        if next > max_bytes {
            break;
        }
        end = next;
    }
    let truncated =
        input[..end].trim_end_matches(|c: char| c.is_whitespace() || c == '.' || c == '_');
    if truncated.is_empty() {
        let fallback_len = "stem".len().min(max_bytes);
        String::from(&"stem"[..fallback_len])
    } else {
        truncated.to_string()
    }
}

fn expand_filename_template(
    template: &str,
    project: &str,
    track: &str,
    bus: &str,
    mode: StemTapMode,
    format: AudioExportFormat,
    sample_rate_hz: u32,
    ordinal_index: usize,
) -> String {
    template
        .replace("{project}", project)
        .replace("{track}", track)
        .replace("{bus}", bus)
        .replace("{mode}", mode.token())
        .replace("{format}", format.token())
        .replace("{sr}", &sample_rate_hz.to_string())
        .replace("{index}", &format!("{ordinal_index:02}"))
}

pub fn compile_batch_stem_export_plan(
    spec: &BatchStemExportSpec,
) -> Result<BatchStemExportPlan, BatchExportError> {
    if spec.sample_rate_hz == 0 {
        return Err(BatchExportError::InvalidSpec {
            detail: String::from("工程采样率必须大于 0 Hz"),
        });
    }
    if spec.timeline_duration_ms == 0 {
        return Err(BatchExportError::InvalidSpec {
            detail: String::from("工程导出时间线时长必须大于 0 毫秒"),
        });
    }
    if spec.max_parallel_workers == 0 {
        return Err(BatchExportError::InvalidSpec {
            detail: String::from("最大并行工作线程数必须至少为 1"),
        });
    }
    if spec.max_filename_bytes < 16 || spec.max_filename_bytes > 255 {
        return Err(BatchExportError::InvalidSpec {
            detail: format!(
                "最大文件名长度限制无效：{} 字节，允许范围 16..=255",
                spec.max_filename_bytes
            ),
        });
    }
    if spec.filename_template.trim().is_empty() {
        return Err(BatchExportError::InvalidSpec {
            detail: String::from("文件名模板不能为空"),
        });
    }
    if spec.stem_requests.is_empty() {
        return Err(BatchExportError::InvalidSpec {
            detail: String::from("至少需要提供一个分轨导出请求"),
        });
    }

    spec.default_tail_policy.validate()?;

    let mut routing_map: BTreeMap<String, RenderGraphNode> = BTreeMap::new();
    for node in &spec.routing_nodes {
        if node.node_id.trim().is_empty() {
            return Err(BatchExportError::InvalidSpec {
                detail: String::from("渲染节点标识不能为空"),
            });
        }
        if node.channel_count == 0 {
            return Err(BatchExportError::InvalidSpec {
                detail: format!("渲染节点 {} 的声道数必须大于 0", node.node_id),
            });
        }
        if routing_map
            .insert(node.node_id.clone(), node.clone())
            .is_some()
        {
            return Err(BatchExportError::DuplicateNodeId {
                node_id: node.node_id.clone(),
            });
        }
    }

    for node in routing_map.values() {
        for upstream in &node.upstream_ids {
            if !routing_map.contains_key(upstream) {
                return Err(BatchExportError::MissingUpstreamNode {
                    node_id: node.node_id.clone(),
                    missing_upstream: upstream.clone(),
                });
            }
        }
    }

    let mut seen_stems: BTreeSet<String> = BTreeSet::new();
    for req in &spec.stem_requests {
        if req.stem_id.trim().is_empty() {
            return Err(BatchExportError::InvalidSpec {
                detail: String::from("分轨导出请求标识不能为空"),
            });
        }
        if !seen_stems.insert(req.stem_id.clone()) {
            return Err(BatchExportError::DuplicateStemId {
                stem_id: req.stem_id.clone(),
            });
        }
        if !routing_map.contains_key(&req.source_node_id) {
            return Err(BatchExportError::MissingStemSourceNode {
                stem_id: req.stem_id.clone(),
                source_node_id: req.source_node_id.clone(),
            });
        }
        if req.formats.is_empty() {
            return Err(BatchExportError::InvalidSpec {
                detail: format!("分轨 {} 至少需要指定一种导出音频格式", req.stem_id),
            });
        }
        for format in &req.formats {
            format.validate()?;
        }
        if let Some(policy) = &req.tail_policy_override {
            policy.validate()?;
        }
    }

    let mut reachable_upstream: BTreeSet<String> = BTreeSet::new();
    let mut bfs: VecDeque<String> = VecDeque::new();
    for req in &spec.stem_requests {
        if reachable_upstream.insert(req.source_node_id.clone()) {
            bfs.push_back(req.source_node_id.clone());
        }
    }
    while let Some(curr) = bfs.pop_front() {
        if let Some(node) = routing_map.get(&curr) {
            for up in &node.upstream_ids {
                if reachable_upstream.insert(up.clone()) {
                    bfs.push_back(up.clone());
                }
            }
        }
    }

    let pruned_unused_nodes: Vec<String> = routing_map
        .keys()
        .filter(|id| !reachable_upstream.contains(*id))
        .cloned()
        .collect();

    let mut active_nodes: BTreeMap<String, RenderGraphNode> = BTreeMap::new();
    for node_id in &reachable_upstream {
        if let Some(node) = routing_map.get(node_id) {
            active_nodes.insert(node_id.clone(), node.clone());
        }
    }

    let mut output_files: Vec<ResolvedOutputFile> = Vec::new();
    let mut filename_collisions: Vec<FilenameCollisionRecord> = Vec::new();
    let mut occupied_canonical_names: BTreeSet<String> = BTreeSet::new();
    let mut sink_tail_duration_by_node: BTreeMap<String, u64> = BTreeMap::new();

    let mut ordinal_counter = 0usize;
    for req in &spec.stem_requests {
        let source_channels = match routing_map.get(&req.source_node_id) {
            Some(node) => node.channel_count,
            None => {
                return Err(BatchExportError::MissingStemSourceNode {
                    stem_id: req.stem_id.clone(),
                    source_node_id: req.source_node_id.clone(),
                });
            }
        };
        let has_override = req.tail_policy_override.is_some();
        let active_policy = match req.tail_policy_override {
            Some(policy) => policy,
            None => spec.default_tail_policy,
        };
        let effective_tail_ms = active_policy.effective_tail_ms(req.tap_mode, has_override);
        let effective_duration_ms = spec.timeline_duration_ms.saturating_add(effective_tail_ms);

        for (fmt_idx, &format) in req.formats.iter().enumerate() {
            ordinal_counter += 1;
            let sink_node_id = format!("sink::{}::{}::{}", req.stem_id, format.token(), fmt_idx);
            let mut upstream_ids = BTreeSet::new();
            upstream_ids.insert(req.source_node_id.clone());

            active_nodes.insert(
                sink_node_id.clone(),
                RenderGraphNode {
                    node_id: sink_node_id.clone(),
                    kind: RenderNodeKind::StemEncodeSink,
                    upstream_ids,
                    channel_count: source_channels,
                    estimated_cost_units: 10,
                },
            );
            sink_tail_duration_by_node.insert(sink_node_id.clone(), effective_duration_ms);

            let raw_expanded = expand_filename_template(
                &spec.filename_template,
                &spec.project_name,
                &req.track_name,
                &req.bus_group,
                req.tap_mode,
                format,
                spec.sample_rate_hz,
                ordinal_counter,
            );
            let sanitized_base = sanitize_filename_component(&raw_expanded);
            let ext = format.extension();
            let ext_with_dot_len = ext.len() + 1;
            let base_budget = spec.max_filename_bytes.saturating_sub(ext_with_dot_len);
            let truncated_base = truncate_utf8_bytes(&sanitized_base, base_budget);
            let base_candidate = format!("{truncated_base}.{ext}");
            let base_canonical = base_candidate.to_ascii_lowercase();

            let (final_filename, disambiguated_index) =
                if occupied_canonical_names.insert(base_canonical.clone()) {
                    (base_candidate, None)
                } else {
                    let mut suffix_idx = 2usize;
                    loop {
                        let suffix = format!("_{suffix_idx:03}");
                        let suffix_budget = base_budget.saturating_sub(suffix.len());
                        let stem_part = truncate_utf8_bytes(&sanitized_base, suffix_budget);
                        let candidate = format!("{stem_part}{suffix}.{ext}");
                        let canonical = candidate.to_ascii_lowercase();
                        if occupied_canonical_names.insert(canonical.clone()) {
                            filename_collisions.push(FilenameCollisionRecord {
                                canonical_key: base_canonical,
                                original_filename: base_candidate,
                                resolved_filename: candidate.clone(),
                                assigned_suffix_index: suffix_idx,
                            });
                            break (candidate, Some(suffix_idx));
                        }
                        suffix_idx += 1;
                    }
                };

            let estimated_bytes = format.estimate_file_bytes(
                spec.sample_rate_hz,
                source_channels,
                effective_duration_ms,
            );

            output_files.push(ResolvedOutputFile {
                sink_node_id,
                stem_id: req.stem_id.clone(),
                format,
                raw_expanded_stem: raw_expanded,
                sanitized_filename: final_filename,
                disambiguated_index,
                effective_duration_ms,
                effective_tail_ms,
                estimated_bytes,
            });
        }
    }

    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut consumers: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for node_id in active_nodes.keys() {
        in_degree.insert(node_id.clone(), 0);
        consumers.insert(node_id.clone(), BTreeSet::new());
    }
    for (node_id, node) in &active_nodes {
        for up in &node.upstream_ids {
            if let Some(deg) = in_degree.get_mut(node_id) {
                *deg += 1;
            }
            if let Some(set) = consumers.get_mut(up) {
                set.insert(node_id.clone());
            }
        }
    }

    let mut waves: Vec<RenderWave> = Vec::new();
    let mut wave_assignment: BTreeMap<String, usize> = BTreeMap::new();
    let mut ready: Vec<String> = in_degree
        .iter()
        .filter_map(|(id, &deg)| if deg == 0 { Some(id.clone()) } else { None })
        .collect();

    let mut visited_count = 0usize;
    while !ready.is_empty() {
        ready.sort();
        let wave_index = waves.len();
        let mut next_ready: Vec<String> = Vec::new();
        let mut total_cost_units = 0u32;

        for node_id in &ready {
            visited_count += 1;
            wave_assignment.insert(node_id.clone(), wave_index);
            if let Some(node) = active_nodes.get(node_id) {
                total_cost_units = total_cost_units.saturating_add(node.estimated_cost_units);
            }
            if let Some(down_set) = consumers.get(node_id) {
                for down_id in down_set {
                    if let Some(deg) = in_degree.get_mut(down_id) {
                        *deg -= 1;
                        if *deg == 0 {
                            next_ready.push(down_id.clone());
                        }
                    }
                }
            }
        }

        let mut worker_batches: Vec<Vec<String>> = Vec::new();
        for chunk in ready.chunks(spec.max_parallel_workers) {
            worker_batches.push(chunk.to_vec());
        }

        waves.push(RenderWave {
            wave_index,
            node_ids: ready,
            worker_batches,
            total_cost_units,
        });
        ready = next_ready;
    }

    if visited_count != active_nodes.len() {
        let cycle_nodes: Vec<String> = in_degree
            .into_iter()
            .filter_map(|(id, deg)| {
                let is_sink = matches!(
                    active_nodes.get(&id).map(|n| n.kind),
                    Some(RenderNodeKind::StemEncodeSink)
                );
                if deg > 0 && !is_sink { Some(id) } else { None }
            })
            .collect();
        return Err(BatchExportError::CyclicDependency { cycle_nodes });
    }

    let mut scheduled_nodes: BTreeMap<String, ScheduledNode> = BTreeMap::new();
    let mut shared_node_ids: Vec<String> = Vec::new();
    let mut total_logical_references = 0usize;

    for (node_id, node) in &active_nodes {
        let wave_index = match wave_assignment.get(node_id) {
            Some(&idx) => idx,
            None => 0,
        };
        let node_consumers = match consumers.get(node_id) {
            Some(set) => set.clone(),
            None => BTreeSet::new(),
        };
        let ref_count = node_consumers.len();
        let reused_across_consumers = node.kind != RenderNodeKind::StemEncodeSink && ref_count > 1;
        if node.kind != RenderNodeKind::StemEncodeSink {
            total_logical_references += ref_count;
            if reused_across_consumers {
                shared_node_ids.push(node_id.clone());
            }
        }

        let mut release_after_wave = wave_index;
        for consumer_id in &node_consumers {
            if let Some(&consumer_wave) = wave_assignment.get(consumer_id) {
                if consumer_wave > release_after_wave {
                    release_after_wave = consumer_wave;
                }
            }
        }

        scheduled_nodes.insert(
            node_id.clone(),
            ScheduledNode {
                node_id: node_id.clone(),
                kind: node.kind,
                wave_index,
                upstream_ids: node.upstream_ids.clone(),
                consumer_ids: node_consumers,
                ref_count,
                reused_across_consumers,
                release_after_wave,
                channel_count: node.channel_count,
                estimated_cost_units: node.estimated_cost_units,
            },
        );
    }

    let unique_upstream_nodes = reachable_upstream.len();
    let deduplicated_renders_saved = total_logical_references.saturating_sub(unique_upstream_nodes);

    let max_duration_ms = match sink_tail_duration_by_node.values().copied().max() {
        Some(ms) => ms,
        None => spec.timeline_duration_ms,
    };

    let mut peak_retained_buffers = 0usize;
    let mut temp_cache_peak_bytes = 0u64;
    for wave in &waves {
        let mut retained_count = 0usize;
        let mut retained_bytes = 0u64;
        for node in scheduled_nodes.values() {
            if node.kind == RenderNodeKind::StemEncodeSink {
                continue;
            }
            if node.wave_index <= wave.wave_index && wave.wave_index <= node.release_after_wave {
                retained_count += 1;
                let buf_bytes = AudioExportFormat::WavFloat32.estimate_file_bytes(
                    spec.sample_rate_hz,
                    node.channel_count,
                    max_duration_ms,
                );
                retained_bytes = retained_bytes.saturating_add(buf_bytes);
            }
        }
        if retained_count > peak_retained_buffers {
            peak_retained_buffers = retained_count;
        }
        if retained_bytes > temp_cache_peak_bytes {
            temp_cache_peak_bytes = retained_bytes;
        }
    }

    let total_output_bytes: u64 = output_files
        .iter()
        .fold(0u64, |acc, item| acc.saturating_add(item.estimated_bytes));
    let effective_temp_bytes = if spec.target_storage.include_temp_cache_bytes {
        temp_cache_peak_bytes
    } else {
        0
    };
    let required_bytes = total_output_bytes
        .saturating_add(effective_temp_bytes)
        .saturating_add(spec.target_storage.safety_reserve_bytes);

    if required_bytes > spec.target_storage.available_bytes {
        return Err(BatchExportError::InsufficientDiskSpace {
            required_bytes,
            available_bytes: spec.target_storage.available_bytes,
            shortfall_bytes: required_bytes - spec.target_storage.available_bytes,
        });
    }

    let storage_report = StorageEstimateReport {
        total_output_bytes,
        temp_cache_peak_bytes: effective_temp_bytes,
        safety_reserve_bytes: spec.target_storage.safety_reserve_bytes,
        required_bytes,
        available_bytes: spec.target_storage.available_bytes,
        remaining_headroom_bytes: spec.target_storage.available_bytes - required_bytes,
    };

    let reuse_summary = UpstreamReuseSummary {
        total_logical_references,
        unique_upstream_nodes,
        deduplicated_renders_saved,
        pruned_unused_nodes,
        shared_node_ids,
        peak_retained_buffers,
    };

    Ok(BatchStemExportPlan {
        waves,
        scheduled_nodes,
        reuse_summary,
        output_files,
        filename_collisions,
        storage_report,
    })
}

#[cfg(test)]
mod tests;
