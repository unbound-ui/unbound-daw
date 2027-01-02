use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SectionKind {
    Intro,
    Verse,
    Chorus,
    Bridge,
    Outro,
}

impl SectionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Intro => "前奏",
            Self::Verse => "主歌",
            Self::Chorus => "副歌",
            Self::Bridge => "桥段",
            Self::Outro => "尾奏",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
}

impl CrossfadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性淡变",
            Self::EqualPower => "等功率淡变",
            Self::SCurve => "S形平滑淡变",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionRegion {
    pub id: String,
    pub name: String,
    pub kind: SectionKind,
    pub start_tick: u64,
    pub end_tick: u64,
    pub tempo_bpm_millis: u32,
}

impl SectionRegion {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerStep {
    pub step_id: String,
    pub region_id: String,
    pub repeat_count: u32,
    pub skipped: bool,
    pub crossfade_out_ticks: u64,
    pub crossfade_curve: CrossfadeCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangerChain {
    pub chain_id: String,
    pub title: String,
    pub steps: Vec<ArrangerStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistSegment {
    pub segment_index: usize,
    pub step_id: String,
    pub region_id: String,
    pub section_kind: SectionKind,
    pub repetition_index: u32,
    pub repeat_total: u32,
    pub virtual_start_tick: u64,
    pub virtual_end_tick: u64,
    pub source_start_tick: u64,
    pub source_end_tick: u64,
    pub crossfade_in_ticks: u64,
    pub crossfade_out_ticks: u64,
    pub crossfade_curve: CrossfadeCurve,
}

impl PlaylistSegment {
    pub fn duration_ticks(&self) -> u64 {
        self.virtual_end_tick
            .saturating_sub(self.virtual_start_tick)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledPlaylist {
    pub chain_id: String,
    pub title: String,
    pub segments: Vec<PlaylistSegment>,
    pub total_virtual_ticks: u64,
    pub total_crossfade_overlap_ticks: u64,
    pub region_play_counts: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePosition {
    pub segment_index: usize,
    pub region_id: String,
    pub repetition_index: u32,
    pub source_tick: u64,
    pub local_offset_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadePartner {
    pub segment_index: usize,
    pub region_id: String,
    pub repetition_index: u32,
    pub source_tick: u64,
    pub outgoing_weight_permille: u16,
    pub incoming_weight_permille: u16,
    pub curve: CrossfadeCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualToSourceMapping {
    pub virtual_tick: u64,
    pub primary: SourcePosition,
    pub crossfade_partner: Option<CrossfadePartner>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualOccurrence {
    pub segment_index: usize,
    pub region_id: String,
    pub repetition_index: u32,
    pub virtual_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceClip {
    pub clip_id: String,
    pub track_id: String,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenedClipSlice {
    pub slice_id: String,
    pub source_clip_id: String,
    pub track_id: String,
    pub segment_index: usize,
    pub region_id: String,
    pub repetition_index: u32,
    pub source_trim_start_tick: u64,
    pub source_trim_end_tick: u64,
    pub dest_start_tick: u64,
    pub dest_end_tick: u64,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
}

impl FlattenedClipSlice {
    pub fn duration_ticks(&self) -> u64 {
        self.dest_end_tick.saturating_sub(self.dest_start_tick)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenPlan {
    pub chain_id: String,
    pub total_virtual_ticks: u64,
    pub segment_count: usize,
    pub total_slice_count: usize,
    pub region_play_counts: BTreeMap<String, u32>,
    pub slices: Vec<FlattenedClipSlice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value_bp: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLane {
    pub lane_id: String,
    pub track_id: String,
    pub parameter_name: String,
    pub points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeamAuditSeverity {
    Pass,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationSeamIssue {
    pub lane_id: String,
    pub track_id: String,
    pub parameter_name: String,
    pub from_segment_index: usize,
    pub to_segment_index: usize,
    pub from_region_id: String,
    pub to_region_id: String,
    pub exit_value_bp: i32,
    pub entry_value_bp: i32,
    pub delta_bp: u32,
    pub crossfade_ticks: u64,
    pub severity: SeamAuditSeverity,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationSeamAuditReport {
    pub chain_id: String,
    pub max_jump_bp: u32,
    pub checked_seam_count: usize,
    pub passed_count: usize,
    pub warning_count: usize,
    pub critical_count: usize,
    pub issues: Vec<AutomationSeamIssue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangerError {
    EmptyIdentifier {
        field_name: String,
    },
    InvalidRegionRange {
        region_id: String,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidTempo {
        region_id: String,
        tempo_bpm_millis: u32,
    },
    DuplicateRegionId {
        region_id: String,
    },
    OverlappingRegion {
        new_region_id: String,
        existing_region_id: String,
        overlap_start_tick: u64,
        overlap_end_tick: u64,
    },
    DuplicateChainId {
        chain_id: String,
    },
    DuplicateStepId {
        chain_id: String,
        step_id: String,
    },
    UnknownChain {
        chain_id: String,
    },
    UnknownRegionReference {
        chain_id: String,
        step_id: String,
        region_id: String,
    },
    InvalidRepeatCount {
        chain_id: String,
        step_id: String,
    },
    EmptyActivePlaylist {
        chain_id: String,
    },
    CrossfadeExceedsLimit {
        chain_id: String,
        from_region_id: String,
        to_region_id: String,
        requested_ticks: u64,
        max_allowed_ticks: u64,
    },
    VirtualTickOutOfBounds {
        virtual_tick: u64,
        total_virtual_ticks: u64,
    },
    InvalidSourceClipRange {
        clip_id: String,
        start_tick: u64,
        end_tick: u64,
    },
    NoActiveChain,
}

impl fmt::Display for ArrangerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field_name } => {
                write!(f, "标识字段“{}”不能为空", field_name)
            }
            Self::InvalidRegionRange {
                region_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "段落“{}”的时间区间非法：起始刻度 {} 必须严格小于结束刻度 {}",
                region_id, start_tick, end_tick
            ),
            Self::InvalidTempo {
                region_id,
                tempo_bpm_millis,
            } => write!(
                f,
                "段落“{}”的速度值 {} 非法，必须大于 0",
                region_id, tempo_bpm_millis
            ),
            Self::DuplicateRegionId { region_id } => {
                write!(f, "段落标识“{}”已存在，禁止重复注册", region_id)
            }
            Self::OverlappingRegion {
                new_region_id,
                existing_region_id,
                overlap_start_tick,
                overlap_end_tick,
            } => write!(
                f,
                "段落“{}”与既有段落“{}”在区间 [{}, {}) 发生重叠",
                new_region_id, existing_region_id, overlap_start_tick, overlap_end_tick
            ),
            Self::DuplicateChainId { chain_id } => {
                write!(f, "编排播放链“{}”已存在，禁止重复注册", chain_id)
            }
            Self::DuplicateStepId { chain_id, step_id } => {
                write!(f, "编排播放链“{}”中存在重复步骤标识“{}”", chain_id, step_id)
            }
            Self::UnknownChain { chain_id } => {
                write!(f, "未找到指定的编排播放链“{}”", chain_id)
            }
            Self::UnknownRegionReference {
                chain_id,
                step_id,
                region_id,
            } => write!(
                f,
                "编排播放链“{}”的步骤“{}”引用了不存在的段落“{}”",
                chain_id, step_id, region_id
            ),
            Self::InvalidRepeatCount { chain_id, step_id } => write!(
                f,
                "编排播放链“{}”的非跳过步骤“{}”重复次数必须至少为 1",
                chain_id, step_id
            ),
            Self::EmptyActivePlaylist { chain_id } => {
                write!(f, "编排播放链“{}”未包含任何有效可播放段落", chain_id)
            }
            Self::CrossfadeExceedsLimit {
                chain_id,
                from_region_id,
                to_region_id,
                requested_ticks,
                max_allowed_ticks,
            } => write!(
                f,
                "编排播放链“{}”从段落“{}”衔接到“{}”的淡变时长 {} 超出允许上限 {}",
                chain_id, from_region_id, to_region_id, requested_ticks, max_allowed_ticks
            ),
            Self::VirtualTickOutOfBounds {
                virtual_tick,
                total_virtual_ticks,
            } => write!(
                f,
                "虚拟播放坐标 {} 超出当前播放列表有效范围 [0, {})",
                virtual_tick, total_virtual_ticks
            ),
            Self::InvalidSourceClipRange {
                clip_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "原始片段“{}”的时间区间非法：起始刻度 {} 必须严格小于结束刻度 {}",
                clip_id, start_tick, end_tick
            ),
            Self::NoActiveChain => write!(f, "当前尚未激活任何编排播放链"),
        }
    }
}

impl std::error::Error for ArrangerError {}

#[derive(Debug, Clone, Default)]
pub struct ArrangerTrackSpec {
    regions: BTreeMap<String, SectionRegion>,
    chains: BTreeMap<String, ArrangerChain>,
    active_chain_id: Option<String>,
}

impl ArrangerTrackSpec {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_region(&mut self, region: SectionRegion) -> Result<(), ArrangerError> {
        if region.id.trim().is_empty() {
            return Err(ArrangerError::EmptyIdentifier {
                field_name: String::from("段落标识"),
            });
        }
        if region.name.trim().is_empty() {
            return Err(ArrangerError::EmptyIdentifier {
                field_name: String::from("段落名称"),
            });
        }
        if region.start_tick >= region.end_tick {
            return Err(ArrangerError::InvalidRegionRange {
                region_id: region.id,
                start_tick: region.start_tick,
                end_tick: region.end_tick,
            });
        }
        if region.tempo_bpm_millis == 0 {
            return Err(ArrangerError::InvalidTempo {
                region_id: region.id,
                tempo_bpm_millis: region.tempo_bpm_millis,
            });
        }
        if self.regions.contains_key(&region.id) {
            return Err(ArrangerError::DuplicateRegionId {
                region_id: region.id,
            });
        }
        for existing in self.regions.values() {
            let overlap_start = region.start_tick.max(existing.start_tick);
            let overlap_end = region.end_tick.min(existing.end_tick);
            if overlap_start < overlap_end {
                return Err(ArrangerError::OverlappingRegion {
                    new_region_id: region.id,
                    existing_region_id: existing.id.clone(),
                    overlap_start_tick: overlap_start,
                    overlap_end_tick: overlap_end,
                });
            }
        }
        self.regions.insert(region.id.clone(), region);
        Ok(())
    }

    pub fn ordered_regions(&self) -> Vec<&SectionRegion> {
        let mut list: Vec<&SectionRegion> = self.regions.values().collect();
        list.sort_by_key(|item| (item.start_tick, item.end_tick));
        list
    }

    pub fn register_chain(&mut self, chain: ArrangerChain) -> Result<(), ArrangerError> {
        if chain.chain_id.trim().is_empty() {
            return Err(ArrangerError::EmptyIdentifier {
                field_name: String::from("播放链标识"),
            });
        }
        if chain.title.trim().is_empty() {
            return Err(ArrangerError::EmptyIdentifier {
                field_name: String::from("播放链标题"),
            });
        }
        if self.chains.contains_key(&chain.chain_id) {
            return Err(ArrangerError::DuplicateChainId {
                chain_id: chain.chain_id,
            });
        }
        let mut seen_steps = BTreeSet::new();
        for step in &chain.steps {
            if step.step_id.trim().is_empty() {
                return Err(ArrangerError::EmptyIdentifier {
                    field_name: String::from("步骤标识"),
                });
            }
            if !seen_steps.insert(step.step_id.clone()) {
                return Err(ArrangerError::DuplicateStepId {
                    chain_id: chain.chain_id.clone(),
                    step_id: step.step_id.clone(),
                });
            }
            if !self.regions.contains_key(&step.region_id) {
                return Err(ArrangerError::UnknownRegionReference {
                    chain_id: chain.chain_id.clone(),
                    step_id: step.step_id.clone(),
                    region_id: step.region_id.clone(),
                });
            }
            if !step.skipped && step.repeat_count == 0 {
                return Err(ArrangerError::InvalidRepeatCount {
                    chain_id: chain.chain_id.clone(),
                    step_id: step.step_id.clone(),
                });
            }
        }
        let should_activate = self.active_chain_id.is_none();
        let inserted_id = chain.chain_id.clone();
        self.chains.insert(inserted_id.clone(), chain);
        if should_activate {
            self.active_chain_id = Some(inserted_id);
        }
        Ok(())
    }

    pub fn set_active_chain(&mut self, chain_id: &str) -> Result<(), ArrangerError> {
        if !self.chains.contains_key(chain_id) {
            return Err(ArrangerError::UnknownChain {
                chain_id: String::from(chain_id),
            });
        }
        self.active_chain_id = Some(String::from(chain_id));
        Ok(())
    }

    pub fn active_chain_id(&self) -> Option<&str> {
        self.active_chain_id.as_deref()
    }

    pub fn compile_active_chain(&self) -> Result<CompiledPlaylist, ArrangerError> {
        let Some(chain_id) = self.active_chain_id.as_deref() else {
            return Err(ArrangerError::NoActiveChain);
        };
        self.compile_chain(chain_id)
    }

    pub fn compile_chain(&self, chain_id: &str) -> Result<CompiledPlaylist, ArrangerError> {
        let Some(chain) = self.chains.get(chain_id) else {
            return Err(ArrangerError::UnknownChain {
                chain_id: String::from(chain_id),
            });
        };

        let mut expanded: Vec<(&ArrangerStep, &SectionRegion, u32)> = Vec::new();
        for step in &chain.steps {
            if step.skipped {
                continue;
            }
            let Some(region) = self.regions.get(&step.region_id) else {
                return Err(ArrangerError::UnknownRegionReference {
                    chain_id: chain.chain_id.clone(),
                    step_id: step.step_id.clone(),
                    region_id: step.region_id.clone(),
                });
            };
            if step.repeat_count == 0 {
                return Err(ArrangerError::InvalidRepeatCount {
                    chain_id: chain.chain_id.clone(),
                    step_id: step.step_id.clone(),
                });
            }
            for rep in 1..=step.repeat_count {
                expanded.push((step, region, rep));
            }
        }

        if expanded.is_empty() {
            return Err(ArrangerError::EmptyActivePlaylist {
                chain_id: chain.chain_id.clone(),
            });
        }

        let mut segments = Vec::with_capacity(expanded.len());
        let mut region_play_counts: BTreeMap<String, u32> = BTreeMap::new();
        let mut cursor_tick: u64 = 0;
        let mut total_crossfade_overlap_ticks: u64 = 0;
        let mut pending_fade_in_ticks: u64 = 0;

        for idx in 0..expanded.len() {
            let (step, region, rep) = expanded[idx];
            let duration = region.duration_ticks();
            let virtual_start_tick = cursor_tick;
            let virtual_end_tick = virtual_start_tick.saturating_add(duration);

            let effective_fade_out = if idx + 1 < expanded.len() {
                let (_, next_region, _) = expanded[idx + 1];
                let max_allowed = duration.min(next_region.duration_ticks()) / 2;
                if step.crossfade_out_ticks > max_allowed {
                    return Err(ArrangerError::CrossfadeExceedsLimit {
                        chain_id: chain.chain_id.clone(),
                        from_region_id: region.id.clone(),
                        to_region_id: next_region.id.clone(),
                        requested_ticks: step.crossfade_out_ticks,
                        max_allowed_ticks: max_allowed,
                    });
                }
                step.crossfade_out_ticks
            } else {
                0
            };

            let count_entry = region_play_counts.entry(region.id.clone()).or_insert(0);
            *count_entry = count_entry.saturating_add(1);

            segments.push(PlaylistSegment {
                segment_index: idx,
                step_id: step.step_id.clone(),
                region_id: region.id.clone(),
                section_kind: region.kind,
                repetition_index: rep,
                repeat_total: step.repeat_count,
                virtual_start_tick,
                virtual_end_tick,
                source_start_tick: region.start_tick,
                source_end_tick: region.end_tick,
                crossfade_in_ticks: pending_fade_in_ticks,
                crossfade_out_ticks: effective_fade_out,
                crossfade_curve: step.crossfade_curve,
            });

            total_crossfade_overlap_ticks =
                total_crossfade_overlap_ticks.saturating_add(effective_fade_out);
            cursor_tick = virtual_end_tick.saturating_sub(effective_fade_out);
            pending_fade_in_ticks = effective_fade_out;
        }

        let total_virtual_ticks = match segments.last() {
            Some(seg) => seg.virtual_end_tick,
            None => 0,
        };

        Ok(CompiledPlaylist {
            chain_id: chain.chain_id.clone(),
            title: chain.title.clone(),
            segments,
            total_virtual_ticks,
            total_crossfade_overlap_ticks,
            region_play_counts,
        })
    }
}

impl CompiledPlaylist {
    pub fn map_virtual_to_source(
        &self,
        virtual_tick: u64,
    ) -> Result<VirtualToSourceMapping, ArrangerError> {
        if virtual_tick >= self.total_virtual_ticks {
            return Err(ArrangerError::VirtualTickOutOfBounds {
                virtual_tick,
                total_virtual_ticks: self.total_virtual_ticks,
            });
        }

        let mut matched: Vec<&PlaylistSegment> = Vec::new();
        for seg in &self.segments {
            if virtual_tick >= seg.virtual_start_tick && virtual_tick < seg.virtual_end_tick {
                matched.push(seg);
            }
        }

        let Some(first_seg) = matched.first().copied() else {
            return Err(ArrangerError::VirtualTickOutOfBounds {
                virtual_tick,
                total_virtual_ticks: self.total_virtual_ticks,
            });
        };

        let local_offset = virtual_tick.saturating_sub(first_seg.virtual_start_tick);
        let primary = SourcePosition {
            segment_index: first_seg.segment_index,
            region_id: first_seg.region_id.clone(),
            repetition_index: first_seg.repetition_index,
            source_tick: first_seg.source_start_tick.saturating_add(local_offset),
            local_offset_ticks: local_offset,
        };

        let crossfade_partner = if let Some(second_seg) = matched.get(1).copied() {
            let overlap_len = first_seg.crossfade_out_ticks.max(1);
            let elapsed = virtual_tick.saturating_sub(second_seg.virtual_start_tick);
            let incoming_weight = ((elapsed.saturating_mul(1000)) / overlap_len).min(1000) as u16;
            let outgoing_weight = 1000u16.saturating_sub(incoming_weight);
            Some(CrossfadePartner {
                segment_index: second_seg.segment_index,
                region_id: second_seg.region_id.clone(),
                repetition_index: second_seg.repetition_index,
                source_tick: second_seg.source_start_tick.saturating_add(elapsed),
                outgoing_weight_permille: outgoing_weight,
                incoming_weight_permille: incoming_weight,
                curve: first_seg.crossfade_curve,
            })
        } else {
            None
        };

        Ok(VirtualToSourceMapping {
            virtual_tick,
            primary,
            crossfade_partner,
        })
    }

    pub fn map_source_to_virtual(&self, source_tick: u64) -> Vec<VirtualOccurrence> {
        let mut results = Vec::new();
        for seg in &self.segments {
            if source_tick >= seg.source_start_tick && source_tick < seg.source_end_tick {
                let offset = source_tick.saturating_sub(seg.source_start_tick);
                results.push(VirtualOccurrence {
                    segment_index: seg.segment_index,
                    region_id: seg.region_id.clone(),
                    repetition_index: seg.repetition_index,
                    virtual_tick: seg.virtual_start_tick.saturating_add(offset),
                });
            }
        }
        results
    }

    pub fn build_flatten_plan(&self, clips: &[SourceClip]) -> Result<FlattenPlan, ArrangerError> {
        for clip in clips {
            if clip.clip_id.trim().is_empty() {
                return Err(ArrangerError::EmptyIdentifier {
                    field_name: String::from("原始片段标识"),
                });
            }
            if clip.start_tick >= clip.end_tick {
                return Err(ArrangerError::InvalidSourceClipRange {
                    clip_id: clip.clip_id.clone(),
                    start_tick: clip.start_tick,
                    end_tick: clip.end_tick,
                });
            }
        }

        let mut slices = Vec::new();
        for seg in &self.segments {
            for clip in clips {
                let trim_start = clip.start_tick.max(seg.source_start_tick);
                let trim_end = clip.end_tick.min(seg.source_end_tick);
                if trim_start >= trim_end {
                    continue;
                }
                let start_offset = trim_start.saturating_sub(seg.source_start_tick);
                let end_offset = trim_end.saturating_sub(seg.source_start_tick);
                let dest_start_tick = seg.virtual_start_tick.saturating_add(start_offset);
                let dest_end_tick = seg.virtual_start_tick.saturating_add(end_offset);
                let slice_len = dest_end_tick.saturating_sub(dest_start_tick);

                let fade_in_ticks = if trim_start == seg.source_start_tick {
                    seg.crossfade_in_ticks.min(slice_len)
                } else {
                    0
                };
                let fade_out_ticks = if trim_end == seg.source_end_tick {
                    seg.crossfade_out_ticks.min(slice_len)
                } else {
                    0
                };

                slices.push(FlattenedClipSlice {
                    slice_id: format!(
                        "{}#段{}#第{}遍",
                        clip.clip_id, seg.segment_index, seg.repetition_index
                    ),
                    source_clip_id: clip.clip_id.clone(),
                    track_id: clip.track_id.clone(),
                    segment_index: seg.segment_index,
                    region_id: seg.region_id.clone(),
                    repetition_index: seg.repetition_index,
                    source_trim_start_tick: trim_start,
                    source_trim_end_tick: trim_end,
                    dest_start_tick,
                    dest_end_tick,
                    fade_in_ticks,
                    fade_out_ticks,
                });
            }
        }

        let total_slice_count = slices.len();
        Ok(FlattenPlan {
            chain_id: self.chain_id.clone(),
            total_virtual_ticks: self.total_virtual_ticks,
            segment_count: self.segments.len(),
            total_slice_count,
            region_play_counts: self.region_play_counts.clone(),
            slices,
        })
    }

    pub fn audit_automation_seams(
        &self,
        lanes: &[AutomationLane],
        max_jump_bp: u32,
    ) -> AutomationSeamAuditReport {
        let mut issues = Vec::new();
        let mut checked_seam_count = 0usize;
        let mut passed_count = 0usize;
        let mut warning_count = 0usize;
        let mut critical_count = 0usize;

        for pair in self.segments.windows(2) {
            let from_seg = &pair[0];
            let to_seg = &pair[1];
            for lane in lanes {
                let Some(exit_val) = sample_lane_bp(&lane.points, from_seg.source_end_tick) else {
                    continue;
                };
                let Some(entry_val) = sample_lane_bp(&lane.points, to_seg.source_start_tick) else {
                    continue;
                };
                checked_seam_count = checked_seam_count.saturating_add(1);
                let delta_bp = exit_val.abs_diff(entry_val);
                let (severity, diagnostic_zh) = if delta_bp <= max_jump_bp {
                    passed_count = passed_count.saturating_add(1);
                    (
                        SeamAuditSeverity::Pass,
                        format!(
                            "轨道“{}”参数“{}”从段落“{}”衔接到“{}”变化 {}bp，处于平滑阈值 {}bp 内",
                            lane.track_id,
                            lane.parameter_name,
                            from_seg.region_id,
                            to_seg.region_id,
                            delta_bp,
                            max_jump_bp
                        ),
                    )
                } else if from_seg.crossfade_out_ticks > 0 {
                    warning_count = warning_count.saturating_add(1);
                    (
                        SeamAuditSeverity::Warning,
                        format!(
                            "轨道“{}”参数“{}”在段落“{}”至“{}”衔接处跳变 {}bp（阈值 {}bp），已配置 {} 刻度{}缓冲，建议复核包络斜率",
                            lane.track_id,
                            lane.parameter_name,
                            from_seg.region_id,
                            to_seg.region_id,
                            delta_bp,
                            max_jump_bp,
                            from_seg.crossfade_out_ticks,
                            from_seg.crossfade_curve.label_zh()
                        ),
                    )
                } else {
                    critical_count = critical_count.saturating_add(1);
                    (
                        SeamAuditSeverity::Critical,
                        format!(
                            "轨道“{}”参数“{}”在段落“{}”至“{}”衔接处存在严重跳变 {}bp（阈值 {}bp）且未配置淡变缓冲，可能导致爆音或突兀切换",
                            lane.track_id,
                            lane.parameter_name,
                            from_seg.region_id,
                            to_seg.region_id,
                            delta_bp,
                            max_jump_bp
                        ),
                    )
                };

                issues.push(AutomationSeamIssue {
                    lane_id: lane.lane_id.clone(),
                    track_id: lane.track_id.clone(),
                    parameter_name: lane.parameter_name.clone(),
                    from_segment_index: from_seg.segment_index,
                    to_segment_index: to_seg.segment_index,
                    from_region_id: from_seg.region_id.clone(),
                    to_region_id: to_seg.region_id.clone(),
                    exit_value_bp: exit_val,
                    entry_value_bp: entry_val,
                    delta_bp,
                    crossfade_ticks: from_seg.crossfade_out_ticks,
                    severity,
                    diagnostic_zh,
                });
            }
        }

        AutomationSeamAuditReport {
            chain_id: self.chain_id.clone(),
            max_jump_bp,
            checked_seam_count,
            passed_count,
            warning_count,
            critical_count,
            issues,
        }
    }
}

fn sample_lane_bp(points: &[AutomationPoint], query_tick: u64) -> Option<i32> {
    if points.is_empty() {
        return None;
    }
    let mut sorted: Vec<AutomationPoint> = points.to_vec();
    sorted.sort_by_key(|pt| pt.tick);
    if query_tick <= sorted[0].tick {
        return Some(sorted[0].value_bp);
    }
    let last_idx = sorted.len().saturating_sub(1);
    if query_tick >= sorted[last_idx].tick {
        return Some(sorted[last_idx].value_bp);
    }
    for pair in sorted.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if query_tick >= left.tick && query_tick <= right.tick {
            let span = right.tick.saturating_sub(left.tick);
            if span == 0 {
                return Some(right.value_bp);
            }
            let offset = query_tick.saturating_sub(left.tick) as i128;
            let delta = (right.value_bp as i128) - (left.value_bp as i128);
            let interpolated = (left.value_bp as i128) + (delta * offset) / (span as i128);
            return Some(interpolated as i32);
        }
    }
    Some(sorted[last_idx].value_bp)
}

#[cfg(test)]
mod tests;
