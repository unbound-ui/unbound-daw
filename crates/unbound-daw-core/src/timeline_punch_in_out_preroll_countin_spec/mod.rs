use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BPM_X100: u32 = 2_000;
const MAX_BPM_X100: u32 = 40_000;
const MAX_TIME_SIGNATURE_NUMERATOR: u16 = 32;
const MAX_COUNT_IN_BARS: u16 = 8;
const MAX_PREROLL_SECONDS: u64 = 60;
const MAX_POSTROLL_SECONDS: u64 = 60;
const MAX_PUNCH_SECONDS: u64 = 3_600;
const MIN_PUNCH_SAMPLES: u64 = 64;
const MAX_FADE_SECONDS: u64 = 10;
const MAX_RECORD_OFFSET_SAMPLES: i64 = 48_000;
const DEFAULT_SUBDIVISIONS: [u16; 4] = [1, 2, 4, 8];
const SECONDS_PER_MINUTE: u128 = 60;
const BPM_SCALE: u128 = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PunchPrerollError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempo {
        bpm_x100: u32,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidPunchRange {
        punch_in_sample: u64,
        punch_out_sample: u64,
    },
    PunchWindowTooShort {
        actual_samples: u64,
        min_samples: u64,
    },
    PunchWindowExceedsLimit {
        actual_samples: u64,
        max_samples: u64,
    },
    InvalidPreroll {
        preroll_samples: u64,
        max_samples: u64,
    },
    InvalidPostroll {
        postroll_samples: u64,
        max_samples: u64,
    },
    InvalidCountIn {
        bars: u16,
        max_bars: u16,
    },
    InvalidMetronomeSubdivision {
        value: u16,
    },
    InvalidFadeLength {
        fade_samples: u64,
        max_samples: u64,
    },
    PreRollUnderflow {
        punch_in_sample: u64,
        preroll_samples: u64,
    },
    PostRollOverflow {
        punch_out_sample: u64,
        postroll_samples: u64,
    },
    TimelineBoundExceeded {
        end_sample: u64,
        timeline_end_sample: u64,
    },
    DuplicateTrackId {
        track_id: String,
    },
    NoArmedTracks,
    CrossfadeExceedsPunchWindow {
        crossfade_samples: u64,
        punch_samples: u64,
    },
    CountInAndPrerollConflict {
        count_in_bars: u16,
        preroll_samples: u64,
    },
    InvalidMonitoringOffset {
        offset_samples: i64,
        max_abs_samples: i64,
    },
    InvalidSegmentOrder {
        segment_label: String,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    InvalidTakeNumber {
        take_number: u32,
    },
    CountInModeMismatch {
        bars: u16,
    },
}

impl fmt::Display for PunchPrerollError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段 `{field}` 不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {sample_rate_hz} Hz 超出有效范围")
            }
            Self::InvalidTempo { bpm_x100 } => {
                write!(f, "速度参数 {bpm_x100}（百分之一 BPM）超出有效范围")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号 {numerator}/{denominator} 无效"),
            Self::InvalidPunchRange {
                punch_in_sample,
                punch_out_sample,
            } => write!(
                f,
                "穿插区间无效：入点 {punch_in_sample} 必须小于出点 {punch_out_sample}"
            ),
            Self::PunchWindowTooShort {
                actual_samples,
                min_samples,
            } => write!(
                f,
                "穿插窗口过短：实际 {actual_samples} 采样点，最小要求 {min_samples} 采样点"
            ),
            Self::PunchWindowExceedsLimit {
                actual_samples,
                max_samples,
            } => write!(
                f,
                "穿插窗口超出上限：实际 {actual_samples} 采样点，最大允许 {max_samples} 采样点"
            ),
            Self::InvalidPreroll {
                preroll_samples,
                max_samples,
            } => write!(
                f,
                "前置卷带长度无效：当前 {preroll_samples} 采样点，最大允许 {max_samples} 采样点"
            ),
            Self::InvalidPostroll {
                postroll_samples,
                max_samples,
            } => write!(
                f,
                "后置延续长度无效：当前 {postroll_samples} 采样点，最大允许 {max_samples} 采样点"
            ),
            Self::InvalidCountIn { bars, max_bars } => {
                write!(f, "倒拍预备小节数 {bars} 无效，最大允许 {max_bars} 小节")
            }
            Self::InvalidMetronomeSubdivision { value } => {
                write!(f, "节拍器细分值 {value} 无效，仅支持 1、2、4 或 8")
            }
            Self::InvalidFadeLength {
                fade_samples,
                max_samples,
            } => write!(
                f,
                "淡变长度 {fade_samples} 采样点超出上限 {max_samples} 采样点"
            ),
            Self::PreRollUnderflow {
                punch_in_sample,
                preroll_samples,
            } => write!(
                f,
                "前置卷带越过时间线起点：入点 {punch_in_sample} 小于前置卷带 {preroll_samples}"
            ),
            Self::PostRollOverflow {
                punch_out_sample,
                postroll_samples,
            } => write!(
                f,
                "后置延续计算溢出：出点 {punch_out_sample} 与后置 {postroll_samples} 相加溢出"
            ),
            Self::TimelineBoundExceeded {
                end_sample,
                timeline_end_sample,
            } => write!(
                f,
                "执行终点 {end_sample} 超出时间线总长度 {timeline_end_sample}"
            ),
            Self::DuplicateTrackId { track_id } => {
                write!(f, "轨道标识重复：`{track_id}`")
            }
            Self::NoArmedTracks => write!(f, "至少需要一条已预备录制的轨道"),
            Self::CrossfadeExceedsPunchWindow {
                crossfade_samples,
                punch_samples,
            } => write!(
                f,
                "入出点淡变总长度 {crossfade_samples} 超过穿插窗口长度 {punch_samples}"
            ),
            Self::CountInAndPrerollConflict {
                count_in_bars,
                preroll_samples,
            } => write!(
                f,
                "倒拍预备（{count_in_bars} 小节）与前置卷带（{preroll_samples} 采样点）存在策略冲突"
            ),
            Self::InvalidMonitoringOffset {
                offset_samples,
                max_abs_samples,
            } => write!(
                f,
                "录制补偿偏移 {offset_samples} 超出允许范围 ±{max_abs_samples}"
            ),
            Self::InvalidSegmentOrder { segment_label } => {
                write!(f, "时间线阶段顺序无效：{segment_label}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
            Self::InvalidTakeNumber { take_number } => {
                write!(f, "录制编号 {take_number} 溢出或无效")
            }
            Self::CountInModeMismatch { bars } => {
                write!(f, "倒拍模式已禁用，但倒拍小节数仍为 {bars}")
            }
        }
    }
}

