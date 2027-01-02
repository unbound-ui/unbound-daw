use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlipBoundaryMode {
    StrictClamp,
    RejectOutOfBounds,
    WrapLoop,
    AllowSilencePadding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GroupBoundaryPolicy {
    SharedClamp,
    IndependentClamp,
    AllOrNothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeAnchorMode {
    KeepWindowAnchored,
    ClampToMediaCoverage,
    RejectOnSilenceOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlipSnapMode {
    Disabled,
    GridStep,
    NearestAnchor,
    ZeroCrossingHint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerVisibility {
    BeforeWindow,
    Visible,
    AfterWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlipDirection {
    None,
    EarlierContent,
    LaterContent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlipClampReason {
    NotClamped,
    HitSourceStart,
    HitSourceEnd,
    HitHeadHandleReserve,
    HitTailHandleReserve,
    HitMinPaddingLimit,
    HitMaxPaddingLimit,
    HitGroupSharedBound,
    WrappedLoopRegion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlipEditError {
    EmptyClipId,
    DuplicateClipId {
        clip_id: String,
    },
    EmptyGroupRequest,
    InvalidTimelineRange {
        clip_id: String,
        start: u64,
        end: u64,
    },
    ZeroSourceLength {
        clip_id: String,
    },
    InvalidPlaybackRate {
        clip_id: String,
        num: u64,
        den: u64,
    },
    ClipLongerThanSource {
        clip_id: String,
        required_frames: u64,
        source_length: u64,
    },
    InvalidHandleReserve {
        clip_id: String,
        head_reserve: u64,
        tail_reserve: u64,
        available_slack: u64,
    },
    InvalidLoopRegion {
        clip_id: String,
        loop_start: u64,
        loop_length: u64,
        source_length: u64,
    },
    LoopDisabledForWrapMode {
        clip_id: String,
    },
    InvalidFadeLengths {
        clip_id: String,
        fade_in: u64,
        fade_out: u64,
        duration: u64,
    },
    FadeOverlapsSilence {
        clip_id: String,
        leading_silence: u64,
        trailing_silence: u64,
        fade_in: u64,
        fade_out: u64,
    },
    OutOfBoundsRejected {
        clip_id: String,
        requested_offset: i128,
        min_offset: i128,
        max_offset: i128,
    },
    InvalidSnapConfig {
        reason: String,
    },
    InvalidPolicy {
        reason: String,
    },
    ArithmeticOverflow {
        context: String,
    },
    LockedClipCannotSlip {
        clip_id: String,
    },
    CrossfadeHandleInsufficient {
        clip_id: String,
        side: String,
        available: u64,
        required: u64,
    },
    FingerprintMismatch {
        expected: u64,
        actual: u64,
    },
    InvalidMarkerPosition {
        clip_id: String,
        marker_id: String,
        source_pos: u64,
        source_length: u64,
    },
    DuplicateMarkerId {
        clip_id: String,
        marker_id: String,
    },
}

impl SlipEditError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyClipId => String::from("片段标识不能为空"),
            Self::DuplicateClipId { clip_id } => {
                format!("检测到重复的片段标识：{clip_id}")
            }
            Self::EmptyGroupRequest => String::from("批量滑移请求不能为空"),
            Self::InvalidTimelineRange {
                clip_id,
                start,
                end,
            } => {
                format!("片段 {clip_id} 的时间轴区间无效：起点 {start} 必须小于终点 {end}")
            }
            Self::ZeroSourceLength { clip_id } => {
                format!("片段 {clip_id} 的源媒体长度必须大于零")
            }
            Self::InvalidPlaybackRate { clip_id, num, den } => {
                format!("片段 {clip_id} 的播放速率比无效：{num}/{den}，分子与分母均必须大于零")
            }
            Self::ClipLongerThanSource {
                clip_id,
                required_frames,
                source_length,
            } => {
                format!(
                    "片段 {clip_id} 所需源采样数 {required_frames} 超过源媒体总长度 {source_length}"
                )
            }
            Self::InvalidHandleReserve {
                clip_id,
                head_reserve,
                tail_reserve,
                available_slack,
            } => {
                format!(
                    "片段 {clip_id} 的安全余量保留无效：头余量 {head_reserve} 与尾余量 {tail_reserve} 之和超过可用余量 {available_slack}"
                )
            }
            Self::InvalidLoopRegion {
                clip_id,
                loop_start,
                loop_length,
                source_length,
            } => {
                format!(
                    "片段 {clip_id} 的循环区间无效：起点 {loop_start}、长度 {loop_length} 超出源长度 {source_length} 或长度为零"
                )
            }
            Self::LoopDisabledForWrapMode { clip_id } => {
                format!("片段 {clip_id} 未启用循环，无法使用循环回绕滑移边界模式")
            }
            Self::InvalidFadeLengths {
                clip_id,
                fade_in,
                fade_out,
                duration,
            } => {
                format!(
                    "片段 {clip_id} 的淡入淡出长度无效：淡入 {fade_in} 与淡出 {fade_out} 之和超过片段时长 {duration}"
                )
            }
            Self::FadeOverlapsSilence {
                clip_id,
                leading_silence,
                trailing_silence,
                fade_in,
                fade_out,
            } => {
                format!(
                    "片段 {clip_id} 的淡变与静音填充区重叠：前导静音 {leading_silence}（淡入 {fade_in}），尾随静音 {trailing_silence}（淡出 {fade_out}）"
                )
            }
            Self::OutOfBoundsRejected {
                clip_id,
                requested_offset,
                min_offset,
                max_offset,
            } => {
                format!(
                    "片段 {clip_id} 的滑移偏移 {requested_offset} 超出允许范围 [{min_offset}, {max_offset}]，已拒绝操作"
                )
            }
            Self::InvalidSnapConfig { reason } => {
                format!("滑移吸附配置无效：{reason}")
            }
            Self::InvalidPolicy { reason } => {
                format!("滑移边界策略无效：{reason}")
            }
            Self::ArithmeticOverflow { context } => {
                format!("滑移偏移计算发生整数溢出：{context}")
            }
            Self::LockedClipCannotSlip { clip_id } => {
                format!("片段 {clip_id} 已锁定内容偏移，不允许执行滑移编辑")
            }
            Self::CrossfadeHandleInsufficient {
                clip_id,
                side,
                available,
                required,
            } => {
                format!(
                    "片段 {clip_id} 的{side}交叉淡化余量不足：可用 {available} 帧，需要 {required} 帧"
                )
            }
            Self::FingerprintMismatch { expected, actual } => {
                format!("滑移计划指纹校验失败：期望值 {expected:#018x}，实际值 {actual:#018x}")
            }
            Self::InvalidMarkerPosition {
                clip_id,
                marker_id,
                source_pos,
                source_length,
            } => {
                format!(
                    "片段 {clip_id} 的内部标记 {marker_id} 位置 {source_pos} 超出源长度 {source_length}"
                )
            }
            Self::DuplicateMarkerId { clip_id, marker_id } => {
                format!("片段 {clip_id} 检测到重复的内部标记标识：{marker_id}")
            }
        }
    }
}

impl fmt::Display for SlipEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for SlipEditError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaybackRateRatio {
    pub numerator: u64,
    pub denominator: u64,
}

impl PlaybackRateRatio {
    pub fn unity() -> Self {
        Self {
            numerator: 1,
            denominator: 1,
        }
    }

    pub fn validate(&self, clip_id: &str) -> Result<(), SlipEditError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(SlipEditError::InvalidPlaybackRate {
                clip_id: clip_id.to_owned(),
                num: self.numerator,
                den: self.denominator,
            });
        }
        Ok(())
    }

    pub fn required_source_frames(
        &self,
        clip_id: &str,
        timeline_duration: u64,
    ) -> Result<u64, SlipEditError> {
        self.validate(clip_id)?;
        let prod = u128::from(timeline_duration)
            .checked_mul(u128::from(self.numerator))
            .ok_or_else(|| SlipEditError::ArithmeticOverflow {
                context: format!("片段 {clip_id} 计算源采样跨度"),
            })?;
        let den = u128::from(self.denominator);
        let frames = prod.div_ceil(den);
        u64::try_from(frames).map_err(|_| SlipEditError::ArithmeticOverflow {
            context: format!("片段 {clip_id} 源采样跨度超出 u64 上限"),
        })
    }

    pub fn timeline_to_source_delta(
        &self,
        clip_id: &str,
        timeline_delta: i64,
    ) -> Result<i128, SlipEditError> {
        self.validate(clip_id)?;
        let scaled = i128::from(timeline_delta)
            .checked_mul(i128::from(self.numerator))
            .ok_or_else(|| SlipEditError::ArithmeticOverflow {
                context: format!("片段 {clip_id} 缩放滑移偏移增量"),
            })?;
        Ok(scaled / i128::from(self.denominator))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegionSpec {
    pub enabled: bool,
    pub loop_start: u64,
    pub loop_length: u64,
}

impl LoopRegionSpec {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            loop_start: 0,
            loop_length: 0,
        }
    }

    pub fn validate(&self, clip_id: &str, source_length: u64) -> Result<(), SlipEditError> {
        if !self.enabled {
            return Ok(());
        }
        let end = self.loop_start.checked_add(self.loop_length);
        let out_of_range = match end {
            Some(v) => v > source_length,
            None => true,
        };
        if self.loop_length == 0 || out_of_range {
            return Err(SlipEditError::InvalidLoopRegion {
                clip_id: clip_id.to_owned(),
                loop_start: self.loop_start,
                loop_length: self.loop_length,
                source_length,
            });
        }
        Ok(())
    }

    pub fn loop_end(&self) -> Option<u64> {
        if !self.enabled {
            return None;
        }
        self.loop_start.checked_add(self.loop_length)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipInternalMarker {
    pub marker_id: String,
    pub source_frame: u64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectedMarker {
    pub marker_id: String,
    pub label: String,
    pub source_frame: u64,
    pub clip_relative_frame: i128,
    pub visibility: MarkerVisibility,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipClipSpec {
    pub clip_id: String,
    pub track_id: String,
    pub timeline_start: u64,
    pub timeline_end: u64,
    pub source_length: u64,
    pub content_offset: i128,
    pub playback_rate: PlaybackRateRatio,
    pub loop_region: LoopRegionSpec,
    pub head_handle_reserve: u64,
    pub tail_handle_reserve: u64,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub left_crossfade_required: u64,
    pub right_crossfade_required: u64,
    pub content_locked: bool,
    pub markers: Vec<ClipInternalMarker>,
}

impl SlipClipSpec {
    pub fn timeline_duration(&self) -> Result<u64, SlipEditError> {
        if self.timeline_start >= self.timeline_end {
            return Err(SlipEditError::InvalidTimelineRange {
                clip_id: self.clip_id.clone(),
                start: self.timeline_start,
                end: self.timeline_end,
            });
        }
        Ok(self.timeline_end - self.timeline_start)
    }

    pub fn validate(&self) -> Result<u64, SlipEditError> {
        if self.clip_id.trim().is_empty() {
            return Err(SlipEditError::EmptyClipId);
        }
        let duration = self.timeline_duration()?;
        if self.source_length == 0 {
            return Err(SlipEditError::ZeroSourceLength {
                clip_id: self.clip_id.clone(),
            });
        }
        self.playback_rate.validate(&self.clip_id)?;
        let required_source = self
            .playback_rate
            .required_source_frames(&self.clip_id, duration)?;
        self.loop_region
            .validate(&self.clip_id, self.source_length)?;
        let fade_sum = self
            .fade_in_frames
            .checked_add(self.fade_out_frames)
            .ok_or_else(|| SlipEditError::ArithmeticOverflow {
                context: format!("片段 {} 淡入淡出长度相加", self.clip_id),
            })?;
        if fade_sum > duration {
            return Err(SlipEditError::InvalidFadeLengths {
                clip_id: self.clip_id.clone(),
                fade_in: self.fade_in_frames,
                fade_out: self.fade_out_frames,
                duration,
            });
        }
        let mut seen_markers = BTreeSet::new();
        for marker in &self.markers {
            if !seen_markers.insert(marker.marker_id.clone()) {
                return Err(SlipEditError::DuplicateMarkerId {
                    clip_id: self.clip_id.clone(),
                    marker_id: marker.marker_id.clone(),
                });
            }
            if marker.source_frame > self.source_length {
                return Err(SlipEditError::InvalidMarkerPosition {
                    clip_id: self.clip_id.clone(),
                    marker_id: marker.marker_id.clone(),
                    source_pos: marker.source_frame,
                    source_length: self.source_length,
                });
            }
        }
        Ok(required_source)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipSnapSpec {
    pub mode: SlipSnapMode,
    pub grid_step_frames: u64,
    pub anchor_frames: BTreeSet<u64>,
    pub anchor_tolerance_frames: u64,
    pub fine_divisor: u64,
    pub fine_active: bool,
    pub zero_crossings: BTreeSet<u64>,
    pub zero_crossing_tolerance_frames: u64,
}

impl SlipSnapSpec {
    pub fn disabled() -> Self {
        Self {
            mode: SlipSnapMode::Disabled,
            grid_step_frames: 0,
            anchor_frames: BTreeSet::new(),
            anchor_tolerance_frames: 0,
            fine_divisor: 1,
            fine_active: false,
            zero_crossings: BTreeSet::new(),
            zero_crossing_tolerance_frames: 0,
        }
    }

    pub fn validate(&self) -> Result<(), SlipEditError> {
        if self.fine_divisor == 0 {
            return Err(SlipEditError::InvalidSnapConfig {
                reason: String::from("精细调节除数不能为零"),
            });
        }
        if self.mode == SlipSnapMode::GridStep && self.grid_step_frames == 0 {
            return Err(SlipEditError::InvalidSnapConfig {
                reason: String::from("网格吸附模式下步长必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipPolicySpec {
    pub boundary_mode: SlipBoundaryMode,
    pub group_policy: GroupBoundaryPolicy,
    pub fade_anchor_mode: FadeAnchorMode,
    pub max_leading_silence_frames: u64,
    pub max_trailing_silence_frames: u64,
    pub enforce_crossfade_handles: bool,
    pub reject_locked_clips: bool,
    pub snap: SlipSnapSpec,
}

impl SlipPolicySpec {
    pub fn validate(&self) -> Result<(), SlipEditError> {
        self.snap.validate()?;
        if self.boundary_mode == SlipBoundaryMode::AllowSilencePadding {
            let max_total = self
                .max_leading_silence_frames
                .checked_add(self.max_trailing_silence_frames);
            if max_total.is_none() {
                return Err(SlipEditError::InvalidPolicy {
                    reason: String::from("前导与尾随静音填充上限之和溢出"),
                });
            }
        }
        Ok(())
    }
}

pub fn studio_audio_clip_policy() -> SlipPolicySpec {
    SlipPolicySpec {
        boundary_mode: SlipBoundaryMode::StrictClamp,
        group_policy: GroupBoundaryPolicy::SharedClamp,
        fade_anchor_mode: FadeAnchorMode::KeepWindowAnchored,
        max_leading_silence_frames: 0,
        max_trailing_silence_frames: 0,
        enforce_crossfade_handles: true,
        reject_locked_clips: true,
        snap: SlipSnapSpec::disabled(),
    }
}

pub fn looped_drum_clip_policy(grid_step_frames: u64) -> SlipPolicySpec {
    SlipPolicySpec {
        boundary_mode: SlipBoundaryMode::WrapLoop,
        group_policy: GroupBoundaryPolicy::IndependentClamp,
        fade_anchor_mode: FadeAnchorMode::KeepWindowAnchored,
        max_leading_silence_frames: 0,
        max_trailing_silence_frames: 0,
        enforce_crossfade_handles: false,
        reject_locked_clips: true,
        snap: SlipSnapSpec {
            mode: if grid_step_frames > 0 {
                SlipSnapMode::GridStep
            } else {
                SlipSnapMode::Disabled
            },
            grid_step_frames,
            anchor_frames: BTreeSet::new(),
            anchor_tolerance_frames: 0,
            fine_divisor: 4,
            fine_active: false,
            zero_crossings: BTreeSet::new(),
            zero_crossing_tolerance_frames: 0,
        },
    }
}

pub fn phase_locked_multitrack_policy() -> SlipPolicySpec {
    SlipPolicySpec {
        boundary_mode: SlipBoundaryMode::RejectOutOfBounds,
        group_policy: GroupBoundaryPolicy::AllOrNothing,
        fade_anchor_mode: FadeAnchorMode::RejectOnSilenceOverlap,
        max_leading_silence_frames: 0,
        max_trailing_silence_frames: 0,
        enforce_crossfade_handles: true,
        reject_locked_clips: true,
        snap: SlipSnapSpec::disabled(),
    }
}

pub fn sound_design_padded_policy(
    max_leading_silence_frames: u64,
    max_trailing_silence_frames: u64,
) -> SlipPolicySpec {
    SlipPolicySpec {
        boundary_mode: SlipBoundaryMode::AllowSilencePadding,
        group_policy: GroupBoundaryPolicy::SharedClamp,
        fade_anchor_mode: FadeAnchorMode::ClampToMediaCoverage,
        max_leading_silence_frames,
        max_trailing_silence_frames,
        enforce_crossfade_handles: false,
        reject_locked_clips: true,
        snap: SlipSnapSpec::disabled(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlipBounds {
    pub min_offset: i128,
    pub max_offset: i128,
    pub required_source_frames: u64,
    pub hard_min_offset: i128,
    pub hard_max_offset: i128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SilenceExposure {
    pub leading_silence_frames: u64,
    pub trailing_silence_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FadeCoverageResult {
    pub original_fade_in: u64,
    pub original_fade_out: u64,
    pub effective_fade_in: u64,
    pub effective_fade_out: u64,
    pub adjusted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipEditResult {
    pub clip_id: String,
    pub track_id: String,
    pub timeline_start: u64,
    pub timeline_end: u64,
    pub previous_offset: i128,
    pub requested_offset: i128,
    pub final_offset: i128,
    pub applied_delta: i128,
    pub direction: SlipDirection,
    pub clamp_reason: SlipClampReason,
    pub was_clamped: bool,
    pub snapped_from_offset: Option<i128>,
    pub left_handle_available: u64,
    pub right_handle_available: u64,
    pub silence_exposure: SilenceExposure,
    pub fade_result: FadeCoverageResult,
    pub projected_markers: Vec<ProjectedMarker>,
    pub bounds: SlipBounds,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipTransaction {
    pub clip_id: String,
    pub before_offset: i128,
    pub after_offset: i128,
    pub clamp_reason: SlipClampReason,
}

impl SlipTransaction {
    pub fn undo_delta(&self) -> Option<i128> {
        self.before_offset.checked_sub(self.after_offset)
    }

    pub fn redo_delta(&self) -> Option<i128> {
        self.after_offset.checked_sub(self.before_offset)
    }

    pub fn is_noop(&self) -> bool {
        self.before_offset == self.after_offset
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipAuditFinding {
    pub severity: AuditSeverity,
    pub clip_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipAuditReport {
    pub clip_count: usize,
    pub clamped_count: usize,
    pub phase_locked: bool,
    pub findings: Vec<SlipAuditFinding>,
    pub fingerprint: u64,
}

impl SlipAuditReport {
    pub fn has_errors(&self) -> bool {
        self.findings
            .iter()
            .any(|item| item.severity == AuditSeverity::Error)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlipGroupPlan {
    pub policy: GroupBoundaryPolicy,
    pub requested_timeline_delta: i64,
    pub shared_effective_source_delta: Option<i128>,
    pub results: BTreeMap<String, SlipEditResult>,
    pub transactions: Vec<SlipTransaction>,
    pub phase_locked: bool,
    pub fingerprint: u64,
}

pub fn compute_slip_bounds(
    clip: &SlipClipSpec,
    policy: &SlipPolicySpec,
) -> Result<SlipBounds, SlipEditError> {
    let required = clip.validate()?;
    policy.validate()?;
    let src_len = i128::from(clip.source_length);
    let req_i = i128::from(required);

    match policy.boundary_mode {
        SlipBoundaryMode::WrapLoop => {
            if !clip.loop_region.enabled {
                return Err(SlipEditError::LoopDisabledForWrapMode {
                    clip_id: clip.clip_id.clone(),
                });
            }
            let min_loop = i128::from(clip.loop_region.loop_start);
            let loop_end =
                clip.loop_region
                    .loop_end()
                    .ok_or_else(|| SlipEditError::InvalidLoopRegion {
                        clip_id: clip.clip_id.clone(),
                        loop_start: clip.loop_region.loop_start,
                        loop_length: clip.loop_region.loop_length,
                        source_length: clip.source_length,
                    })?;
            let max_loop = i128::from(loop_end.saturating_sub(1));
            Ok(SlipBounds {
                min_offset: min_loop,
                max_offset: max_loop,
                required_source_frames: required,
                hard_min_offset: 0,
                hard_max_offset: src_len.saturating_sub(1),
            })
        }
        SlipBoundaryMode::AllowSilencePadding => {
            let min_offset = -i128::from(policy.max_leading_silence_frames);
            let max_offset = src_len
                .checked_sub(req_i)
                .and_then(|v| v.checked_add(i128::from(policy.max_trailing_silence_frames)))
                .ok_or_else(|| SlipEditError::ArithmeticOverflow {
                    context: format!("片段 {} 计算静音填充最大偏移", clip.clip_id),
                })?;
            let hard_min = min_offset;
            let hard_max = max_offset;
            Ok(SlipBounds {
                min_offset,
                max_offset,
                required_source_frames: required,
                hard_min_offset: hard_min,
                hard_max_offset: hard_max,
            })
        }
        SlipBoundaryMode::StrictClamp | SlipBoundaryMode::RejectOutOfBounds => {
            if required > clip.source_length {
                return Err(SlipEditError::ClipLongerThanSource {
                    clip_id: clip.clip_id.clone(),
                    required_frames: required,
                    source_length: clip.source_length,
                });
            }
            let available_slack = clip.source_length - required;
            let reserve_sum = clip
                .head_handle_reserve
                .checked_add(clip.tail_handle_reserve)
                .ok_or_else(|| SlipEditError::ArithmeticOverflow {
                    context: format!("片段 {} 安全余量相加", clip.clip_id),
                })?;
            if reserve_sum > available_slack {
                return Err(SlipEditError::InvalidHandleReserve {
                    clip_id: clip.clip_id.clone(),
                    head_reserve: clip.head_handle_reserve,
                    tail_reserve: clip.tail_handle_reserve,
                    available_slack,
                });
            }
            let hard_min = 0_i128;
            let hard_max = i128::from(available_slack);
            let min_offset = i128::from(clip.head_handle_reserve);
            let max_offset = i128::from(available_slack - clip.tail_handle_reserve);
            Ok(SlipBounds {
                min_offset,
                max_offset,
                required_source_frames: required,
                hard_min_offset: hard_min,
                hard_max_offset: hard_max,
            })
        }
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn fnv1a_init() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn apply_snap(
    requested_offset: i128,
    previous_offset: i128,
    snap: &SlipSnapSpec,
) -> (i128, Option<i128>) {
    let raw_delta = requested_offset - previous_offset;
    let adjusted_delta = if snap.fine_active && snap.fine_divisor > 1 {
        raw_delta / i128::from(snap.fine_divisor)
    } else {
        raw_delta
    };
    let working = previous_offset + adjusted_delta;
    match snap.mode {
        SlipSnapMode::Disabled => (working, None),
        SlipSnapMode::GridStep => {
            let step = i128::from(snap.grid_step_frames);
            if step <= 0 {
                return (working, None);
            }
            let rem = working.rem_euclid(step);
            let down = working - rem;
            let snapped = if rem * 2 >= step { down + step } else { down };
            if snapped != working {
                (snapped, Some(working))
            } else {
                (working, None)
            }
        }
        SlipSnapMode::NearestAnchor => {
            if let Some(best) =
                find_nearest_in_set(working, &snap.anchor_frames, snap.anchor_tolerance_frames)
            {
                if best != working {
                    return (best, Some(working));
                }
            }
            (working, None)
        }
        SlipSnapMode::ZeroCrossingHint => {
            if let Some(best) = find_nearest_in_set(
                working,
                &snap.zero_crossings,
                snap.zero_crossing_tolerance_frames,
            ) {
                if best != working {
                    return (best, Some(working));
                }
            }
            (working, None)
        }
    }
}

fn find_nearest_in_set(target: i128, candidates: &BTreeSet<u64>, tolerance: u64) -> Option<i128> {
    let tol = i128::from(tolerance);
    let mut best: Option<(i128, i128)> = None;
    for candidate in candidates {
        let pos = i128::from(*candidate);
        let dist = (pos - target).abs();
        if dist <= tol {
            let replace = match best {
                Some((_, best_dist)) => dist < best_dist,
                None => true,
            };
            if replace {
                best = Some((pos, dist));
            }
        }
    }
    best.map(|(pos, _)| pos)
}

fn compute_silence_exposure(
    offset: i128,
    required_source: u64,
    source_length: u64,
) -> SilenceExposure {
    let src_len = i128::from(source_length);
    let end = offset + i128::from(required_source);
    let leading = if offset < 0 { (-offset).max(0) } else { 0 };
    let trailing = if end > src_len {
        (end - src_len).max(0)
    } else {
        0
    };
    SilenceExposure {
        leading_silence_frames: u64::try_from(leading).unwrap_or(u64::MAX),
        trailing_silence_frames: u64::try_from(trailing).unwrap_or(u64::MAX),
    }
}

fn resolve_fade_coverage(
    clip: &SlipClipSpec,
    silence: SilenceExposure,
    mode: FadeAnchorMode,
) -> Result<FadeCoverageResult, SlipEditError> {
    match mode {
        FadeAnchorMode::KeepWindowAnchored => Ok(FadeCoverageResult {
            original_fade_in: clip.fade_in_frames,
            original_fade_out: clip.fade_out_frames,
            effective_fade_in: clip.fade_in_frames,
            effective_fade_out: clip.fade_out_frames,
            adjusted: false,
        }),
        FadeAnchorMode::RejectOnSilenceOverlap => {
            if silence.leading_silence_frames >= clip.fade_in_frames && clip.fade_in_frames > 0
                || silence.trailing_silence_frames >= clip.fade_out_frames
                    && clip.fade_out_frames > 0
            {
                return Err(SlipEditError::FadeOverlapsSilence {
                    clip_id: clip.clip_id.clone(),
                    leading_silence: silence.leading_silence_frames,
                    trailing_silence: silence.trailing_silence_frames,
                    fade_in: clip.fade_in_frames,
                    fade_out: clip.fade_out_frames,
                });
            }
            Ok(FadeCoverageResult {
                original_fade_in: clip.fade_in_frames,
                original_fade_out: clip.fade_out_frames,
                effective_fade_in: clip.fade_in_frames,
                effective_fade_out: clip.fade_out_frames,
                adjusted: false,
            })
        }
        FadeAnchorMode::ClampToMediaCoverage => {
            let eff_in = clip
                .fade_in_frames
                .saturating_sub(silence.leading_silence_frames);
            let eff_out = clip
                .fade_out_frames
                .saturating_sub(silence.trailing_silence_frames);
            let adjusted = eff_in != clip.fade_in_frames || eff_out != clip.fade_out_frames;
            Ok(FadeCoverageResult {
                original_fade_in: clip.fade_in_frames,
                original_fade_out: clip.fade_out_frames,
                effective_fade_in: eff_in,
                effective_fade_out: eff_out,
                adjusted,
            })
        }
    }
}

fn project_markers(
    markers: &[ClipInternalMarker],
    offset: i128,
    required_source: u64,
) -> Vec<ProjectedMarker> {
    let req = i128::from(required_source);
    let mut projected = Vec::with_capacity(markers.len());
    for marker in markers {
        let rel = i128::from(marker.source_frame) - offset;
        let visibility = if rel < 0 {
            MarkerVisibility::BeforeWindow
        } else if rel >= req {
            MarkerVisibility::AfterWindow
        } else {
            MarkerVisibility::Visible
        };
        projected.push(ProjectedMarker {
            marker_id: marker.marker_id.clone(),
            label: marker.label.clone(),
            source_frame: marker.source_frame,
            clip_relative_frame: rel,
            visibility,
        });
    }
    projected
}

fn compute_single_fingerprint(
    clip_id: &str,
    previous_offset: i128,
    final_offset: i128,
    clamp_reason: SlipClampReason,
    leading_silence: u64,
    trailing_silence: u64,
) -> u64 {
    let mut hash = fnv1a_init();
    fnv1a_update(&mut hash, clip_id.as_bytes());
    fnv1a_update(&mut hash, &previous_offset.to_le_bytes());
    fnv1a_update(&mut hash, &final_offset.to_le_bytes());
    let reason_tag: u8 = match clamp_reason {
        SlipClampReason::NotClamped => 0,
        SlipClampReason::HitSourceStart => 1,
        SlipClampReason::HitSourceEnd => 2,
        SlipClampReason::HitHeadHandleReserve => 3,
        SlipClampReason::HitTailHandleReserve => 4,
        SlipClampReason::HitMinPaddingLimit => 5,
        SlipClampReason::HitMaxPaddingLimit => 6,
        SlipClampReason::HitGroupSharedBound => 7,
        SlipClampReason::WrappedLoopRegion => 8,
    };
    fnv1a_update(&mut hash, &[reason_tag]);
    fnv1a_update(&mut hash, &leading_silence.to_le_bytes());
    fnv1a_update(&mut hash, &trailing_silence.to_le_bytes());
    hash
}

fn classify_direction(delta: i128) -> SlipDirection {
    if delta < 0 {
        SlipDirection::EarlierContent
    } else if delta > 0 {
        SlipDirection::LaterContent
    } else {
        SlipDirection::None
    }
}

fn compute_available_handles(offset: i128, required_source: u64, source_length: u64) -> (u64, u64) {
    let left_i = offset.max(0);
    let end = offset + i128::from(required_source);
    let right_i = (i128::from(source_length) - end).max(0);
    (
        u64::try_from(left_i).unwrap_or(u64::MAX),
        u64::try_from(right_i).unwrap_or(u64::MAX),
    )
}

fn resolve_bounded_offset(
    clip: &SlipClipSpec,
    policy: &SlipPolicySpec,
    bounds: SlipBounds,
    candidate: i128,
) -> Result<(i128, SlipClampReason), SlipEditError> {
    match policy.boundary_mode {
        SlipBoundaryMode::WrapLoop => {
            let start = i128::from(clip.loop_region.loop_start);
            let len = i128::from(clip.loop_region.loop_length);
            let wrapped = start + (candidate - start).rem_euclid(len);
            let reason = if wrapped != candidate {
                SlipClampReason::WrappedLoopRegion
            } else {
                SlipClampReason::NotClamped
            };
            Ok((wrapped, reason))
        }
        SlipBoundaryMode::RejectOutOfBounds => {
            if candidate < bounds.min_offset || candidate > bounds.max_offset {
                return Err(SlipEditError::OutOfBoundsRejected {
                    clip_id: clip.clip_id.clone(),
                    requested_offset: candidate,
                    min_offset: bounds.min_offset,
                    max_offset: bounds.max_offset,
                });
            }
            Ok((candidate, SlipClampReason::NotClamped))
        }
        SlipBoundaryMode::StrictClamp => {
            if candidate < bounds.min_offset {
                let reason = if clip.head_handle_reserve > 0 {
                    SlipClampReason::HitHeadHandleReserve
                } else {
                    SlipClampReason::HitSourceStart
                };
                Ok((bounds.min_offset, reason))
            } else if candidate > bounds.max_offset {
                let reason = if clip.tail_handle_reserve > 0 {
                    SlipClampReason::HitTailHandleReserve
                } else {
                    SlipClampReason::HitSourceEnd
                };
                Ok((bounds.max_offset, reason))
            } else {
                Ok((candidate, SlipClampReason::NotClamped))
            }
        }
        SlipBoundaryMode::AllowSilencePadding => {
            if candidate < bounds.min_offset {
                Ok((bounds.min_offset, SlipClampReason::HitMinPaddingLimit))
            } else if candidate > bounds.max_offset {
                Ok((bounds.max_offset, SlipClampReason::HitMaxPaddingLimit))
            } else {
                Ok((candidate, SlipClampReason::NotClamped))
            }
        }
    }
}

pub fn plan_slip_edit(
    clip: &SlipClipSpec,
    policy: &SlipPolicySpec,
    timeline_delta: i64,
) -> Result<SlipEditResult, SlipEditError> {
    if policy.reject_locked_clips && clip.content_locked {
        return Err(SlipEditError::LockedClipCannotSlip {
            clip_id: clip.clip_id.clone(),
        });
    }
    let bounds = compute_slip_bounds(clip, policy)?;
    let source_delta = clip
        .playback_rate
        .timeline_to_source_delta(&clip.clip_id, timeline_delta)?;
    let requested_offset = clip
        .content_offset
        .checked_add(source_delta)
        .ok_or_else(|| SlipEditError::ArithmeticOverflow {
            context: format!("片段 {} 累加滑移偏移", clip.clip_id),
        })?;
    let (candidate, snapped_from_offset) =
        apply_snap(requested_offset, clip.content_offset, &policy.snap);
    let (final_offset, clamp_reason) = resolve_bounded_offset(clip, policy, bounds, candidate)?;
    let (left_handle, right_handle) = compute_available_handles(
        final_offset,
        bounds.required_source_frames,
        clip.source_length,
    );
    if policy.enforce_crossfade_handles {
        if left_handle < clip.left_crossfade_required {
            return Err(SlipEditError::CrossfadeHandleInsufficient {
                clip_id: clip.clip_id.clone(),
                side: String::from("左侧"),
                available: left_handle,
                required: clip.left_crossfade_required,
            });
        }
        if right_handle < clip.right_crossfade_required {
            return Err(SlipEditError::CrossfadeHandleInsufficient {
                clip_id: clip.clip_id.clone(),
                side: String::from("右侧"),
                available: right_handle,
                required: clip.right_crossfade_required,
            });
        }
    }
    let silence = if policy.boundary_mode == SlipBoundaryMode::WrapLoop {
        SilenceExposure {
            leading_silence_frames: 0,
            trailing_silence_frames: 0,
        }
    } else {
        compute_silence_exposure(
            final_offset,
            bounds.required_source_frames,
            clip.source_length,
        )
    };
    let fade_result = resolve_fade_coverage(clip, silence, policy.fade_anchor_mode)?;
    let applied_delta = final_offset - clip.content_offset;
    let projected_markers =
        project_markers(&clip.markers, final_offset, bounds.required_source_frames);
    let fingerprint = compute_single_fingerprint(
        &clip.clip_id,
        clip.content_offset,
        final_offset,
        clamp_reason,
        silence.leading_silence_frames,
        silence.trailing_silence_frames,
    );
    Ok(SlipEditResult {
        clip_id: clip.clip_id.clone(),
        track_id: clip.track_id.clone(),
        timeline_start: clip.timeline_start,
        timeline_end: clip.timeline_end,
        previous_offset: clip.content_offset,
        requested_offset,
        final_offset,
        applied_delta,
        direction: classify_direction(applied_delta),
        clamp_reason,
        was_clamped: clamp_reason != SlipClampReason::NotClamped,
        snapped_from_offset,
        left_handle_available: left_handle,
        right_handle_available: right_handle,
        silence_exposure: silence,
        fade_result,
        projected_markers,
        bounds,
        fingerprint,
    })
}

pub fn plan_group_slip_edit(
    clips: &[SlipClipSpec],
    policy: &SlipPolicySpec,
    timeline_delta: i64,
) -> Result<SlipGroupPlan, SlipEditError> {
    if clips.is_empty() {
        return Err(SlipEditError::EmptyGroupRequest);
    }
    policy.validate()?;
    let mut seen = BTreeSet::new();
    for clip in clips {
        if !seen.insert(clip.clip_id.clone()) {
            return Err(SlipEditError::DuplicateClipId {
                clip_id: clip.clip_id.clone(),
            });
        }
    }

    match policy.group_policy {
        GroupBoundaryPolicy::IndependentClamp | GroupBoundaryPolicy::AllOrNothing => {
            let mut results = BTreeMap::new();
            let mut transactions = Vec::with_capacity(clips.len());
            let mut delta_set = BTreeSet::new();
            for clip in clips {
                let effective_policy = if policy.group_policy == GroupBoundaryPolicy::AllOrNothing
                    && policy.boundary_mode != SlipBoundaryMode::WrapLoop
                {
                    let mut strict = policy.clone();
                    strict.boundary_mode = SlipBoundaryMode::RejectOutOfBounds;
                    strict
                } else {
                    policy.clone()
                };
                let res = plan_slip_edit(clip, &effective_policy, timeline_delta)?;
                delta_set.insert(res.applied_delta);
                transactions.push(SlipTransaction {
                    clip_id: res.clip_id.clone(),
                    before_offset: res.previous_offset,
                    after_offset: res.final_offset,
                    clamp_reason: res.clamp_reason,
                });
                results.insert(res.clip_id.clone(), res);
            }
            let phase_locked = delta_set.len() <= 1;
            let shared_effective = if phase_locked {
                delta_set.iter().next().copied()
            } else {
                None
            };
            let fingerprint =
                compute_group_fingerprint(&results, policy.group_policy, timeline_delta);
            Ok(SlipGroupPlan {
                policy: policy.group_policy,
                requested_timeline_delta: timeline_delta,
                shared_effective_source_delta: shared_effective,
                results,
                transactions,
                phase_locked,
                fingerprint,
            })
        }
        GroupBoundaryPolicy::SharedClamp => {
            let mut min_allowed_delta: Option<i128> = None;
            let mut max_allowed_delta: Option<i128> = None;
            let mut requested_deltas = Vec::with_capacity(clips.len());
            let mut per_clip_bounds = Vec::with_capacity(clips.len());

            for clip in clips {
                if policy.reject_locked_clips && clip.content_locked {
                    return Err(SlipEditError::LockedClipCannotSlip {
                        clip_id: clip.clip_id.clone(),
                    });
                }
                let bounds = compute_slip_bounds(clip, policy)?;
                let req_delta = clip
                    .playback_rate
                    .timeline_to_source_delta(&clip.clip_id, timeline_delta)?;
                let req_offset = clip.content_offset.checked_add(req_delta).ok_or_else(|| {
                    SlipEditError::ArithmeticOverflow {
                        context: format!("片段 {} 计算共享滑移目标偏移", clip.clip_id),
                    }
                })?;
                let (snapped, _) = apply_snap(req_offset, clip.content_offset, &policy.snap);
                requested_deltas.push(snapped - clip.content_offset);
                let low = bounds.min_offset - clip.content_offset;
                let high = bounds.max_offset - clip.content_offset;
                min_allowed_delta = Some(match min_allowed_delta {
                    Some(cur) => cur.max(low),
                    None => low,
                });
                max_allowed_delta = Some(match max_allowed_delta {
                    Some(cur) => cur.min(high),
                    None => high,
                });
                per_clip_bounds.push(bounds);
            }

            let target_delta = requested_deltas.first().copied().unwrap_or(0);
            let low_bound = min_allowed_delta.unwrap_or(target_delta);
            let high_bound = max_allowed_delta.unwrap_or(target_delta);
            let shared_delta = if policy.boundary_mode == SlipBoundaryMode::WrapLoop {
                target_delta
            } else {
                target_delta.clamp(low_bound, high_bound)
            };
            let shared_clamped = shared_delta != target_delta;

            let mut results = BTreeMap::new();
            let mut transactions = Vec::with_capacity(clips.len());
            for (idx, clip) in clips.iter().enumerate() {
                let bounds = per_clip_bounds[idx];
                let raw_target = clip.content_offset + target_delta;
                let candidate = clip.content_offset + shared_delta;
                let (final_offset, base_reason) =
                    resolve_bounded_offset(clip, policy, bounds, candidate)?;
                let clamp_reason = if shared_clamped && base_reason == SlipClampReason::NotClamped {
                    SlipClampReason::HitGroupSharedBound
                } else {
                    base_reason
                };
                let (left_handle, right_handle) = compute_available_handles(
                    final_offset,
                    bounds.required_source_frames,
                    clip.source_length,
                );
                if policy.enforce_crossfade_handles {
                    if left_handle < clip.left_crossfade_required {
                        return Err(SlipEditError::CrossfadeHandleInsufficient {
                            clip_id: clip.clip_id.clone(),
                            side: String::from("左侧"),
                            available: left_handle,
                            required: clip.left_crossfade_required,
                        });
                    }
                    if right_handle < clip.right_crossfade_required {
                        return Err(SlipEditError::CrossfadeHandleInsufficient {
                            clip_id: clip.clip_id.clone(),
                            side: String::from("右侧"),
                            available: right_handle,
                            required: clip.right_crossfade_required,
                        });
                    }
                }
                let silence = if policy.boundary_mode == SlipBoundaryMode::WrapLoop {
                    SilenceExposure {
                        leading_silence_frames: 0,
                        trailing_silence_frames: 0,
                    }
                } else {
                    compute_silence_exposure(
                        final_offset,
                        bounds.required_source_frames,
                        clip.source_length,
                    )
                };
                let fade_result = resolve_fade_coverage(clip, silence, policy.fade_anchor_mode)?;
                let applied_delta = final_offset - clip.content_offset;
                let projected_markers =
                    project_markers(&clip.markers, final_offset, bounds.required_source_frames);
                let fingerprint = compute_single_fingerprint(
                    &clip.clip_id,
                    clip.content_offset,
                    final_offset,
                    clamp_reason,
                    silence.leading_silence_frames,
                    silence.trailing_silence_frames,
                );
                transactions.push(SlipTransaction {
                    clip_id: clip.clip_id.clone(),
                    before_offset: clip.content_offset,
                    after_offset: final_offset,
                    clamp_reason,
                });
                results.insert(
                    clip.clip_id.clone(),
                    SlipEditResult {
                        clip_id: clip.clip_id.clone(),
                        track_id: clip.track_id.clone(),
                        timeline_start: clip.timeline_start,
                        timeline_end: clip.timeline_end,
                        previous_offset: clip.content_offset,
                        requested_offset: raw_target,
                        final_offset,
                        applied_delta,
                        direction: classify_direction(applied_delta),
                        clamp_reason,
                        was_clamped: clamp_reason != SlipClampReason::NotClamped,
                        snapped_from_offset: None,
                        left_handle_available: left_handle,
                        right_handle_available: right_handle,
                        silence_exposure: silence,
                        fade_result,
                        projected_markers,
                        bounds,
                        fingerprint,
                    },
                );
            }
            let delta_set: BTreeSet<i128> = results.values().map(|r| r.applied_delta).collect();
            let phase_locked = delta_set.len() <= 1;
            let fingerprint =
                compute_group_fingerprint(&results, policy.group_policy, timeline_delta);
            Ok(SlipGroupPlan {
                policy: policy.group_policy,
                requested_timeline_delta: timeline_delta,
                shared_effective_source_delta: if phase_locked {
                    Some(shared_delta)
                } else {
                    None
                },
                results,
                transactions,
                phase_locked,
                fingerprint,
            })
        }
    }
}

fn compute_group_fingerprint(
    results: &BTreeMap<String, SlipEditResult>,
    policy: GroupBoundaryPolicy,
    requested_delta: i64,
) -> u64 {
    let mut hash = fnv1a_init();
    let tag: u8 = match policy {
        GroupBoundaryPolicy::SharedClamp => 1,
        GroupBoundaryPolicy::IndependentClamp => 2,
        GroupBoundaryPolicy::AllOrNothing => 3,
    };
    fnv1a_update(&mut hash, &[tag]);
    fnv1a_update(&mut hash, &requested_delta.to_le_bytes());
    for (clip_id, res) in results {
        fnv1a_update(&mut hash, clip_id.as_bytes());
        fnv1a_update(&mut hash, &res.fingerprint.to_le_bytes());
    }
    hash
}

pub fn verify_plan_fingerprint(plan: &SlipGroupPlan) -> Result<(), SlipEditError> {
    let actual =
        compute_group_fingerprint(&plan.results, plan.policy, plan.requested_timeline_delta);
    if actual != plan.fingerprint {
        return Err(SlipEditError::FingerprintMismatch {
            expected: plan.fingerprint,
            actual,
        });
    }
    Ok(())
}

pub fn audit_group_plan(plan: &SlipGroupPlan) -> SlipAuditReport {
    let mut findings = Vec::new();
    let mut clamped_count = 0usize;

    if !plan.phase_locked {
        findings.push(SlipAuditFinding {
            severity: AuditSeverity::Warning,
            clip_id: String::from("<group>"),
            message: String::from("组内片段滑移增量不一致，已失去严格相位锁定"),
        });
    }

    for (clip_id, res) in &plan.results {
        if res.was_clamped {
            clamped_count += 1;
            findings.push(SlipAuditFinding {
                severity: AuditSeverity::Info,
                clip_id: clip_id.clone(),
                message: format!("片段已触发边界约束：{:?}", res.clamp_reason),
            });
        }
        let expected_fp = compute_single_fingerprint(
            &res.clip_id,
            res.previous_offset,
            res.final_offset,
            res.clamp_reason,
            res.silence_exposure.leading_silence_frames,
            res.silence_exposure.trailing_silence_frames,
        );
        if expected_fp != res.fingerprint {
            findings.push(SlipAuditFinding {
                severity: AuditSeverity::Error,
                clip_id: clip_id.clone(),
                message: String::from("片段滑移结果指纹与内容不一致"),
            });
        }
        if res.timeline_start >= res.timeline_end {
            findings.push(SlipAuditFinding {
                severity: AuditSeverity::Error,
                clip_id: clip_id.clone(),
                message: String::from("滑移编辑后时间轴起止范围非法"),
            });
        }
        if res.fade_result.adjusted {
            findings.push(SlipAuditFinding {
                severity: AuditSeverity::Warning,
                clip_id: clip_id.clone(),
                message: format!(
                    "片段淡入淡出已按媒体覆盖裁剪：({}, {}) -> ({}, {})",
                    res.fade_result.original_fade_in,
                    res.fade_result.original_fade_out,
                    res.fade_result.effective_fade_in,
                    res.fade_result.effective_fade_out
                ),
            });
        }
    }

    let expected_group_fp =
        compute_group_fingerprint(&plan.results, plan.policy, plan.requested_timeline_delta);
    if expected_group_fp != plan.fingerprint {
        findings.push(SlipAuditFinding {
            severity: AuditSeverity::Error,
            clip_id: String::from("<group>"),
            message: String::from("批量滑移计划总指纹校验失败"),
        });
    }

    SlipAuditReport {
        clip_count: plan.results.len(),
        clamped_count,
        phase_locked: plan.phase_locked,
        findings,
        fingerprint: plan.fingerprint,
    }
}

#[cfg(test)]
mod tests;
