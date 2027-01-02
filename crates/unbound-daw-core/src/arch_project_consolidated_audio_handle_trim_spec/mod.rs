use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsolidateTrimError {
    InvalidPolicy(String),
    InvalidAsset {
        source_id: String,
        reason: String,
    },
    InvalidClip {
        clip_id: String,
        reason: String,
    },
    DuplicateSourceId(String),
    DuplicateClipId(String),
    MissingSource {
        clip_id: String,
        source_id: String,
    },
    ClipOutOfBounds {
        clip_id: String,
        source_id: String,
        clip_end: u64,
        asset_total: u64,
    },
    ArithmeticOverflow(String),
    PathConflict(String),
    RewriteIntegrityViolation(String),
}

impl fmt::Display for ConsolidateTrimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "整理余量策略无效: {}", msg),
            Self::InvalidAsset { source_id, reason } => {
                write!(f, "源音频资产 {} 无效: {}", source_id, reason)
            }
            Self::InvalidClip { clip_id, reason } => {
                write!(f, "音频片段 {} 无效: {}", clip_id, reason)
            }
            Self::DuplicateSourceId(id) => write!(f, "存在重复的源音频标识: {}", id),
            Self::DuplicateClipId(id) => write!(f, "存在重复的音频片段标识: {}", id),
            Self::MissingSource { clip_id, source_id } => {
                write!(f, "音频片段 {} 引用的源音频 {} 不存在", clip_id, source_id)
            }
            Self::ClipOutOfBounds {
                clip_id,
                source_id,
                clip_end,
                asset_total,
            } => write!(
                f,
                "音频片段 {} 超出源音频 {} 长度范围: 结束采样 {} > 总采样 {}",
                clip_id, source_id, clip_end, asset_total
            ),
            Self::ArithmeticOverflow(ctx) => write!(f, "采样计数运算溢出: {}", ctx),
            Self::PathConflict(path) => write!(f, "整理后相对路径发生冲突: {}", path),
            Self::RewriteIntegrityViolation(msg) => write!(f, "源引重写完整性校验失败: {}", msg),
        }
    }
}

impl std::error::Error for ConsolidateTrimError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsolidateHandlePolicy {
    pub pre_handle_samples: u64,
    pub post_handle_samples: u64,
    pub merge_gap_samples: u64,
    pub max_source_duration_samples: u64,
    pub target_pool_dir: String,
    pub file_format_ext: String,
    pub normalize_case_for_path: bool,
    pub clamp_handles_to_asset_bounds: bool,
}

