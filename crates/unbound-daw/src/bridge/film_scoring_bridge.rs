use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::film_hitpoint_solver::{HitPointImportance, HitPointMarker, MeterSignature};
use unbound_daw_core::film_scoring_studio_bridge::{
    FilmScoringStudioState, frame_rate_as_f64, set_studio_frame_rate, solve_studio_tempo_candidates,
};
use unbound_daw_core::film_timecode::{
    ALL_FILM_FRAME_RATES, FilmFrameRate, SmpteTimecode, SubframeMode, total_frames_to_tc,
};
use unbound_daw_dsp::film_cue_audio_dsp::CueBlockTelemetry;

use crate::views::film_conformer_cuesheet_ui::{
    FilmConformerCuesheetState, FilmConformerPanelAction,
};
use crate::views::film_timeline_ruler_ui::{
    FilmHitPointVm, FilmTimelineRulerAction, FilmTimelineRulerState, PunchFlashState,
};

pub const FILM_SCORING_PPQ_PER_BEAT: u16 = 960;
pub const FILM_SCORING_MIN_BPM: f64 = 20.0;
pub const FILM_SCORING_MAX_BPM: f64 = 300.0;
pub const FILM_SCORING_DEFAULT_TOLERANCE_MS: f64 = 15.0;

pub const ALL_TIMECODE_STANDARDS: [FilmTimecodeStandard; 6] = [
    FilmTimecodeStandard::Fps23_976,
    FilmTimecodeStandard::Fps24,
    FilmTimecodeStandard::Fps25,
    FilmTimecodeStandard::Fps29_97Drop,
    FilmTimecodeStandard::Fps29_97NonDrop,
    FilmTimecodeStandard::Fps30,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FilmTimecodeStandard {
    Fps23_976,
    Fps24,
    Fps25,
    Fps29_97Drop,
    Fps29_97NonDrop,
    Fps30,
}

impl FilmTimecodeStandard {
    #[must_use]
    pub const fn all() -> [Self; 6] {
        ALL_TIMECODE_STANDARDS
    }

    #[must_use]
    pub const fn to_film_frame_rate(self) -> FilmFrameRate {
        match self {
            Self::Fps23_976 => FilmFrameRate::Fps23_976,
            Self::Fps24 => FilmFrameRate::Fps24,
            Self::Fps25 => FilmFrameRate::Fps25,
            Self::Fps29_97Drop => FilmFrameRate::Fps29_97Drop,
            Self::Fps29_97NonDrop => FilmFrameRate::Fps29_97NonDrop,
            Self::Fps30 => FilmFrameRate::Fps30,
        }
    }

    #[must_use]
    pub const fn from_film_frame_rate(rate: FilmFrameRate) -> Option<Self> {
        match rate {
            FilmFrameRate::Fps23_976 => Some(Self::Fps23_976),
            FilmFrameRate::Fps24 => Some(Self::Fps24),
            FilmFrameRate::Fps25 => Some(Self::Fps25),
            FilmFrameRate::Fps29_97Drop => Some(Self::Fps29_97Drop),
            FilmFrameRate::Fps29_97NonDrop => Some(Self::Fps29_97NonDrop),
            FilmFrameRate::Fps30 => Some(Self::Fps30),
            FilmFrameRate::Fps50 | FilmFrameRate::Fps59_94 | FilmFrameRate::Fps60 => None,
        }
    }

    #[must_use]
    pub fn fps_f64(self) -> f64 {
        frame_rate_as_f64(self.to_film_frame_rate())
    }

    #[must_use]
    pub const fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97Drop)
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Fps23_976 => "23.976 帧/秒（电影下拉）",
            Self::Fps24 => "24 帧/秒（标准电影）",
            Self::Fps25 => "25 帧/秒（PAL 广播）",
            Self::Fps29_97Drop => "29.97 帧/秒（NTSC 丢帧）",
            Self::Fps29_97NonDrop => "29.97 帧/秒（NTSC 非丢帧）",
            Self::Fps30 => "30 帧/秒（标准数字）",
        }
    }

    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Fps23_976 => "23.976",
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps29_97Drop => "29.97 DF",
            Self::Fps29_97NonDrop => "29.97 NDF",
            Self::Fps30 => "30",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilmBarBeatPosition {
    pub bar: u32,
    pub beat: u8,
    pub sub_beat_tick: u16,
}

