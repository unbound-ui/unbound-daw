use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const FLOAT_EPSILON: f64 = 1e-6;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_SEND_DB: f64 = -144.0;
const MAX_SEND_DB: f64 = 12.0;
const MIN_PEAK_DBFS: f64 = -144.0;
const MAX_PEAK_DBFS: f64 = 24.0;
const MIN_BUDGET_DBFS: f64 = -120.0;
const MAX_BUDGET_DBFS: f64 = 6.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const SILENCE_FLOOR_DBFS: f64 = -144.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SnapshotError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(&self) -> Result<(), SnapshotError> {
        if self.numerator == 0 || self.numerator > 32 {
            return Err(SnapshotError::new(
                "拍号分子非法",
                format!("拍号分子必须在 1 到 32 之间，当前为 {}", self.numerator),
            ));
        }
        let valid_den = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_den {
            return Err(SnapshotError::new(
                "拍号分母非法",
                format!(
                    "拍号分母必须为 1/2/4/8/16/32 中的 2 的幂次，当前为 {}",
                    self.denominator
                ),
            ));
        }
        Ok(())
    }
}

impl fmt::Display for TimeSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportSpec {
    pub tempo_bpm: f64,
    pub time_signature: TimeSignature,
    pub sample_rate_hz: u32,
    pub peak_budget_dbfs: f64,
}

