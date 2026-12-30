use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum CourseDifficulty {
    Beginner,
    Intermediate,
    Advanced,
}

impl CourseDifficulty {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Beginner => "入门",
            Self::Intermediate => "进阶",
            Self::Advanced => "高级",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StepAssertion {
    TrackCountAtLeast {
        min_tracks: u16,
    },
    TrackCountEquals {
        expected: u16,
    },
    TempoWithin {
        min_bpm: u16,
        max_bpm: u16,
    },
    SampleRateEquals {
        expected_hz: u32,
    },
    BusGainWithinDb {
        bus_id: String,
        min_db_milli: i32,
        max_db_milli: i32,
    },
    PluginInserted {
        track_id: String,
        plugin_id: String,
    },
    FlagEnabled {
        key: String,
    },
    ParameterWithin {
        target: String,
        min_milli: i64,
        max_milli: i64,
    },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CourseSnapshot {
    pub track_count: u16,
    pub bpm: u16,
    pub sample_rate_hz: u32,
    pub bus_gains_db_milli: BTreeMap<String, i32>,
    pub inserted_plugins: BTreeMap<String, BTreeSet<String>>,
    pub flags: BTreeSet<String>,
    pub params_milli: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CourseStep {
    pub step_id: String,
    pub title: String,
    pub instruction: String,
    pub hint: String,
    pub assertions: Vec<StepAssertion>,
    pub points: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoursePack {
    pub course_id: String,
    pub title: String,
    pub difficulty: CourseDifficulty,
    pub estimated_minutes: u16,
    pub linked_template_id: Option<String>,
    pub steps: Vec<CourseStep>,
    pub pass_threshold_bps: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StepEvaluationResult {
    pub step_id: String,
    pub passed_assertions: usize,
    pub total_assertions: usize,
    pub completed: bool,
    pub earned_points: u16,
    pub failure_reasons: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CourseScoreReport {
    pub course_id: String,
    pub earned_points: u32,
    pub total_points: u32,
    pub score_bps: u16,
    pub completed_step_ids: BTreeSet<String>,
    pub passed: bool,
    pub step_results: Vec<StepEvaluationResult>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CourseProgressState {
    pub active_course_id: Option<String>,
    pub completed_steps: BTreeMap<String, BTreeSet<String>>,
    pub best_scores_bps: BTreeMap<String, u16>,
    pub hints_used: BTreeMap<String, u16>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CourseError {
    EmptyField { field: &'static str },
    EmptySteps,
    DuplicateStepId { step_id: String },
    ZeroStepPoints { step_id: String },
    InvalidPassThreshold { threshold_bps: u16 },
    InvalidRange { step_id: String, reason: String },
    CodecFormat { detail: String },
}

impl fmt::Display for CourseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "字段不能为空：{field}"),
            Self::EmptySteps => write!(f, "课程包至少需要包含一个步骤"),
            Self::DuplicateStepId { step_id } => {
                write!(f, "步骤编号重复：{step_id}")
            }
            Self::ZeroStepPoints { step_id } => {
                write!(f, "步骤分值必须大于零：{step_id}")
            }
            Self::InvalidPassThreshold { threshold_bps } => {
                write!(
                    f,
                    "通过阈值超出有效范围（0 至 10000 基点）：{threshold_bps}"
                )
            }
            Self::InvalidRange { step_id, reason } => {
                write!(f, "步骤 {step_id} 的断言区间无效：{reason}")
            }
            Self::CodecFormat { detail } => {
                write!(f, "课程进度编解码失败：{detail}")
            }
        }
    }
}

impl Error for CourseError {}
