use std::collections::BTreeMap;
use std::fmt;

const MIN_GAIN_DB: f64 = -96.0;
const MAX_GAIN_DB: f64 = 24.0;
const SILENCE_FLOOR_DB: f64 = -95.9;
const MIN_TENSION: f64 = -1.0;
const MAX_TENSION: f64 = 1.0;
const MAX_BREAKPOINTS_PER_CLIP: usize = 4096;
const MAX_HANDLES_PER_CLIP: usize = 64;
const MAX_CLIPS_PER_REGISTRY: usize = 256;
const MAX_UNDO_DEPTH: usize = 64;
const TIME_QUANTUM_NS: f64 = 1_000_000_000.0;
const TIME_EPSILON_SEC: f64 = 1.0e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum ClipGainError {
    InvalidClipId,
    ClipAlreadyExists(String),
    ClipNotFound(String),
    InvalidDuration(f64),
    InvalidSampleRate(u32),
    InvalidGainDb(f64),
    InvalidLinearGain(f64),
    InvalidTimePosition(f64),
    TimeOutOfClipBounds {
        time_sec: f64,
        duration_sec: f64,
    },
    InvalidCurveTension(f64),
    DuplicateBreakpointTime(u64),
    BreakpointNotFound(u64),
    HandleNotFound(u64),
    HandleLocked(u64),
    InvalidHandleRange {
        start_sec: f64,
        end_sec: f64,
    },
    OverlappingHandleRange {
        handle_id: u64,
    },
    LimitExceeded {
        label: &'static str,
        max: usize,
    },
    EmptySampleBlock,
    BufferLengthMismatch {
        input_len: usize,
        output_len: usize,
    },
    NonFiniteSample,
    SnapshotSourceMismatch {
        clip_fingerprint: u64,
        snapshot_fingerprint: u64,
    },
    HistoryEmpty(&'static str),
}

impl fmt::Display for ClipGainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidClipId => write!(f, "音频片段标识不能为空或包含空白字符"),
            Self::ClipAlreadyExists(id) => write!(f, "音频片段标识已存在: {id}"),
            Self::ClipNotFound(id) => write!(f, "未找到指定音频片段: {id}"),
            Self::InvalidDuration(d) => write!(f, "片段时长必须为有限正数，当前值: {d}"),
            Self::InvalidSampleRate(sr) => write!(f, "采样率必须大于零，当前值: {sr}"),
            Self::InvalidGainDb(db) => {
                write!(
                    f,
                    "增益值超出允许范围 [{MIN_GAIN_DB}, {MAX_GAIN_DB}] dB: {db}"
                )
            }
            Self::InvalidLinearGain(lin) => write!(f, "线性增益必须为非负有限值: {lin}"),
            Self::InvalidTimePosition(t) => write!(f, "时间位置必须为非负有限值: {t}"),
            Self::TimeOutOfClipBounds {
                time_sec,
                duration_sec,
            } => write!(f, "时间位置 {time_sec} 秒超出片段范围 [0, {duration_sec}]"),
            Self::InvalidCurveTension(v) => {
                write!(
                    f,
                    "曲线张力必须处于 [{MIN_TENSION}, {MAX_TENSION}] 范围: {v}"
                )
            }
            Self::DuplicateBreakpointTime(key) => {
                write!(f, "包络断点时间键已存在（纳秒量化键）: {key}")
            }
            Self::BreakpointNotFound(id) => write!(f, "未找到指定包络断点: {id}"),
            Self::HandleNotFound(id) => write!(f, "未找到指定增益手柄: {id}"),
            Self::HandleLocked(id) => write!(f, "增益手柄已锁定，禁止修改: {id}"),
            Self::InvalidHandleRange { start_sec, end_sec } => {
                write!(f, "增益手柄时间区间无效: [{start_sec}, {end_sec}]")
            }
            Self::OverlappingHandleRange { handle_id } => {
                write!(f, "增益手柄时间区间与既有手柄重叠: {handle_id}")
            }
            Self::LimitExceeded { label, max } => write!(f, "{label}数量超过上限: {max}"),
            Self::EmptySampleBlock => write!(f, "采样缓冲块不能为空"),
            Self::BufferLengthMismatch {
                input_len,
                output_len,
            } => write!(
                f,
                "输入输出缓冲长度不一致: input={input_len}, output={output_len}"
            ),
            Self::NonFiniteSample => write!(f, "采样数据包含 NaN 或无穷大"),
            Self::SnapshotSourceMismatch {
                clip_fingerprint,
                snapshot_fingerprint,
            } => {
                write!(
                    f,
                    "快照源音频指纹不匹配: clip={clip_fingerprint}, snapshot={snapshot_fingerprint}"
                )
            }
            Self::HistoryEmpty(kind) => write!(f, "{kind}历史栈为空"),
        }
    }
}

