use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_TEMPO_BPM: f64 = 999.0;
const MAX_BEATS_PER_BAR: u32 = 64;
const MAX_TAIL_MS_LIMIT: f64 = 600_000.0;
const MAX_FILENAME_BYTES_MIN: usize = 16;
const MAX_FILENAME_BYTES_LIMIT: usize = 255;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum ExportSpecError {
    InvalidSampleRate(u32),
    InvalidTempo(String),
    InvalidBeatsPerBar(u32),
    InvalidTimelineLength,
    EmptyRegionList,
    EmptyRegionName(u64),
    DuplicateRegionId(u64),
    InvalidBeatRange {
        region_id: u64,
        start_beat: String,
        end_beat: String,
    },
    InvalidSampleRange {
        region_id: u64,
        start_sample: u64,
        end_sample: u64,
    },
    RegionOutOfBounds {
        region_id: u64,
        end_sample: u64,
        max_timeline_samples: u64,
    },
    BeatSampleMismatch {
        region_id: u64,
        expected_samples: u64,
        actual_samples: u64,
        tolerance_samples: u64,
    },
    OverlappingRegions {
        first_id: u64,
        second_id: u64,
    },
    EmptyTemplate,
    UnbalancedBraces,
    UnknownPlaceholder(String),
    InvalidExtension(String),
    InvalidMaxFilenameBytes(usize),
    InvalidReplacementChar(char),
    EmptyExpandedFilename(u64),
    InvalidTailValue(String),
    TailExceedsLimit {
        tail_ms: String,
        max_tail_ms: String,
    },
    InvalidFadeOut {
        fade_out_ms: String,
        max_allowed_ms: String,
    },
    AllRegionsSkipped,
}

impl ExportSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate(sr) => {
                format!("采样率无效：{sr} Hz，允许范围为 1..={MAX_SAMPLE_RATE_HZ} Hz")
            }
            Self::InvalidTempo(bpm) => {
                format!("速度 BPM 无效：{bpm}，必须为有限正数且不超过 {MAX_TEMPO_BPM}")
            }
            Self::InvalidBeatsPerBar(bpb) => {
                format!("每小节拍数无效：{bpb}，允许范围为 1..={MAX_BEATS_PER_BAR}")
            }
            Self::InvalidTimelineLength => "时间线总采样点数必须大于 0".to_string(),
            Self::EmptyRegionList => "标记区段列表不能为空".to_string(),
            Self::EmptyRegionName(id) => format!("区段 #{id} 的名称不能为空"),
            Self::DuplicateRegionId(id) => format!("检测到重复的区段 ID：{id}"),
            Self::InvalidBeatRange {
                region_id,
                start_beat,
                end_beat,
            } => {
                format!("区段 #{region_id} 的拍号范围无效：起始拍 {start_beat}，结束拍 {end_beat}")
            }
            Self::InvalidSampleRange {
                region_id,
                start_sample,
                end_sample,
            } => format!(
                "区段 #{region_id} 的采样范围无效：起始采样点 {start_sample}，结束采样点 {end_sample}"
            ),
            Self::RegionOutOfBounds {
                region_id,
                end_sample,
                max_timeline_samples,
            } => format!(
                "区段 #{region_id} 的结束采样点 {end_sample} 超出时间线上界 {max_timeline_samples}"
            ),
            Self::BeatSampleMismatch {
                region_id,
                expected_samples,
                actual_samples,
                tolerance_samples,
            } => format!(
                "区段 #{region_id} 的拍号与采样点换算不一致：期望 {expected_samples}，实际 {actual_samples}，容差 {tolerance_samples}"
            ),
            Self::OverlappingRegions {
                first_id,
                second_id,
            } => format!("检测到重叠区段：#{first_id} 与 #{second_id} 存在时间交集"),
            Self::EmptyTemplate => "文件命名模板不能为空".to_string(),
            Self::UnbalancedBraces => "文件命名模板中的花括号未成对闭合".to_string(),
            Self::UnknownPlaceholder(token) => format!("文件命名模板包含未知占位符：{{{token}}}"),
            Self::InvalidExtension(ext) => format!("输出文件扩展名无效：{ext}"),
            Self::InvalidMaxFilenameBytes(len) => format!(
                "文件名最大字节数无效：{len}，允许范围为 {MAX_FILENAME_BYTES_MIN}..={MAX_FILENAME_BYTES_LIMIT}"
            ),
            Self::InvalidReplacementChar(ch) => {
                format!("非法字符替换符无效：{ch:?}，不能为路径分隔符或控制字符")
            }
            Self::EmptyExpandedFilename(id) => {
                format!("区段 #{id} 展开并清洗后的文件名为空")
            }
            Self::InvalidTailValue(val) => {
                format!("尾音延展参数无效：{val}，必须为有限非负数且不超过上限")
            }
            Self::TailExceedsLimit {
                tail_ms,
                max_tail_ms,
            } => format!("尾音延展时长 {tail_ms} ms 超过允许上限 {max_tail_ms} ms"),
            Self::InvalidFadeOut {
                fade_out_ms,
                max_allowed_ms,
            } => format!("尾音淡出时长 {fade_out_ms} ms 无效，允许范围为 0..={max_allowed_ms} ms"),
            Self::AllRegionsSkipped => "所有区段均被禁用或因重叠策略跳过，渲染队列为空".to_string(),
        }
    }
}