impl ConsolidateHandlePolicy {
    pub fn validate(&self) -> Result<(), ConsolidateTrimError> {
        let dir = self.target_pool_dir.trim();
        if dir.is_empty() {
            return Err(ConsolidateTrimError::InvalidPolicy(
                "目标整理目录不能为空".to_string(),
            ));
        }
        if dir.starts_with('/') || dir.starts_with('\\') || dir.contains("..") {
            return Err(ConsolidateTrimError::InvalidPolicy(
                "目标整理目录必须为安全的相对路径".to_string(),
            ));
        }
        let ext = self.file_format_ext.trim().trim_start_matches('.');
        if ext.is_empty() || ext.contains('/') || ext.contains('\\') {
            return Err(ConsolidateTrimError::InvalidPolicy(
                "输出文件扩展名无效".to_string(),
            ));
        }
        if self.max_source_duration_samples == 0 {
            return Err(ConsolidateTrimError::InvalidPolicy(
                "源音频最大时长上限必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

impl Default for ConsolidateHandlePolicy {
    fn default() -> Self {
        Self {
            pre_handle_samples: 48_000,
            post_handle_samples: 48_000,
            merge_gap_samples: 24_000,
            max_source_duration_samples: 48_000 * 60 * 60 * 4,
            target_pool_dir: "Audio/Consolidated".to_string(),
            file_format_ext: "wav".to_string(),
            normalize_case_for_path: true,
            clamp_handles_to_asset_bounds: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceAudioAsset {
    pub source_id: String,
    pub original_rel_path: String,
    pub total_samples: u64,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bit_depth: u16,
    pub is_external_unmanaged: bool,
}

impl SourceAudioAsset {
    pub fn validate(&self) -> Result<(), ConsolidateTrimError> {
        if self.source_id.trim().is_empty() {
            return Err(ConsolidateTrimError::InvalidAsset {
                source_id: self.source_id.clone(),
                reason: "源音频标识不能为空".to_string(),
            });
        }
        if self.original_rel_path.trim().is_empty() {
            return Err(ConsolidateTrimError::InvalidAsset {
                source_id: self.source_id.clone(),
                reason: "原始相对路径不能为空".to_string(),
            });
        }
        if self.total_samples == 0 {
            return Err(ConsolidateTrimError::InvalidAsset {
                source_id: self.source_id.clone(),
                reason: "总采样数必须大于零".to_string(),
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(ConsolidateTrimError::InvalidAsset {
                source_id: self.source_id.clone(),
                reason: "采样率必须大于零".to_string(),
            });
        }
        if self.channels == 0 {
            return Err(ConsolidateTrimError::InvalidAsset {
                source_id: self.source_id.clone(),
                reason: "声道数必须大于零".to_string(),
            });
        }
        if self.bit_depth == 0 {
            return Err(ConsolidateTrimError::InvalidAsset {
                source_id: self.source_id.clone(),
                reason: "位深必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipUsageRef {
    pub clip_id: String,
    pub track_id: String,
    pub source_id: String,
    pub source_start_sample: u64,
    pub source_length_samples: u64,
    pub timeline_start_sample: u64,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub muted: bool,
}

impl ClipUsageRef {
    pub fn validate(&self) -> Result<(), ConsolidateTrimError> {
        if self.clip_id.trim().is_empty() {
            return Err(ConsolidateTrimError::InvalidClip {
                clip_id: self.clip_id.clone(),
                reason: "片段标识不能为空".to_string(),
            });
        }
        if self.track_id.trim().is_empty() {
            return Err(ConsolidateTrimError::InvalidClip {
                clip_id: self.clip_id.clone(),
                reason: "所属轨道标识不能为空".to_string(),
            });
        }
        if self.source_id.trim().is_empty() {
            return Err(ConsolidateTrimError::InvalidClip {
                clip_id: self.clip_id.clone(),
                reason: "引用的源音频标识不能为空".to_string(),
            });
        }
        if self.source_length_samples == 0 {
            return Err(ConsolidateTrimError::InvalidClip {
                clip_id: self.clip_id.clone(),
                reason: "片段采样长度必须大于零".to_string(),
            });
        }
        if self.fade_in_samples > self.source_length_samples
            || self.fade_out_samples > self.source_length_samples
        {
            return Err(ConsolidateTrimError::InvalidClip {
                clip_id: self.clip_id.clone(),
                reason: "淡入或淡出长度不能超过片段长度".to_string(),
            });
        }
        Ok(())
    }

    pub fn source_end_sample(&self) -> Result<u64, ConsolidateTrimError> {
        self.source_start_sample
            .checked_add(self.source_length_samples)
            .ok_or_else(|| {
                ConsolidateTrimError::ArithmeticOverflow(format!(
                    "片段 {} 结束位置溢出",
                    self.clip_id
                ))
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandleTrimWindow {
    pub window_id: String,
    pub source_id: String,
    pub trim_start_sample: u64,
    pub trim_end_sample: u64,
    pub consolidated_rel_path: String,
    pub used_length_samples: u64,
    pub member_clip_ids: Vec<String>,
}

impl HandleTrimWindow {
    pub fn total_samples(&self) -> u64 {
        self.trim_end_sample.saturating_sub(self.trim_start_sample)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRefRewrite {
    pub clip_id: String,
    pub track_id: String,
    pub old_source_id: String,
    pub old_rel_path: String,
    pub old_start_sample: u64,
    pub new_source_id: String,
    pub new_rel_path: String,
    pub new_start_sample: u64,
    pub preserved_length_samples: u64,
    pub pre_handle_available_samples: u64,
    pub post_handle_available_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsolidateTrimSummary {
    pub total_clips: usize,
    pub unique_sources: usize,
    pub consolidated_window_count: usize,
    pub original_total_samples: u64,
    pub consolidated_total_samples: u64,
    pub saved_samples: u64,
    pub saved_ratio_bps: u32,
    pub rewrites_count: usize,
    pub skipped_muted_clips: usize,
    pub orphan_source_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsolidateTrimPlan {
    pub windows: Vec<HandleTrimWindow>,
    pub rewrites: Vec<SourceRefRewrite>,
    pub orphan_source_ids: Vec<String>,
    pub summary: ConsolidateTrimSummary,
}

pub fn compute_savings_ratio_bps(original_samples: u64, consolidated_samples: u64) -> u32 {
    if original_samples == 0 || consolidated_samples >= original_samples {
        return 0;
    }
    let saved = original_samples.saturating_sub(consolidated_samples) as u128;
    let orig = original_samples as u128;
    let bps = saved.saturating_mul(10_000) / orig;
    bps.min(10_000) as u32
}

pub fn sanitize_id_segment(raw: &str, normalize_case: bool) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            if normalize_case {
                out.push(ch.to_ascii_lowercase());
            } else {
                out.push(ch);
            }
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "item".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn format_consolidated_rel_path(
    target_dir: &str,
    source_id: &str,
    window_index: usize,
    ext: &str,
    normalize_case: bool,
) -> String {
    let dir = target_dir.trim().trim_end_matches('/');
    let clean_dir = dir.replace('\\', "/");
    let clean_ext = ext.trim().trim_start_matches('.');
    let final_ext = if normalize_case {
        clean_ext.to_ascii_lowercase()
    } else {
        clean_ext.to_string()
    };
    let clean_src = sanitize_id_segment(source_id, normalize_case);
    format!(
        "{}/{}_w{:03}.{}",
        clean_dir,
        clean_src,
        window_index.saturating_add(1),
        final_ext
    )
}

pub fn compute_clip_handle_bounds(
    clip: &ClipUsageRef,
    asset: &SourceAudioAsset,
    policy: &ConsolidateHandlePolicy,
) -> Result<(u64, u64), ConsolidateTrimError> {
    let clip_end = clip.source_end_sample()?;
    if clip_end > asset.total_samples {
        return Err(ConsolidateTrimError::ClipOutOfBounds {
            clip_id: clip.clip_id.clone(),
            source_id: asset.source_id.clone(),
            clip_end,
            asset_total: asset.total_samples,
        });
    }
    let raw_start = clip
        .source_start_sample
        .saturating_sub(policy.pre_handle_samples);
    let raw_end = clip_end
        .checked_add(policy.post_handle_samples)
        .ok_or_else(|| {
            ConsolidateTrimError::ArithmeticOverflow(format!(
                "片段 {} 后置余量计算溢出",
                clip.clip_id
            ))
        })?;

    if !policy.clamp_handles_to_asset_bounds {
        if clip.source_start_sample < policy.pre_handle_samples || raw_end > asset.total_samples {
            return Err(ConsolidateTrimError::ClipOutOfBounds {
                clip_id: clip.clip_id.clone(),
                source_id: asset.source_id.clone(),
                clip_end: raw_end,
                asset_total: asset.total_samples,
            });
        }
        return Ok((raw_start, raw_end));
    }

    let clamped_start = raw_start;
    let clamped_end = raw_end.min(asset.total_samples);
    Ok((clamped_start, clamped_end))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RawWindowSpan {
    start: u64,
    end: u64,
    clip_id: String,
    used_start: u64,
    used_end: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct MergedWindowSpan {
    start: u64,
    end: u64,
    used_start: u64,
    used_end: u64,
    clip_ids: Vec<String>,
}

fn merge_raw_spans(mut spans: Vec<RawWindowSpan>, merge_gap: u64) -> Vec<MergedWindowSpan> {
    spans.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then_with(|| a.end.cmp(&b.end))
            .then_with(|| a.clip_id.cmp(&b.clip_id))
    });

    let mut merged: Vec<MergedWindowSpan> = Vec::new();
    for span in spans {
        if let Some(last) = merged.last_mut() {
            let join_limit = last.end.saturating_add(merge_gap);
            if span.start <= join_limit {
                if span.end > last.end {
                    last.end = span.end;
                }
                if span.used_start < last.used_start {
                    last.used_start = span.used_start;
                }
                if span.used_end > last.used_end {
                    last.used_end = span.used_end;
                }
                last.clip_ids.push(span.clip_id);
                continue;
            }
        }
        merged.push(MergedWindowSpan {
            start: span.start,
            end: span.end,
            used_start: span.used_start,
            used_end: span.used_end,
            clip_ids: vec![span.clip_id],
        });
    }
    merged
}

pub fn build_consolidate_trim_plan(
    assets: &[SourceAudioAsset],
    clips: &[ClipUsageRef],
    policy: &ConsolidateHandlePolicy,
    include_muted: bool,
) -> Result<ConsolidateTrimPlan, ConsolidateTrimError> {
    policy.validate()?;

    let mut asset_map: BTreeMap<String, &SourceAudioAsset> = BTreeMap::new();
    for asset in assets {
        asset.validate()?;
        if asset.total_samples > policy.max_source_duration_samples {
            return Err(ConsolidateTrimError::InvalidAsset {
                source_id: asset.source_id.clone(),
                reason: "源音频时长超过策略上限".to_string(),
            });
        }
        if asset_map.contains_key(&asset.source_id) {
            return Err(ConsolidateTrimError::DuplicateSourceId(
                asset.source_id.clone(),
            ));
        }
        asset_map.insert(asset.source_id.clone(), asset);
    }

    let mut seen_clips: BTreeSet<String> = BTreeSet::new();
    let mut active_clips_by_id: BTreeMap<String, &ClipUsageRef> = BTreeMap::new();
    let mut spans_by_source: BTreeMap<String, Vec<RawWindowSpan>> = BTreeMap::new();
    let mut used_sources: BTreeSet<String> = BTreeSet::new();
    let mut skipped_muted_clips: usize = 0;

    for clip in clips {
        clip.validate()?;
        if !seen_clips.insert(clip.clip_id.clone()) {
            return Err(ConsolidateTrimError::DuplicateClipId(clip.clip_id.clone()));
        }
        let asset =
            asset_map
                .get(&clip.source_id)
                .ok_or_else(|| ConsolidateTrimError::MissingSource {
                    clip_id: clip.clip_id.clone(),
                    source_id: clip.source_id.clone(),
                })?;
        if clip.muted && !include_muted {
            skipped_muted_clips = skipped_muted_clips.saturating_add(1);
            continue;
        }
        let (trim_start, trim_end) = compute_clip_handle_bounds(clip, asset, policy)?;
        let clip_end = clip.source_end_sample()?;
        used_sources.insert(clip.source_id.clone());
        active_clips_by_id.insert(clip.clip_id.clone(), clip);
        spans_by_source
            .entry(clip.source_id.clone())
            .or_default()
            .push(RawWindowSpan {
                start: trim_start,
                end: trim_end,
                clip_id: clip.clip_id.clone(),
                used_start: clip.source_start_sample,
                used_end: clip_end,
            });
    }

    let mut orphan_source_ids: Vec<String> = Vec::new();
    for src_id in asset_map.keys() {
        if !used_sources.contains(src_id) {
            orphan_source_ids.push(src_id.clone());
        }
    }

    let mut windows: Vec<HandleTrimWindow> = Vec::new();
    let mut rewrites: Vec<SourceRefRewrite> = Vec::new();
    let mut used_paths: BTreeSet<String> = BTreeSet::new();

    for (source_id, raw_spans) in spans_by_source {
        let asset = match asset_map.get(&source_id) {
            Some(a) => *a,
            None => {
                return Err(ConsolidateTrimError::MissingSource {
                    clip_id: String::new(),
                    source_id,
                });
            }
        };
        let merged = merge_raw_spans(raw_spans, policy.merge_gap_samples);
        for (idx, span) in merged.into_iter().enumerate() {
            let rel_path = format_consolidated_rel_path(
                &policy.target_pool_dir,
                &source_id,
                idx,
                &policy.file_format_ext,
                policy.normalize_case_for_path,
            );
            let path_key = if policy.normalize_case_for_path {
                rel_path.to_ascii_lowercase()
            } else {
                rel_path.clone()
            };
            if !used_paths.insert(path_key) {
                return Err(ConsolidateTrimError::PathConflict(rel_path));
            }
            let window_id = format!(
                "{}_w{:03}",
                sanitize_id_segment(&source_id, policy.normalize_case_for_path),
                idx.saturating_add(1)
            );
            let used_length_samples = span.used_end.saturating_sub(span.used_start);
            let mut member_ids = span.clip_ids;
            member_ids.sort();

            for clip_id in &member_ids {
                let clip = match active_clips_by_id.get(clip_id) {
                    Some(c) => *c,
                    None => {
                        return Err(ConsolidateTrimError::RewriteIntegrityViolation(format!(
                            "找不到活动片段 {}",
                            clip_id
                        )));
                    }
                };
                let clip_end = clip.source_end_sample()?;
                let new_start = clip.source_start_sample.saturating_sub(span.start);
                let pre_avail = new_start;
                let post_avail = span.end.saturating_sub(clip_end);
                rewrites.push(SourceRefRewrite {
                    clip_id: clip.clip_id.clone(),
                    track_id: clip.track_id.clone(),
                    old_source_id: clip.source_id.clone(),
                    old_rel_path: asset.original_rel_path.clone(),
                    old_start_sample: clip.source_start_sample,
                    new_source_id: window_id.clone(),
                    new_rel_path: rel_path.clone(),
                    new_start_sample: new_start,
                    preserved_length_samples: clip.source_length_samples,
                    pre_handle_available_samples: pre_avail,
                    post_handle_available_samples: post_avail,
                });
            }

            windows.push(HandleTrimWindow {
                window_id,
                source_id: source_id.clone(),
                trim_start_sample: span.start,
                trim_end_sample: span.end,
                consolidated_rel_path: rel_path,
                used_length_samples,
                member_clip_ids: member_ids,
            });
        }
    }

    rewrites.sort_by(|a, b| a.clip_id.cmp(&b.clip_id));

    let mut original_total_samples: u64 = 0;
    for asset in assets {
        original_total_samples = original_total_samples
            .checked_add(asset.total_samples)
            .ok_or_else(|| {
                ConsolidateTrimError::ArithmeticOverflow("原始总采样数累计溢出".to_string())
            })?;
    }

    let mut consolidated_total_samples: u64 = 0;
    for window in &windows {
        consolidated_total_samples = consolidated_total_samples
            .checked_add(window.total_samples())
            .ok_or_else(|| {
                ConsolidateTrimError::ArithmeticOverflow("整理后总采样数累计溢出".to_string())
            })?;
    }

    let saved_samples = original_total_samples.saturating_sub(consolidated_total_samples);
    let saved_ratio_bps =
        compute_savings_ratio_bps(original_total_samples, consolidated_total_samples);

    let summary = ConsolidateTrimSummary {
        total_clips: clips.len(),
        unique_sources: used_sources.len(),
        consolidated_window_count: windows.len(),
        original_total_samples,
        consolidated_total_samples,
        saved_samples,
        saved_ratio_bps,
        rewrites_count: rewrites.len(),
        skipped_muted_clips,
        orphan_source_ids: orphan_source_ids.clone(),
    };

    Ok(ConsolidateTrimPlan {
        windows,
        rewrites,
        orphan_source_ids,
        summary,
    })
}

pub fn verify_rewrite_integrity(
    assets: &[SourceAudioAsset],
    clips: &[ClipUsageRef],
    plan: &ConsolidateTrimPlan,
) -> Result<(), ConsolidateTrimError> {
    let mut asset_map: BTreeMap<&str, &SourceAudioAsset> = BTreeMap::new();
    for asset in assets {
        asset_map.insert(asset.source_id.as_str(), asset);
    }
    let mut clip_map: BTreeMap<&str, &ClipUsageRef> = BTreeMap::new();
    for clip in clips {
        clip_map.insert(clip.clip_id.as_str(), clip);
    }
    let mut window_map: BTreeMap<&str, &HandleTrimWindow> = BTreeMap::new();
    for window in &plan.windows {
        window_map.insert(window.window_id.as_str(), window);
    }

    for rw in &plan.rewrites {
        let clip = clip_map.get(rw.clip_id.as_str()).ok_or_else(|| {
            ConsolidateTrimError::RewriteIntegrityViolation(format!(
                "重写记录引用了未知片段 {}",
                rw.clip_id
            ))
        })?;
        let window = window_map.get(rw.new_source_id.as_str()).ok_or_else(|| {
            ConsolidateTrimError::RewriteIntegrityViolation(format!(
                "重写记录引用了未知裁剪窗口 {}",
                rw.new_source_id
            ))
        })?;
        let asset = asset_map.get(rw.old_source_id.as_str()).ok_or_else(|| {
            ConsolidateTrimError::RewriteIntegrityViolation(format!(
                "重写记录引用了未知原始源 {}",
                rw.old_source_id
            ))
        })?;
        if window.source_id != rw.old_source_id {
            return Err(ConsolidateTrimError::RewriteIntegrityViolation(format!(
                "片段 {} 的裁剪窗口归属源不一致",
                rw.clip_id
            )));
        }
        if rw.old_rel_path != asset.original_rel_path {
            return Err(ConsolidateTrimError::RewriteIntegrityViolation(format!(
                "片段 {} 的原始路径与源资产不一致",
                rw.clip_id
            )));
        }
        if rw.preserved_length_samples != clip.source_length_samples {
            return Err(ConsolidateTrimError::RewriteIntegrityViolation(format!(
                "片段 {} 的重写长度与原始片段不一致",
                rw.clip_id
            )));
        }
        let reconstructed_start = window
            .trim_start_sample
            .checked_add(rw.new_start_sample)
            .ok_or_else(|| {
                ConsolidateTrimError::ArithmeticOverflow("还原起始采样位置溢出".to_string())
            })?;
        if reconstructed_start != clip.source_start_sample {
            return Err(ConsolidateTrimError::RewriteIntegrityViolation(format!(
                "片段 {} 无法无损还原原始起始采样位置",
                rw.clip_id
            )));
        }
        let new_end = rw
            .new_start_sample
            .checked_add(rw.preserved_length_samples)
            .ok_or_else(|| {
                ConsolidateTrimError::ArithmeticOverflow("重写结束采样位置溢出".to_string())
            })?;
        if new_end > window.total_samples() {
            return Err(ConsolidateTrimError::RewriteIntegrityViolation(format!(
                "片段 {} 重写后超出裁剪窗口边界",
                rw.clip_id
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
