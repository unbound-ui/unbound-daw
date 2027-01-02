use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 36.0;
const DEFAULT_GAIN_DB: f64 = 0.0;
const MAX_BREAKPOINTS_PER_CLIP: usize = 4096;
const MIN_SEGMENT_CURVE_TENSION: f64 = -1.0;
const MAX_SEGMENT_CURVE_TENSION: f64 = 1.0;
const MAX_HISTORY_DEPTH: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BreakpointId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GainInterpolationKind {
    #[default]
    Linear,
    StepHold,
    BezierCurve,
    LogarithmicDb,
}

impl GainInterpolationKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性插值",
            Self::StepHold => "阶跃保持",
            Self::BezierCurve => "贝塞尔曲线",
            Self::LogarithmicDb => "对数分贝",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GainStagePoint {
    #[default]
    PreFaderClipLine,
    PostClipGainTrim,
    PreInsertSendTap,
}

impl GainStagePoint {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreFaderClipLine => "推子前片段增益线",
            Self::PostClipGainTrim => "片段修剪增益后",
            Self::PreInsertSendTap => "插入效果前发送节点",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipGainError {
    ClipNotFound(ClipId),
    BreakpointNotFound(BreakpointId),
    DuplicateBreakpointTime {
        clip_id: ClipId,
        frame_offset: u64,
    },
    FrameOutOfBounds {
        clip_id: ClipId,
        frame_offset: u64,
        clip_length_frames: u64,
    },
    InvalidRange {
        start_frame: u64,
        end_frame: u64,
    },
    NonFiniteGainDb,
    GainOutOfRange {
        gain_db: f64,
    },
    NonFiniteCurveTension,
    CurveTensionOutOfRange {
        tension: f64,
    },
    InvalidClipLength,
    CapacityExceeded {
        clip_id: ClipId,
        limit: usize,
    },
    ClipProtected(ClipId),
    EmptySelection,
    NothingToUndo,
    NothingToRedo,
    BatchOffsetWouldClip {
        clamped_count: usize,
    },
}

impl fmt::Display for ClipGainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ClipNotFound(id) => write!(f, "未找到编号为 {} 的音频片段", id.0),
            Self::BreakpointNotFound(id) => write!(f, "未找到编号为 {} 的增益断点", id.0),
            Self::DuplicateBreakpointTime {
                clip_id,
                frame_offset,
            } => write!(
                f,
                "片段 {} 在帧偏移 {} 处已存在增益断点",
                clip_id.0, frame_offset
            ),
            Self::FrameOutOfBounds {
                clip_id,
                frame_offset,
                clip_length_frames,
            } => write!(
                f,
                "片段 {} 的帧偏移 {} 超出有效长度 {}",
                clip_id.0, frame_offset, clip_length_frames
            ),
            Self::InvalidRange {
                start_frame,
                end_frame,
            } => write!(
                f,
                "无效的帧区间：起点 {} 大于终点 {}",
                start_frame, end_frame
            ),
            Self::NonFiniteGainDb => write!(f, "增益分贝值必须为有限数值"),
            Self::GainOutOfRange { gain_db } => write!(
                f,
                "增益值 {:.2} dB 超出允许范围（{:.1} 至 {:.1} dB）",
                gain_db, MIN_GAIN_DB, MAX_GAIN_DB
            ),
            Self::NonFiniteCurveTension => write!(f, "曲线张力参数必须为有限数值"),
            Self::CurveTensionOutOfRange { tension } => write!(
                f,
                "曲线张力 {:.2} 超出允许范围（{:.1} 至 {:.1}）",
                tension, MIN_SEGMENT_CURVE_TENSION, MAX_SEGMENT_CURVE_TENSION
            ),
            Self::InvalidClipLength => write!(f, "音频片段帧长度必须大于零"),
            Self::CapacityExceeded { clip_id, limit } => {
                write!(f, "片段 {} 的增益断点数量已达上限 {}", clip_id.0, limit)
            }
            Self::ClipProtected(id) => write!(f, "片段 {} 已锁定，无法修改增益线", id.0),
            Self::EmptySelection => write!(f, "当前没有选中的增益断点"),
            Self::NothingToUndo => write!(f, "撤销栈为空，无可撤销操作"),
            Self::NothingToRedo => write!(f, "重做栈为空，无可重做操作"),
            Self::BatchOffsetWouldClip { clamped_count } => write!(
                f,
                "批量偏移将导致 {} 个断点超出增益上下限，操作已取消",
                clamped_count
            ),
        }
    }
}