impl Error for PunchPrerollError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn validate(&self) -> Result<(), PunchPrerollError> {
        let denom_ok = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > MAX_TIME_SIGNATURE_NUMERATOR || !denom_ok {
            return Err(PunchPrerollError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransportClock {
    pub sample_rate_hz: u32,
    pub bpm_x100: u32,
    pub time_signature: TimeSignature,
}

impl TransportClock {
    pub fn samples_per_beat(&self) -> Result<u64, PunchPrerollError> {
        validate_clock(self)?;
        let denom_factor = 4_u128;
        let numerator = (self.sample_rate_hz as u128)
            .checked_mul(SECONDS_PER_MINUTE)
            .and_then(|v| v.checked_mul(BPM_SCALE))
            .and_then(|v| v.checked_mul(denom_factor))
            .ok_or(PunchPrerollError::ArithmeticOverflow {
                context: "每拍采样点分子计算",
            })?;
        let denominator = (self.bpm_x100 as u128)
            .checked_mul(self.time_signature.denominator as u128)
            .ok_or(PunchPrerollError::ArithmeticOverflow {
                context: "每拍采样点分母计算",
            })?;
        if denominator == 0 {
            return Err(PunchPrerollError::InvalidTempo {
                bpm_x100: self.bpm_x100,
            });
        }
        let samples = numerator / denominator;
        u64::try_from(samples).map_err(|_| PunchPrerollError::ArithmeticOverflow {
            context: "每拍采样点转换",
        })
    }

    pub fn samples_per_bar(&self) -> Result<u64, PunchPrerollError> {
        let per_beat = self.samples_per_beat()?;
        per_beat
            .checked_mul(self.time_signature.numerator as u64)
            .ok_or(PunchPrerollError::ArithmeticOverflow {
                context: "每小节采样点计算",
            })
    }

    pub fn samples_for_subdivision(&self, subdivision: u16) -> Result<u64, PunchPrerollError> {
        if !DEFAULT_SUBDIVISIONS.contains(&subdivision) {
            return Err(PunchPrerollError::InvalidMetronomeSubdivision { value: subdivision });
        }
        let per_beat = self.samples_per_beat()?;
        Ok(per_beat / (subdivision as u64))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountInMode {
    Disabled,
    BeforePlayback,
    DuringPreroll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountInSpec {
    pub mode: CountInMode,
    pub bars: u16,
    pub subdivision: u16,
    pub accent_first_beat: bool,
    pub audible_in_playback: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrerollSpec {
    pub enabled: bool,
    pub duration_samples: u64,
    pub clamp_to_timeline_start: bool,
    pub monitor_existing_audio: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PostrollSpec {
    pub enabled: bool,
    pub duration_samples: u64,
    pub auto_stop_after_postroll: bool,
    pub continue_monitoring: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PunchBoundarySpec {
    pub punch_in_sample: u64,
    pub punch_out_sample: u64,
    pub entry_crossfade_samples: u64,
    pub exit_crossfade_samples: u64,
    pub preroll: PrerollSpec,
    pub postroll: PostrollSpec,
    pub count_in: CountInSpec,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackArmState {
    pub track_id: String,
    pub armed: bool,
    pub input_monitor_enabled: bool,
    pub record_offset_samples: i64,
    pub existing_take_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PunchRecordingRequest {
    pub session_id: String,
    pub timeline_end_sample: u64,
    pub clock: TransportClock,
    pub boundary: PunchBoundarySpec,
    pub tracks: BTreeMap<String, TrackArmState>,
    pub allow_count_in_with_preroll: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordingPhaseKind {
    CountIn,
    PreRoll,
    PunchRecord,
    PostRoll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordingPhaseWindow {
    pub kind: RecordingPhaseKind,
    pub start_sample: u64,
    pub end_sample: u64,
    pub write_enabled: bool,
    pub metronome_active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountInCue {
    pub cue_index: u32,
    pub bar_number: u16,
    pub beat_in_bar: u16,
    pub subdivision_index: u16,
    pub offset_from_start_samples: u64,
    pub accented: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackPunchPlan {
    pub track_id: String,
    pub write_start_sample: u64,
    pub write_end_sample: u64,
    pub compensated_start_sample: u64,
    pub compensated_end_sample: u64,
    pub entry_fade_samples: u64,
    pub exit_fade_samples: u64,
    pub next_take_number: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PunchExecutionPlan {
    pub session_id: String,
    pub playback_start_sample: u64,
    pub playback_end_sample: u64,
    pub punch_in_sample: u64,
    pub punch_out_sample: u64,
    pub effective_preroll_samples: u64,
    pub effective_postroll_samples: u64,
    pub count_in_total_samples: u64,
    pub count_in_cues: Vec<CountInCue>,
    pub phases: Vec<RecordingPhaseWindow>,
    pub armed_track_ids: BTreeSet<String>,
    pub track_plans: BTreeMap<String, TrackPunchPlan>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PunchAuditCheck {
    pub check_code: &'static str,
    pub passed: bool,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PunchValidationReport {
    pub is_valid: bool,
    pub total_playback_samples: u64,
    pub armed_count: usize,
    pub checks: Vec<PunchAuditCheck>,
}

pub fn validate_clock(clock: &TransportClock) -> Result<(), PunchPrerollError> {
    if clock.sample_rate_hz < MIN_SAMPLE_RATE_HZ || clock.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(PunchPrerollError::InvalidSampleRate {
            sample_rate_hz: clock.sample_rate_hz,
        });
    }
    if clock.bpm_x100 < MIN_BPM_X100 || clock.bpm_x100 > MAX_BPM_X100 {
        return Err(PunchPrerollError::InvalidTempo {
            bpm_x100: clock.bpm_x100,
        });
    }
    clock.time_signature.validate()
}

pub fn validate_punch_boundary(
    boundary: &PunchBoundarySpec,
    clock: &TransportClock,
    timeline_end_sample: u64,
    allow_count_in_with_preroll: bool,
) -> Result<(), PunchPrerollError> {
    validate_clock(clock)?;

    if boundary.punch_in_sample >= boundary.punch_out_sample {
        return Err(PunchPrerollError::InvalidPunchRange {
            punch_in_sample: boundary.punch_in_sample,
            punch_out_sample: boundary.punch_out_sample,
        });
    }

    let punch_samples = boundary.punch_out_sample - boundary.punch_in_sample;
    if punch_samples < MIN_PUNCH_SAMPLES {
        return Err(PunchPrerollError::PunchWindowTooShort {
            actual_samples: punch_samples,
            min_samples: MIN_PUNCH_SAMPLES,
        });
    }

    let max_punch_samples = (clock.sample_rate_hz as u64)
        .checked_mul(MAX_PUNCH_SECONDS)
        .ok_or(PunchPrerollError::ArithmeticOverflow {
            context: "穿插窗口上限计算",
        })?;
    if punch_samples > max_punch_samples {
        return Err(PunchPrerollError::PunchWindowExceedsLimit {
            actual_samples: punch_samples,
            max_samples: max_punch_samples,
        });
    }

    let max_fade_samples = (clock.sample_rate_hz as u64)
        .checked_mul(MAX_FADE_SECONDS)
        .ok_or(PunchPrerollError::ArithmeticOverflow {
            context: "淡变上限计算",
        })?;
    if boundary.entry_crossfade_samples > max_fade_samples {
        return Err(PunchPrerollError::InvalidFadeLength {
            fade_samples: boundary.entry_crossfade_samples,
            max_samples: max_fade_samples,
        });
    }
    if boundary.exit_crossfade_samples > max_fade_samples {
        return Err(PunchPrerollError::InvalidFadeLength {
            fade_samples: boundary.exit_crossfade_samples,
            max_samples: max_fade_samples,
        });
    }

    let total_fade = boundary
        .entry_crossfade_samples
        .checked_add(boundary.exit_crossfade_samples)
        .ok_or(PunchPrerollError::ArithmeticOverflow {
            context: "淡变总长度计算",
        })?;
    if total_fade > punch_samples {
        return Err(PunchPrerollError::CrossfadeExceedsPunchWindow {
            crossfade_samples: total_fade,
            punch_samples,
        });
    }

    let max_preroll = (clock.sample_rate_hz as u64)
        .checked_mul(MAX_PREROLL_SECONDS)
        .ok_or(PunchPrerollError::ArithmeticOverflow {
            context: "前置卷带上限计算",
        })?;
    if boundary.preroll.enabled && boundary.preroll.duration_samples > max_preroll {
        return Err(PunchPrerollError::InvalidPreroll {
            preroll_samples: boundary.preroll.duration_samples,
            max_samples: max_preroll,
        });
    }

    let max_postroll = (clock.sample_rate_hz as u64)
        .checked_mul(MAX_POSTROLL_SECONDS)
        .ok_or(PunchPrerollError::ArithmeticOverflow {
            context: "后置延续上限计算",
        })?;
    if boundary.postroll.enabled && boundary.postroll.duration_samples > max_postroll {
        return Err(PunchPrerollError::InvalidPostroll {
            postroll_samples: boundary.postroll.duration_samples,
            max_samples: max_postroll,
        });
    }

    if boundary.preroll.enabled
        && !boundary.preroll.clamp_to_timeline_start
        && boundary.preroll.duration_samples > boundary.punch_in_sample
    {
        return Err(PunchPrerollError::PreRollUnderflow {
            punch_in_sample: boundary.punch_in_sample,
            preroll_samples: boundary.preroll.duration_samples,
        });
    }

    let postroll_len = if boundary.postroll.enabled {
        boundary.postroll.duration_samples
    } else {
        0
    };
    let playback_end = boundary.punch_out_sample.checked_add(postroll_len).ok_or(
        PunchPrerollError::PostRollOverflow {
            punch_out_sample: boundary.punch_out_sample,
            postroll_samples: postroll_len,
        },
    )?;

    if playback_end > timeline_end_sample {
        return Err(PunchPrerollError::TimelineBoundExceeded {
            end_sample: playback_end,
            timeline_end_sample,
        });
    }

    match boundary.count_in.mode {
        CountInMode::Disabled => {
            if boundary.count_in.bars != 0 {
                return Err(PunchPrerollError::CountInModeMismatch {
                    bars: boundary.count_in.bars,
                });
            }
        }
        CountInMode::BeforePlayback | CountInMode::DuringPreroll => {
            if boundary.count_in.bars == 0 || boundary.count_in.bars > MAX_COUNT_IN_BARS {
                return Err(PunchPrerollError::InvalidCountIn {
                    bars: boundary.count_in.bars,
                    max_bars: MAX_COUNT_IN_BARS,
                });
            }
            if !DEFAULT_SUBDIVISIONS.contains(&boundary.count_in.subdivision) {
                return Err(PunchPrerollError::InvalidMetronomeSubdivision {
                    value: boundary.count_in.subdivision,
                });
            }
        }
    }

    if !allow_count_in_with_preroll
        && boundary.count_in.mode == CountInMode::DuringPreroll
        && boundary.preroll.enabled
        && boundary.preroll.duration_samples > 0
    {
        return Err(PunchPrerollError::CountInAndPrerollConflict {
            count_in_bars: boundary.count_in.bars,
            preroll_samples: boundary.preroll.duration_samples,
        });
    }

    Ok(())
}

pub fn build_count_in_cues(
    clock: &TransportClock,
    count_in: &CountInSpec,
) -> Result<Vec<CountInCue>, PunchPrerollError> {
    validate_clock(clock)?;
    if count_in.mode == CountInMode::Disabled {
        if count_in.bars != 0 {
            return Err(PunchPrerollError::CountInModeMismatch {
                bars: count_in.bars,
            });
        }
        return Ok(Vec::new());
    }
    if count_in.bars == 0 || count_in.bars > MAX_COUNT_IN_BARS {
        return Err(PunchPrerollError::InvalidCountIn {
            bars: count_in.bars,
            max_bars: MAX_COUNT_IN_BARS,
        });
    }
    let step_samples = clock.samples_for_subdivision(count_in.subdivision)?;
    let beats_per_bar = clock.time_signature.numerator;
    let mut cues = Vec::new();
    let mut cue_index: u32 = 0;

    for bar in 1..=count_in.bars {
        for beat in 1..=beats_per_bar {
            for sub in 0..count_in.subdivision {
                let offset = step_samples.checked_mul(cue_index as u64).ok_or(
                    PunchPrerollError::ArithmeticOverflow {
                        context: "倒拍提示点偏移计算",
                    },
                )?;
                let accented = count_in.accent_first_beat && beat == 1 && sub == 0;
                cues.push(CountInCue {
                    cue_index,
                    bar_number: bar,
                    beat_in_bar: beat,
                    subdivision_index: sub,
                    offset_from_start_samples: offset,
                    accented,
                });
                cue_index =
                    cue_index
                        .checked_add(1)
                        .ok_or(PunchPrerollError::ArithmeticOverflow {
                            context: "倒拍提示点索引递增",
                        })?;
            }
        }
    }

    Ok(cues)
}

fn apply_record_offset(sample: u64, offset: i64) -> Result<u64, PunchPrerollError> {
    if offset >= 0 {
        sample
            .checked_add(offset as u64)
            .ok_or(PunchPrerollError::ArithmeticOverflow {
                context: "正向录制补偿计算",
            })
    } else {
        let abs_offset = offset.unsigned_abs();
        Ok(sample.saturating_sub(abs_offset))
    }
}

pub fn build_punch_execution_plan(
    request: &PunchRecordingRequest,
) -> Result<PunchExecutionPlan, PunchPrerollError> {
    if request.session_id.trim().is_empty() {
        return Err(PunchPrerollError::EmptyIdentifier {
            field: "session_id",
        });
    }

    validate_punch_boundary(
        &request.boundary,
        &request.clock,
        request.timeline_end_sample,
        request.allow_count_in_with_preroll,
    )?;

    let effective_preroll_samples = if request.boundary.preroll.enabled {
        if request.boundary.preroll.clamp_to_timeline_start {
            request
                .boundary
                .preroll
                .duration_samples
                .min(request.boundary.punch_in_sample)
        } else {
            request.boundary.preroll.duration_samples
        }
    } else {
        0
    };

    let effective_postroll_samples = if request.boundary.postroll.enabled {
        request.boundary.postroll.duration_samples
    } else {
        0
    };

    let playback_start_sample = request.boundary.punch_in_sample - effective_preroll_samples;
    let playback_end_sample = request
        .boundary
        .punch_out_sample
        .checked_add(effective_postroll_samples)
        .ok_or(PunchPrerollError::PostRollOverflow {
            punch_out_sample: request.boundary.punch_out_sample,
            postroll_samples: effective_postroll_samples,
        })?;

    let count_in_cues = build_count_in_cues(&request.clock, &request.boundary.count_in)?;
    let count_in_total_samples = if request.boundary.count_in.mode == CountInMode::Disabled {
        0
    } else {
        request
            .clock
            .samples_per_bar()?
            .checked_mul(request.boundary.count_in.bars as u64)
            .ok_or(PunchPrerollError::ArithmeticOverflow {
                context: "倒拍总采样点计算",
            })?
    };

    let mut phases = Vec::new();
    if request.boundary.count_in.mode == CountInMode::BeforePlayback && count_in_total_samples > 0 {
        phases.push(RecordingPhaseWindow {
            kind: RecordingPhaseKind::CountIn,
            start_sample: 0,
            end_sample: count_in_total_samples,
            write_enabled: false,
            metronome_active: request.boundary.count_in.audible_in_playback,
        });
    }

    if effective_preroll_samples > 0 {
        let metro_active = request.boundary.count_in.mode == CountInMode::DuringPreroll
            && request.boundary.count_in.audible_in_playback;
        phases.push(RecordingPhaseWindow {
            kind: RecordingPhaseKind::PreRoll,
            start_sample: playback_start_sample,
            end_sample: request.boundary.punch_in_sample,
            write_enabled: false,
            metronome_active: metro_active,
        });
    }

    phases.push(RecordingPhaseWindow {
        kind: RecordingPhaseKind::PunchRecord,
        start_sample: request.boundary.punch_in_sample,
        end_sample: request.boundary.punch_out_sample,
        write_enabled: true,
        metronome_active: request.boundary.count_in.audible_in_playback
            && request.boundary.count_in.mode != CountInMode::Disabled,
    });

    if effective_postroll_samples > 0 {
        phases.push(RecordingPhaseWindow {
            kind: RecordingPhaseKind::PostRoll,
            start_sample: request.boundary.punch_out_sample,
            end_sample: playback_end_sample,
            write_enabled: false,
            metronome_active: false,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut armed_track_ids = BTreeSet::new();
    let mut track_plans = BTreeMap::new();

    for (key, state) in &request.tracks {
        if key.trim().is_empty() || state.track_id.trim().is_empty() {
            return Err(PunchPrerollError::EmptyIdentifier { field: "track_id" });
        }
        if key != &state.track_id || !seen_ids.insert(state.track_id.clone()) {
            return Err(PunchPrerollError::DuplicateTrackId {
                track_id: state.track_id.clone(),
            });
        }
        if state.record_offset_samples.unsigned_abs() > (MAX_RECORD_OFFSET_SAMPLES as u64) {
            return Err(PunchPrerollError::InvalidMonitoringOffset {
                offset_samples: state.record_offset_samples,
                max_abs_samples: MAX_RECORD_OFFSET_SAMPLES,
            });
        }
        if !state.armed {
            continue;
        }
        let next_take_number = state.existing_take_count.checked_add(1).ok_or(
            PunchPrerollError::InvalidTakeNumber {
                take_number: state.existing_take_count,
            },
        )?;
        let compensated_start_sample = apply_record_offset(
            request.boundary.punch_in_sample,
            state.record_offset_samples,
        )?;
        let compensated_end_sample = apply_record_offset(
            request.boundary.punch_out_sample,
            state.record_offset_samples,
        )?;

        armed_track_ids.insert(state.track_id.clone());
        track_plans.insert(
            state.track_id.clone(),
            TrackPunchPlan {
                track_id: state.track_id.clone(),
                write_start_sample: request.boundary.punch_in_sample,
                write_end_sample: request.boundary.punch_out_sample,
                compensated_start_sample,
                compensated_end_sample,
                entry_fade_samples: request.boundary.entry_crossfade_samples,
                exit_fade_samples: request.boundary.exit_crossfade_samples,
                next_take_number,
            },
        );
    }

    if armed_track_ids.is_empty() {
        return Err(PunchPrerollError::NoArmedTracks);
    }

    Ok(PunchExecutionPlan {
        session_id: request.session_id.clone(),
        playback_start_sample,
        playback_end_sample,
        punch_in_sample: request.boundary.punch_in_sample,
        punch_out_sample: request.boundary.punch_out_sample,
        effective_preroll_samples,
        effective_postroll_samples,
        count_in_total_samples,
        count_in_cues,
        phases,
        armed_track_ids,
        track_plans,
    })
}

pub fn audit_punch_execution_plan(
    plan: &PunchExecutionPlan,
    timeline_end_sample: u64,
) -> Result<PunchValidationReport, PunchPrerollError> {
    let mut checks = Vec::new();
    let mut all_passed = true;

    let range_ok = plan.playback_start_sample <= plan.punch_in_sample
        && plan.punch_in_sample < plan.punch_out_sample
        && plan.punch_out_sample <= plan.playback_end_sample
        && plan.playback_end_sample <= timeline_end_sample;
    if !range_ok {
        all_passed = false;
    }
    checks.push(PunchAuditCheck {
        check_code: "BOUNDARY_ORDER",
        passed: range_ok,
        message: if range_ok {
            "回放起止点与穿插窗口顺序有效且未越界".to_string()
        } else {
            "回放起止点或穿插窗口顺序越界".to_string()
        },
    });

    let mut write_phase_count = 0_usize;
    let mut timeline_cursor: Option<u64> = None;
    let mut phase_order_ok = true;

    for phase in &plan.phases {
        if phase.start_sample >= phase.end_sample {
            return Err(PunchPrerollError::InvalidSegmentOrder {
                segment_label: "阶段起点必须小于阶段终点".to_string(),
            });
        }
        if phase.write_enabled {
            write_phase_count += 1;
        }
        if phase.kind != RecordingPhaseKind::CountIn {
            if let Some(cursor) = timeline_cursor
                && phase.start_sample != cursor
            {
                phase_order_ok = false;
            }
            timeline_cursor = Some(phase.end_sample);
        }
    }

    let single_write_ok = write_phase_count == 1;
    if !single_write_ok || !phase_order_ok {
        all_passed = false;
    }
    checks.push(PunchAuditCheck {
        check_code: "SINGLE_WRITE_WINDOW",
        passed: single_write_ok && phase_order_ok,
        message: if single_write_ok && phase_order_ok {
            "仅包含唯一连续写入窗口且阶段衔接紧密".to_string()
        } else {
            "写入窗口数量或阶段连续性不符合规范".to_string()
        },
    });

    let track_consistency_ok = !plan.armed_track_ids.is_empty()
        && plan.armed_track_ids.len() == plan.track_plans.len()
        && plan
            .armed_track_ids
            .iter()
            .all(|id| plan.track_plans.contains_key(id));
    if !track_consistency_ok {
        all_passed = false;
    }
    checks.push(PunchAuditCheck {
        check_code: "ARMED_TRACK_SYNC",
        passed: track_consistency_ok,
        message: if track_consistency_ok {
            "已预备轨道集合与轨道执行计划完全一致".to_string()
        } else {
            "已预备轨道集合与轨道执行计划不一致".to_string()
        },
    });

    let total_playback_samples = plan
        .playback_end_sample
        .checked_sub(plan.playback_start_sample)
        .ok_or(PunchPrerollError::ArithmeticOverflow {
            context: "总回放长度计算",
        })?;

    Ok(PunchValidationReport {
        is_valid: all_passed,
        total_playback_samples,
        armed_count: plan.armed_track_ids.len(),
        checks,
    })
}

pub fn build_and_audit(
    request: &PunchRecordingRequest,
) -> Result<(PunchExecutionPlan, PunchValidationReport), PunchPrerollError> {
    let plan = build_punch_execution_plan(request)?;
    let report = audit_punch_execution_plan(&plan, request.timeline_end_sample)?;
    Ok((plan, report))
}

#[cfg(test)]
mod tests;