impl FilmBarBeatPosition {
    #[must_use]
    pub fn display_zh(self) -> String {
        if self.sub_beat_tick == 0 {
            format!("第 {} 小节第 {} 拍", self.bar, self.beat)
        } else {
            format!(
                "第 {} 小节第 {} 拍+{} 刻",
                self.bar, self.beat, self.sub_beat_tick
            )
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilmHitpointLockMode {
    FreeTime,
    SnapToBeat,
    SnapToBar,
}

impl FilmHitpointLockMode {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::FreeTime => "自由时间",
            Self::SnapToBeat => "锁定节拍",
            Self::SnapToBar => "锁定小节",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilmHitpointEntry {
    pub id: String,
    pub title: String,
    pub time_seconds: f64,
    pub frame_index: u64,
    pub timecode_label: String,
    pub importance: HitPointImportance,
    pub force_downbeat: bool,
    pub locked: bool,
    pub lock_mode: FilmHitpointLockMode,
    pub locked_position: Option<FilmBarBeatPosition>,
    pub beat_error_ms: f64,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMicroAdjustmentSuggestion {
    pub hitpoint_id: String,
    pub hitpoint_title: String,
    pub target_bar: u32,
    pub target_beat: u8,
    pub current_bpm: f64,
    pub suggested_bpm: f64,
    pub delta_bpm: f64,
    pub error_before_ms: f64,
    pub error_after_ms: f64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitpointAlignmentRow {
    pub id: String,
    pub title: String,
    pub timecode_label: String,
    pub position_label: String,
    pub lock_mode_label: String,
    pub error_ms: f64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilmAlignmentReportSnapshot {
    pub frame_rate_label: String,
    pub is_drop_frame: bool,
    pub active_bpm: f64,
    pub meter_label: String,
    pub tolerance_ms: f64,
    pub total_hitpoints: usize,
    pub locked_hitpoints: usize,
    pub aligned_within_tolerance: usize,
    pub max_abs_error_ms: f64,
    pub avg_abs_error_ms: f64,
    pub rows: Vec<HitpointAlignmentRow>,
    pub suggestions: Vec<TempoMicroAdjustmentSuggestion>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilmScoringBridgeError {
    EmptyHitpointId,
    DuplicateHitpointId(String),
    HitpointNotFound(String),
    InvalidTimeSeconds(String),
    InvalidBpm(String),
    InvalidTolerance(String),
    InvalidBarBeat(String),
    SuggestionIndexOutOfRange { index: usize, total: usize },
    TimecodeOutOfRange(String),
}

impl fmt::Display for FilmScoringBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyHitpointId => write!(f, "切点标识不能为空"),
            Self::DuplicateHitpointId(id) => write!(f, "切点标识已存在：{id}"),
            Self::HitpointNotFound(id) => write!(f, "未找到指定切点：{id}"),
            Self::InvalidTimeSeconds(detail) => write!(f, "无效的切点时间：{detail}"),
            Self::InvalidBpm(detail) => write!(f, "无效的速度值：{detail}"),
            Self::InvalidTolerance(detail) => write!(f, "无效的对齐容差：{detail}"),
            Self::InvalidBarBeat(detail) => write!(f, "无效的小节节拍位置：{detail}"),
            Self::SuggestionIndexOutOfRange { index, total } => {
                write!(f, "速度微调建议索引越界：第 {index} 项，共 {total} 项")
            }
            Self::TimecodeOutOfRange(detail) => write!(f, "时间码换算超出合法范围：{detail}"),
        }
    }
}

impl std::error::Error for FilmScoringBridgeError {}

#[derive(Debug, Clone)]
pub struct FilmScoringBridge {
    frame_rate: FilmTimecodeStandard,
    subframe_mode: SubframeMode,
    active_bpm: f64,
    meter: MeterSignature,
    tolerance_ms: f64,
    hitpoints: Vec<FilmHitpointEntry>,
    lock_free: std::sync::Arc<FilmScoringLockFreeBridge>,
}

impl Default for FilmScoringBridge {
    fn default() -> Self {
        Self::new(FilmTimecodeStandard::Fps24, 120.0)
    }
}

impl FilmScoringBridge {
    #[must_use]
    pub fn new(frame_rate: FilmTimecodeStandard, initial_bpm: f64) -> Self {
        let clamped_bpm = if initial_bpm.is_finite() {
            initial_bpm.clamp(FILM_SCORING_MIN_BPM, FILM_SCORING_MAX_BPM)
        } else {
            120.0
        };
        let meter = MeterSignature {
            numerator: 4,
            denominator: 4,
        };
        let lock_free = std::sync::Arc::new(FilmScoringLockFreeBridge::new());
        lock_free.frame_rate_index.store(
            frame_rate_to_index(frame_rate.to_film_frame_rate()),
            Ordering::Relaxed,
        );
        lock_free
            .active_bpm_bits
            .store((clamped_bpm as f32).to_bits(), Ordering::Relaxed);
        Self {
            frame_rate,
            subframe_mode: SubframeMode::Bit80,
            active_bpm: clamped_bpm,
            meter,
            tolerance_ms: FILM_SCORING_DEFAULT_TOLERANCE_MS,
            hitpoints: Vec::new(),
            lock_free,
        }
    }

    #[must_use]
    pub fn frame_rate(&self) -> FilmTimecodeStandard {
        self.frame_rate
    }

    pub fn set_frame_rate(&mut self, rate: FilmTimecodeStandard) {
        self.frame_rate = rate;
        let film_rate = rate.to_film_frame_rate();
        self.lock_free
            .frame_rate_index
            .store(frame_rate_to_index(film_rate), Ordering::Relaxed);
        self.lock_free.generation.fetch_add(1, Ordering::Release);
        self.recompute_all_hitpoints();
    }

    #[must_use]
    pub fn subframe_mode(&self) -> SubframeMode {
        self.subframe_mode
    }

    pub fn set_subframe_mode(&mut self, mode: SubframeMode) {
        self.subframe_mode = mode;
        let sf_idx = match mode {
            SubframeMode::Bit80 => 0,
            SubframeMode::Hundred => 1,
        };
        self.lock_free
            .subframe_mode_index
            .store(sf_idx, Ordering::Relaxed);
        self.lock_free.generation.fetch_add(1, Ordering::Release);
        self.recompute_all_hitpoints();
    }

    #[must_use]
    pub fn active_bpm(&self) -> f64 {
        self.active_bpm
    }

    pub fn set_active_bpm(&mut self, bpm: f64) -> Result<(), FilmScoringBridgeError> {
        if !bpm.is_finite() || !(FILM_SCORING_MIN_BPM..=FILM_SCORING_MAX_BPM).contains(&bpm) {
            return Err(FilmScoringBridgeError::InvalidBpm(format!(
                "需位于 {FILM_SCORING_MIN_BPM:.1} 至 {FILM_SCORING_MAX_BPM:.1} BPM 之间"
            )));
        }
        self.active_bpm = bpm;
        self.lock_free
            .active_bpm_bits
            .store((bpm as f32).to_bits(), Ordering::Relaxed);
        self.lock_free.generation.fetch_add(1, Ordering::Release);
        self.recompute_all_hitpoints();
        Ok(())
    }

    #[must_use]
    pub fn meter(&self) -> MeterSignature {
        self.meter
    }

    pub fn set_meter(
        &mut self,
        numerator: u8,
        denominator: u8,
    ) -> Result<(), FilmScoringBridgeError> {
        let meter = MeterSignature::new(numerator, denominator).map_err(|_| {
            FilmScoringBridgeError::InvalidBarBeat(format!("{numerator}/{denominator}"))
        })?;
        self.meter = meter;
        self.recompute_all_hitpoints();
        Ok(())
    }

    #[must_use]
    pub fn tolerance_ms(&self) -> f64 {
        self.tolerance_ms
    }

    pub fn set_tolerance_ms(&mut self, tolerance_ms: f64) -> Result<(), FilmScoringBridgeError> {
        if !tolerance_ms.is_finite() || tolerance_ms <= 0.0 || tolerance_ms > 500.0 {
            return Err(FilmScoringBridgeError::InvalidTolerance(
                "需位于 0 至 500 毫秒之间".to_string(),
            ));
        }
        self.tolerance_ms = tolerance_ms;
        Ok(())
    }

    #[must_use]
    pub fn lock_free_channel(&self) -> &FilmScoringLockFreeBridge {
        &self.lock_free
    }

    pub fn frame_to_timecode(
        &self,
        frame_index: u64,
    ) -> Result<SmpteTimecode, FilmScoringBridgeError> {
        total_frames_to_tc(
            frame_index,
            self.frame_rate.to_film_frame_rate(),
            self.subframe_mode,
        )
        .map_err(|err| FilmScoringBridgeError::TimecodeOutOfRange(err.to_string()))
    }

    pub fn seconds_to_timecode(
        &self,
        seconds: f64,
    ) -> Result<SmpteTimecode, FilmScoringBridgeError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(FilmScoringBridgeError::InvalidTimeSeconds(
                "时间必须为非负有限数值".to_string(),
            ));
        }
        let fps = self.frame_rate.fps_f64();
        let frame_index = (seconds * fps).round().max(0.0) as u64;
        self.frame_to_timecode(frame_index)
    }

    pub fn add_hitpoint(
        &mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        time_seconds: f64,
        importance: HitPointImportance,
        force_downbeat: bool,
        notes: impl Into<String>,
    ) -> Result<(), FilmScoringBridgeError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(FilmScoringBridgeError::EmptyHitpointId);
        }
        if self.hitpoints.iter().any(|item| item.id == id) {
            return Err(FilmScoringBridgeError::DuplicateHitpointId(id));
        }
        if !time_seconds.is_finite() || time_seconds < 0.0 {
            return Err(FilmScoringBridgeError::InvalidTimeSeconds(
                "时间必须为非负有限数值".to_string(),
            ));
        }
        let fps = self.frame_rate.fps_f64();
        let frame_index = (time_seconds * fps).round().max(0.0) as u64;
        let tc = self.frame_to_timecode(frame_index)?;
        let timecode_label = format_timecode_zh(&tc);
        let lock_mode = if force_downbeat {
            FilmHitpointLockMode::SnapToBar
        } else {
            FilmHitpointLockMode::SnapToBeat
        };
        let (locked_position, beat_error_ms) =
            compute_bar_beat_and_error(time_seconds, self.active_bpm, self.meter, lock_mode);
        self.hitpoints.push(FilmHitpointEntry {
            id,
            title: title.into(),
            time_seconds,
            frame_index,
            timecode_label,
            importance,
            force_downbeat,
            locked: true,
            lock_mode,
            locked_position: Some(locked_position),
            beat_error_ms,
            notes: notes.into(),
        });
        self.sort_hitpoints();
        Ok(())
    }

    pub fn remove_hitpoint(
        &mut self,
        id: &str,
    ) -> Result<FilmHitpointEntry, FilmScoringBridgeError> {
        let Some(pos) = self.hitpoints.iter().position(|item| item.id == id) else {
            return Err(FilmScoringBridgeError::HitpointNotFound(id.to_string()));
        };
        Ok(self.hitpoints.remove(pos))
    }

    pub fn toggle_hitpoint_lock(&mut self, id: &str) -> Result<bool, FilmScoringBridgeError> {
        let Some(entry) = self.hitpoints.iter_mut().find(|item| item.id == id) else {
            return Err(FilmScoringBridgeError::HitpointNotFound(id.to_string()));
        };
        entry.locked = !entry.locked;
        Ok(entry.locked)
    }

    pub fn set_hitpoint_lock_mode(
        &mut self,
        id: &str,
        lock_mode: FilmHitpointLockMode,
    ) -> Result<(), FilmScoringBridgeError> {
        let bpm = self.active_bpm;
        let meter = self.meter;
        let Some(entry) = self.hitpoints.iter_mut().find(|item| item.id == id) else {
            return Err(FilmScoringBridgeError::HitpointNotFound(id.to_string()));
        };
        entry.lock_mode = lock_mode;
        entry.locked = !matches!(lock_mode, FilmHitpointLockMode::FreeTime);
        let (position, err_ms) =
            compute_bar_beat_and_error(entry.time_seconds, bpm, meter, lock_mode);
        entry.locked_position = if entry.locked { Some(position) } else { None };
        entry.beat_error_ms = err_ms;
        Ok(())
    }

    pub fn lock_hitpoint_to_bar_beat(
        &mut self,
        id: &str,
        bar: u32,
        beat: u8,
    ) -> Result<f64, FilmScoringBridgeError> {
        if bar == 0 {
            return Err(FilmScoringBridgeError::InvalidBarBeat(
                "小节号必须从 1 开始".to_string(),
            ));
        }
        if beat == 0 || beat > self.meter.numerator {
            return Err(FilmScoringBridgeError::InvalidBarBeat(format!(
                "节拍号必须位于 1 至 {} 之间",
                self.meter.numerator
            )));
        }
        let bpm = self.active_bpm;
        let meter = self.meter;
        let Some(entry) = self.hitpoints.iter_mut().find(|item| item.id == id) else {
            return Err(FilmScoringBridgeError::HitpointNotFound(id.to_string()));
        };
        let target_seconds = bar_beat_to_seconds(bar, beat, bpm, meter);
        let err_ms = (entry.time_seconds - target_seconds) * 1000.0;
        entry.locked = true;
        entry.lock_mode = if beat == 1 {
            FilmHitpointLockMode::SnapToBar
        } else {
            FilmHitpointLockMode::SnapToBeat
        };
        entry.force_downbeat = beat == 1;
        entry.locked_position = Some(FilmBarBeatPosition {
            bar,
            beat,
            sub_beat_tick: 0,
        });
        entry.beat_error_ms = err_ms;
        Ok(err_ms)
    }

    #[must_use]
    pub fn hitpoints(&self) -> &[FilmHitpointEntry] {
        &self.hitpoints
    }

    #[must_use]
    pub fn locked_hitpoint_count(&self) -> usize {
        self.hitpoints.iter().filter(|item| item.locked).count()
    }

    #[must_use]
    pub fn suggest_tempo_micro_adjustments(&self) -> Vec<TempoMicroAdjustmentSuggestion> {
        let mut suggestions = Vec::new();
        for entry in &self.hitpoints {
            if !entry.locked || entry.time_seconds <= 0.05 {
                continue;
            }
            let Some(pos) = entry.locked_position else {
                continue;
            };
            if entry.beat_error_ms.abs() <= self.tolerance_ms {
                continue;
            }
            let target_beats = bar_beat_to_quarter_beats(pos.bar, pos.beat, self.meter);
            if target_beats <= 0.0 {
                continue;
            }
            let ideal_bpm = (target_beats * 60.0) / entry.time_seconds;
            if !ideal_bpm.is_finite()
                || !(FILM_SCORING_MIN_BPM..=FILM_SCORING_MAX_BPM).contains(&ideal_bpm)
            {
                continue;
            }
            let delta_bpm = ideal_bpm - self.active_bpm;
            let ideal_time = bar_beat_to_seconds(pos.bar, pos.beat, ideal_bpm, self.meter);
            let error_after_ms = (entry.time_seconds - ideal_time) * 1000.0;
            let direction = if delta_bpm >= 0.0 { "提速" } else { "放缓" };
            let reason_zh = format!(
                "将速度{direction} {:+.2} BPM 至 {:.2} BPM，使「{}」精确对齐第 {} 小节第 {} 拍",
                delta_bpm, ideal_bpm, entry.title, pos.bar, pos.beat
            );
            suggestions.push(TempoMicroAdjustmentSuggestion {
                hitpoint_id: entry.id.clone(),
                hitpoint_title: entry.title.clone(),
                target_bar: pos.bar,
                target_beat: pos.beat,
                current_bpm: self.active_bpm,
                suggested_bpm: ideal_bpm,
                delta_bpm,
                error_before_ms: entry.beat_error_ms,
                error_after_ms,
                reason_zh,
            });
        }
        suggestions.sort_by(|a, b| {
            b.error_before_ms
                .abs()
                .total_cmp(&a.error_before_ms.abs())
                .then_with(|| a.hitpoint_id.cmp(&b.hitpoint_id))
        });
        suggestions
    }

    pub fn apply_tempo_suggestion(&mut self, index: usize) -> Result<f64, FilmScoringBridgeError> {
        let suggestions = self.suggest_tempo_micro_adjustments();
        let Some(chosen) = suggestions.get(index) else {
            return Err(FilmScoringBridgeError::SuggestionIndexOutOfRange {
                index,
                total: suggestions.len(),
            });
        };
        let next_bpm = chosen.suggested_bpm;
        self.set_active_bpm(next_bpm)?;
        Ok(next_bpm)
    }

    #[must_use]
    pub fn export_alignment_report_snapshot(&self) -> FilmAlignmentReportSnapshot {
        let total_hitpoints = self.hitpoints.len();
        let locked_hitpoints = self.locked_hitpoint_count();
        let mut aligned_within_tolerance = 0usize;
        let mut max_abs_error_ms = 0.0_f64;
        let mut sum_abs_error_ms = 0.0_f64;
        let mut rows = Vec::with_capacity(total_hitpoints);

        for entry in &self.hitpoints {
            let abs_err = entry.beat_error_ms.abs();
            let within = abs_err <= self.tolerance_ms;
            if within {
                aligned_within_tolerance += 1;
            }
            if abs_err > max_abs_error_ms {
                max_abs_error_ms = abs_err;
            }
            sum_abs_error_ms += abs_err;
            let position_label = entry
                .locked_position
                .map_or_else(|| "未锁定".to_string(), FilmBarBeatPosition::display_zh);
            rows.push(HitpointAlignmentRow {
                id: entry.id.clone(),
                title: entry.title.clone(),
                timecode_label: entry.timecode_label.clone(),
                position_label,
                lock_mode_label: entry.lock_mode.label_zh().to_string(),
                error_ms: entry.beat_error_ms,
                within_tolerance: within,
            });
        }

        let avg_abs_error_ms = if total_hitpoints > 0 {
            sum_abs_error_ms / total_hitpoints as f64
        } else {
            0.0
        };
        let suggestions = self.suggest_tempo_micro_adjustments();
        let summary_zh = format!(
            "制式：{} | 速度：{:.2} BPM | 拍号：{} | 切点：{}/{} 容差内（{} 已锁定）| 最大偏差：{:.2} ms | 平均偏差：{:.2} ms | 微调建议：{} 条",
            self.frame_rate.label_zh(),
            self.active_bpm,
            self.meter.display_label(),
            aligned_within_tolerance,
            total_hitpoints,
            locked_hitpoints,
            max_abs_error_ms,
            avg_abs_error_ms,
            suggestions.len()
        );

        FilmAlignmentReportSnapshot {
            frame_rate_label: self.frame_rate.label_zh().to_string(),
            is_drop_frame: self.frame_rate.is_drop_frame(),
            active_bpm: self.active_bpm,
            meter_label: self.meter.display_label(),
            tolerance_ms: self.tolerance_ms,
            total_hitpoints,
            locked_hitpoints,
            aligned_within_tolerance,
            max_abs_error_ms,
            avg_abs_error_ms,
            rows,
            suggestions,
            summary_zh,
        }
    }

    #[must_use]
    pub fn export_alignment_report_markdown(&self) -> String {
        let report = self.export_alignment_report_snapshot();
        let mut out = String::new();
        out.push_str("# 影视配乐时间码与切点对齐报告\n\n");
        out.push_str(&format!("- {}\n\n", report.summary_zh));
        out.push_str(
            "| 切点标识 | 标题 | 时间码 | 小节节拍位置 | 锁定模式 | 偏差（ms） | 状态 |\n",
        );
        out.push_str("| :--- | :--- | :--- | :--- | :--- | ---: | :--- |\n");
        for row in &report.rows {
            let status = if row.within_tolerance {
                "符合容差"
            } else {
                "需微调"
            };
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {:+.2} | {} |\n",
                row.id,
                row.title,
                row.timecode_label,
                row.position_label,
                row.lock_mode_label,
                row.error_ms,
                status
            ));
        }
        if !report.suggestions.is_empty() {
            out.push_str("\n## 速度映射微调建议\n\n");
            for suggestion in &report.suggestions {
                out.push_str(&format!("- {}\n", suggestion.reason_zh));
            }
        }
        out
    }

    #[must_use]
    pub fn export_alignment_report_csv(&self) -> String {
        let report = self.export_alignment_report_snapshot();
        let mut out = String::new();
        out.push_str("切点标识,标题,时间码,小节节拍位置,锁定模式,偏差毫秒,符合容差\n");
        for row in &report.rows {
            let status = if row.within_tolerance { "是" } else { "否" };
            out.push_str(&format!(
                "{},{},{},{},{},{:.2},{}\n",
                escape_csv_field(&row.id),
                escape_csv_field(&row.title),
                escape_csv_field(&row.timecode_label),
                escape_csv_field(&row.position_label),
                escape_csv_field(&row.lock_mode_label),
                row.error_ms,
                escape_csv_field(status)
            ));
        }
        out
    }

    fn sort_hitpoints(&mut self) {
        self.hitpoints.sort_by(|a, b| {
            a.time_seconds
                .total_cmp(&b.time_seconds)
                .then_with(|| a.frame_index.cmp(&b.frame_index))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    fn recompute_all_hitpoints(&mut self) {
        let fps = self.frame_rate.fps_f64();
        let film_rate = self.frame_rate.to_film_frame_rate();
        let sf_mode = self.subframe_mode;
        let bpm = self.active_bpm;
        let meter = self.meter;
        for entry in &mut self.hitpoints {
            let frame_index = (entry.time_seconds * fps).round().max(0.0) as u64;
            entry.frame_index = frame_index;
            if let Ok(tc) = total_frames_to_tc(frame_index, film_rate, sf_mode) {
                entry.timecode_label = format_timecode_zh(&tc);
            }
            if let Some(pos) = entry.locked_position
                && entry.locked
            {
                let target_seconds = bar_beat_to_seconds(pos.bar, pos.beat, bpm, meter);
                entry.beat_error_ms = (entry.time_seconds - target_seconds) * 1000.0;
            } else {
                let (_, err_ms) =
                    compute_bar_beat_and_error(entry.time_seconds, bpm, meter, entry.lock_mode);
                entry.beat_error_ms = err_ms;
            }
        }
    }
}

#[must_use]
pub fn format_timecode_zh(tc: &SmpteTimecode) -> String {
    let sep = tc.rate.frame_separator();
    format!(
        "{:02}:{:02}:{:02}{}{:02}",
        tc.hours, tc.minutes, tc.seconds, sep, tc.frames
    )
}

fn bar_beat_to_quarter_beats(bar: u32, beat: u8, meter: MeterSignature) -> f64 {
    let bar_index = f64::from(bar.saturating_sub(1));
    let beat_index = f64::from(beat.saturating_sub(1));
    bar_index * meter.bar_quarters() + beat_index * meter.beat_unit_quarters()
}

fn bar_beat_to_seconds(bar: u32, beat: u8, bpm: f64, meter: MeterSignature) -> f64 {
    let quarters = bar_beat_to_quarter_beats(bar, beat, meter);
    (quarters * 60.0) / bpm
}

fn compute_bar_beat_and_error(
    time_seconds: f64,
    bpm: f64,
    meter: MeterSignature,
    lock_mode: FilmHitpointLockMode,
) -> (FilmBarBeatPosition, f64) {
    let quarters_total = (time_seconds * bpm) / 60.0;
    let bar_quarters = meter.bar_quarters();
    let beat_quarters = meter.beat_unit_quarters();

    match lock_mode {
        FilmHitpointLockMode::SnapToBar => {
            let bar_idx = (quarters_total / bar_quarters).round().max(0.0) as u32;
            let bar = bar_idx.saturating_add(1);
            let snapped_seconds = bar_beat_to_seconds(bar, 1, bpm, meter);
            let err_ms = (time_seconds - snapped_seconds) * 1000.0;
            (
                FilmBarBeatPosition {
                    bar,
                    beat: 1,
                    sub_beat_tick: 0,
                },
                err_ms,
            )
        }
        FilmHitpointLockMode::SnapToBeat => {
            let beat_step = (quarters_total / beat_quarters).round().max(0.0) as u64;
            let beats_per_bar = u64::from(meter.numerator.max(1));
            let bar = (beat_step / beats_per_bar) as u32 + 1;
            let beat = (beat_step % beats_per_bar) as u8 + 1;
            let snapped_seconds = bar_beat_to_seconds(bar, beat, bpm, meter);
            let err_ms = (time_seconds - snapped_seconds) * 1000.0;
            (
                FilmBarBeatPosition {
                    bar,
                    beat,
                    sub_beat_tick: 0,
                },
                err_ms,
            )
        }
        FilmHitpointLockMode::FreeTime => {
            let beat_float = (quarters_total / beat_quarters).max(0.0);
            let beat_floor = beat_float.floor() as u64;
            let frac = beat_float - beat_floor as f64;
            let beats_per_bar = u64::from(meter.numerator.max(1));
            let bar = (beat_floor / beats_per_bar) as u32 + 1;
            let beat = (beat_floor % beats_per_bar) as u8 + 1;
            let sub_beat_tick = (frac * f64::from(FILM_SCORING_PPQ_PER_BEAT)).round() as u16;
            (
                FilmBarBeatPosition {
                    bar,
                    beat,
                    sub_beat_tick: sub_beat_tick.min(FILM_SCORING_PPQ_PER_BEAT.saturating_sub(1)),
                },
                0.0,
            )
        }
    }
}

fn escape_csv_field(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        let escaped = value.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        value.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilmScoringTelemetrySnapshot {
    pub playhead_sample: u64,
    pub last_ltc_frame: u64,
    pub peak_l: f32,
    pub peak_r: f32,
    pub active_two_pops: u32,
    pub active_streamers: u32,
    pub active_clicks: u32,
    pub ltc_locked: bool,
    pub generation: u64,
}

impl Default for FilmScoringTelemetrySnapshot {
    fn default() -> Self {
        Self {
            playhead_sample: 0,
            last_ltc_frame: 0,
            peak_l: 0.0,
            peak_r: 0.0,
            active_two_pops: 0,
            active_streamers: 0,
            active_clicks: 0,
            ltc_locked: false,
            generation: 0,
        }
    }
}

#[derive(Debug)]
pub struct FilmScoringLockFreeBridge {
    playhead_sample: AtomicU64,
    frame_rate_index: AtomicU8,
    subframe_mode_index: AtomicU8,
    frame_offset: AtomicI64,
    ltc_enabled: AtomicBool,
    ltc_locked: AtomicBool,
    streamer_enabled: AtomicBool,
    punch_enabled: AtomicBool,
    click_enabled: AtomicBool,
    active_bpm_bits: AtomicU32,
    ltc_gain_bits: AtomicU32,
    cue_gain_bits: AtomicU32,
    last_ltc_frame: AtomicU64,
    peak_l_bits: AtomicU32,
    peak_r_bits: AtomicU32,
    active_two_pops: AtomicU32,
    active_streamers: AtomicU32,
    active_clicks: AtomicU32,
    generation: AtomicU64,
}

impl Default for FilmScoringLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl FilmScoringLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            playhead_sample: AtomicU64::new(0),
            frame_rate_index: AtomicU8::new(1),
            subframe_mode_index: AtomicU8::new(0),
            frame_offset: AtomicI64::new(0),
            ltc_enabled: AtomicBool::new(true),
            ltc_locked: AtomicBool::new(true),
            streamer_enabled: AtomicBool::new(true),
            punch_enabled: AtomicBool::new(true),
            click_enabled: AtomicBool::new(true),
            active_bpm_bits: AtomicU32::new(120.0_f32.to_bits()),
            ltc_gain_bits: AtomicU32::new(0.35_f32.to_bits()),
            cue_gain_bits: AtomicU32::new(0.55_f32.to_bits()),
            last_ltc_frame: AtomicU64::new(0),
            peak_l_bits: AtomicU32::new(0.0_f32.to_bits()),
            peak_r_bits: AtomicU32::new(0.0_f32.to_bits()),
            active_two_pops: AtomicU32::new(0),
            active_streamers: AtomicU32::new(0),
            active_clicks: AtomicU32::new(0),
            generation: AtomicU64::new(0),
        }
    }

    pub fn push_studio_state(&self, state: &FilmScoringStudioState) {
        let rate_idx = frame_rate_to_index(state.settings.frame_rate);
        let sf_idx = match state.settings.subframe_mode {
            SubframeMode::Bit80 => 0,
            SubframeMode::Hundred => 1,
        };
        self.frame_rate_index.store(rate_idx, Ordering::Relaxed);
        self.subframe_mode_index.store(sf_idx, Ordering::Relaxed);
        self.frame_offset
            .store(state.settings.frame_offset, Ordering::Relaxed);
        self.ltc_enabled.store(state.ltc_enabled, Ordering::Relaxed);
        self.streamer_enabled
            .store(state.streamer_enabled, Ordering::Relaxed);
        self.punch_enabled
            .store(state.punch_enabled, Ordering::Relaxed);
        self.click_enabled
            .store(state.click_enabled, Ordering::Relaxed);
        let bpm = if state.active_bpm.is_finite() {
            (state.active_bpm as f32).clamp(20.0, 300.0)
        } else {
            120.0
        };
        let ltc_gain = if state.ltc_gain.is_finite() {
            state.ltc_gain.clamp(0.0, 1.0)
        } else {
            0.35
        };
        let cue_gain = if state.cue_gain.is_finite() {
            state.cue_gain.clamp(0.0, 1.0)
        } else {
            0.55
        };
        self.active_bpm_bits.store(bpm.to_bits(), Ordering::Relaxed);
        self.ltc_gain_bits
            .store(ltc_gain.to_bits(), Ordering::Relaxed);
        self.cue_gain_bits
            .store(cue_gain.to_bits(), Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::Release);
    }

    pub fn publish_rt_telemetry(&self, playhead_sample: u64, telemetry: &CueBlockTelemetry) {
        self.playhead_sample
            .store(playhead_sample, Ordering::Relaxed);
        self.last_ltc_frame
            .store(telemetry.last_ltc_frame, Ordering::Relaxed);
        let peak_l = if telemetry.peak_l.is_finite() {
            telemetry.peak_l.clamp(0.0, 2.0)
        } else {
            0.0
        };
        let peak_r = if telemetry.peak_r.is_finite() {
            telemetry.peak_r.clamp(0.0, 2.0)
        } else {
            0.0
        };
        self.peak_l_bits.store(peak_l.to_bits(), Ordering::Relaxed);
        self.peak_r_bits.store(peak_r.to_bits(), Ordering::Relaxed);
        self.active_two_pops
            .store(telemetry.active_two_pops as u32, Ordering::Relaxed);
        self.active_streamers
            .store(telemetry.active_streamers as u32, Ordering::Relaxed);
        self.active_clicks
            .store(telemetry.active_clicks as u32, Ordering::Relaxed);
        self.ltc_locked
            .store(self.ltc_enabled.load(Ordering::Relaxed), Ordering::Relaxed);
        self.generation.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn read_telemetry_snapshot(&self) -> FilmScoringTelemetrySnapshot {
        let generation = self.generation.load(Ordering::Acquire);
        FilmScoringTelemetrySnapshot {
            playhead_sample: self.playhead_sample.load(Ordering::Relaxed),
            last_ltc_frame: self.last_ltc_frame.load(Ordering::Relaxed),
            peak_l: f32::from_bits(self.peak_l_bits.load(Ordering::Relaxed)),
            peak_r: f32::from_bits(self.peak_r_bits.load(Ordering::Relaxed)),
            active_two_pops: self.active_two_pops.load(Ordering::Relaxed),
            active_streamers: self.active_streamers.load(Ordering::Relaxed),
            active_clicks: self.active_clicks.load(Ordering::Relaxed),
            ltc_locked: self.ltc_locked.load(Ordering::Relaxed),
            generation,
        }
    }

    #[must_use]
    pub fn current_frame_rate(&self) -> FilmFrameRate {
        let idx = usize::from(self.frame_rate_index.load(Ordering::Acquire));
        ALL_FILM_FRAME_RATES
            .get(idx)
            .copied()
            .unwrap_or(FilmFrameRate::Fps24)
    }

    #[must_use]
    pub fn current_active_bpm(&self) -> f32 {
        f32::from_bits(self.active_bpm_bits.load(Ordering::Acquire))
    }

    #[must_use]
    pub fn current_frame_offset(&self) -> i64 {
        self.frame_offset.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn current_generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }
}

fn frame_rate_to_index(rate: FilmFrameRate) -> u8 {
    for (idx, candidate) in ALL_FILM_FRAME_RATES.iter().enumerate() {
        if *candidate == rate {
            return idx as u8;
        }
    }
    1
}

pub fn sync_film_views_from_studio_state(
    studio: &FilmScoringStudioState,
    ruler: &mut FilmTimelineRulerState,
    conformer: &mut FilmConformerCuesheetState,
) {
    ruler.frame_rate = studio.settings.frame_rate;
    ruler.subframe_mode = studio.settings.subframe_mode;
    ruler.frame_offset = studio.settings.frame_offset;
    ruler.ltc_locked = studio.ltc_enabled;
    ruler.streamer_enabled = studio.streamer_enabled;
    ruler.punch_enabled = studio.punch_enabled;
    ruler.streamer_duration_seconds = (studio.streamer_duration_ms / 1000.0) as f32;
    ruler.hitpoints = studio
        .hitpoints
        .iter()
        .map(|hp| FilmHitPointVm {
            id: hp.id.clone(),
            title: hp.title.clone(),
            frame_index: hp.frame_index,
            importance: hp.importance,
            locked: hp.locked,
            force_downbeat: hp.force_downbeat,
        })
        .collect();
    if let Some(first) = ruler.hitpoints.first()
        && ruler.selected_hitpoint_id.is_none()
    {
        ruler.selected_hitpoint_id = Some(first.id.clone());
    }

    let candidates = solve_studio_tempo_candidates(studio).unwrap_or_default();
    let theme_id = conformer.theme_id;
    let export_format = conformer.export_format;
    let mut rebuilt = FilmConformerCuesheetState::from_solver_outputs(
        theme_id,
        frame_rate_as_f64(studio.settings.frame_rate),
        studio.settings.frame_rate.is_drop_frame(),
        studio.hitpoints.len(),
        &candidates,
        studio.cue_sheet.clone(),
    );
    rebuilt.export_format = export_format;
    rebuilt.recompute_export_and_compliance();
    *conformer = rebuilt;
}

pub fn apply_ruler_action_to_studio_state(
    studio: &mut FilmScoringStudioState,
    ruler: &mut FilmTimelineRulerState,
    action: &FilmTimelineRulerAction,
) {
    ruler.apply_action(action.clone());
    match action {
        FilmTimelineRulerAction::SelectFrameRate(rate) => {
            let _ = set_studio_frame_rate(studio, *rate);
        }
        FilmTimelineRulerAction::CycleFrameRate => {
            let _ = set_studio_frame_rate(studio, ruler.frame_rate);
        }
        FilmTimelineRulerAction::ToggleSubframeMode => {
            studio.settings.subframe_mode = ruler.subframe_mode;
            studio.settings.session_start_tc.subframe_mode = ruler.subframe_mode;
        }
        FilmTimelineRulerAction::AdjustFrameOffset(_) => {
            studio.settings.frame_offset = ruler.frame_offset;
        }
        FilmTimelineRulerAction::ToggleStreamer(enabled) => {
            studio.streamer_enabled = *enabled;
        }
        FilmTimelineRulerAction::TogglePunch(enabled) => {
            studio.punch_enabled = *enabled;
        }
        FilmTimelineRulerAction::ToggleLtcLock(enabled) => {
            studio.ltc_enabled = *enabled;
        }
        FilmTimelineRulerAction::AddHitPointAtPlayhead => {
            let fps = frame_rate_as_f64(studio.settings.frame_rate);
            let next_idx = studio.hitpoints.len() + 1;
            let frame_index = ruler.playhead_frame;
            let time_seconds = if fps > 0.0 {
                frame_index as f64 / fps
            } else {
                0.0
            };
            studio.hitpoints.push(HitPointMarker {
                id: format!("hp_{next_idx:02}"),
                title: format!("切点 {next_idx}"),
                time_seconds,
                frame_index,
                importance: HitPointImportance::Major,
                weight_override: None,
                force_downbeat: false,
                locked: true,
                notes: String::new(),
            });
        }
        FilmTimelineRulerAction::DragHitPointFrame { id, frame_index } => {
            let fps = frame_rate_as_f64(studio.settings.frame_rate);
            for hp in &mut studio.hitpoints {
                if hp.id == *id {
                    hp.frame_index = *frame_index;
                    hp.time_seconds = if fps > 0.0 {
                        *frame_index as f64 / fps
                    } else {
                        0.0
                    };
                }
            }
        }
        FilmTimelineRulerAction::ToggleHitPointLock(id) => {
            for hp in &mut studio.hitpoints {
                if hp.id == *id {
                    hp.locked = !hp.locked;
                }
            }
        }
        FilmTimelineRulerAction::ToggleHitPointDownbeat(id) => {
            for hp in &mut studio.hitpoints {
                if hp.id == *id {
                    hp.force_downbeat = !hp.force_downbeat;
                }
            }
        }
        FilmTimelineRulerAction::SeekPlayheadFrame(_)
        | FilmTimelineRulerAction::SelectHitPoint(_) => {}
    }
}

pub fn apply_conformer_action_to_studio_state(
    studio: &mut FilmScoringStudioState,
    conformer: &mut FilmConformerCuesheetState,
    action: &FilmConformerPanelAction,
) {
    let next = conformer.apply_action(action);
    if let FilmConformerPanelAction::AdoptCandidate(_) = action
        && let Some(adopted) = next.adopted_candidate()
    {
        studio.active_bpm = adopted.bpm;
        studio.active_meter = adopted.meter;
        for entry in &mut studio.cue_sheet.entries {
            entry.bpm = adopted.bpm;
            entry.meter = adopted.meter;
        }
    }
    if let FilmConformerPanelAction::ToggleDropFrame = action {
        let target_rate = if next.drop_frame {
            FilmFrameRate::Fps29_97Drop
        } else {
            FilmFrameRate::Fps29_97NonDrop
        };
        let _ = set_studio_frame_rate(studio, target_rate);
    }
    *conformer = next;
}

pub fn feed_cue_telemetry_to_timeline(
    telemetry: &CueBlockTelemetry,
    ruler: &mut FilmTimelineRulerState,
) {
    ruler.playhead_frame = telemetry.last_ltc_frame;
    if telemetry.active_two_pops > 0 {
        ruler.punch_state = PunchFlashState::Flashing { intensity: 1.0 };
    } else if telemetry.active_streamers > 0 {
        ruler.punch_state = PunchFlashState::PreRoll {
            remaining_frames: 12,
        };
    } else {
        ruler.punch_state = PunchFlashState::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timecode_standards_roundtrip_and_chinese_labels() {
        for standard in FilmTimecodeStandard::all() {
            let film_rate = standard.to_film_frame_rate();
            assert_eq!(
                FilmTimecodeStandard::from_film_frame_rate(film_rate),
                Some(standard)
            );
            assert!(standard.label_zh().contains("帧/秒"));
            assert!(standard.fps_f64() > 23.0 && standard.fps_f64() <= 30.0);
        }
        assert!(FilmTimecodeStandard::Fps29_97Drop.is_drop_frame());
        assert!(!FilmTimecodeStandard::Fps29_97NonDrop.is_drop_frame());
        assert_eq!(
            FilmTimecodeStandard::from_film_frame_rate(FilmFrameRate::Fps60),
            None
        );
    }

    #[test]
    fn drop_frame_boundaries_format_correctly() -> Result<(), FilmScoringBridgeError> {
        let bridge = FilmScoringBridge::new(FilmTimecodeStandard::Fps29_97Drop, 120.0);
        let before_drop = bridge.frame_to_timecode(1_799)?;
        let after_drop = bridge.frame_to_timecode(1_800)?;
        let before_ten = bridge.frame_to_timecode(17_981)?;
        let at_ten = bridge.frame_to_timecode(17_982)?;
        assert_eq!(format_timecode_zh(&before_drop), "00:00:59;29");
        assert_eq!(format_timecode_zh(&after_drop), "00:01:00;02");
        assert_eq!(format_timecode_zh(&before_ten), "00:09:59;29");
        assert_eq!(format_timecode_zh(&at_ten), "00:10:00;00");
        Ok(())
    }

    #[test]
    fn seconds_to_timecode_rejects_invalid_values() {
        let bridge = FilmScoringBridge::new(FilmTimecodeStandard::Fps24, 120.0);
        assert!(bridge.seconds_to_timecode(-0.1).is_err());
        assert!(bridge.seconds_to_timecode(f64::NAN).is_err());
        assert!(bridge.seconds_to_timecode(f64::INFINITY).is_err());
        if let Err(err) = bridge.seconds_to_timecode(-1.0) {
            assert!(err.to_string().contains("时间"));
        }
    }

    #[test]
    fn add_remove_and_validate_hitpoints() -> Result<(), FilmScoringBridgeError> {
        let mut bridge = FilmScoringBridge::new(FilmTimecodeStandard::Fps25, 120.0);
        assert!(
            bridge
                .add_hitpoint("", "空标识", 1.0, HitPointImportance::Minor, false, "")
                .is_err()
        );
        bridge.add_hitpoint(
            "hp_02",
            "镜头切换",
            4.0,
            HitPointImportance::Major,
            false,
            "中景切特写",
        )?;
        bridge.add_hitpoint(
            "hp_01",
            "片头淡入",
            2.0,
            HitPointImportance::Critical,
            true,
            "主标题出现",
        )?;
        assert!(
            bridge
                .add_hitpoint("hp_01", "重复", 3.0, HitPointImportance::Minor, false, "")
                .is_err()
        );
        assert_eq!(bridge.hitpoints().len(), 2);
        assert_eq!(bridge.hitpoints()[0].id, "hp_01");
        let removed = bridge.remove_hitpoint("hp_02")?;
        assert_eq!(removed.id, "hp_02");
        assert_eq!(bridge.hitpoints().len(), 1);
        assert!(bridge.remove_hitpoint("missing").is_err());
        Ok(())
    }

    #[test]
    fn hitpoint_lock_mode_and_toggle_work() -> Result<(), FilmScoringBridgeError> {
        let mut bridge = FilmScoringBridge::new(FilmTimecodeStandard::Fps24, 120.0);
        bridge.add_hitpoint(
            "hp_01",
            "开场击鼓",
            2.0,
            HitPointImportance::Critical,
            true,
            "",
        )?;
        assert_eq!(bridge.locked_hitpoint_count(), 1);
        let toggled = bridge.toggle_hitpoint_lock("hp_01")?;
        assert!(!toggled);
        assert_eq!(bridge.locked_hitpoint_count(), 0);
        bridge.set_hitpoint_lock_mode("hp_01", FilmHitpointLockMode::FreeTime)?;
        assert!(!bridge.hitpoints()[0].locked);
        assert_eq!(bridge.hitpoints()[0].lock_mode.label_zh(), "自由时间");
        bridge.set_hitpoint_lock_mode("hp_01", FilmHitpointLockMode::SnapToBar)?;
        assert!(bridge.hitpoints()[0].locked);
        assert_eq!(bridge.hitpoints()[0].lock_mode.label_zh(), "锁定小节");
        Ok(())
    }

    #[test]
    fn lock_hitpoint_to_bar_beat_validates_bounds() -> Result<(), FilmScoringBridgeError> {
        let mut bridge = FilmScoringBridge::new(FilmTimecodeStandard::Fps30, 120.0);
        bridge.set_meter(3, 4)?;
        bridge.add_hitpoint("hp_01", "转场点", 3.0, HitPointImportance::Major, false, "")?;
        assert!(bridge.lock_hitpoint_to_bar_beat("hp_01", 0, 1).is_err());
        assert!(bridge.lock_hitpoint_to_bar_beat("hp_01", 1, 0).is_err());
        assert!(bridge.lock_hitpoint_to_bar_beat("hp_01", 1, 4).is_err());
        let err_ms = bridge.lock_hitpoint_to_bar_beat("hp_01", 3, 1)?;
        assert!(err_ms.abs() < 1e-6);
        assert_eq!(
            bridge.hitpoints()[0].lock_mode,
            FilmHitpointLockMode::SnapToBar
        );
        Ok(())
    }

    #[test]
    fn beat_error_calculation_is_accurate_at_120_bpm() -> Result<(), FilmScoringBridgeError> {
        let mut bridge = FilmScoringBridge::new(FilmTimecodeStandard::Fps24, 120.0);
        bridge.add_hitpoint(
            "hp_01",
            "精准小节线",
            2.0,
            HitPointImportance::Critical,
            true,
            "",
        )?;
        assert!(bridge.hitpoints()[0].beat_error_ms.abs() < 1e-6);
        let pos = bridge.hitpoints()[0]
            .locked_position
            .ok_or_else(|| FilmScoringBridgeError::HitpointNotFound("hp_01".to_string()))?;
        assert_eq!(pos.bar, 2);
        assert_eq!(pos.beat, 1);
        assert_eq!(pos.display_zh(), "第 2 小节第 1 拍");
        Ok(())
    }

    #[test]
    fn tempo_micro_adjustment_suggestions_and_apply() -> Result<(), FilmScoringBridgeError> {
        let mut bridge = FilmScoringBridge::new(FilmTimecodeStandard::Fps24, 120.0);
        bridge.set_tolerance_ms(10.0)?;
        bridge.add_hitpoint(
            "hp_01",
            "爆破切点",
            4.12,
            HitPointImportance::Critical,
            true,
            "",
        )?;
        let suggestions = bridge.suggest_tempo_micro_adjustments();
        assert_eq!(suggestions.len(), 1);
        assert!(suggestions[0].reason_zh.contains("放缓"));
        assert!(suggestions[0].error_before_ms.abs() > 100.0);
        assert!(suggestions[0].error_after_ms.abs() < 1e-6);
        let next_bpm = bridge.apply_tempo_suggestion(0)?;
        assert!((next_bpm - suggestions[0].suggested_bpm).abs() < 1e-6);
        assert!(bridge.hitpoints()[0].beat_error_ms.abs() < 1e-6);
        assert!(bridge.apply_tempo_suggestion(99).is_err());
        Ok(())
    }

    #[test]
    fn set_bpm_and_tolerance_reject_out_of_range() {
        let mut bridge = FilmScoringBridge::default();
        assert!(bridge.set_active_bpm(10.0).is_err());
        assert!(bridge.set_active_bpm(400.0).is_err());
        assert!(bridge.set_active_bpm(f64::NAN).is_err());
        assert!(bridge.set_tolerance_ms(0.0).is_err());
        assert!(bridge.set_tolerance_ms(999.0).is_err());
    }

    #[test]
    fn alignment_report_snapshot_aggregates_metrics() -> Result<(), FilmScoringBridgeError> {
        let mut bridge = FilmScoringBridge::new(FilmTimecodeStandard::Fps23_976, 120.0);
        bridge.set_tolerance_ms(15.0)?;
        bridge.add_hitpoint("hp_01", "精准点", 2.0, HitPointImportance::Major, true, "")?;
        bridge.add_hitpoint(
            "hp_02",
            "偏移点",
            4.08,
            HitPointImportance::Critical,
            true,
            "",
        )?;
        let report = bridge.export_alignment_report_snapshot();
        assert_eq!(report.total_hitpoints, 2);
        assert_eq!(report.locked_hitpoints, 2);
        assert_eq!(report.aligned_within_tolerance, 1);
        assert!(!report.is_drop_frame);
        assert!(report.max_abs_error_ms > 70.0);
        assert!(report.avg_abs_error_ms > 30.0);
        assert_eq!(report.suggestions.len(), 1);
        assert!(report.summary_zh.contains("23.976 帧/秒"));
        assert!(report.summary_zh.contains("1/2 容差内"));
        Ok(())
    }

    #[test]
    fn alignment_report_markdown_and_csv_exports() -> Result<(), FilmScoringBridgeError> {
        let mut bridge = FilmScoringBridge::new(FilmTimecodeStandard::Fps25, 120.0);
        bridge.add_hitpoint(
            "hp_01",
            "对话,开场\"特写\"",
            2.0,
            HitPointImportance::Major,
            true,
            "",
        )?;
        let md = bridge.export_alignment_report_markdown();
        assert!(md.contains("# 影视配乐时间码与切点对齐报告"));
        assert!(md.contains("符合容差"));
        let csv = bridge.export_alignment_report_csv();
        assert!(csv.starts_with("切点标识,标题,时间码,小节节拍位置,锁定模式,偏差毫秒,符合容差\n"));
        assert!(csv.contains("\"对话,开场\"\"特写\"\"\""));
        assert!(csv.contains(",是\n"));
        Ok(())
    }

    #[test]
    fn lock_free_bridge_updates_on_frame_rate_and_bpm_changes() -> Result<(), FilmScoringBridgeError>
    {
        let mut bridge = FilmScoringBridge::new(FilmTimecodeStandard::Fps24, 120.0);
        bridge.set_frame_rate(FilmTimecodeStandard::Fps29_97Drop);
        bridge.set_active_bpm(128.0)?;
        assert_eq!(
            bridge.lock_free_channel().current_frame_rate(),
            FilmFrameRate::Fps29_97Drop
        );
        assert!((bridge.lock_free_channel().current_active_bpm() - 128.0).abs() < 1e-4);
        assert!(bridge.lock_free_channel().current_generation() >= 2);
        let telemetry = CueBlockTelemetry {
            last_ltc_frame: 240,
            peak_l: 0.4,
            peak_r: 0.5,
            active_two_pops: 1,
            active_streamers: 0,
            active_clicks: 2,
        };
        bridge
            .lock_free_channel()
            .publish_rt_telemetry(96_000, &telemetry);
        let snap = bridge.lock_free_channel().read_telemetry_snapshot();
        assert_eq!(snap.playhead_sample, 96_000);
        assert_eq!(snap.last_ltc_frame, 240);
        assert_eq!(snap.active_two_pops, 1);
        assert_eq!(snap.active_clicks, 2);
        Ok(())
    }
}