impl fmt::Display for ExportSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ExportSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineContext {
    pub sample_rate_hz: u32,
    pub tempo_bpm: f64,
    pub beats_per_bar: u32,
    pub max_timeline_samples: u64,
}

impl TimelineContext {
    pub fn validate(&self) -> Result<(), ExportSpecError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ExportSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.tempo_bpm.is_finite() || self.tempo_bpm <= 0.0 || self.tempo_bpm > MAX_TEMPO_BPM {
            return Err(ExportSpecError::InvalidTempo(format!(
                "{:.3}",
                self.tempo_bpm
            )));
        }
        if self.beats_per_bar == 0 || self.beats_per_bar > MAX_BEATS_PER_BAR {
            return Err(ExportSpecError::InvalidBeatsPerBar(self.beats_per_bar));
        }
        if self.max_timeline_samples == 0 {
            return Err(ExportSpecError::InvalidTimelineLength);
        }
        Ok(())
    }

    pub fn beats_to_samples(&self, beats: f64) -> Result<u64, ExportSpecError> {
        self.validate()?;
        if !beats.is_finite() || beats < 0.0 {
            return Err(ExportSpecError::InvalidBeatRange {
                region_id: 0,
                start_beat: format!("{beats:.3}"),
                end_beat: format!("{beats:.3}"),
            });
        }
        let seconds = beats * 60.0 / self.tempo_bpm;
        let samples = (seconds * f64::from(self.sample_rate_hz)).round();
        if !samples.is_finite() || samples < 0.0 || samples > (u64::MAX as f64) {
            return Err(ExportSpecError::InvalidBeatRange {
                region_id: 0,
                start_beat: format!("{beats:.3}"),
                end_beat: "溢出".to_string(),
            });
        }
        Ok(samples as u64)
    }

    pub fn ms_to_samples(&self, ms: f64) -> u64 {
        if !ms.is_finite() || ms <= 0.0 {
            return 0;
        }
        let samples = (ms / 1000.0 * f64::from(self.sample_rate_hz)).round();
        if !samples.is_finite() || samples <= 0.0 {
            0
        } else if samples > (u64::MAX as f64) {
            u64::MAX
        } else {
            samples as u64
        }
    }

    pub fn samples_to_ms(&self, samples: u64) -> f64 {
        if self.sample_rate_hz == 0 {
            return 0.0;
        }
        (samples as f64) * 1000.0 / f64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegionEntry {
    pub id: u64,
    pub name: String,
    pub category: String,
    pub color_tag: String,
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub priority: i32,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    Reject,
    KeepEarlierStart,
    KeepHigherPriority,
    TrimLaterStart,
    AllowOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueOrder {
    StartSampleAsc,
    StartSampleDesc,
    NameAsc,
    PriorityDesc,
    InputOrder,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TailMode {
    None,
    FixedMs(f64),
    FixedSamples(u64),
    FixedBeats(f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailPolicy {
    pub mode: TailMode,
    pub max_tail_ms: f64,
    pub fade_out_ms: f64,
    pub clamp_to_timeline_end: bool,
}

impl Default for TailPolicy {
    fn default() -> Self {
        Self {
            mode: TailMode::None,
            max_tail_ms: 10_000.0,
            fade_out_ms: 0.0,
            clamp_to_timeline_end: false,
        }
    }
}

impl TailPolicy {
    pub fn resolve_tail_samples(&self, ctx: &TimelineContext) -> Result<u64, ExportSpecError> {
        ctx.validate()?;
        if !self.max_tail_ms.is_finite()
            || self.max_tail_ms < 0.0
            || self.max_tail_ms > MAX_TAIL_MS_LIMIT
        {
            return Err(ExportSpecError::InvalidTailValue(format!(
                "{:.3}",
                self.max_tail_ms
            )));
        }
        let tail_samples = match self.mode {
            TailMode::None => 0,
            TailMode::FixedMs(ms) => {
                if !ms.is_finite() || ms < 0.0 {
                    return Err(ExportSpecError::InvalidTailValue(format!("{ms:.3} ms")));
                }
                ctx.ms_to_samples(ms)
            }
            TailMode::FixedSamples(samples) => samples,
            TailMode::FixedBeats(beats) => {
                if !beats.is_finite() || beats < 0.0 {
                    return Err(ExportSpecError::InvalidTailValue(format!("{beats:.3} 拍")));
                }
                ctx.beats_to_samples(beats)?
            }
        };
        let tail_ms = ctx.samples_to_ms(tail_samples);
        if tail_ms > self.max_tail_ms + 1e-6 {
            return Err(ExportSpecError::TailExceedsLimit {
                tail_ms: format!("{tail_ms:.2}"),
                max_tail_ms: format!("{:.2}", self.max_tail_ms),
            });
        }
        if !self.fade_out_ms.is_finite() || self.fade_out_ms < 0.0 {
            return Err(ExportSpecError::InvalidFadeOut {
                fade_out_ms: format!("{:.2}", self.fade_out_ms),
                max_allowed_ms: format!("{tail_ms:.2}"),
            });
        }
        if self.fade_out_ms > 0.0 && tail_samples > 0 && self.fade_out_ms > tail_ms + 1e-6 {
            return Err(ExportSpecError::InvalidFadeOut {
                fade_out_ms: format!("{:.2}", self.fade_out_ms),
                max_allowed_ms: format!("{tail_ms:.2}"),
            });
        }
        Ok(tail_samples)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingTemplate {
    pub pattern: String,
    pub extension: String,
    pub index_padding: usize,
    pub replacement_char: char,
    pub collapse_replacements: bool,
    pub max_filename_bytes: usize,
}

impl Default for NamingTemplate {
    fn default() -> Self {
        Self {
            pattern: "{index}_{name}".to_string(),
            extension: "wav".to_string(),
            index_padding: 2,
            replacement_char: '_',
            collapse_replacements: true,
            max_filename_bytes: 128,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TemplatePart {
    Literal(String),
    Placeholder(String),
}

impl NamingTemplate {
    pub fn validate(&self) -> Result<(), ExportSpecError> {
        if self.pattern.trim().is_empty() {
            return Err(ExportSpecError::EmptyTemplate);
        }
        if self.max_filename_bytes < MAX_FILENAME_BYTES_MIN
            || self.max_filename_bytes > MAX_FILENAME_BYTES_LIMIT
        {
            return Err(ExportSpecError::InvalidMaxFilenameBytes(
                self.max_filename_bytes,
            ));
        }
        if is_illegal_filename_char(self.replacement_char) || self.replacement_char == '.' {
            return Err(ExportSpecError::InvalidReplacementChar(
                self.replacement_char,
            ));
        }
        let clean_ext = self.extension.trim().trim_start_matches('.');
        if clean_ext.is_empty()
            || clean_ext.chars().any(is_illegal_filename_char)
            || clean_ext.contains('.')
            || clean_ext.contains(' ')
        {
            return Err(ExportSpecError::InvalidExtension(self.extension.clone()));
        }
        let parts = parse_template(&self.pattern)?;
        for part in parts {
            if let TemplatePart::Placeholder(name) = part
                && !is_supported_placeholder(&name)
            {
                return Err(ExportSpecError::UnknownPlaceholder(name));
            }
        }
        Ok(())
    }

    pub fn expand_filename(
        &self,
        order_index: usize,
        region: &RegionEntry,
        ctx: &TimelineContext,
        tail_ms: u64,
    ) -> Result<String, ExportSpecError> {
        self.validate()?;
        let parts = parse_template(&self.pattern)?;
        let mut raw = String::new();
        let bar_number =
            ((region.start_beat / f64::from(ctx.beats_per_bar)).floor() as u64).saturating_add(1);
        let start_beat_int = region.start_beat.floor() as u64;
        let clean_ext = self.extension.trim().trim_start_matches('.');
        for part in parts {
            match part {
                TemplatePart::Literal(lit) => raw.push_str(&lit),
                TemplatePart::Placeholder(token) => match token.as_str() {
                    "index" => {
                        let width = self.index_padding;
                        raw.push_str(&format!("{order_index:0width$}"));
                    }
                    "id" => raw.push_str(&region.id.to_string()),
                    "name" => raw.push_str(&region.name),
                    "category" => raw.push_str(&region.category),
                    "color" => raw.push_str(&region.color_tag),
                    "start_bar" => raw.push_str(&bar_number.to_string()),
                    "start_beat" => raw.push_str(&start_beat_int.to_string()),
                    "start_sample" => raw.push_str(&region.start_sample.to_string()),
                    "end_sample" => raw.push_str(&region.end_sample.to_string()),
                    "tail_ms" => raw.push_str(&tail_ms.to_string()),
                    "sr" => raw.push_str(&ctx.sample_rate_hz.to_string()),
                    "ext" => raw.push_str(clean_ext),
                    other => {
                        return Err(ExportSpecError::UnknownPlaceholder(other.to_string()));
                    }
                },
            }
        }
        let mut sanitized =
            sanitize_filename_stem(&raw, self.replacement_char, self.collapse_replacements);
        if sanitized.is_empty() {
            return Err(ExportSpecError::EmptyExpandedFilename(region.id));
        }
        if is_windows_reserved_name(&sanitized) {
            sanitized.push(self.replacement_char);
        }
        let ext_suffix = format!(".{clean_ext}");
        let max_stem_bytes = self.max_filename_bytes.saturating_sub(ext_suffix.len());
        if max_stem_bytes == 0 {
            return Err(ExportSpecError::InvalidMaxFilenameBytes(
                self.max_filename_bytes,
            ));
        }
        let truncated = truncate_utf8_bytes(&sanitized, max_stem_bytes);
        let final_stem = truncated.trim_end_matches([' ', '.']);
        if final_stem.is_empty() {
            return Err(ExportSpecError::EmptyExpandedFilename(region.id));
        }
        Ok(format!("{final_stem}{ext_suffix}"))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportPlanConfig {
    pub overlap_policy: OverlapPolicy,
    pub queue_order: QueueOrder,
    pub tail_policy: TailPolicy,
    pub naming_template: NamingTemplate,
    pub beat_sample_tolerance_samples: Option<u64>,
}

impl Default for ExportPlanConfig {
    fn default() -> Self {
        Self {
            overlap_policy: OverlapPolicy::Reject,
            queue_order: QueueOrder::StartSampleAsc,
            tail_policy: TailPolicy::default(),
            naming_template: NamingTemplate::default(),
            beat_sample_tolerance_samples: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    Disabled,
    OverlapConflict { kept_region_id: u64 },
    TrimmedToEmpty { kept_region_id: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedRegion {
    pub region_id: u64,
    pub region_name: String,
    pub reason: SkipReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderQueueItem {
    pub order_index: usize,
    pub region_id: u64,
    pub region_name: String,
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub tail_samples: u64,
    pub render_end_sample: u64,
    pub total_samples: u64,
    pub fade_out_samples: u64,
    pub output_filename: String,
    pub was_trimmed: bool,
    pub was_deduplicated: bool,
    pub clamped_to_timeline: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchRenderPlan {
    pub items: Vec<RenderQueueItem>,
    pub skipped: Vec<SkippedRegion>,
    pub overlap_count: usize,
    pub deduplicated_count: usize,
    pub total_render_samples: u64,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone)]
struct WorkingRegion {
    input_pos: usize,
    region: RegionEntry,
    was_trimmed: bool,
}

pub fn build_batch_render_plan(
    ctx: &TimelineContext,
    regions: &[RegionEntry],
    config: &ExportPlanConfig,
) -> Result<BatchRenderPlan, ExportSpecError> {
    ctx.validate()?;
    config.naming_template.validate()?;
    let tail_samples = config.tail_policy.resolve_tail_samples(ctx)?;
    let tail_ms_u64 = ctx.samples_to_ms(tail_samples).round() as u64;
    if regions.is_empty() {
        return Err(ExportSpecError::EmptyRegionList);
    }

    let mut seen_ids = BTreeSet::new();
    let mut active = Vec::new();
    let mut skipped = Vec::new();

    for (pos, region) in regions.iter().enumerate() {
        validate_region(ctx, region, config.beat_sample_tolerance_samples)?;
        if !seen_ids.insert(region.id) {
            return Err(ExportSpecError::DuplicateRegionId(region.id));
        }
        if !region.enabled {
            skipped.push(SkippedRegion {
                region_id: region.id,
                region_name: region.name.clone(),
                reason: SkipReason::Disabled,
            });
            continue;
        }
        active.push(WorkingRegion {
            input_pos: pos,
            region: region.clone(),
            was_trimmed: false,
        });
    }

    if active.is_empty() {
        return Err(ExportSpecError::AllRegionsSkipped);
    }

    let (resolved, overlap_count, mut overlap_skipped) =
        resolve_overlaps(active, config.overlap_policy)?;
    skipped.append(&mut overlap_skipped);

    if resolved.is_empty() {
        return Err(ExportSpecError::AllRegionsSkipped);
    }

    let mut ordered = resolved;
    sort_working_regions(&mut ordered, config.queue_order);

    let mut used_names: BTreeMap<String, usize> = BTreeMap::new();
    let mut items = Vec::with_capacity(ordered.len());
    let mut deduplicated_count = 0usize;
    let mut total_render_samples = 0u64;
    let fade_out_samples_cfg = ctx.ms_to_samples(config.tail_policy.fade_out_ms);

    for (idx, wr) in ordered.into_iter().enumerate() {
        let order_index = idx + 1;
        let region = wr.region;
        let raw_end = region.end_sample.saturating_add(tail_samples);
        let (render_end_sample, clamped_to_timeline) =
            if config.tail_policy.clamp_to_timeline_end && raw_end > ctx.max_timeline_samples {
                (ctx.max_timeline_samples, true)
            } else {
                (raw_end, false)
            };
        let applied_tail = render_end_sample.saturating_sub(region.end_sample);
        let total_samples = render_end_sample.saturating_sub(region.start_sample);
        if total_samples == 0 {
            skipped.push(SkippedRegion {
                region_id: region.id,
                region_name: region.name,
                reason: SkipReason::TrimmedToEmpty {
                    kept_region_id: region.id,
                },
            });
            continue;
        }
        let fade_out_samples = if fade_out_samples_cfg > total_samples {
            return Err(ExportSpecError::InvalidFadeOut {
                fade_out_ms: format!("{:.2}", config.tail_policy.fade_out_ms),
                max_allowed_ms: format!("{:.2}", ctx.samples_to_ms(total_samples)),
            });
        } else {
            fade_out_samples_cfg
        };

        let expanded = config.naming_template.expand_filename(
            order_index,
            &region,
            ctx,
            if tail_samples > 0 {
                ctx.samples_to_ms(applied_tail).round() as u64
            } else {
                tail_ms_u64
            },
        )?;
        let (output_filename, was_deduplicated) = deduplicate_filename(
            &expanded,
            &mut used_names,
            config.naming_template.replacement_char,
            config.naming_template.max_filename_bytes,
        );
        if was_deduplicated {
            deduplicated_count += 1;
        }
        total_render_samples = total_render_samples.saturating_add(total_samples);

        items.push(RenderQueueItem {
            order_index,
            region_id: region.id,
            region_name: region.name,
            start_beat: region.start_beat,
            end_beat: region.end_beat,
            start_sample: region.start_sample,
            end_sample: region.end_sample,
            tail_samples: applied_tail,
            render_end_sample,
            total_samples,
            fade_out_samples,
            output_filename,
            was_trimmed: wr.was_trimmed,
            was_deduplicated,
            clamped_to_timeline,
        });
    }

    if items.is_empty() {
        return Err(ExportSpecError::AllRegionsSkipped);
    }

    let digest_fnv1a64 = compute_plan_digest(&items, overlap_count, deduplicated_count);

    Ok(BatchRenderPlan {
        items,
        skipped,
        overlap_count,
        deduplicated_count,
        total_render_samples,
        digest_fnv1a64,
    })
}

fn validate_region(
    ctx: &TimelineContext,
    region: &RegionEntry,
    beat_sample_tolerance_samples: Option<u64>,
) -> Result<(), ExportSpecError> {
    if region.name.trim().is_empty() {
        return Err(ExportSpecError::EmptyRegionName(region.id));
    }
    if !region.start_beat.is_finite()
        || !region.end_beat.is_finite()
        || region.start_beat < 0.0
        || region.end_beat <= region.start_beat
    {
        return Err(ExportSpecError::InvalidBeatRange {
            region_id: region.id,
            start_beat: format!("{:.3}", region.start_beat),
            end_beat: format!("{:.3}", region.end_beat),
        });
    }
    if region.end_sample <= region.start_sample {
        return Err(ExportSpecError::InvalidSampleRange {
            region_id: region.id,
            start_sample: region.start_sample,
            end_sample: region.end_sample,
        });
    }
    if region.end_sample > ctx.max_timeline_samples {
        return Err(ExportSpecError::RegionOutOfBounds {
            region_id: region.id,
            end_sample: region.end_sample,
            max_timeline_samples: ctx.max_timeline_samples,
        });
    }
    if let Some(tolerance) = beat_sample_tolerance_samples {
        let expected_start = ctx.beats_to_samples(region.start_beat)?;
        let expected_end = ctx.beats_to_samples(region.end_beat)?;
        let start_diff = expected_start.abs_diff(region.start_sample);
        if start_diff > tolerance {
            return Err(ExportSpecError::BeatSampleMismatch {
                region_id: region.id,
                expected_samples: expected_start,
                actual_samples: region.start_sample,
                tolerance_samples: tolerance,
            });
        }
        let end_diff = expected_end.abs_diff(region.end_sample);
        if end_diff > tolerance {
            return Err(ExportSpecError::BeatSampleMismatch {
                region_id: region.id,
                expected_samples: expected_end,
                actual_samples: region.end_sample,
                tolerance_samples: tolerance,
            });
        }
    }
    Ok(())
}

fn resolve_overlaps(
    mut active: Vec<WorkingRegion>,
    policy: OverlapPolicy,
) -> Result<(Vec<WorkingRegion>, usize, Vec<SkippedRegion>), ExportSpecError> {
    let mut skipped = Vec::new();
    match policy {
        OverlapPolicy::AllowOverlap => {
            active.sort_by_key(|wr| (wr.region.start_sample, wr.region.id));
            let mut overlap_count = 0usize;
            for i in 0..active.len() {
                for j in (i + 1)..active.len() {
                    if active[j].region.start_sample < active[i].region.end_sample {
                        overlap_count += 1;
                    } else {
                        break;
                    }
                }
            }
            Ok((active, overlap_count, skipped))
        }
        OverlapPolicy::Reject => {
            active.sort_by_key(|wr| (wr.region.start_sample, wr.region.id));
            for pair in active.windows(2) {
                if pair[1].region.start_sample < pair[0].region.end_sample {
                    return Err(ExportSpecError::OverlappingRegions {
                        first_id: pair[0].region.id,
                        second_id: pair[1].region.id,
                    });
                }
            }
            Ok((active, 0, skipped))
        }
        OverlapPolicy::KeepEarlierStart => {
            active.sort_by_key(|wr| (wr.region.start_sample, wr.region.id));
            let mut kept: Vec<WorkingRegion> = Vec::new();
            let mut overlap_count = 0usize;
            for wr in active {
                if let Some(last) = kept.last()
                    && wr.region.start_sample < last.region.end_sample
                {
                    overlap_count += 1;
                    skipped.push(SkippedRegion {
                        region_id: wr.region.id,
                        region_name: wr.region.name,
                        reason: SkipReason::OverlapConflict {
                            kept_region_id: last.region.id,
                        },
                    });
                    continue;
                }
                kept.push(wr);
            }
            Ok((kept, overlap_count, skipped))
        }
        OverlapPolicy::TrimLaterStart => {
            active.sort_by_key(|wr| (wr.region.start_sample, wr.region.id));
            let mut kept: Vec<WorkingRegion> = Vec::new();
            let mut overlap_count = 0usize;
            for mut wr in active {
                if let Some(last) = kept.last()
                    && wr.region.start_sample < last.region.end_sample
                {
                    overlap_count += 1;
                    if wr.region.end_sample <= last.region.end_sample {
                        skipped.push(SkippedRegion {
                            region_id: wr.region.id,
                            region_name: wr.region.name,
                            reason: SkipReason::TrimmedToEmpty {
                                kept_region_id: last.region.id,
                            },
                        });
                        continue;
                    }
                    wr.region.start_sample = last.region.end_sample;
                    wr.was_trimmed = true;
                }
                kept.push(wr);
            }
            Ok((kept, overlap_count, skipped))
        }
        OverlapPolicy::KeepHigherPriority => {
            active.sort_by(|a, b| {
                b.region
                    .priority
                    .cmp(&a.region.priority)
                    .then_with(|| a.region.start_sample.cmp(&b.region.start_sample))
                    .then_with(|| a.region.id.cmp(&b.region.id))
            });
            let mut kept: Vec<WorkingRegion> = Vec::new();
            let mut overlap_count = 0usize;
            for wr in active {
                if let Some(conflict) = kept.iter().find(|k| {
                    wr.region.start_sample < k.region.end_sample
                        && k.region.start_sample < wr.region.end_sample
                }) {
                    overlap_count += 1;
                    skipped.push(SkippedRegion {
                        region_id: wr.region.id,
                        region_name: wr.region.name,
                        reason: SkipReason::OverlapConflict {
                            kept_region_id: conflict.region.id,
                        },
                    });
                    continue;
                }
                kept.push(wr);
            }
            Ok((kept, overlap_count, skipped))
        }
    }
}

fn sort_working_regions(items: &mut [WorkingRegion], order: QueueOrder) {
    match order {
        QueueOrder::StartSampleAsc => {
            items.sort_by_key(|wr| (wr.region.start_sample, wr.region.id));
        }
        QueueOrder::StartSampleDesc => {
            items.sort_by(|a, b| {
                b.region
                    .start_sample
                    .cmp(&a.region.start_sample)
                    .then_with(|| a.region.id.cmp(&b.region.id))
            });
        }
        QueueOrder::NameAsc => {
            items.sort_by(|a, b| {
                a.region
                    .name
                    .cmp(&b.region.name)
                    .then_with(|| a.region.id.cmp(&b.region.id))
            });
        }
        QueueOrder::PriorityDesc => {
            items.sort_by(|a, b| {
                b.region
                    .priority
                    .cmp(&a.region.priority)
                    .then_with(|| a.region.start_sample.cmp(&b.region.start_sample))
                    .then_with(|| a.region.id.cmp(&b.region.id))
            });
        }
        QueueOrder::InputOrder => {
            items.sort_by_key(|wr| wr.input_pos);
        }
    }
}

fn parse_template(pattern: &str) -> Result<Vec<TemplatePart>, ExportSpecError> {
    let mut parts = Vec::new();
    let mut buf = String::new();
    let mut in_brace = false;
    for ch in pattern.chars() {
        match ch {
            '{' => {
                if in_brace {
                    return Err(ExportSpecError::UnbalancedBraces);
                }
                if !buf.is_empty() {
                    parts.push(TemplatePart::Literal(std::mem::take(&mut buf)));
                }
                in_brace = true;
            }
            '}' => {
                if !in_brace {
                    return Err(ExportSpecError::UnbalancedBraces);
                }
                if buf.is_empty() {
                    return Err(ExportSpecError::UnknownPlaceholder(String::new()));
                }
                parts.push(TemplatePart::Placeholder(std::mem::take(&mut buf)));
                in_brace = false;
            }
            other => buf.push(other),
        }
    }
    if in_brace {
        return Err(ExportSpecError::UnbalancedBraces);
    }
    if !buf.is_empty() {
        parts.push(TemplatePart::Literal(buf));
    }
    Ok(parts)
}

fn is_supported_placeholder(name: &str) -> bool {
    matches!(
        name,
        "index"
            | "id"
            | "name"
            | "category"
            | "color"
            | "start_bar"
            | "start_beat"
            | "start_sample"
            | "end_sample"
            | "tail_ms"
            | "sr"
            | "ext"
    )
}

fn is_illegal_filename_char(ch: char) -> bool {
    matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || (ch as u32) < 0x20
}

fn sanitize_filename_stem(raw: &str, replacement: char, collapse: bool) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_rep = false;
    for ch in raw.chars() {
        let mapped = if is_illegal_filename_char(ch) {
            replacement
        } else {
            ch
        };
        if mapped == replacement {
            if collapse && prev_rep {
                continue;
            }
            prev_rep = true;
            out.push(mapped);
        } else {
            prev_rep = false;
            out.push(mapped);
        }
    }
    out.trim_matches([' ', '.']).to_string()
}

fn is_windows_reserved_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn deduplicate_filename(
    filename: &str,
    used: &mut BTreeMap<String, usize>,
    replacement: char,
    max_bytes: usize,
) -> (String, bool) {
    let key = filename.to_ascii_lowercase();
    if let Some(mut count) = used.get(&key).copied() {
        let (stem, ext) = match filename.rfind('.') {
            Some(pos) => (&filename[..pos], &filename[pos..]),
            None => (filename, ""),
        };
        loop {
            count += 1;
            let suffix = format!("{replacement}{count}");
            let max_stem = max_bytes.saturating_sub(ext.len() + suffix.len());
            let trimmed_stem = truncate_utf8_bytes(stem, max_stem).trim_end_matches([' ', '.']);
            let candidate = format!("{trimmed_stem}{suffix}{ext}");
            let cand_key = candidate.to_ascii_lowercase();
            if !used.contains_key(&cand_key) {
                used.insert(key, count);
                used.insert(cand_key, 1);
                return (candidate, true);
            }
        }
    } else {
        used.insert(key, 1);
        (filename.to_string(), false)
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_plan_digest(
    items: &[RenderQueueItem],
    overlap_count: usize,
    deduplicated_count: usize,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update(&mut hash, &overlap_count.to_le_bytes());
    fnv1a_update(&mut hash, &deduplicated_count.to_le_bytes());
    for item in items {
        fnv1a_update(&mut hash, &item.order_index.to_le_bytes());
        fnv1a_update(&mut hash, &item.region_id.to_le_bytes());
        fnv1a_update(&mut hash, &item.start_sample.to_le_bytes());
        fnv1a_update(&mut hash, &item.render_end_sample.to_le_bytes());
        fnv1a_update(&mut hash, &item.tail_samples.to_le_bytes());
        fnv1a_update(&mut hash, item.output_filename.as_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