impl TransportSpec {
    pub fn validate(&self) -> Result<(), SnapshotError> {
        if !self.tempo_bpm.is_finite()
            || self.tempo_bpm < MIN_TEMPO_BPM
            || self.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(SnapshotError::new(
                "速度参数非法",
                format!(
                    "速度必须在 {:.1} 到 {:.1} BPM 之间且为有限数值，当前为 {}",
                    MIN_TEMPO_BPM, MAX_TEMPO_BPM, self.tempo_bpm
                ),
            ));
        }
        self.time_signature.validate()?;
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(SnapshotError::new(
                "采样率非法",
                format!(
                    "采样率必须在 {} 到 {} Hz 之间，当前为 {} Hz",
                    MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ, self.sample_rate_hz
                ),
            ));
        }
        if !self.peak_budget_dbfs.is_finite()
            || self.peak_budget_dbfs < MIN_BUDGET_DBFS
            || self.peak_budget_dbfs > MAX_BUDGET_DBFS
        {
            return Err(SnapshotError::new(
                "峰值预算非法",
                format!(
                    "峰值预算必须在 {:.1} 到 {:.1} dBFS 之间且为有限数值，当前为 {}",
                    MIN_BUDGET_DBFS, MAX_BUDGET_DBFS, self.peak_budget_dbfs
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackSnapshot {
    pub track_id: String,
    pub name: String,
    pub gain_db: f64,
    pub muted: bool,
    pub soloed: bool,
    pub output_bus: String,
    pub sends: BTreeMap<String, f64>,
    pub required_resources: BTreeSet<String>,
    pub estimated_peak_dbfs: f64,
}

impl TrackSnapshot {
    pub fn validate(
        &self,
        expected_key: &str,
        declared_buses: &BTreeSet<String>,
    ) -> Result<(), SnapshotError> {
        if self.track_id.trim().is_empty() {
            return Err(SnapshotError::new("轨道标识为空", "轨道标识不能为空白字符"));
        }
        if self.track_id != expected_key {
            return Err(SnapshotError::new(
                "轨道键名不一致",
                format!(
                    "映射键名 '{}' 与轨道标识 '{}' 不一致",
                    expected_key, self.track_id
                ),
            ));
        }
        if self.name.trim().is_empty() {
            return Err(SnapshotError::new(
                "轨道名称为空",
                format!("轨道 '{}' 的显示名称不能为空", self.track_id),
            ));
        }
        if !self.gain_db.is_finite() || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB {
            return Err(SnapshotError::new(
                "轨道增益非法",
                format!(
                    "轨道 '{}' 的增益必须在 {:.1} 到 {:.1} dB 之间且为有限数值，当前为 {}",
                    self.track_id, MIN_GAIN_DB, MAX_GAIN_DB, self.gain_db
                ),
            ));
        }
        if !self.estimated_peak_dbfs.is_finite()
            || self.estimated_peak_dbfs < MIN_PEAK_DBFS
            || self.estimated_peak_dbfs > MAX_PEAK_DBFS
        {
            return Err(SnapshotError::new(
                "轨道预估峰值非法",
                format!(
                    "轨道 '{}' 的预估峰值必须在 {:.1} 到 {:.1} dBFS 之间且为有限数值，当前为 {}",
                    self.track_id, MIN_PEAK_DBFS, MAX_PEAK_DBFS, self.estimated_peak_dbfs
                ),
            ));
        }
        if self.output_bus.trim().is_empty() {
            return Err(SnapshotError::new(
                "轨道输出总线为空",
                format!("轨道 '{}' 必须指定有效的输出总线", self.track_id),
            ));
        }
        if !declared_buses.is_empty() && !declared_buses.contains(&self.output_bus) {
            return Err(SnapshotError::new(
                "输出总线未声明",
                format!(
                    "轨道 '{}' 的输出总线 '{}' 不在场景总线清单中",
                    self.track_id, self.output_bus
                ),
            ));
        }
        for (bus, level) in &self.sends {
            if bus.trim().is_empty() {
                return Err(SnapshotError::new(
                    "发送目标总线为空",
                    format!("轨道 '{}' 包含空白发送目标总线", self.track_id),
                ));
            }
            if !declared_buses.is_empty() && !declared_buses.contains(bus) {
                return Err(SnapshotError::new(
                    "发送总线未声明",
                    format!(
                        "轨道 '{}' 的发送目标总线 '{}' 不在场景总线清单中",
                        self.track_id, bus
                    ),
                ));
            }
            if !level.is_finite() || *level < MIN_SEND_DB || *level > MAX_SEND_DB {
                return Err(SnapshotError::new(
                    "发送电平非法",
                    format!(
                        "轨道 '{}' 到总线 '{}' 的发送电平必须在 {:.1} 到 {:.1} dB 之间，当前为 {}",
                        self.track_id, bus, MIN_SEND_DB, MAX_SEND_DB, level
                    ),
                ));
            }
        }
        for res in &self.required_resources {
            if res.trim().is_empty() {
                return Err(SnapshotError::new(
                    "资源标识为空",
                    format!("轨道 '{}' 包含空白依赖资源标识", self.track_id),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LiveSceneSnapshot {
    pub scene_id: String,
    pub title: String,
    pub revision: u64,
    pub transport: TransportSpec,
    pub tracks: BTreeMap<String, TrackSnapshot>,
    pub required_buses: BTreeSet<String>,
    pub fingerprint: u64,
}

impl LiveSceneSnapshot {
    pub fn compute_fingerprint(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_tagged_str("scene_id", &self.scene_id);
        hasher.write_tagged_str("title", &self.title);
        hasher.write_u64(self.revision);
        hasher.write_f64(self.transport.tempo_bpm);
        hasher.write_u8(self.transport.time_signature.numerator);
        hasher.write_u8(self.transport.time_signature.denominator);
        hasher.write_u32(self.transport.sample_rate_hz);
        hasher.write_f64(self.transport.peak_budget_dbfs);

        hasher.write_u64(self.required_buses.len() as u64);
        for bus in &self.required_buses {
            hasher.write_tagged_str("bus", bus);
        }

        hasher.write_u64(self.tracks.len() as u64);
        for (key, track) in &self.tracks {
            hasher.write_tagged_str("track_key", key);
            hasher.write_tagged_str("track_id", &track.track_id);
            hasher.write_tagged_str("track_name", &track.name);
            hasher.write_f64(track.gain_db);
            hasher.write_bool(track.muted);
            hasher.write_bool(track.soloed);
            hasher.write_tagged_str("output_bus", &track.output_bus);
            hasher.write_f64(track.estimated_peak_dbfs);

            hasher.write_u64(track.sends.len() as u64);
            for (bus, level) in &track.sends {
                hasher.write_tagged_str("send_bus", bus);
                hasher.write_f64(*level);
            }

            hasher.write_u64(track.required_resources.len() as u64);
            for res in &track.required_resources {
                hasher.write_tagged_str("resource", res);
            }
        }
        hasher.finish()
    }

    pub fn with_fingerprint(mut self) -> Self {
        self.fingerprint = self.compute_fingerprint();
        self
    }

    pub fn verify_fingerprint(&self) -> Result<(), SnapshotError> {
        let expected = self.compute_fingerprint();
        if self.fingerprint != expected {
            return Err(SnapshotError::new(
                "场景指纹校验失败",
                format!(
                    "场景 '{}' 指纹不匹配：记录为 {:#018x}，实际计算为 {:#018x}",
                    self.scene_id, self.fingerprint, expected
                ),
            ));
        }
        Ok(())
    }

    pub fn validate_integrity(&self) -> Result<(), SnapshotError> {
        if self.scene_id.trim().is_empty() {
            return Err(SnapshotError::new("场景标识为空", "场景标识不能为空白字符"));
        }
        if self.title.trim().is_empty() {
            return Err(SnapshotError::new(
                "场景标题为空",
                format!("场景 '{}' 的标题不能为空白字符", self.scene_id),
            ));
        }
        if self.tracks.is_empty() {
            return Err(SnapshotError::new(
                "场景轨道为空",
                format!("场景 '{}' 至少需要包含一条轨道快照", self.scene_id),
            ));
        }
        self.transport.validate()?;
        for bus in &self.required_buses {
            if bus.trim().is_empty() {
                return Err(SnapshotError::new(
                    "总线标识为空",
                    format!("场景 '{}' 包含空白总线标识", self.scene_id),
                ));
            }
        }
        for (key, track) in &self.tracks {
            track.validate(key, &self.required_buses)?;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SnapshotError> {
        self.validate_integrity()?;
        self.verify_fingerprint()
    }

    pub fn estimate_total_peak_dbfs(&self) -> f64 {
        let any_solo = self.tracks.values().any(|t| t.soloed && !t.muted);
        let mut linear_sum = 0.0_f64;
        for track in self.tracks.values() {
            if track.muted {
                continue;
            }
            if any_solo && !track.soloed {
                continue;
            }
            let effective_db = track.estimated_peak_dbfs + track.gain_db;
            if effective_db.is_finite() && effective_db > SILENCE_FLOOR_DBFS {
                linear_sum += 10.0_f64.powf(effective_db / 20.0);
            }
        }
        if linear_sum <= 0.0 {
            SILENCE_FLOOR_DBFS
        } else {
            20.0 * linear_sum.log10()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotError {
    pub code: String,
    pub message: String,
}

impl SnapshotError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}：{}", self.code, self.message)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeEnvironment {
    pub available_resources: BTreeSet<String>,
    pub active_sample_rate_hz: u32,
    pub max_peak_budget_dbfs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreflightIssueKind {
    IntegrityViolation,
    FingerprintMismatch,
    MissingResource,
    SampleRateMismatch,
    PeakBudgetExceeded,
}

impl PreflightIssueKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::IntegrityViolation => "完整性校验失败",
            Self::FingerprintMismatch => "指纹校验失败",
            Self::MissingResource => "缺失运行资源",
            Self::SampleRateMismatch => "采样率不匹配",
            Self::PeakBudgetExceeded => "峰值预算超限",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreflightIssue {
    pub kind: PreflightIssueKind,
    pub target: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreflightReport {
    pub ready: bool,
    pub issues: Vec<PreflightIssue>,
    pub estimated_total_peak_dbfs: f64,
    pub effective_peak_budget_dbfs: f64,
    pub target_fingerprint: u64,
}

pub fn preflight_scene(snapshot: &LiveSceneSnapshot, env: &RuntimeEnvironment) -> PreflightReport {
    let mut issues = Vec::new();
    let computed_fp = snapshot.compute_fingerprint();

    if let Err(err) = snapshot.validate_integrity() {
        issues.push(PreflightIssue {
            kind: PreflightIssueKind::IntegrityViolation,
            target: snapshot.scene_id.clone(),
            message: err.to_string(),
        });
    }

    if let Err(err) = snapshot.verify_fingerprint() {
        issues.push(PreflightIssue {
            kind: PreflightIssueKind::FingerprintMismatch,
            target: snapshot.scene_id.clone(),
            message: err.to_string(),
        });
    }

    if snapshot.transport.sample_rate_hz != env.active_sample_rate_hz {
        issues.push(PreflightIssue {
            kind: PreflightIssueKind::SampleRateMismatch,
            target: snapshot.scene_id.clone(),
            message: format!(
                "场景要求采样率 {} Hz，但当前音频引擎运行于 {} Hz",
                snapshot.transport.sample_rate_hz, env.active_sample_rate_hz
            ),
        });
    }

    let mut missing_resources = BTreeMap::<String, BTreeSet<String>>::new();
    for (track_id, track) in &snapshot.tracks {
        for res in &track.required_resources {
            if !env.available_resources.contains(res) {
                missing_resources
                    .entry(res.clone())
                    .or_default()
                    .insert(track_id.clone());
            }
        }
    }
    for (res, tracks) in missing_resources {
        let track_list = tracks.into_iter().collect::<Vec<_>>().join("、");
        issues.push(PreflightIssue {
            kind: PreflightIssueKind::MissingResource,
            target: res.clone(),
            message: format!("缺少资源 '{}'（被轨道 {} 引用）", res, track_list),
        });
    }

    let estimated_peak = snapshot.estimate_total_peak_dbfs();
    let effective_budget = if snapshot.transport.peak_budget_dbfs.is_finite()
        && env.max_peak_budget_dbfs.is_finite()
    {
        snapshot
            .transport
            .peak_budget_dbfs
            .min(env.max_peak_budget_dbfs)
    } else if env.max_peak_budget_dbfs.is_finite() {
        env.max_peak_budget_dbfs
    } else {
        snapshot.transport.peak_budget_dbfs
    };

    if !effective_budget.is_finite() {
        issues.push(PreflightIssue {
            kind: PreflightIssueKind::IntegrityViolation,
            target: snapshot.scene_id.clone(),
            message: "运行环境峰值预算不是有效有限数值".to_string(),
        });
    } else if estimated_peak > effective_budget + FLOAT_EPSILON {
        issues.push(PreflightIssue {
            kind: PreflightIssueKind::PeakBudgetExceeded,
            target: snapshot.scene_id.clone(),
            message: format!(
                "场景预估总峰值 {:.2} dBFS 超出有效预算 {:.2} dBFS",
                estimated_peak, effective_budget
            ),
        });
    }

    PreflightReport {
        ready: issues.is_empty(),
        issues,
        estimated_total_peak_dbfs: estimated_peak,
        effective_peak_budget_dbfs: effective_budget,
        target_fingerprint: computed_fp,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParameterChangeKind {
    TempoBpm,
    TimeSignature,
    SampleRateHz,
    PeakBudgetDbfs,
    TrackAdded,
    TrackRemoved,
    TrackName,
    TrackGainDb,
    TrackMuted,
    TrackSoloed,
    TrackOutputBus,
    TrackEstimatedPeakDbfs,
    TrackSendAdded,
    TrackSendRemoved,
    TrackSendLevelDb,
    TrackResources,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParameterDelta {
    pub scope: String,
    pub kind: ParameterChangeKind,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneDiffSummary {
    pub from_scene_id: Option<String>,
    pub to_scene_id: String,
    pub deltas: Vec<ParameterDelta>,
    pub changed_track_count: usize,
    pub unchanged_track_count: usize,
    pub total_parameter_changes: usize,
}

impl SceneDiffSummary {
    pub fn is_noop(&self) -> bool {
        self.total_parameter_changes == 0
    }
}

pub fn compute_scene_diff(
    from: Option<&LiveSceneSnapshot>,
    to: &LiveSceneSnapshot,
) -> SceneDiffSummary {
    let mut deltas = Vec::new();
    let mut changed_tracks = BTreeSet::new();
    let mut unchanged_track_count = 0_usize;

    match from {
        None => {
            deltas.push(ParameterDelta {
                scope: "transport".to_string(),
                kind: ParameterChangeKind::TempoBpm,
                before: "无".to_string(),
                after: format!("{:.3}", to.transport.tempo_bpm),
            });
            deltas.push(ParameterDelta {
                scope: "transport".to_string(),
                kind: ParameterChangeKind::TimeSignature,
                before: "无".to_string(),
                after: to.transport.time_signature.to_string(),
            });
            deltas.push(ParameterDelta {
                scope: "transport".to_string(),
                kind: ParameterChangeKind::SampleRateHz,
                before: "无".to_string(),
                after: to.transport.sample_rate_hz.to_string(),
            });
            deltas.push(ParameterDelta {
                scope: "transport".to_string(),
                kind: ParameterChangeKind::PeakBudgetDbfs,
                before: "无".to_string(),
                after: format!("{:.3}", to.transport.peak_budget_dbfs),
            });
            for (track_id, track) in &to.tracks {
                deltas.push(ParameterDelta {
                    scope: format!("track:{track_id}"),
                    kind: ParameterChangeKind::TrackAdded,
                    before: "无".to_string(),
                    after: track.name.clone(),
                });
                changed_tracks.insert(track_id.clone());
            }
        }
        Some(prev) => {
            if !approx_eq(prev.transport.tempo_bpm, to.transport.tempo_bpm) {
                deltas.push(ParameterDelta {
                    scope: "transport".to_string(),
                    kind: ParameterChangeKind::TempoBpm,
                    before: format!("{:.3}", prev.transport.tempo_bpm),
                    after: format!("{:.3}", to.transport.tempo_bpm),
                });
            }
            if prev.transport.time_signature != to.transport.time_signature {
                deltas.push(ParameterDelta {
                    scope: "transport".to_string(),
                    kind: ParameterChangeKind::TimeSignature,
                    before: prev.transport.time_signature.to_string(),
                    after: to.transport.time_signature.to_string(),
                });
            }
            if prev.transport.sample_rate_hz != to.transport.sample_rate_hz {
                deltas.push(ParameterDelta {
                    scope: "transport".to_string(),
                    kind: ParameterChangeKind::SampleRateHz,
                    before: prev.transport.sample_rate_hz.to_string(),
                    after: to.transport.sample_rate_hz.to_string(),
                });
            }
            if !approx_eq(
                prev.transport.peak_budget_dbfs,
                to.transport.peak_budget_dbfs,
            ) {
                deltas.push(ParameterDelta {
                    scope: "transport".to_string(),
                    kind: ParameterChangeKind::PeakBudgetDbfs,
                    before: format!("{:.3}", prev.transport.peak_budget_dbfs),
                    after: format!("{:.3}", to.transport.peak_budget_dbfs),
                });
            }

            for (track_id, old_track) in &prev.tracks {
                if !to.tracks.contains_key(track_id) {
                    deltas.push(ParameterDelta {
                        scope: format!("track:{track_id}"),
                        kind: ParameterChangeKind::TrackRemoved,
                        before: old_track.name.clone(),
                        after: "无".to_string(),
                    });
                    changed_tracks.insert(track_id.clone());
                }
            }

            for (track_id, new_track) in &to.tracks {
                let scope = format!("track:{track_id}");
                let Some(old_track) = prev.tracks.get(track_id) else {
                    deltas.push(ParameterDelta {
                        scope,
                        kind: ParameterChangeKind::TrackAdded,
                        before: "无".to_string(),
                        after: new_track.name.clone(),
                    });
                    changed_tracks.insert(track_id.clone());
                    continue;
                };

                let mut track_changed = false;
                if old_track.name != new_track.name {
                    deltas.push(ParameterDelta {
                        scope: scope.clone(),
                        kind: ParameterChangeKind::TrackName,
                        before: old_track.name.clone(),
                        after: new_track.name.clone(),
                    });
                    track_changed = true;
                }
                if !approx_eq(old_track.gain_db, new_track.gain_db) {
                    deltas.push(ParameterDelta {
                        scope: scope.clone(),
                        kind: ParameterChangeKind::TrackGainDb,
                        before: format!("{:.3}", old_track.gain_db),
                        after: format!("{:.3}", new_track.gain_db),
                    });
                    track_changed = true;
                }
                if old_track.muted != new_track.muted {
                    deltas.push(ParameterDelta {
                        scope: scope.clone(),
                        kind: ParameterChangeKind::TrackMuted,
                        before: bool_zh(old_track.muted).to_string(),
                        after: bool_zh(new_track.muted).to_string(),
                    });
                    track_changed = true;
                }
                if old_track.soloed != new_track.soloed {
                    deltas.push(ParameterDelta {
                        scope: scope.clone(),
                        kind: ParameterChangeKind::TrackSoloed,
                        before: bool_zh(old_track.soloed).to_string(),
                        after: bool_zh(new_track.soloed).to_string(),
                    });
                    track_changed = true;
                }
                if old_track.output_bus != new_track.output_bus {
                    deltas.push(ParameterDelta {
                        scope: scope.clone(),
                        kind: ParameterChangeKind::TrackOutputBus,
                        before: old_track.output_bus.clone(),
                        after: new_track.output_bus.clone(),
                    });
                    track_changed = true;
                }
                if !approx_eq(old_track.estimated_peak_dbfs, new_track.estimated_peak_dbfs) {
                    deltas.push(ParameterDelta {
                        scope: scope.clone(),
                        kind: ParameterChangeKind::TrackEstimatedPeakDbfs,
                        before: format!("{:.3}", old_track.estimated_peak_dbfs),
                        after: format!("{:.3}", new_track.estimated_peak_dbfs),
                    });
                    track_changed = true;
                }

                for (bus, old_level) in &old_track.sends {
                    if !new_track.sends.contains_key(bus) {
                        deltas.push(ParameterDelta {
                            scope: format!("{scope}:send:{bus}"),
                            kind: ParameterChangeKind::TrackSendRemoved,
                            before: format!("{:.3}", old_level),
                            after: "无".to_string(),
                        });
                        track_changed = true;
                    }
                }
                for (bus, new_level) in &new_track.sends {
                    let send_scope = format!("{scope}:send:{bus}");
                    match old_track.sends.get(bus) {
                        None => {
                            deltas.push(ParameterDelta {
                                scope: send_scope,
                                kind: ParameterChangeKind::TrackSendAdded,
                                before: "无".to_string(),
                                after: format!("{:.3}", new_level),
                            });
                            track_changed = true;
                        }
                        Some(old_level) if !approx_eq(*old_level, *new_level) => {
                            deltas.push(ParameterDelta {
                                scope: send_scope,
                                kind: ParameterChangeKind::TrackSendLevelDb,
                                before: format!("{:.3}", old_level),
                                after: format!("{:.3}", new_level),
                            });
                            track_changed = true;
                        }
                        Some(_) => {}
                    }
                }

                if old_track.required_resources != new_track.required_resources {
                    let before_res = old_track
                        .required_resources
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(",");
                    let after_res = new_track
                        .required_resources
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(",");
                    deltas.push(ParameterDelta {
                        scope,
                        kind: ParameterChangeKind::TrackResources,
                        before: before_res,
                        after: after_res,
                    });
                    track_changed = true;
                }

                if track_changed {
                    changed_tracks.insert(track_id.clone());
                } else {
                    unchanged_track_count += 1;
                }
            }
        }
    }

    let total_parameter_changes = deltas.len();
    SceneDiffSummary {
        from_scene_id: from.map(|s| s.scene_id.clone()),
        to_scene_id: to.scene_id.clone(),
        deltas,
        changed_track_count: changed_tracks.len(),
        unchanged_track_count,
        total_parameter_changes,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwitchOutcome {
    pub active_scene_id: String,
    pub active_fingerprint: u64,
    pub diff: SceneDiffSummary,
    pub rolled_back: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SwitchError {
    PreflightRejected(PreflightReport),
    NoSafeSceneAvailable(SnapshotError),
}

impl fmt::Display for SwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PreflightRejected(report) => {
                let reasons = report
                    .issues
                    .iter()
                    .map(|i| format!("[{}] {}", i.kind.label_zh(), i.message))
                    .collect::<Vec<_>>()
                    .join("；");
                write!(f, "场景切换预检未通过：{}", reasons)
            }
            Self::NoSafeSceneAvailable(err) => write!(f, "{}", err),
        }
    }
}

#[derive(Debug, Clone)]
pub struct LiveSceneController {
    environment: RuntimeEnvironment,
    current_scene: Option<LiveSceneSnapshot>,
    previous_safe_scene: Option<LiveSceneSnapshot>,
}

impl LiveSceneController {
    pub fn new(environment: RuntimeEnvironment) -> Self {
        Self {
            environment,
            current_scene: None,
            previous_safe_scene: None,
        }
    }

    pub fn environment(&self) -> &RuntimeEnvironment {
        &self.environment
    }

    pub fn set_environment(&mut self, environment: RuntimeEnvironment) {
        self.environment = environment;
    }

    pub fn current_scene(&self) -> Option<&LiveSceneSnapshot> {
        self.current_scene.as_ref()
    }

    pub fn previous_safe_scene(&self) -> Option<&LiveSceneSnapshot> {
        self.previous_safe_scene.as_ref()
    }

    pub fn switch_to(&mut self, target: LiveSceneSnapshot) -> Result<SwitchOutcome, SwitchError> {
        let report = preflight_scene(&target, &self.environment);
        if !report.ready {
            return Err(SwitchError::PreflightRejected(report));
        }

        let diff = compute_scene_diff(self.current_scene.as_ref(), &target);
        let outcome = SwitchOutcome {
            active_scene_id: target.scene_id.clone(),
            active_fingerprint: target.fingerprint,
            diff,
            rolled_back: false,
        };

        if let Some(prev) = self.current_scene.take() {
            self.previous_safe_scene = Some(prev);
        }
        self.current_scene = Some(target);
        Ok(outcome)
    }

    pub fn rollback_last_safe(&mut self) -> Result<SwitchOutcome, SwitchError> {
        let Some(safe_scene) = self.previous_safe_scene.take() else {
            return Err(SwitchError::NoSafeSceneAvailable(SnapshotError::new(
                "无可用回退场景",
                "当前不存在上一安全场景可供回退",
            )));
        };

        let diff = compute_scene_diff(self.current_scene.as_ref(), &safe_scene);
        let outcome = SwitchOutcome {
            active_scene_id: safe_scene.scene_id.clone(),
            active_fingerprint: safe_scene.fingerprint,
            diff,
            rolled_back: true,
        };
        self.current_scene = Some(safe_scene);
        Ok(outcome)
    }
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV1A_OFFSET_BASIS,
        }
    }

    fn write_byte(&mut self, byte: u8) {
        self.state ^= u64::from(byte);
        self.state = self.state.wrapping_mul(FNV1A_PRIME);
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_byte(*byte);
        }
    }

    fn write_bool(&mut self, value: bool) {
        self.write_byte(u8::from(value));
    }

    fn write_u8(&mut self, value: u8) {
        self.write_byte(value);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_f64(&mut self, value: f64) {
        let canonical = if value == 0.0 { 0.0_f64 } else { value };
        self.write_bytes(&canonical.to_bits().to_le_bytes());
    }

    fn write_tagged_str(&mut self, tag: &str, value: &str) {
        self.write_u64(tag.len() as u64);
        self.write_bytes(tag.as_bytes());
        self.write_u64(value.len() as u64);
        self.write_bytes(value.as_bytes());
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

fn approx_eq(a: f64, b: f64) -> bool {
    (a - b).abs() <= FLOAT_EPSILON
}

fn bool_zh(value: bool) -> &'static str {
    if value { "开启" } else { "关闭" }
}

#[cfg(test)]
mod tests;