impl std::error::Error for ClipGainError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveShape {
    Linear,
    StepHold,
    Exponential,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipGainBreakpoint {
    pub id: u64,
    pub time_sec: f64,
    pub gain_db: f64,
    pub curve_to_next: CurveShape,
    pub tension: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipGainHandle {
    pub id: u64,
    pub label: String,
    pub start_sec: f64,
    pub end_sec: f64,
    pub offset_db: f64,
    pub enabled: bool,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainEvalSample {
    pub time_sec: f64,
    pub base_db: f64,
    pub envelope_db: f64,
    pub handle_offset_db: f64,
    pub total_db: f64,
    pub linear_gain: f64,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockEvalReport {
    pub frames_processed: usize,
    pub start_sample: u64,
    pub peak_input_abs: f64,
    pub peak_output_abs: f64,
    pub rms_output: f64,
    pub clamped_frames: usize,
    pub max_linear_gain: f64,
    pub min_linear_gain: f64,
    pub non_destructive_verified: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipGainStateSnapshot {
    pub clip_id: String,
    pub source_fingerprint: u64,
    pub source_sample_count: u64,
    pub sample_rate_hz: u32,
    pub duration_sec: f64,
    pub base_gain_db: f64,
    pub bypassed: bool,
    pub handles: BTreeMap<u64, ClipGainHandle>,
    pub breakpoints: BTreeMap<u64, ClipGainBreakpoint>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityReport {
    pub clip_id: String,
    pub breakpoint_count: usize,
    pub handle_count: usize,
    pub locked_handle_count: usize,
    pub breakpoints_strictly_ordered: bool,
    pub handles_non_overlapping: bool,
    pub source_fingerprint: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySummary {
    pub clip_count: usize,
    pub bypassed_count: usize,
    pub total_breakpoints: usize,
    pub total_handles: usize,
}

pub fn db_to_linear(db: f64) -> Result<f64, ClipGainError> {
    validate_gain_db(db)?;
    if db <= SILENCE_FLOOR_DB {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> Result<f64, ClipGainError> {
    if !linear.is_finite() || linear < 0.0 {
        return Err(ClipGainError::InvalidLinearGain(linear));
    }
    if linear == 0.0 {
        return Ok(MIN_GAIN_DB);
    }
    let db = 20.0 * linear.log10();
    Ok(db.clamp(MIN_GAIN_DB, MAX_GAIN_DB))
}

fn validate_clip_id(id: &str) -> Result<(), ClipGainError> {
    if id.is_empty() || id.chars().any(char::is_whitespace) {
        return Err(ClipGainError::InvalidClipId);
    }
    Ok(())
}

fn validate_gain_db(db: f64) -> Result<(), ClipGainError> {
    if !db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&db) {
        return Err(ClipGainError::InvalidGainDb(db));
    }
    Ok(())
}

fn validate_tension(tension: f64) -> Result<(), ClipGainError> {
    if !tension.is_finite() || !(MIN_TENSION..=MAX_TENSION).contains(&tension) {
        return Err(ClipGainError::InvalidCurveTension(tension));
    }
    Ok(())
}

fn validate_time_in_bounds(time_sec: f64, duration_sec: f64) -> Result<(), ClipGainError> {
    if !time_sec.is_finite() || time_sec < 0.0 {
        return Err(ClipGainError::InvalidTimePosition(time_sec));
    }
    if time_sec > duration_sec + TIME_EPSILON_SEC {
        return Err(ClipGainError::TimeOutOfClipBounds {
            time_sec,
            duration_sec,
        });
    }
    Ok(())
}

fn time_key_ns(time_sec: f64) -> u64 {
    let clamped = time_sec.max(0.0);
    (clamped * TIME_QUANTUM_NS).round() as u64
}

fn clamp_total_db(db: f64) -> (f64, bool) {
    if db < MIN_GAIN_DB {
        (MIN_GAIN_DB, true)
    } else if db > MAX_GAIN_DB {
        (MAX_GAIN_DB, true)
    } else {
        (db, false)
    }
}

fn apply_tension(t: f64, tension: f64) -> f64 {
    let clamped_t = t.clamp(0.0, 1.0);
    if tension.abs() < 1.0e-12 {
        return clamped_t;
    }
    let exponent = if tension > 0.0 {
        1.0 + tension * 3.0
    } else {
        1.0 / (1.0 + (-tension) * 3.0)
    };
    clamped_t.powf(exponent)
}

fn interpolate_segment(a: &ClipGainBreakpoint, b: &ClipGainBreakpoint, time_sec: f64) -> f64 {
    let span = b.time_sec - a.time_sec;
    if span <= TIME_EPSILON_SEC {
        return b.gain_db;
    }
    let raw_t = ((time_sec - a.time_sec) / span).clamp(0.0, 1.0);
    match a.curve_to_next {
        CurveShape::StepHold => {
            if raw_t >= 1.0 {
                b.gain_db
            } else {
                a.gain_db
            }
        }
        CurveShape::Linear => {
            let shaped = apply_tension(raw_t, a.tension);
            a.gain_db + (b.gain_db - a.gain_db) * shaped
        }
        CurveShape::Exponential => {
            let shaped = apply_tension(raw_t, a.tension).powf(2.0);
            a.gain_db + (b.gain_db - a.gain_db) * shaped
        }
        CurveShape::Logarithmic => {
            let base = 1.0 - (1.0 - raw_t).powf(2.0);
            let shaped = apply_tension(base, a.tension);
            a.gain_db + (b.gain_db - a.gain_db) * shaped
        }
        CurveShape::SCurve => {
            let warped = apply_tension(raw_t, a.tension);
            let smooth = warped * warped * (3.0 - 2.0 * warped);
            a.gain_db + (b.gain_db - a.gain_db) * smooth
        }
    }
}

fn ranges_overlap(a_start: f64, a_end: f64, b_start: f64, b_end: f64) -> bool {
    a_start < b_end - TIME_EPSILON_SEC && b_start < a_end - TIME_EPSILON_SEC
}

#[derive(Debug, Clone)]
pub struct AudioClipGainSpec {
    clip_id: String,
    source_fingerprint: u64,
    source_sample_count: u64,
    sample_rate_hz: u32,
    duration_sec: f64,
    base_gain_db: f64,
    bypassed: bool,
    handles: BTreeMap<u64, ClipGainHandle>,
    breakpoints: BTreeMap<u64, ClipGainBreakpoint>,
    time_index: BTreeMap<u64, u64>,
    next_breakpoint_id: u64,
    next_handle_id: u64,
    revision: u64,
    undo_stack: Vec<ClipGainStateSnapshot>,
    redo_stack: Vec<ClipGainStateSnapshot>,
}

impl AudioClipGainSpec {
    pub fn new(
        clip_id: String,
        source_fingerprint: u64,
        source_sample_count: u64,
        sample_rate_hz: u32,
        duration_sec: f64,
        base_gain_db: f64,
    ) -> Result<Self, ClipGainError> {
        validate_clip_id(&clip_id)?;
        if sample_rate_hz == 0 {
            return Err(ClipGainError::InvalidSampleRate(sample_rate_hz));
        }
        if !duration_sec.is_finite() || duration_sec <= 0.0 {
            return Err(ClipGainError::InvalidDuration(duration_sec));
        }
        validate_gain_db(base_gain_db)?;
        Ok(Self {
            clip_id,
            source_fingerprint,
            source_sample_count,
            sample_rate_hz,
            duration_sec,
            base_gain_db,
            bypassed: false,
            handles: BTreeMap::new(),
            breakpoints: BTreeMap::new(),
            time_index: BTreeMap::new(),
            next_breakpoint_id: 1,
            next_handle_id: 1,
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn clip_id(&self) -> &str {
        &self.clip_id
    }

    pub fn source_fingerprint(&self) -> u64 {
        self.source_fingerprint
    }

    pub fn source_sample_count(&self) -> u64 {
        self.source_sample_count
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn duration_sec(&self) -> f64 {
        self.duration_sec
    }

    pub fn base_gain_db(&self) -> f64 {
        self.base_gain_db
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn breakpoint_count(&self) -> usize {
        self.breakpoints.len()
    }

    pub fn handle_count(&self) -> usize {
        self.handles.len()
    }

    pub fn handles(&self) -> &BTreeMap<u64, ClipGainHandle> {
        &self.handles
    }

    pub fn breakpoints(&self) -> &BTreeMap<u64, ClipGainBreakpoint> {
        &self.breakpoints
    }

    fn push_undo_point(&mut self) {
        let snap = self.snapshot();
        if self.undo_stack.len() >= MAX_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
        self.revision += 1;
    }

    pub fn set_base_gain_db(&mut self, gain_db: f64) -> Result<(), ClipGainError> {
        validate_gain_db(gain_db)?;
        self.push_undo_point();
        self.base_gain_db = gain_db;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        if self.bypassed != bypassed {
            self.push_undo_point();
            self.bypassed = bypassed;
        }
    }

    pub fn add_breakpoint(
        &mut self,
        time_sec: f64,
        gain_db: f64,
        curve_to_next: CurveShape,
        tension: f64,
    ) -> Result<u64, ClipGainError> {
        validate_time_in_bounds(time_sec, self.duration_sec)?;
        validate_gain_db(gain_db)?;
        validate_tension(tension)?;
        if self.breakpoints.len() >= MAX_BREAKPOINTS_PER_CLIP {
            return Err(ClipGainError::LimitExceeded {
                label: "包络断点",
                max: MAX_BREAKPOINTS_PER_CLIP,
            });
        }
        let clamped_time = time_sec.clamp(0.0, self.duration_sec);
        let key = time_key_ns(clamped_time);
        if self.time_index.contains_key(&key) {
            return Err(ClipGainError::DuplicateBreakpointTime(key));
        }
        self.push_undo_point();
        let id = self.next_breakpoint_id;
        self.next_breakpoint_id += 1;
        let bp = ClipGainBreakpoint {
            id,
            time_sec: clamped_time,
            gain_db,
            curve_to_next,
            tension,
        };
        self.breakpoints.insert(id, bp);
        self.time_index.insert(key, id);
        Ok(id)
    }

    pub fn move_breakpoint(
        &mut self,
        id: u64,
        new_time_sec: f64,
        new_gain_db: f64,
    ) -> Result<(), ClipGainError> {
        validate_time_in_bounds(new_time_sec, self.duration_sec)?;
        validate_gain_db(new_gain_db)?;
        let old_time = match self.breakpoints.get(&id) {
            Some(bp) => bp.time_sec,
            None => return Err(ClipGainError::BreakpointNotFound(id)),
        };
        let clamped_time = new_time_sec.clamp(0.0, self.duration_sec);
        let old_key = time_key_ns(old_time);
        let new_key = time_key_ns(clamped_time);
        if old_key != new_key && self.time_index.contains_key(&new_key) {
            return Err(ClipGainError::DuplicateBreakpointTime(new_key));
        }
        self.push_undo_point();
        self.time_index.remove(&old_key);
        self.time_index.insert(new_key, id);
        if let Some(bp) = self.breakpoints.get_mut(&id) {
            bp.time_sec = clamped_time;
            bp.gain_db = new_gain_db;
        }
        Ok(())
    }

    pub fn set_breakpoint_curve(
        &mut self,
        id: u64,
        curve_to_next: CurveShape,
        tension: f64,
    ) -> Result<(), ClipGainError> {
        validate_tension(tension)?;
        if !self.breakpoints.contains_key(&id) {
            return Err(ClipGainError::BreakpointNotFound(id));
        }
        self.push_undo_point();
        if let Some(bp) = self.breakpoints.get_mut(&id) {
            bp.curve_to_next = curve_to_next;
            bp.tension = tension;
        }
        Ok(())
    }

    pub fn remove_breakpoint(&mut self, id: u64) -> Result<ClipGainBreakpoint, ClipGainError> {
        if !self.breakpoints.contains_key(&id) {
            return Err(ClipGainError::BreakpointNotFound(id));
        }
        self.push_undo_point();
        match self.breakpoints.remove(&id) {
            Some(bp) => {
                self.time_index.remove(&time_key_ns(bp.time_sec));
                Ok(bp)
            }
            None => Err(ClipGainError::BreakpointNotFound(id)),
        }
    }

    pub fn add_handle(
        &mut self,
        label: String,
        start_sec: f64,
        end_sec: f64,
        offset_db: f64,
    ) -> Result<u64, ClipGainError> {
        validate_time_in_bounds(start_sec, self.duration_sec)?;
        validate_time_in_bounds(end_sec, self.duration_sec)?;
        validate_gain_db(offset_db)?;
        if end_sec <= start_sec + TIME_EPSILON_SEC {
            return Err(ClipGainError::InvalidHandleRange { start_sec, end_sec });
        }
        if self.handles.len() >= MAX_HANDLES_PER_CLIP {
            return Err(ClipGainError::LimitExceeded {
                label: "增益手柄",
                max: MAX_HANDLES_PER_CLIP,
            });
        }
        let s = start_sec.clamp(0.0, self.duration_sec);
        let e = end_sec.clamp(0.0, self.duration_sec);
        for existing in self.handles.values() {
            if ranges_overlap(s, e, existing.start_sec, existing.end_sec) {
                return Err(ClipGainError::OverlappingHandleRange {
                    handle_id: existing.id,
                });
            }
        }
        self.push_undo_point();
        let id = self.next_handle_id;
        self.next_handle_id += 1;
        self.handles.insert(
            id,
            ClipGainHandle {
                id,
                label,
                start_sec: s,
                end_sec: e,
                offset_db,
                enabled: true,
                locked: false,
            },
        );
        Ok(id)
    }

    pub fn nudge_handle_db(&mut self, handle_id: u64, delta_db: f64) -> Result<f64, ClipGainError> {
        if !delta_db.is_finite() {
            return Err(ClipGainError::InvalidGainDb(delta_db));
        }
        let current = match self.handles.get(&handle_id) {
            Some(h) if h.locked => return Err(ClipGainError::HandleLocked(handle_id)),
            Some(h) => h.offset_db,
            None => return Err(ClipGainError::HandleNotFound(handle_id)),
        };
        let next = (current + delta_db).clamp(MIN_GAIN_DB, MAX_GAIN_DB);
        self.push_undo_point();
        if let Some(h) = self.handles.get_mut(&handle_id) {
            h.offset_db = next;
        }
        Ok(next)
    }

    pub fn set_handle_enabled(
        &mut self,
        handle_id: u64,
        enabled: bool,
    ) -> Result<(), ClipGainError> {
        match self.handles.get(&handle_id) {
            Some(h) if h.locked => return Err(ClipGainError::HandleLocked(handle_id)),
            Some(_) => {}
            None => return Err(ClipGainError::HandleNotFound(handle_id)),
        }
        self.push_undo_point();
        if let Some(h) = self.handles.get_mut(&handle_id) {
            h.enabled = enabled;
        }
        Ok(())
    }

    pub fn set_handle_locked(&mut self, handle_id: u64, locked: bool) -> Result<(), ClipGainError> {
        if !self.handles.contains_key(&handle_id) {
            return Err(ClipGainError::HandleNotFound(handle_id));
        }
        self.push_undo_point();
        if let Some(h) = self.handles.get_mut(&handle_id) {
            h.locked = locked;
        }
        Ok(())
    }

    pub fn remove_handle(&mut self, handle_id: u64) -> Result<ClipGainHandle, ClipGainError> {
        match self.handles.get(&handle_id) {
            Some(h) if h.locked => return Err(ClipGainError::HandleLocked(handle_id)),
            Some(_) => {}
            None => return Err(ClipGainError::HandleNotFound(handle_id)),
        }
        self.push_undo_point();
        match self.handles.remove(&handle_id) {
            Some(h) => Ok(h),
            None => Err(ClipGainError::HandleNotFound(handle_id)),
        }
    }

    fn eval_envelope_db(&self, time_sec: f64) -> f64 {
        if self.time_index.is_empty() {
            return 0.0;
        }
        let target_key = time_key_ns(time_sec);
        let prev = self.time_index.range(..=target_key).next_back();
        let next = self.time_index.range(target_key..).next();
        match (prev, next) {
            (Some((_, &id_a)), Some((_, &id_b))) if id_a == id_b => {
                match self.breakpoints.get(&id_a) {
                    Some(bp) => bp.gain_db,
                    None => 0.0,
                }
            }
            (Some((_, &id_a)), Some((_, &id_b))) => {
                match (self.breakpoints.get(&id_a), self.breakpoints.get(&id_b)) {
                    (Some(a), Some(b)) => interpolate_segment(a, b, time_sec),
                    (Some(a), None) => a.gain_db,
                    (None, Some(b)) => b.gain_db,
                    (None, None) => 0.0,
                }
            }
            (None, Some((_, &id_b))) => match self.breakpoints.get(&id_b) {
                Some(b) => b.gain_db,
                None => 0.0,
            },
            (Some((_, &id_a)), None) => match self.breakpoints.get(&id_a) {
                Some(a) => a.gain_db,
                None => 0.0,
            },
            (None, None) => 0.0,
        }
    }

    fn eval_handle_offset_db(&self, time_sec: f64) -> f64 {
        for handle in self.handles.values() {
            if handle.enabled
                && time_sec >= handle.start_sec - TIME_EPSILON_SEC
                && time_sec <= handle.end_sec + TIME_EPSILON_SEC
            {
                return handle.offset_db;
            }
        }
        0.0
    }

    pub fn eval_at_time(&self, time_sec: f64) -> Result<GainEvalSample, ClipGainError> {
        validate_time_in_bounds(time_sec, self.duration_sec)?;
        let clamped_time = time_sec.clamp(0.0, self.duration_sec);
        if self.bypassed {
            return Ok(GainEvalSample {
                time_sec: clamped_time,
                base_db: self.base_gain_db,
                envelope_db: 0.0,
                handle_offset_db: 0.0,
                total_db: 0.0,
                linear_gain: 1.0,
                clamped: false,
            });
        }
        let envelope_db = self.eval_envelope_db(clamped_time);
        let handle_offset_db = self.eval_handle_offset_db(clamped_time);
        let raw_total = self.base_gain_db + envelope_db + handle_offset_db;
        let (total_db, clamped) = clamp_total_db(raw_total);
        let linear_gain = db_to_linear(total_db)?;
        Ok(GainEvalSample {
            time_sec: clamped_time,
            base_db: self.base_gain_db,
            envelope_db,
            handle_offset_db,
            total_db,
            linear_gain,
            clamped,
        })
    }

    pub fn eval_block(
        &self,
        start_sample: u64,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<BlockEvalReport, ClipGainError> {
        if input.is_empty() {
            return Err(ClipGainError::EmptySampleBlock);
        }
        if input.len() != output.len() {
            return Err(ClipGainError::BufferLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        let sr = f64::from(self.sample_rate_hz);
        let mut peak_in = 0.0_f64;
        let mut peak_out = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let mut clamped_frames = 0_usize;
        let mut max_lin = 0.0_f64;
        let mut min_lin = f64::MAX;

        for (i, &sample) in input.iter().enumerate() {
            if !sample.is_finite() {
                return Err(ClipGainError::NonFiniteSample);
            }
            let t = ((start_sample + i as u64) as f64 / sr).clamp(0.0, self.duration_sec);
            let eval = self.eval_at_time(t)?;
            let out_sample = sample * eval.linear_gain;
            output[i] = out_sample;
            peak_in = peak_in.max(sample.abs());
            peak_out = peak_out.max(out_sample.abs());
            sum_sq += out_sample * out_sample;
            if eval.clamped {
                clamped_frames += 1;
            }
            max_lin = max_lin.max(eval.linear_gain);
            min_lin = min_lin.min(eval.linear_gain);
        }

        let rms_output = (sum_sq / input.len() as f64).sqrt();
        Ok(BlockEvalReport {
            frames_processed: input.len(),
            start_sample,
            peak_input_abs: peak_in,
            peak_output_abs: peak_out,
            rms_output,
            clamped_frames,
            max_linear_gain: max_lin,
            min_linear_gain: if min_lin == f64::MAX { 0.0 } else { min_lin },
            non_destructive_verified: true,
        })
    }

    pub fn eval_block_smoothed(
        &self,
        start_sample: u64,
        input: &[f64],
        output: &mut [f64],
        smooth_samples: u64,
    ) -> Result<BlockEvalReport, ClipGainError> {
        if input.is_empty() {
            return Err(ClipGainError::EmptySampleBlock);
        }
        if input.len() != output.len() {
            return Err(ClipGainError::BufferLengthMismatch {
                input_len: input.len(),
                output_len: output.len(),
            });
        }
        if smooth_samples <= 1 {
            return self.eval_block(start_sample, input, output);
        }
        let sr = f64::from(self.sample_rate_hz);
        let alpha = 1.0 / (smooth_samples as f64);
        let mut peak_in = 0.0_f64;
        let mut peak_out = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let mut clamped_frames = 0_usize;
        let mut max_lin = 0.0_f64;
        let mut min_lin = f64::MAX;
        let mut smoothed_gain = self
            .eval_at_time((start_sample as f64 / sr).clamp(0.0, self.duration_sec))?
            .linear_gain;

        for (i, &sample) in input.iter().enumerate() {
            if !sample.is_finite() {
                return Err(ClipGainError::NonFiniteSample);
            }
            let t = ((start_sample + i as u64) as f64 / sr).clamp(0.0, self.duration_sec);
            let eval = self.eval_at_time(t)?;
            smoothed_gain += (eval.linear_gain - smoothed_gain) * alpha;
            let out_sample = sample * smoothed_gain;
            output[i] = out_sample;
            peak_in = peak_in.max(sample.abs());
            peak_out = peak_out.max(out_sample.abs());
            sum_sq += out_sample * out_sample;
            if eval.clamped {
                clamped_frames += 1;
            }
            max_lin = max_lin.max(smoothed_gain);
            min_lin = min_lin.min(smoothed_gain);
        }

        let rms_output = (sum_sq / input.len() as f64).sqrt();
        Ok(BlockEvalReport {
            frames_processed: input.len(),
            start_sample,
            peak_input_abs: peak_in,
            peak_output_abs: peak_out,
            rms_output,
            clamped_frames,
            max_linear_gain: max_lin,
            min_linear_gain: if min_lin == f64::MAX { 0.0 } else { min_lin },
            non_destructive_verified: true,
        })
    }

    pub fn split_at(
        &self,
        split_sec: f64,
        right_clip_id: String,
    ) -> Result<(Self, Self), ClipGainError> {
        validate_clip_id(&right_clip_id)?;
        if !split_sec.is_finite()
            || split_sec <= TIME_EPSILON_SEC
            || split_sec >= self.duration_sec - TIME_EPSILON_SEC
        {
            return Err(ClipGainError::TimeOutOfClipBounds {
                time_sec: split_sec,
                duration_sec: self.duration_sec,
            });
        }
        let split_env_db = self.eval_envelope_db(split_sec);
        let left_samples = (split_sec * f64::from(self.sample_rate_hz)).round() as u64;
        let right_samples = self.source_sample_count.saturating_sub(left_samples);

        let mut left = Self::new(
            self.clip_id.clone(),
            self.source_fingerprint,
            left_samples,
            self.sample_rate_hz,
            split_sec,
            self.base_gain_db,
        )?;
        left.bypassed = self.bypassed;

        let mut right = Self::new(
            right_clip_id,
            self.source_fingerprint,
            right_samples,
            self.sample_rate_hz,
            self.duration_sec - split_sec,
            self.base_gain_db,
        )?;
        right.bypassed = self.bypassed;

        for (_, &bp_id) in &self.time_index {
            if let Some(bp) = self.breakpoints.get(&bp_id) {
                if bp.time_sec < split_sec - TIME_EPSILON_SEC {
                    left.add_breakpoint(bp.time_sec, bp.gain_db, bp.curve_to_next, bp.tension)?;
                } else if bp.time_sec > split_sec + TIME_EPSILON_SEC {
                    right.add_breakpoint(
                        bp.time_sec - split_sec,
                        bp.gain_db,
                        bp.curve_to_next,
                        bp.tension,
                    )?;
                }
            }
        }
        if !left.time_index.contains_key(&time_key_ns(split_sec)) {
            left.add_breakpoint(split_sec, split_env_db, CurveShape::Linear, 0.0)?;
        }
        if !right.time_index.contains_key(&0) {
            right.add_breakpoint(0.0, split_env_db, CurveShape::Linear, 0.0)?;
        }

        for h in self.handles.values() {
            if h.end_sec <= split_sec + TIME_EPSILON_SEC {
                let hid = left.add_handle(h.label.clone(), h.start_sec, h.end_sec, h.offset_db)?;
                if !h.enabled {
                    left.set_handle_enabled(hid, false)?;
                }
                if h.locked {
                    left.set_handle_locked(hid, true)?;
                }
            } else if h.start_sec >= split_sec - TIME_EPSILON_SEC {
                let hid = right.add_handle(
                    h.label.clone(),
                    h.start_sec - split_sec,
                    h.end_sec - split_sec,
                    h.offset_db,
                )?;
                if !h.enabled {
                    right.set_handle_enabled(hid, false)?;
                }
                if h.locked {
                    right.set_handle_locked(hid, true)?;
                }
            } else {
                let lid = left.add_handle(h.label.clone(), h.start_sec, split_sec, h.offset_db)?;
                let rid =
                    right.add_handle(h.label.clone(), 0.0, h.end_sec - split_sec, h.offset_db)?;
                if !h.enabled {
                    left.set_handle_enabled(lid, false)?;
                    right.set_handle_enabled(rid, false)?;
                }
                if h.locked {
                    left.set_handle_locked(lid, true)?;
                    right.set_handle_locked(rid, true)?;
                }
            }
        }

        left.undo_stack.clear();
        left.redo_stack.clear();
        right.undo_stack.clear();
        right.redo_stack.clear();
        Ok((left, right))
    }

    pub fn snapshot(&self) -> ClipGainStateSnapshot {
        ClipGainStateSnapshot {
            clip_id: self.clip_id.clone(),
            source_fingerprint: self.source_fingerprint,
            source_sample_count: self.source_sample_count,
            sample_rate_hz: self.sample_rate_hz,
            duration_sec: self.duration_sec,
            base_gain_db: self.base_gain_db,
            bypassed: self.bypassed,
            handles: self.handles.clone(),
            breakpoints: self.breakpoints.clone(),
            revision: self.revision,
        }
    }

    fn apply_snapshot(&mut self, snap: &ClipGainStateSnapshot) -> Result<(), ClipGainError> {
        if snap.source_fingerprint != self.source_fingerprint {
            return Err(ClipGainError::SnapshotSourceMismatch {
                clip_fingerprint: self.source_fingerprint,
                snapshot_fingerprint: snap.source_fingerprint,
            });
        }
        validate_gain_db(snap.base_gain_db)?;
        let mut rebuilt_index = BTreeMap::new();
        let mut max_bp_id = 0_u64;
        for (&id, bp) in &snap.breakpoints {
            validate_time_in_bounds(bp.time_sec, self.duration_sec)?;
            validate_gain_db(bp.gain_db)?;
            validate_tension(bp.tension)?;
            let key = time_key_ns(bp.time_sec);
            if rebuilt_index.contains_key(&key) {
                return Err(ClipGainError::DuplicateBreakpointTime(key));
            }
            rebuilt_index.insert(key, id);
            max_bp_id = max_bp_id.max(id);
        }
        let mut max_h_id = 0_u64;
        for (&id, h) in &snap.handles {
            validate_time_in_bounds(h.start_sec, self.duration_sec)?;
            validate_time_in_bounds(h.end_sec, self.duration_sec)?;
            validate_gain_db(h.offset_db)?;
            max_h_id = max_h_id.max(id);
        }
        self.base_gain_db = snap.base_gain_db;
        self.bypassed = snap.bypassed;
        self.handles = snap.handles.clone();
        self.breakpoints = snap.breakpoints.clone();
        self.time_index = rebuilt_index;
        self.next_breakpoint_id = max_bp_id + 1;
        self.next_handle_id = max_h_id + 1;
        self.revision = snap.revision;
        Ok(())
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &ClipGainStateSnapshot,
    ) -> Result<(), ClipGainError> {
        if snapshot.source_fingerprint != self.source_fingerprint {
            return Err(ClipGainError::SnapshotSourceMismatch {
                clip_fingerprint: self.source_fingerprint,
                snapshot_fingerprint: snapshot.source_fingerprint,
            });
        }
        self.push_undo_point();
        let target_revision = self.revision;
        self.apply_snapshot(snapshot)?;
        self.revision = target_revision;
        Ok(())
    }

    pub fn undo(&mut self) -> Result<u64, ClipGainError> {
        let prev = match self.undo_stack.pop() {
            Some(s) => s,
            None => return Err(ClipGainError::HistoryEmpty("撤销")),
        };
        let current = self.snapshot();
        self.redo_stack.push(current);
        self.apply_snapshot(&prev)?;
        Ok(self.revision)
    }

    pub fn redo(&mut self) -> Result<u64, ClipGainError> {
        let next = match self.redo_stack.pop() {
            Some(s) => s,
            None => return Err(ClipGainError::HistoryEmpty("重做")),
        };
        let current = self.snapshot();
        self.undo_stack.push(current);
        self.apply_snapshot(&next)?;
        Ok(self.revision)
    }

    pub fn audit_integrity(&self) -> IntegrityReport {
        let mut last_time: Option<f64> = None;
        let mut ordered = true;
        for (_, &bp_id) in &self.time_index {
            if let Some(bp) = self.breakpoints.get(&bp_id) {
                if let Some(prev) = last_time
                    && bp.time_sec <= prev + TIME_EPSILON_SEC
                {
                    ordered = false;
                }
                last_time = Some(bp.time_sec);
            } else {
                ordered = false;
            }
        }
        let handles_vec: Vec<&ClipGainHandle> = self.handles.values().collect();
        let mut non_overlapping = true;
        let mut locked_count = 0_usize;
        for (i, h) in handles_vec.iter().enumerate() {
            if h.locked {
                locked_count += 1;
            }
            for other in handles_vec.iter().skip(i + 1) {
                if ranges_overlap(h.start_sec, h.end_sec, other.start_sec, other.end_sec) {
                    non_overlapping = false;
                }
            }
        }
        IntegrityReport {
            clip_id: self.clip_id.clone(),
            breakpoint_count: self.breakpoints.len(),
            handle_count: self.handles.len(),
            locked_handle_count: locked_count,
            breakpoints_strictly_ordered: ordered,
            handles_non_overlapping: non_overlapping,
            source_fingerprint: self.source_fingerprint,
            revision: self.revision,
        }
    }
}

#[derive(Debug, Default)]
pub struct ClipGainRegistry {
    clips: BTreeMap<String, AudioClipGainSpec>,
}

impl ClipGainRegistry {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
        }
    }

    pub fn register_clip(&mut self, clip: AudioClipGainSpec) -> Result<(), ClipGainError> {
        if self.clips.len() >= MAX_CLIPS_PER_REGISTRY {
            return Err(ClipGainError::LimitExceeded {
                label: "音频片段",
                max: MAX_CLIPS_PER_REGISTRY,
            });
        }
        let id = clip.clip_id().to_string();
        if self.clips.contains_key(&id) {
            return Err(ClipGainError::ClipAlreadyExists(id));
        }
        self.clips.insert(id, clip);
        Ok(())
    }

    pub fn get_clip(&self, clip_id: &str) -> Result<&AudioClipGainSpec, ClipGainError> {
        match self.clips.get(clip_id) {
            Some(c) => Ok(c),
            None => Err(ClipGainError::ClipNotFound(clip_id.to_string())),
        }
    }

    pub fn get_clip_mut(&mut self, clip_id: &str) -> Result<&mut AudioClipGainSpec, ClipGainError> {
        match self.clips.get_mut(clip_id) {
            Some(c) => Ok(c),
            None => Err(ClipGainError::ClipNotFound(clip_id.to_string())),
        }
    }

    pub fn remove_clip(&mut self, clip_id: &str) -> Result<AudioClipGainSpec, ClipGainError> {
        match self.clips.remove(clip_id) {
            Some(c) => Ok(c),
            None => Err(ClipGainError::ClipNotFound(clip_id.to_string())),
        }
    }

    pub fn split_clip(
        &mut self,
        clip_id: &str,
        split_sec: f64,
        right_clip_id: String,
    ) -> Result<(), ClipGainError> {
        if self.clips.contains_key(&right_clip_id) {
            return Err(ClipGainError::ClipAlreadyExists(right_clip_id));
        }
        if self.clips.len() >= MAX_CLIPS_PER_REGISTRY {
            return Err(ClipGainError::LimitExceeded {
                label: "音频片段",
                max: MAX_CLIPS_PER_REGISTRY,
            });
        }
        let (left, right) = {
            let clip = self.get_clip(clip_id)?;
            clip.split_at(split_sec, right_clip_id.clone())?
        };
        self.clips.insert(left.clip_id().to_string(), left);
        self.clips.insert(right_clip_id, right);
        Ok(())
    }

    pub fn summary(&self) -> RegistrySummary {
        let mut bypassed_count = 0_usize;
        let mut total_breakpoints = 0_usize;
        let mut total_handles = 0_usize;
        for clip in self.clips.values() {
            if clip.is_bypassed() {
                bypassed_count += 1;
            }
            total_breakpoints += clip.breakpoint_count();
            total_handles += clip.handle_count();
        }
        RegistrySummary {
            clip_count: self.clips.len(),
            bypassed_count,
            total_breakpoints,
            total_handles,
        }
    }
}

#[cfg(test)]
mod tests;