impl std::error::Error for ClipGainError {}

#[derive(Debug, Clone, PartialEq)]
pub struct GainBreakpoint {
    pub id: BreakpointId,
    pub frame_offset: u64,
    pub gain_db: f64,
    pub interpolation: GainInterpolationKind,
    pub curve_tension: f64,
    pub selected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipGainEvaluation {
    pub frame_offset: u64,
    pub gain_db: f64,
    pub linear_gain: f64,
    pub stage: GainStagePoint,
    pub segment_interpolation: GainInterpolationKind,
    pub is_muted_floor: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatchOffsetOptions {
    pub delta_db: f64,
    pub clamp_to_bounds: bool,
    pub create_boundary_anchors: bool,
}

impl Default for BatchOffsetOptions {
    fn default() -> Self {
        Self {
            delta_db: 0.0,
            clamp_to_bounds: true,
            create_boundary_anchors: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatchOffsetReport {
    pub affected_count: usize,
    pub clamped_high_count: usize,
    pub clamped_low_count: usize,
    pub min_after_db: f64,
    pub max_after_db: f64,
    pub requested_delta_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipGainEnvelope {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub length_frames: u64,
    pub static_trim_db: f64,
    pub bypassed: bool,
    pub locked: bool,
    pub stage: GainStagePoint,
    breakpoints: BTreeMap<u64, GainBreakpoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipGainDelta {
    pub clip_id: ClipId,
    pub label_zh: String,
    before_breakpoints: BTreeMap<u64, GainBreakpoint>,
    after_breakpoints: BTreeMap<u64, GainBreakpoint>,
    before_trim_db: f64,
    after_trim_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistrySummary {
    pub clip_count: usize,
    pub total_breakpoints: usize,
    pub locked_clips: usize,
    pub bypassed_clips: usize,
    pub revision: u64,
    pub undo_depth: usize,
    pub redo_depth: usize,
}

#[derive(Debug, Clone)]
pub struct PreFaderGainRegistry {
    clips: BTreeMap<ClipId, ClipGainEnvelope>,
    next_breakpoint_id: u64,
    revision: u64,
    undo_stack: Vec<ClipGainDelta>,
    redo_stack: Vec<ClipGainDelta>,
    max_history_depth: usize,
}

pub fn gain_db_bounds() -> (f64, f64) {
    (MIN_GAIN_DB, MAX_GAIN_DB)
}

pub fn db_to_linear(gain_db: f64) -> f64 {
    if !gain_db.is_finite() || gain_db <= MIN_GAIN_DB {
        0.0
    } else {
        let clamped = gain_db.clamp(MIN_GAIN_DB, MAX_GAIN_DB);
        10.0_f64.powf(clamped / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        MIN_GAIN_DB
    } else {
        (20.0 * linear.log10()).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
    }
}

pub fn validate_gain_db(gain_db: f64) -> Result<f64, ClipGainError> {
    if !gain_db.is_finite() {
        return Err(ClipGainError::NonFiniteGainDb);
    }
    if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        return Err(ClipGainError::GainOutOfRange { gain_db });
    }
    Ok(gain_db)
}

pub fn validate_curve_tension(tension: f64) -> Result<f64, ClipGainError> {
    if !tension.is_finite() {
        return Err(ClipGainError::NonFiniteCurveTension);
    }
    if !(MIN_SEGMENT_CURVE_TENSION..=MAX_SEGMENT_CURVE_TENSION).contains(&tension) {
        return Err(ClipGainError::CurveTensionOutOfRange { tension });
    }
    Ok(tension)
}

pub fn interpolate_segment(
    left: &GainBreakpoint,
    right: &GainBreakpoint,
    frame_offset: u64,
) -> f64 {
    if frame_offset <= left.frame_offset {
        return left.gain_db;
    }
    if frame_offset >= right.frame_offset || right.frame_offset <= left.frame_offset {
        return right.gain_db;
    }
    let span = (right.frame_offset - left.frame_offset) as f64;
    let t = ((frame_offset - left.frame_offset) as f64 / span).clamp(0.0, 1.0);
    match left.interpolation {
        GainInterpolationKind::Linear => left.gain_db + (right.gain_db - left.gain_db) * t,
        GainInterpolationKind::StepHold => left.gain_db,
        GainInterpolationKind::BezierCurve => {
            let tension = left
                .curve_tension
                .clamp(MIN_SEGMENT_CURVE_TENSION, MAX_SEGMENT_CURVE_TENSION);
            let shaped = if tension >= 0.0 {
                t.powf(1.0 + tension * 2.0)
            } else {
                1.0 - (1.0 - t).powf(1.0 + (-tension) * 2.0)
            };
            left.gain_db + (right.gain_db - left.gain_db) * shaped
        }
        GainInterpolationKind::LogarithmicDb => {
            let left_lin = db_to_linear(left.gain_db);
            let right_lin = db_to_linear(right.gain_db);
            let interp_lin = left_lin + (right_lin - left_lin) * t;
            linear_to_db(interp_lin)
        }
    }
}

pub fn apply_pre_fader_gain(sample: f64, evaluation: &ClipGainEvaluation) -> f64 {
    if !sample.is_finite() {
        return 0.0;
    }
    sample * evaluation.linear_gain
}

impl ClipGainEnvelope {
    pub fn new(
        clip_id: ClipId,
        track_id: TrackId,
        length_frames: u64,
        stage: GainStagePoint,
    ) -> Result<Self, ClipGainError> {
        if length_frames == 0 {
            return Err(ClipGainError::InvalidClipLength);
        }
        Ok(Self {
            clip_id,
            track_id,
            length_frames,
            static_trim_db: DEFAULT_GAIN_DB,
            bypassed: false,
            locked: false,
            stage,
            breakpoints: BTreeMap::new(),
        })
    }

    pub fn breakpoint_count(&self) -> usize {
        self.breakpoints.len()
    }

    pub fn breakpoints(&self) -> &BTreeMap<u64, GainBreakpoint> {
        &self.breakpoints
    }

    pub fn breakpoints_in_range(
        &self,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<Vec<&GainBreakpoint>, ClipGainError> {
        if start_frame > end_frame {
            return Err(ClipGainError::InvalidRange {
                start_frame,
                end_frame,
            });
        }
        Ok(self
            .breakpoints
            .range(start_frame..=end_frame)
            .map(|(_, bp)| bp)
            .collect())
    }

    pub fn find_by_id(&self, id: BreakpointId) -> Option<&GainBreakpoint> {
        self.breakpoints.values().find(|bp| bp.id == id)
    }

    pub fn add_breakpoint(
        &mut self,
        id: BreakpointId,
        frame_offset: u64,
        gain_db: f64,
        interpolation: GainInterpolationKind,
        curve_tension: f64,
    ) -> Result<GainBreakpoint, ClipGainError> {
        if self.locked {
            return Err(ClipGainError::ClipProtected(self.clip_id));
        }
        if frame_offset > self.length_frames {
            return Err(ClipGainError::FrameOutOfBounds {
                clip_id: self.clip_id,
                frame_offset,
                clip_length_frames: self.length_frames,
            });
        }
        let validated_db = validate_gain_db(gain_db)?;
        let validated_tension = validate_curve_tension(curve_tension)?;
        if self.breakpoints.contains_key(&frame_offset) {
            return Err(ClipGainError::DuplicateBreakpointTime {
                clip_id: self.clip_id,
                frame_offset,
            });
        }
        if self.breakpoints.len() >= MAX_BREAKPOINTS_PER_CLIP {
            return Err(ClipGainError::CapacityExceeded {
                clip_id: self.clip_id,
                limit: MAX_BREAKPOINTS_PER_CLIP,
            });
        }
        let bp = GainBreakpoint {
            id,
            frame_offset,
            gain_db: validated_db,
            interpolation,
            curve_tension: validated_tension,
            selected: false,
        };
        self.breakpoints.insert(frame_offset, bp.clone());
        Ok(bp)
    }

    pub fn update_breakpoint_gain(
        &mut self,
        id: BreakpointId,
        gain_db: f64,
    ) -> Result<GainBreakpoint, ClipGainError> {
        if self.locked {
            return Err(ClipGainError::ClipProtected(self.clip_id));
        }
        let validated_db = validate_gain_db(gain_db)?;
        let frame_key = self
            .breakpoints
            .iter()
            .find(|(_, bp)| bp.id == id)
            .map(|(k, _)| *k)
            .ok_or(ClipGainError::BreakpointNotFound(id))?;
        let bp = self
            .breakpoints
            .get_mut(&frame_key)
            .ok_or(ClipGainError::BreakpointNotFound(id))?;
        bp.gain_db = validated_db;
        Ok(bp.clone())
    }

    pub fn update_breakpoint_interpolation(
        &mut self,
        id: BreakpointId,
        interpolation: GainInterpolationKind,
        curve_tension: f64,
    ) -> Result<GainBreakpoint, ClipGainError> {
        if self.locked {
            return Err(ClipGainError::ClipProtected(self.clip_id));
        }
        let validated_tension = validate_curve_tension(curve_tension)?;
        let frame_key = self
            .breakpoints
            .iter()
            .find(|(_, bp)| bp.id == id)
            .map(|(k, _)| *k)
            .ok_or(ClipGainError::BreakpointNotFound(id))?;
        let bp = self
            .breakpoints
            .get_mut(&frame_key)
            .ok_or(ClipGainError::BreakpointNotFound(id))?;
        bp.interpolation = interpolation;
        bp.curve_tension = validated_tension;
        Ok(bp.clone())
    }

    pub fn move_breakpoint(
        &mut self,
        id: BreakpointId,
        new_frame_offset: u64,
    ) -> Result<GainBreakpoint, ClipGainError> {
        if self.locked {
            return Err(ClipGainError::ClipProtected(self.clip_id));
        }
        if new_frame_offset > self.length_frames {
            return Err(ClipGainError::FrameOutOfBounds {
                clip_id: self.clip_id,
                frame_offset: new_frame_offset,
                clip_length_frames: self.length_frames,
            });
        }
        let old_key = self
            .breakpoints
            .iter()
            .find(|(_, bp)| bp.id == id)
            .map(|(k, _)| *k)
            .ok_or(ClipGainError::BreakpointNotFound(id))?;
        if old_key != new_frame_offset && self.breakpoints.contains_key(&new_frame_offset) {
            return Err(ClipGainError::DuplicateBreakpointTime {
                clip_id: self.clip_id,
                frame_offset: new_frame_offset,
            });
        }
        let mut bp = self
            .breakpoints
            .remove(&old_key)
            .ok_or(ClipGainError::BreakpointNotFound(id))?;
        bp.frame_offset = new_frame_offset;
        self.breakpoints.insert(new_frame_offset, bp.clone());
        Ok(bp)
    }

    pub fn remove_breakpoint(&mut self, id: BreakpointId) -> Result<GainBreakpoint, ClipGainError> {
        if self.locked {
            return Err(ClipGainError::ClipProtected(self.clip_id));
        }
        let frame_key = self
            .breakpoints
            .iter()
            .find(|(_, bp)| bp.id == id)
            .map(|(k, _)| *k)
            .ok_or(ClipGainError::BreakpointNotFound(id))?;
        self.breakpoints
            .remove(&frame_key)
            .ok_or(ClipGainError::BreakpointNotFound(id))
    }

    pub fn clear_range(
        &mut self,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<usize, ClipGainError> {
        if self.locked {
            return Err(ClipGainError::ClipProtected(self.clip_id));
        }
        if start_frame > end_frame {
            return Err(ClipGainError::InvalidRange {
                start_frame,
                end_frame,
            });
        }
        let keys: Vec<u64> = self
            .breakpoints
            .range(start_frame..=end_frame)
            .map(|(k, _)| *k)
            .collect();
        let removed = keys.len();
        for key in keys {
            self.breakpoints.remove(&key);
        }
        Ok(removed)
    }

    pub fn set_static_trim_db(&mut self, trim_db: f64) -> Result<(), ClipGainError> {
        if self.locked {
            return Err(ClipGainError::ClipProtected(self.clip_id));
        }
        self.static_trim_db = validate_gain_db(trim_db)?;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn select_range(
        &mut self,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<usize, ClipGainError> {
        if start_frame > end_frame {
            return Err(ClipGainError::InvalidRange {
                start_frame,
                end_frame,
            });
        }
        let mut count = 0usize;
        for (_, bp) in self.breakpoints.iter_mut() {
            if bp.frame_offset >= start_frame && bp.frame_offset <= end_frame {
                bp.selected = true;
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn clear_selection(&mut self) {
        for bp in self.breakpoints.values_mut() {
            bp.selected = false;
        }
    }

    pub fn evaluate_line_db_at(&self, frame_offset: u64) -> (f64, GainInterpolationKind) {
        if self.breakpoints.is_empty() {
            return (DEFAULT_GAIN_DB, GainInterpolationKind::Linear);
        }
        let left = self.breakpoints.range(..=frame_offset).next_back();
        let right = self.breakpoints.range(frame_offset..).next();
        match (left, right) {
            (Some((_, l)), Some((_, r))) if l.frame_offset == r.frame_offset => {
                (l.gain_db, l.interpolation)
            }
            (Some((_, l)), Some((_, r))) => {
                (interpolate_segment(l, r, frame_offset), l.interpolation)
            }
            (Some((_, l)), None) => (l.gain_db, l.interpolation),
            (None, Some((_, r))) => (r.gain_db, r.interpolation),
            (None, None) => (DEFAULT_GAIN_DB, GainInterpolationKind::Linear),
        }
    }

    pub fn evaluate_at(&self, frame_offset: u64) -> ClipGainEvaluation {
        let clamped_frame = frame_offset.min(self.length_frames);
        let (line_db, seg_interp) = if self.bypassed {
            (DEFAULT_GAIN_DB, GainInterpolationKind::Linear)
        } else {
            self.evaluate_line_db_at(clamped_frame)
        };
        let combined_db = (line_db + self.static_trim_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB);
        let linear_gain = db_to_linear(combined_db);
        ClipGainEvaluation {
            frame_offset: clamped_frame,
            gain_db: combined_db,
            linear_gain,
            stage: self.stage,
            segment_interpolation: seg_interp,
            is_muted_floor: combined_db <= MIN_GAIN_DB,
        }
    }

    pub fn evaluate_block_linear(&self, start_frame: u64, frame_count: usize) -> Vec<f64> {
        let mut out = Vec::with_capacity(frame_count);
        for idx in 0..frame_count {
            let offset = start_frame.saturating_add(idx as u64);
            out.push(self.evaluate_at(offset).linear_gain);
        }
        out
    }

    pub fn batch_offset_range(
        &mut self,
        start_frame: u64,
        end_frame: u64,
        options: BatchOffsetOptions,
        anchor_id_alloc: &mut impl FnMut() -> BreakpointId,
    ) -> Result<BatchOffsetReport, ClipGainError> {
        if self.locked {
            return Err(ClipGainError::ClipProtected(self.clip_id));
        }
        if start_frame > end_frame {
            return Err(ClipGainError::InvalidRange {
                start_frame,
                end_frame,
            });
        }
        if !options.delta_db.is_finite() {
            return Err(ClipGainError::NonFiniteGainDb);
        }
        let target_keys: Vec<u64> = self
            .breakpoints
            .range(start_frame..=end_frame)
            .map(|(k, _)| *k)
            .collect();
        if target_keys.is_empty() {
            return Err(ClipGainError::EmptySelection);
        }

        let mut would_clip_count = 0usize;
        for key in &target_keys {
            if let Some(bp) = self.breakpoints.get(key) {
                let candidate = bp.gain_db + options.delta_db;
                if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&candidate) {
                    would_clip_count += 1;
                }
            }
        }
        if would_clip_count > 0 && !options.clamp_to_bounds {
            return Err(ClipGainError::BatchOffsetWouldClip {
                clamped_count: would_clip_count,
            });
        }

        if options.create_boundary_anchors {
            if start_frame > 0 && !self.breakpoints.contains_key(&(start_frame - 1)) {
                let (anchor_db, anchor_interp) = self.evaluate_line_db_at(start_frame - 1);
                if self.breakpoints.len() < MAX_BREAKPOINTS_PER_CLIP {
                    self.breakpoints.insert(
                        start_frame - 1,
                        GainBreakpoint {
                            id: anchor_id_alloc(),
                            frame_offset: start_frame - 1,
                            gain_db: anchor_db,
                            interpolation: anchor_interp,
                            curve_tension: 0.0,
                            selected: false,
                        },
                    );
                }
            }
            if end_frame < self.length_frames && !self.breakpoints.contains_key(&(end_frame + 1)) {
                let (anchor_db, anchor_interp) = self.evaluate_line_db_at(end_frame + 1);
                if self.breakpoints.len() < MAX_BREAKPOINTS_PER_CLIP {
                    self.breakpoints.insert(
                        end_frame + 1,
                        GainBreakpoint {
                            id: anchor_id_alloc(),
                            frame_offset: end_frame + 1,
                            gain_db: anchor_db,
                            interpolation: anchor_interp,
                            curve_tension: 0.0,
                            selected: false,
                        },
                    );
                }
            }
        }

        let mut clamped_high_count = 0usize;
        let mut clamped_low_count = 0usize;
        let mut min_after_db = MAX_GAIN_DB;
        let mut max_after_db = MIN_GAIN_DB;

        for key in &target_keys {
            if let Some(bp) = self.breakpoints.get_mut(key) {
                let raw = bp.gain_db + options.delta_db;
                let adjusted = if raw > MAX_GAIN_DB {
                    clamped_high_count += 1;
                    MAX_GAIN_DB
                } else if raw < MIN_GAIN_DB {
                    clamped_low_count += 1;
                    MIN_GAIN_DB
                } else {
                    raw
                };
                bp.gain_db = adjusted;
                if adjusted < min_after_db {
                    min_after_db = adjusted;
                }
                if adjusted > max_after_db {
                    max_after_db = adjusted;
                }
            }
        }

        Ok(BatchOffsetReport {
            affected_count: target_keys.len(),
            clamped_high_count,
            clamped_low_count,
            min_after_db,
            max_after_db,
            requested_delta_db: options.delta_db,
        })
    }

    pub fn batch_offset_selected(
        &mut self,
        delta_db: f64,
        clamp_to_bounds: bool,
    ) -> Result<BatchOffsetReport, ClipGainError> {
        if self.locked {
            return Err(ClipGainError::ClipProtected(self.clip_id));
        }
        if !delta_db.is_finite() {
            return Err(ClipGainError::NonFiniteGainDb);
        }
        let target_keys: Vec<u64> = self
            .breakpoints
            .iter()
            .filter(|(_, bp)| bp.selected)
            .map(|(k, _)| *k)
            .collect();
        if target_keys.is_empty() {
            return Err(ClipGainError::EmptySelection);
        }

        let mut would_clip_count = 0usize;
        for key in &target_keys {
            if let Some(bp) = self.breakpoints.get(key) {
                let candidate = bp.gain_db + delta_db;
                if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&candidate) {
                    would_clip_count += 1;
                }
            }
        }
        if would_clip_count > 0 && !clamp_to_bounds {
            return Err(ClipGainError::BatchOffsetWouldClip {
                clamped_count: would_clip_count,
            });
        }

        let mut clamped_high_count = 0usize;
        let mut clamped_low_count = 0usize;
        let mut min_after_db = MAX_GAIN_DB;
        let mut max_after_db = MIN_GAIN_DB;

        for key in &target_keys {
            if let Some(bp) = self.breakpoints.get_mut(key) {
                let raw = bp.gain_db + delta_db;
                let adjusted = if raw > MAX_GAIN_DB {
                    clamped_high_count += 1;
                    MAX_GAIN_DB
                } else if raw < MIN_GAIN_DB {
                    clamped_low_count += 1;
                    MIN_GAIN_DB
                } else {
                    raw
                };
                bp.gain_db = adjusted;
                if adjusted < min_after_db {
                    min_after_db = adjusted;
                }
                if adjusted > max_after_db {
                    max_after_db = adjusted;
                }
            }
        }

        Ok(BatchOffsetReport {
            affected_count: target_keys.len(),
            clamped_high_count,
            clamped_low_count,
            min_after_db,
            max_after_db,
            requested_delta_db: delta_db,
        })
    }

    pub fn simplify_collinear(&mut self, tolerance_db: f64) -> Result<usize, ClipGainError> {
        if self.locked {
            return Err(ClipGainError::ClipProtected(self.clip_id));
        }
        if !tolerance_db.is_finite() || tolerance_db < 0.0 {
            return Err(ClipGainError::NonFiniteGainDb);
        }
        if self.breakpoints.len() < 3 {
            return Ok(0);
        }
        let ordered: Vec<GainBreakpoint> = self.breakpoints.values().cloned().collect();
        let mut to_remove = Vec::new();
        for idx in 1..(ordered.len() - 1) {
            let prev = &ordered[idx - 1];
            let curr = &ordered[idx];
            let next = &ordered[idx + 1];
            if prev.interpolation == GainInterpolationKind::Linear
                && curr.interpolation == GainInterpolationKind::Linear
            {
                let expected = interpolate_segment(prev, next, curr.frame_offset);
                if (curr.gain_db - expected).abs() <= tolerance_db {
                    to_remove.push(curr.frame_offset);
                }
            }
        }
        let removed_count = to_remove.len();
        for key in to_remove {
            self.breakpoints.remove(&key);
        }
        Ok(removed_count)
    }

    pub fn peak_gain_db(&self) -> f64 {
        let line_peak = self
            .breakpoints
            .values()
            .map(|bp| bp.gain_db)
            .fold(MIN_GAIN_DB, f64::max);
        let base = if self.breakpoints.is_empty() {
            DEFAULT_GAIN_DB
        } else {
            line_peak
        };
        (base + self.static_trim_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
    }

    pub fn min_gain_db(&self) -> f64 {
        let line_min = self
            .breakpoints
            .values()
            .map(|bp| bp.gain_db)
            .fold(MAX_GAIN_DB, f64::min);
        let base = if self.breakpoints.is_empty() {
            DEFAULT_GAIN_DB
        } else {
            line_min
        };
        (base + self.static_trim_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB)
    }
}

impl Default for PreFaderGainRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PreFaderGainRegistry {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
            next_breakpoint_id: 1,
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history_depth: MAX_HISTORY_DEPTH,
        }
    }

    fn alloc_breakpoint_id(&mut self) -> BreakpointId {
        let id = BreakpointId(self.next_breakpoint_id);
        self.next_breakpoint_id = self.next_breakpoint_id.saturating_add(1);
        id
    }

    fn record_delta(&mut self, delta: ClipGainDelta) {
        if self.undo_stack.len() >= self.max_history_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(delta);
        self.redo_stack.clear();
        self.revision = self.revision.saturating_add(1);
    }

    pub fn register_clip(&mut self, envelope: ClipGainEnvelope) {
        let clip_id = envelope.clip_id;
        self.clips.insert(clip_id, envelope);
        self.revision = self.revision.saturating_add(1);
    }

    pub fn remove_clip(&mut self, clip_id: ClipId) -> Option<ClipGainEnvelope> {
        let removed = self.clips.remove(&clip_id);
        if removed.is_some() {
            self.revision = self.revision.saturating_add(1);
        }
        removed
    }

    pub fn get_clip(&self, clip_id: ClipId) -> Option<&ClipGainEnvelope> {
        self.clips.get(&clip_id)
    }

    pub fn clip_ids_for_track(&self, track_id: TrackId) -> BTreeSet<ClipId> {
        self.clips
            .values()
            .filter(|env| env.track_id == track_id)
            .map(|env| env.clip_id)
            .collect()
    }

    pub fn add_breakpoint(
        &mut self,
        clip_id: ClipId,
        frame_offset: u64,
        gain_db: f64,
        interpolation: GainInterpolationKind,
        curve_tension: f64,
    ) -> Result<GainBreakpoint, ClipGainError> {
        let bp_id = self.alloc_breakpoint_id();
        let (before_bps, before_trim, created, after_bps, after_trim) = {
            let env = self
                .clips
                .get_mut(&clip_id)
                .ok_or(ClipGainError::ClipNotFound(clip_id))?;
            let before_bps = env.breakpoints.clone();
            let before_trim = env.static_trim_db;
            let created =
                env.add_breakpoint(bp_id, frame_offset, gain_db, interpolation, curve_tension)?;
            (
                before_bps,
                before_trim,
                created,
                env.breakpoints.clone(),
                env.static_trim_db,
            )
        };
        self.record_delta(ClipGainDelta {
            clip_id,
            label_zh: "新增增益断点".to_string(),
            before_breakpoints: before_bps,
            after_breakpoints: after_bps,
            before_trim_db: before_trim,
            after_trim_db: after_trim,
        });
        Ok(created)
    }

    pub fn remove_breakpoint(
        &mut self,
        clip_id: ClipId,
        bp_id: BreakpointId,
    ) -> Result<GainBreakpoint, ClipGainError> {
        let (before_bps, before_trim, removed, after_bps, after_trim) = {
            let env = self
                .clips
                .get_mut(&clip_id)
                .ok_or(ClipGainError::ClipNotFound(clip_id))?;
            let before_bps = env.breakpoints.clone();
            let before_trim = env.static_trim_db;
            let removed = env.remove_breakpoint(bp_id)?;
            (
                before_bps,
                before_trim,
                removed,
                env.breakpoints.clone(),
                env.static_trim_db,
            )
        };
        self.record_delta(ClipGainDelta {
            clip_id,
            label_zh: "删除增益断点".to_string(),
            before_breakpoints: before_bps,
            after_breakpoints: after_bps,
            before_trim_db: before_trim,
            after_trim_db: after_trim,
        });
        Ok(removed)
    }

    pub fn set_clip_static_trim(
        &mut self,
        clip_id: ClipId,
        trim_db: f64,
    ) -> Result<(), ClipGainError> {
        let (before_bps, before_trim, after_bps, after_trim) = {
            let env = self
                .clips
                .get_mut(&clip_id)
                .ok_or(ClipGainError::ClipNotFound(clip_id))?;
            let before_bps = env.breakpoints.clone();
            let before_trim = env.static_trim_db;
            env.set_static_trim_db(trim_db)?;
            (
                before_bps,
                before_trim,
                env.breakpoints.clone(),
                env.static_trim_db,
            )
        };
        self.record_delta(ClipGainDelta {
            clip_id,
            label_zh: "调整片段修剪增益".to_string(),
            before_breakpoints: before_bps,
            after_breakpoints: after_bps,
            before_trim_db: before_trim,
            after_trim_db: after_trim,
        });
        Ok(())
    }

    pub fn batch_offset_clip_range(
        &mut self,
        clip_id: ClipId,
        start_frame: u64,
        end_frame: u64,
        options: BatchOffsetOptions,
    ) -> Result<BatchOffsetReport, ClipGainError> {
        let mut local_next = self.next_breakpoint_id;
        let mut alloc = || {
            let id = BreakpointId(local_next);
            local_next = local_next.saturating_add(1);
            id
        };
        let (before_bps, before_trim, report, after_bps, after_trim) = {
            let env = self
                .clips
                .get_mut(&clip_id)
                .ok_or(ClipGainError::ClipNotFound(clip_id))?;
            let before_bps = env.breakpoints.clone();
            let before_trim = env.static_trim_db;
            let report = env.batch_offset_range(start_frame, end_frame, options, &mut alloc)?;
            (
                before_bps,
                before_trim,
                report,
                env.breakpoints.clone(),
                env.static_trim_db,
            )
        };
        self.next_breakpoint_id = local_next;
        self.record_delta(ClipGainDelta {
            clip_id,
            label_zh: "批量偏移区间增益".to_string(),
            before_breakpoints: before_bps,
            after_breakpoints: after_bps,
            before_trim_db: before_trim,
            after_trim_db: after_trim,
        });
        Ok(report)
    }

    pub fn evaluate_clip_at(
        &self,
        clip_id: ClipId,
        frame_offset: u64,
    ) -> Result<ClipGainEvaluation, ClipGainError> {
        let env = self
            .clips
            .get(&clip_id)
            .ok_or(ClipGainError::ClipNotFound(clip_id))?;
        Ok(env.evaluate_at(frame_offset))
    }

    pub fn evaluate_pre_fader_sample(
        &self,
        clip_id: ClipId,
        frame_offset: u64,
        input_sample: f64,
    ) -> Result<f64, ClipGainError> {
        let eval = self.evaluate_clip_at(clip_id, frame_offset)?;
        Ok(apply_pre_fader_gain(input_sample, &eval))
    }

    pub fn undo(&mut self) -> Result<ClipGainDelta, ClipGainError> {
        let delta = self.undo_stack.pop().ok_or(ClipGainError::NothingToUndo)?;
        if let Some(env) = self.clips.get_mut(&delta.clip_id) {
            env.breakpoints = delta.before_breakpoints.clone();
            env.static_trim_db = delta.before_trim_db;
        }
        self.redo_stack.push(delta.clone());
        self.revision = self.revision.saturating_add(1);
        Ok(delta)
    }

    pub fn redo(&mut self) -> Result<ClipGainDelta, ClipGainError> {
        let delta = self.redo_stack.pop().ok_or(ClipGainError::NothingToRedo)?;
        if let Some(env) = self.clips.get_mut(&delta.clip_id) {
            env.breakpoints = delta.after_breakpoints.clone();
            env.static_trim_db = delta.after_trim_db;
        }
        self.undo_stack.push(delta.clone());
        self.revision = self.revision.saturating_add(1);
        Ok(delta)
    }

    pub fn summary(&self) -> RegistrySummary {
        let total_breakpoints = self.clips.values().map(|c| c.breakpoints.len()).sum();
        let locked_clips = self.clips.values().filter(|c| c.locked).count();
        let bypassed_clips = self.clips.values().filter(|c| c.bypassed).count();
        RegistrySummary {
            clip_count: self.clips.len(),
            total_breakpoints,
            locked_clips,
            bypassed_clips,
            revision: self.revision,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
        }
    }
}

#[cfg(test)]
mod tests;
