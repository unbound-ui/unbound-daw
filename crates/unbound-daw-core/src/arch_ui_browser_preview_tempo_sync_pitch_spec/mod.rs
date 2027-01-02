use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TempoSyncMode {
    Free,
    ProjectTempo,
    HalfTime,
    DoubleTime,
    AutoMatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaunchQuantize {
    Immediate,
    NextBeat,
    NextHalfBar,
    NextBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchPreviewMode {
    Original,
    KeyMatch,
    ManualSemitones,
    FollowRootNote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StretchAlgorithm {
    Varispeed,
    ElastiquePro,
    TransientBeats,
    ComplexSmooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreviewTransportState {
    Stopped,
    Armed,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreviewWarning {
    MissingAssetTempoFallbackFree,
    MissingAssetKeyFallbackOriginal,
    MissingProjectKeyFallbackOriginal,
    MissingRootNoteFallbackOriginal,
    StretchRatioClamped,
    PitchShiftClamped,
    VarispeedCouplesPitchAndTempo,
    LoopCrossfadeClamped,
    QuantizeIgnoredWhileStopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewError {
    InvalidPolicy(String),
    InvalidProjectContext(String),
    InvalidAsset(String),
    AssetNotFound(String),
    InvalidRequest(String),
    RegistryCapacityExceeded {
        limit: usize,
    },
    DuplicateAsset(String),
    NoActivePreview,
    InvalidStateTransition {
        current: PreviewTransportState,
        target: PreviewTransportState,
    },
}

impl fmt::Display for PreviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "试听策略配置无效：{}", msg),
            Self::InvalidProjectContext(msg) => write!(f, "工程音乐上下文无效：{}", msg),
            Self::InvalidAsset(msg) => write!(f, "媒体试听素材元数据无效：{}", msg),
            Self::AssetNotFound(id) => write!(f, "未找到指定的媒体试听素材：{}", id),
            Self::InvalidRequest(msg) => write!(f, "试听请求参数无效：{}", msg),
            Self::RegistryCapacityExceeded { limit } => {
                write!(f, "媒体试听索引已达到上限：{}", limit)
            }
            Self::DuplicateAsset(id) => write!(f, "媒体试听素材标识重复：{}", id),
            Self::NoActivePreview => write!(f, "当前没有正在进行或待命的试听任务"),
            Self::InvalidStateTransition { current, target } => {
                write!(f, "非法的试听状态迁移：{:?} -> {:?}", current, target)
            }
        }
    }
}

impl std::error::Error for PreviewError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioKey {
    pub root_pitch_class: u8,
    pub is_minor: bool,
}

impl AudioKey {
    pub fn new(root_pitch_class: u8, is_minor: bool) -> Result<Self, PreviewError> {
        if root_pitch_class >= 12 {
            return Err(PreviewError::InvalidAsset(format!(
                "调性主音音级超出 0..=11 范围：{}",
                root_pitch_class
            )));
        }
        Ok(Self {
            root_pitch_class,
            is_minor,
        })
    }

    pub fn is_valid(&self) -> bool {
        self.root_pitch_class < 12
    }

    pub fn relative_major_root(&self) -> u8 {
        if self.is_minor {
            (self.root_pitch_class + 3) % 12
        } else {
            self.root_pitch_class % 12
        }
    }

    pub fn shortest_semitone_delta(&self, target: Self) -> i8 {
        if self.is_minor == target.is_minor {
            shortest_pitch_class_delta(self.root_pitch_class, target.root_pitch_class)
        } else {
            shortest_pitch_class_delta(self.relative_major_root(), target.relative_major_root())
        }
    }

    pub fn key_name(&self) -> String {
        let names = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let idx = usize::from(self.root_pitch_class % 12);
        let mode = if self.is_minor { " Minor" } else { " Major" };
        format!("{}{}", names[idx], mode)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaPreviewAsset {
    pub asset_id: String,
    pub title: String,
    pub duration_secs: f64,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub detected_bpm: Option<f64>,
    pub detected_key: Option<AudioKey>,
    pub is_loop: bool,
    pub beats_per_bar: u8,
    pub source_root_note: Option<u8>,
    pub preview_gain_db: f64,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectMusicalContext {
    pub bpm: f64,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub key: Option<AudioKey>,
    pub target_root_note: Option<u8>,
    pub transport_playing: bool,
    pub current_beat: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewPolicy {
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub max_pitch_shift_semitones: i8,
    pub auto_match_low_threshold: f64,
    pub auto_match_high_threshold: f64,
    pub default_loop_crossfade_ms: f64,
    pub max_loop_crossfade_ms: f64,
    pub min_preview_gain_db: f64,
    pub max_preview_gain_db: f64,
    pub max_queued_assets: usize,
    pub default_stretch_algorithm: StretchAlgorithm,
    pub default_quantize: LaunchQuantize,
}

impl Default for PreviewPolicy {
    fn default() -> Self {
        Self {
            min_stretch_ratio: 0.25,
            max_stretch_ratio: 4.0,
            max_pitch_shift_semitones: 24,
            auto_match_low_threshold: 0.70,
            auto_match_high_threshold: 1.45,
            default_loop_crossfade_ms: 8.0,
            max_loop_crossfade_ms: 250.0,
            min_preview_gain_db: -60.0,
            max_preview_gain_db: 12.0,
            max_queued_assets: 128,
            default_stretch_algorithm: StretchAlgorithm::ElastiquePro,
            default_quantize: LaunchQuantize::NextBeat,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewRequest {
    pub asset_id: String,
    pub sync_mode: TempoSyncMode,
    pub pitch_mode: PitchPreviewMode,
    pub manual_semitones: i8,
    pub manual_fine_cents: i16,
    pub quantize: Option<LaunchQuantize>,
    pub stretch_algorithm: Option<StretchAlgorithm>,
    pub loop_enabled: bool,
    pub override_gain_db: Option<f64>,
    pub start_offset_beats: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewPlan {
    pub asset_id: String,
    pub effective_bpm: f64,
    pub stretch_ratio: f64,
    pub effective_duration_secs: f64,
    pub pitch_shift_semitones: i8,
    pub fine_tune_cents: i16,
    pub pitch_ratio: f64,
    pub stretch_algorithm: StretchAlgorithm,
    pub launch_quantize: LaunchQuantize,
    pub scheduled_start_beat: f64,
    pub wait_beats: f64,
    pub loop_enabled: bool,
    pub loop_crossfade_ms: f64,
    pub effective_gain_db: f64,
    pub effective_gain_linear: f64,
    pub auto_octave_adjustment: i8,
    pub warnings: Vec<PreviewWarning>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewSessionSnapshot {
    pub transport_state: PreviewTransportState,
    pub active_plan: Option<PreviewPlan>,
    pub last_requested_asset_id: Option<String>,
    pub revision: u64,
}

#[derive(Debug, Clone)]
pub struct BrowserPreviewEngine {
    policy: PreviewPolicy,
    assets: BTreeMap<String, MediaPreviewAsset>,
    plans_by_asset: BTreeMap<String, PreviewPlan>,
    history: Vec<String>,
    transport_state: PreviewTransportState,
    active_plan: Option<PreviewPlan>,
    revision: u64,
}

impl BrowserPreviewEngine {
    pub fn new(policy: PreviewPolicy) -> Result<Self, PreviewError> {
        validate_policy(&policy)?;
        Ok(Self {
            policy,
            assets: BTreeMap::new(),
            plans_by_asset: BTreeMap::new(),
            history: Vec::new(),
            transport_state: PreviewTransportState::Stopped,
            active_plan: None,
            revision: 0,
        })
    }

    pub fn policy(&self) -> &PreviewPolicy {
        &self.policy
    }

    pub fn register_asset(&mut self, asset: MediaPreviewAsset) -> Result<(), PreviewError> {
        validate_asset(&asset)?;
        if self.assets.contains_key(&asset.asset_id) {
            return Err(PreviewError::DuplicateAsset(asset.asset_id));
        }
        if self.assets.len() >= self.policy.max_queued_assets {
            return Err(PreviewError::RegistryCapacityExceeded {
                limit: self.policy.max_queued_assets,
            });
        }
        self.assets.insert(asset.asset_id.clone(), asset);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn remove_asset(&mut self, asset_id: &str) -> Result<MediaPreviewAsset, PreviewError> {
        let removed = self
            .assets
            .remove(asset_id)
            .ok_or_else(|| PreviewError::AssetNotFound(asset_id.to_string()))?;
        self.plans_by_asset.remove(asset_id);
        if self
            .active_plan
            .as_ref()
            .is_some_and(|plan| plan.asset_id == asset_id)
        {
            self.active_plan = None;
            self.transport_state = PreviewTransportState::Stopped;
        }
        self.revision = self.revision.saturating_add(1);
        Ok(removed)
    }

    pub fn get_asset(&self, asset_id: &str) -> Option<&MediaPreviewAsset> {
        self.assets.get(asset_id)
    }

    pub fn asset_count(&self) -> usize {
        self.assets.len()
    }

    pub fn filter_assets_by_tag(&self, tag: &str) -> Vec<&MediaPreviewAsset> {
        self.assets
            .values()
            .filter(|asset| asset.tags.contains(tag))
            .collect()
    }

    pub fn filter_assets_by_bpm_range(
        &self,
        min_bpm: f64,
        max_bpm: f64,
    ) -> Vec<&MediaPreviewAsset> {
        if !min_bpm.is_finite() || !max_bpm.is_finite() || min_bpm > max_bpm {
            return Vec::new();
        }
        self.assets
            .values()
            .filter(|asset| {
                asset
                    .detected_bpm
                    .is_some_and(|bpm| bpm >= min_bpm && bpm <= max_bpm)
            })
            .collect()
    }

    pub fn compute_plan(
        &self,
        project: &ProjectMusicalContext,
        request: &PreviewRequest,
    ) -> Result<PreviewPlan, PreviewError> {
        validate_project_context(project)?;
        validate_request(request)?;
        let asset = self
            .assets
            .get(&request.asset_id)
            .ok_or_else(|| PreviewError::AssetNotFound(request.asset_id.clone()))?;
        build_preview_plan(&self.policy, asset, project, request)
    }

    pub fn arm_or_play(
        &mut self,
        project: &ProjectMusicalContext,
        request: &PreviewRequest,
    ) -> Result<PreviewPlan, PreviewError> {
        let plan = self.compute_plan(project, request)?;
        let next_state = if plan.wait_beats > 0.0 {
            PreviewTransportState::Armed
        } else {
            PreviewTransportState::Playing
        };
        self.plans_by_asset
            .insert(plan.asset_id.clone(), plan.clone());
        self.history.push(plan.asset_id.clone());
        self.active_plan = Some(plan.clone());
        self.transport_state = next_state;
        self.revision = self.revision.saturating_add(1);
        Ok(plan)
    }

    pub fn promote_armed_to_playing(&mut self, current_beat: f64) -> Result<bool, PreviewError> {
        if !current_beat.is_finite() || current_beat < 0.0 {
            return Err(PreviewError::InvalidProjectContext(
                "当前拍号必须为非负有限数值".to_string(),
            ));
        }
        if self.transport_state != PreviewTransportState::Armed {
            return Ok(false);
        }
        let Some(plan) = self.active_plan.as_ref() else {
            return Err(PreviewError::NoActivePreview);
        };
        if current_beat + 1e-9 >= plan.scheduled_start_beat {
            self.transport_state = PreviewTransportState::Playing;
            self.revision = self.revision.saturating_add(1);
            return Ok(true);
        }
        Ok(false)
    }

    pub fn pause(&mut self) -> Result<(), PreviewError> {
        if self.active_plan.is_none() {
            return Err(PreviewError::NoActivePreview);
        }
        if self.transport_state != PreviewTransportState::Playing {
            return Err(PreviewError::InvalidStateTransition {
                current: self.transport_state,
                target: PreviewTransportState::Paused,
            });
        }
        self.transport_state = PreviewTransportState::Paused;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn resume(&mut self) -> Result<(), PreviewError> {
        if self.active_plan.is_none() {
            return Err(PreviewError::NoActivePreview);
        }
        if self.transport_state != PreviewTransportState::Paused {
            return Err(PreviewError::InvalidStateTransition {
                current: self.transport_state,
                target: PreviewTransportState::Playing,
            });
        }
        self.transport_state = PreviewTransportState::Playing;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), PreviewError> {
        if self.transport_state == PreviewTransportState::Stopped && self.active_plan.is_none() {
            return Err(PreviewError::NoActivePreview);
        }
        self.transport_state = PreviewTransportState::Stopped;
        self.active_plan = None;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn snapshot(&self) -> PreviewSessionSnapshot {
        PreviewSessionSnapshot {
            transport_state: self.transport_state,
            active_plan: self.active_plan.clone(),
            last_requested_asset_id: self.history.last().cloned(),
            revision: self.revision,
        }
    }

    pub fn history(&self) -> &[String] {
        &self.history
    }

    pub fn cached_plan(&self, asset_id: &str) -> Option<&PreviewPlan> {
        self.plans_by_asset.get(asset_id)
    }

    pub fn clear_cache(&mut self) {
        self.plans_by_asset.clear();
        self.revision = self.revision.saturating_add(1);
    }
}

pub fn validate_policy(policy: &PreviewPolicy) -> Result<(), PreviewError> {
    if !policy.min_stretch_ratio.is_finite()
        || !policy.max_stretch_ratio.is_finite()
        || policy.min_stretch_ratio <= 0.0
        || policy.min_stretch_ratio >= policy.max_stretch_ratio
    {
        return Err(PreviewError::InvalidPolicy(
            "伸缩倍率上下限必须为正有限数值且下限小于上限".to_string(),
        ));
    }
    if policy.max_pitch_shift_semitones <= 0 || policy.max_pitch_shift_semitones > 48 {
        return Err(PreviewError::InvalidPolicy(
            "最大半音移调限制必须在 1..=48 范围内".to_string(),
        ));
    }
    if !policy.auto_match_low_threshold.is_finite()
        || !policy.auto_match_high_threshold.is_finite()
        || policy.auto_match_low_threshold <= 0.0
        || policy.auto_match_low_threshold >= policy.auto_match_high_threshold
    {
        return Err(PreviewError::InvalidPolicy(
            "智能倍半速对齐阈值必须为正有限数值且低阈值小于高阈值".to_string(),
        ));
    }
    if !policy.default_loop_crossfade_ms.is_finite()
        || !policy.max_loop_crossfade_ms.is_finite()
        || policy.default_loop_crossfade_ms < 0.0
        || policy.max_loop_crossfade_ms <= 0.0
        || policy.default_loop_crossfade_ms > policy.max_loop_crossfade_ms
    {
        return Err(PreviewError::InvalidPolicy(
            "循环交叉淡化时间配置无效".to_string(),
        ));
    }
    if !policy.min_preview_gain_db.is_finite()
        || !policy.max_preview_gain_db.is_finite()
        || policy.min_preview_gain_db >= policy.max_preview_gain_db
    {
        return Err(PreviewError::InvalidPolicy(
            "试听增益上下限必须为有限数值且下限小于上限".to_string(),
        ));
    }
    if policy.max_queued_assets == 0 {
        return Err(PreviewError::InvalidPolicy(
            "试听索引容量上限必须大于 0".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_project_context(project: &ProjectMusicalContext) -> Result<(), PreviewError> {
    if !project.bpm.is_finite() || project.bpm < 20.0 || project.bpm > 999.0 {
        return Err(PreviewError::InvalidProjectContext(
            "工程速度必须处于 20.0..=999.0 BPM 范围内".to_string(),
        ));
    }
    if project.time_sig_numerator == 0 || project.time_sig_numerator > 32 {
        return Err(PreviewError::InvalidProjectContext(
            "拍号分子必须处于 1..=32 范围内".to_string(),
        ));
    }
    if !matches!(project.time_sig_denominator, 1 | 2 | 4 | 8 | 16 | 32) {
        return Err(PreviewError::InvalidProjectContext(
            "拍号分母必须为 1、2、4、8、16 或 32".to_string(),
        ));
    }
    if let Some(key) = project.key
        && !key.is_valid()
    {
        return Err(PreviewError::InvalidProjectContext(
            "工程调性主音音级超出 0..=11 范围".to_string(),
        ));
    }
    if let Some(note) = project.target_root_note
        && note > 127
    {
        return Err(PreviewError::InvalidProjectContext(
            "工程目标根音 MIDI 编号超出 0..=127 范围".to_string(),
        ));
    }
    if !project.current_beat.is_finite() || project.current_beat < 0.0 {
        return Err(PreviewError::InvalidProjectContext(
            "当前工程拍号必须为非负有限数值".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_asset(asset: &MediaPreviewAsset) -> Result<(), PreviewError> {
    if asset.asset_id.trim().is_empty() {
        return Err(PreviewError::InvalidAsset("素材标识不能为空".to_string()));
    }
    if asset.title.trim().is_empty() {
        return Err(PreviewError::InvalidAsset("素材标题不能为空".to_string()));
    }
    if !asset.duration_secs.is_finite() || asset.duration_secs <= 0.0 {
        return Err(PreviewError::InvalidAsset(
            "素材时长必须为正有限数值".to_string(),
        ));
    }
    if asset.sample_rate_hz == 0 {
        return Err(PreviewError::InvalidAsset(
            "素材采样率必须大于 0 Hz".to_string(),
        ));
    }
    if asset.channels == 0 || asset.channels > 64 {
        return Err(PreviewError::InvalidAsset(
            "素材声道数必须处于 1..=64 范围内".to_string(),
        ));
    }
    if let Some(bpm) = asset.detected_bpm
        && (!bpm.is_finite() || bpm < 20.0 || bpm > 999.0)
    {
        return Err(PreviewError::InvalidAsset(
            "素材检测速度必须处于 20.0..=999.0 BPM 范围内".to_string(),
        ));
    }
    if let Some(key) = asset.detected_key
        && !key.is_valid()
    {
        return Err(PreviewError::InvalidAsset(
            "素材检测调性主音音级超出 0..=11 范围".to_string(),
        ));
    }
    if asset.beats_per_bar == 0 || asset.beats_per_bar > 32 {
        return Err(PreviewError::InvalidAsset(
            "素材每小节拍数必须处于 1..=32 范围内".to_string(),
        ));
    }
    if let Some(note) = asset.source_root_note
        && note > 127
    {
        return Err(PreviewError::InvalidAsset(
            "素材根音 MIDI 编号超出 0..=127 范围".to_string(),
        ));
    }
    if !asset.preview_gain_db.is_finite() {
        return Err(PreviewError::InvalidAsset(
            "素材默认试听增益必须为有限数值".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_request(request: &PreviewRequest) -> Result<(), PreviewError> {
    if request.asset_id.trim().is_empty() {
        return Err(PreviewError::InvalidRequest(
            "请求素材标识不能为空".to_string(),
        ));
    }
    if request.manual_fine_cents < -100 || request.manual_fine_cents > 100 {
        return Err(PreviewError::InvalidRequest(
            "微调音分必须处于 -100..=100 范围内".to_string(),
        ));
    }
    if !request.start_offset_beats.is_finite() || request.start_offset_beats < 0.0 {
        return Err(PreviewError::InvalidRequest(
            "起始偏移拍数必须为非负有限数值".to_string(),
        ));
    }
    if let Some(gain) = request.override_gain_db
        && !gain.is_finite()
    {
        return Err(PreviewError::InvalidRequest(
            "覆盖试听增益必须为有限数值".to_string(),
        ));
    }
    Ok(())
}

pub fn shortest_pitch_class_delta(from: u8, to: u8) -> i8 {
    let f = i16::from(from % 12);
    let t = i16::from(to % 12);
    let raw = (t - f).rem_euclid(12);
    if raw > 6 { (raw - 12) as i8 } else { raw as i8 }
}

pub fn compute_pitch_ratio(semitones: i8, fine_cents: i16) -> f64 {
    let total_semitones = f64::from(semitones) + f64::from(fine_cents) / 100.0;
    2.0_f64.powf(total_semitones / 12.0)
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn compute_stretch_ratio(
    asset_bpm: f64,
    project_bpm: f64,
    mode: TempoSyncMode,
    policy: &PreviewPolicy,
) -> (f64, i8, bool) {
    let base_ratio = project_bpm / asset_bpm;
    let (raw_ratio, octave_adj) = match mode {
        TempoSyncMode::Free => (1.0, 0),
        TempoSyncMode::ProjectTempo => (base_ratio, 0),
        TempoSyncMode::HalfTime => (base_ratio * 0.5, -1),
        TempoSyncMode::DoubleTime => (base_ratio * 2.0, 1),
        TempoSyncMode::AutoMatch => {
            if base_ratio < policy.auto_match_low_threshold {
                (base_ratio * 2.0, 1)
            } else if base_ratio > policy.auto_match_high_threshold {
                (base_ratio * 0.5, -1)
            } else {
                (base_ratio, 0)
            }
        }
    };
    let clamped = raw_ratio.clamp(policy.min_stretch_ratio, policy.max_stretch_ratio);
    let was_clamped = (clamped - raw_ratio).abs() > 1e-12;
    (clamped, octave_adj, was_clamped)
}

pub fn compute_scheduled_start_beat(
    current_beat: f64,
    beats_per_bar: u8,
    quantize: LaunchQuantize,
    transport_playing: bool,
) -> (f64, f64, bool) {
    if !transport_playing {
        return (current_beat, 0.0, quantize != LaunchQuantize::Immediate);
    }
    let bar = f64::from(beats_per_bar.max(1));
    let half_bar = (bar * 0.5).max(1.0);
    let grid = match quantize {
        LaunchQuantize::Immediate => return (current_beat, 0.0, false),
        LaunchQuantize::NextBeat => 1.0,
        LaunchQuantize::NextHalfBar => half_bar,
        LaunchQuantize::NextBar => bar,
    };
    let next_index = (current_beat / grid).ceil();
    let scheduled = next_index * grid;
    let wait = (scheduled - current_beat).max(0.0);
    (scheduled, wait, false)
}

fn build_preview_plan(
    policy: &PreviewPolicy,
    asset: &MediaPreviewAsset,
    project: &ProjectMusicalContext,
    request: &PreviewRequest,
) -> Result<PreviewPlan, PreviewError> {
    let mut warnings = Vec::new();
    let stretch_algorithm = request
        .stretch_algorithm
        .unwrap_or(policy.default_stretch_algorithm);
    let launch_quantize = request.quantize.unwrap_or(policy.default_quantize);

    let (stretch_ratio, auto_octave_adjustment, effective_bpm) = match request.sync_mode {
        TempoSyncMode::Free => (1.0, 0, asset.detected_bpm.unwrap_or(project.bpm)),
        mode => match asset.detected_bpm {
            Some(asset_bpm) => {
                let (ratio, oct, clamped) =
                    compute_stretch_ratio(asset_bpm, project.bpm, mode, policy);
                if clamped {
                    warnings.push(PreviewWarning::StretchRatioClamped);
                }
                (ratio, oct, asset_bpm * ratio)
            }
            None => {
                warnings.push(PreviewWarning::MissingAssetTempoFallbackFree);
                (1.0, 0, project.bpm)
            }
        },
    };

    let raw_semitones = match request.pitch_mode {
        PitchPreviewMode::Original => 0,
        PitchPreviewMode::ManualSemitones => request.manual_semitones,
        PitchPreviewMode::KeyMatch => match (asset.detected_key, project.key) {
            (Some(asset_key), Some(project_key)) => asset_key.shortest_semitone_delta(project_key),
            (None, _) => {
                warnings.push(PreviewWarning::MissingAssetKeyFallbackOriginal);
                0
            }
            (Some(_), None) => {
                warnings.push(PreviewWarning::MissingProjectKeyFallbackOriginal);
                0
            }
        },
        PitchPreviewMode::FollowRootNote => {
            match (asset.source_root_note, project.target_root_note) {
                (Some(src), Some(dst)) => {
                    let delta = i16::from(dst) - i16::from(src);
                    delta.clamp(i16::from(i8::MIN), i16::from(i8::MAX)) as i8
                }
                _ => {
                    warnings.push(PreviewWarning::MissingRootNoteFallbackOriginal);
                    0
                }
            }
        }
    };

    let (pitch_shift_semitones, fine_tune_cents) =
        if stretch_algorithm == StretchAlgorithm::Varispeed {
            if (stretch_ratio - 1.0).abs() > 1e-9 {
                warnings.push(PreviewWarning::VarispeedCouplesPitchAndTempo);
            }
            let coupled_total_semitones = 12.0 * stretch_ratio.log2();
            let rounded_semi = coupled_total_semitones.round();
            let remainder_cents = ((coupled_total_semitones - rounded_semi) * 100.0).round();
            let max_s = f64::from(policy.max_pitch_shift_semitones);
            let clamped_semi = rounded_semi.clamp(-max_s, max_s);
            if (clamped_semi - rounded_semi).abs() > 1e-9 {
                warnings.push(PreviewWarning::PitchShiftClamped);
            }
            (
                clamped_semi as i8,
                remainder_cents.clamp(-100.0, 100.0) as i16,
            )
        } else {
            let max_s = policy.max_pitch_shift_semitones;
            let clamped_semi = raw_semitones.clamp(-max_s, max_s);
            if clamped_semi != raw_semitones {
                warnings.push(PreviewWarning::PitchShiftClamped);
            }
            (clamped_semi, request.manual_fine_cents)
        };

    let pitch_ratio = compute_pitch_ratio(pitch_shift_semitones, fine_tune_cents);
    let effective_duration_secs = asset.duration_secs / stretch_ratio;

    let (scheduled_start_beat, wait_beats, quantize_ignored) = compute_scheduled_start_beat(
        project.current_beat,
        project.time_sig_numerator,
        launch_quantize,
        project.transport_playing,
    );
    if quantize_ignored {
        warnings.push(PreviewWarning::QuantizeIgnoredWhileStopped);
    }

    let loop_crossfade_ms = if request.loop_enabled {
        let max_from_duration = effective_duration_secs * 1000.0 * 0.25;
        let cap = policy.max_loop_crossfade_ms.min(max_from_duration);
        let clamped = policy.default_loop_crossfade_ms.clamp(0.0, cap);
        if (clamped - policy.default_loop_crossfade_ms).abs() > 1e-9 {
            warnings.push(PreviewWarning::LoopCrossfadeClamped);
        }
        clamped
    } else {
        0.0
    };

    let raw_gain = request.override_gain_db.unwrap_or(asset.preview_gain_db);
    let effective_gain_db = raw_gain.clamp(policy.min_preview_gain_db, policy.max_preview_gain_db);
    let effective_gain_linear = db_to_linear(effective_gain_db);

    Ok(PreviewPlan {
        asset_id: asset.asset_id.clone(),
        effective_bpm,
        stretch_ratio,
        effective_duration_secs,
        pitch_shift_semitones,
        fine_tune_cents,
        pitch_ratio,
        stretch_algorithm,
        launch_quantize,
        scheduled_start_beat,
        wait_beats,
        loop_enabled: request.loop_enabled,
        loop_crossfade_ms,
        effective_gain_db,
        effective_gain_linear,
        auto_octave_adjustment,
        warnings,
    })
}

#[cfg(test)]
mod tests;
