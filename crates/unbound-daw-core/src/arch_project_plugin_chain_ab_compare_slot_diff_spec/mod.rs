use core::f64::consts::{FRAC_PI_2, PI};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CROSSFADE_MS: f64 = 1.0;
const MAX_CROSSFADE_MS: f64 = 500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompareSlot {
    A,
    B,
    C,
    D,
}

impl CompareSlot {
    #[must_use]
    pub fn all() -> [CompareSlot; 4] {
        [
            CompareSlot::A,
            CompareSlot::B,
            CompareSlot::C,
            CompareSlot::D,
        ]
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            CompareSlot::A => "A",
            CompareSlot::B => "B",
            CompareSlot::C => "C",
            CompareSlot::D => "D",
        }
    }

    #[must_use]
    pub fn index(self) -> usize {
        match self {
            CompareSlot::A => 0,
            CompareSlot::B => 1,
            CompareSlot::C => 2,
            CompareSlot::D => 3,
        }
    }

    #[must_use]
    pub fn next_cycle(self) -> CompareSlot {
        match self {
            CompareSlot::A => CompareSlot::B,
            CompareSlot::B => CompareSlot::C,
            CompareSlot::C => CompareSlot::D,
            CompareSlot::D => CompareSlot::A,
        }
    }
}

impl fmt::Display for CompareSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassLatencyPolicy {
    ZeroWhenBypassed,
    PreservePdcWhenBypassed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LoudnessMatchMode {
    Disabled,
    MatchSourceSlot,
    MatchReferenceLufs(f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    EqualPower,
    Linear,
    RaisedCosine,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SlotCompareError {
    EmptySlot(CompareSlot),
    LockedSlot(CompareSlot),
    SameSlotOperation(CompareSlot),
    InvalidPluginId,
    DuplicatePluginId(String),
    InvalidParamName(String),
    InvalidParamRange {
        plugin_id: String,
        param_name: String,
        min: f64,
        max: f64,
    },
    NonFiniteValue {
        context: String,
    },
    InvalidWetDryMix {
        plugin_id: String,
        mix: f64,
    },
    InvalidSampleRate(u32),
    InvalidCrossfadeDurationMs(f64),
    InvalidLoudnessBounds {
        min_gain_db: f64,
        max_gain_db: f64,
    },
    InvalidTolerance(f64),
    InvalidBlockLength {
        source_len: usize,
        target_len: usize,
    },
    EmptyAudioBlock,
}

impl fmt::Display for SlotCompareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SlotCompareError::EmptySlot(slot) => {
                write!(f, "对比槽位 {} 尚未保存快照", slot.label())
            }
            SlotCompareError::LockedSlot(slot) => {
                write!(f, "对比槽位 {} 已锁定，无法覆盖、交换或清空", slot.label())
            }
            SlotCompareError::SameSlotOperation(slot) => {
                write!(f, "源槽位与目标槽位均为 {}，无需执行该操作", slot.label())
            }
            SlotCompareError::InvalidPluginId => {
                write!(f, "插件实例标识不能为空白字符串")
            }
            SlotCompareError::DuplicatePluginId(id) => {
                write!(f, "效果链中存在重复的插件实例标识：{}", id)
            }
            SlotCompareError::InvalidParamName(plugin_id) => {
                write!(f, "插件 {} 中存在空白参数名称", plugin_id)
            }
            SlotCompareError::InvalidParamRange {
                plugin_id,
                param_name,
                min,
                max,
            } => {
                write!(
                    f,
                    "插件 {} 参数 {} 的取值范围非法：[{}, {}]",
                    plugin_id, param_name, min, max
                )
            }
            SlotCompareError::NonFiniteValue { context } => {
                write!(f, "检测到非有限数值（NaN 或无穷大）：{}", context)
            }
            SlotCompareError::InvalidWetDryMix { plugin_id, mix } => {
                write!(
                    f,
                    "插件 {} 的干湿比 {:.4} 超出允许范围 [0.0, 1.0]",
                    plugin_id, mix
                )
            }
            SlotCompareError::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {} Hz 非法，必须在 {} 至 {} Hz 之间",
                    rate, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            SlotCompareError::InvalidCrossfadeDurationMs(ms) => {
                write!(
                    f,
                    "交叉淡化时长 {:.3} ms 非法，必须在 {:.1} 至 {:.1} ms 之间",
                    ms, MIN_CROSSFADE_MS, MAX_CROSSFADE_MS
                )
            }
            SlotCompareError::InvalidLoudnessBounds {
                min_gain_db,
                max_gain_db,
            } => {
                write!(
                    f,
                    "响度补偿增益范围非法：最小 {:.2} dB 大于最大 {:.2} dB",
                    min_gain_db, max_gain_db
                )
            }
            SlotCompareError::InvalidTolerance(eps) => {
                write!(f, "差异比对容差 {} 必须为非负有限数值", eps)
            }
            SlotCompareError::InvalidBlockLength {
                source_len,
                target_len,
            } => {
                write!(
                    f,
                    "交叉淡化音频块长度不一致：源 {} 采样，目标 {} 采样",
                    source_len, target_len
                )
            }
            SlotCompareError::EmptyAudioBlock => {
                write!(f, "交叉淡化音频处理块不能为空")
            }
        }
    }
}

impl Error for SlotCompareError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginParamSnapshot {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub unit: String,
}

impl PluginParamSnapshot {
    #[must_use]
    pub fn new(value: f64, min: f64, max: f64, unit: impl Into<String>) -> Self {
        Self {
            value,
            min,
            max,
            unit: unit.into(),
        }
    }

    pub fn validate(&self, plugin_id: &str, param_name: &str) -> Result<(), SlotCompareError> {
        if !self.value.is_finite() || !self.min.is_finite() || !self.max.is_finite() {
            return Err(SlotCompareError::NonFiniteValue {
                context: format!("插件 {} 参数 {}", plugin_id, param_name),
            });
        }
        if self.min > self.max {
            return Err(SlotCompareError::InvalidParamRange {
                plugin_id: plugin_id.to_owned(),
                param_name: param_name.to_owned(),
                min: self.min,
                max: self.max,
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn normalized(&self) -> f64 {
        let span = self.max - self.min;
        if span <= f64::EPSILON {
            return 0.0;
        }
        ((self.value - self.min) / span).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginNodeSnapshot {
    pub plugin_id: String,
    pub plugin_type: String,
    pub display_name: String,
    pub bypassed: bool,
    pub wet_dry_mix: f64,
    pub latency_samples: u32,
    pub preset_hash: u64,
    pub params: BTreeMap<String, PluginParamSnapshot>,
}

impl PluginNodeSnapshot {
    #[must_use]
    pub fn new(
        plugin_id: impl Into<String>,
        plugin_type: impl Into<String>,
        display_name: impl Into<String>,
    ) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            plugin_type: plugin_type.into(),
            display_name: display_name.into(),
            bypassed: false,
            wet_dry_mix: 1.0,
            latency_samples: 0,
            preset_hash: 0,
            params: BTreeMap::new(),
        }
    }

    pub fn with_param(mut self, name: impl Into<String>, param: PluginParamSnapshot) -> Self {
        self.params.insert(name.into(), param);
        self
    }

    pub fn validate(&self) -> Result<(), SlotCompareError> {
        if self.plugin_id.trim().is_empty() {
            return Err(SlotCompareError::InvalidPluginId);
        }
        if !self.wet_dry_mix.is_finite() {
            return Err(SlotCompareError::NonFiniteValue {
                context: format!("插件 {} 干湿比", self.plugin_id),
            });
        }
        if !(0.0..=1.0).contains(&self.wet_dry_mix) {
            return Err(SlotCompareError::InvalidWetDryMix {
                plugin_id: self.plugin_id.clone(),
                mix: self.wet_dry_mix,
            });
        }
        for (name, param) in &self.params {
            if name.trim().is_empty() {
                return Err(SlotCompareError::InvalidParamName(self.plugin_id.clone()));
            }
            param.validate(&self.plugin_id, name)?;
        }
        Ok(())
    }

    #[must_use]
    pub fn effective_latency(&self, policy: BypassLatencyPolicy) -> u32 {
        match policy {
            BypassLatencyPolicy::ZeroWhenBypassed if self.bypassed => 0,
            BypassLatencyPolicy::ZeroWhenBypassed
            | BypassLatencyPolicy::PreservePdcWhenBypassed => self.latency_samples,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotLoudnessProfile {
    pub integrated_lufs: f64,
    pub short_term_lufs: f64,
    pub true_peak_dbtp: f64,
}

impl SlotLoudnessProfile {
    #[must_use]
    pub fn new(integrated_lufs: f64, short_term_lufs: f64, true_peak_dbtp: f64) -> Self {
        Self {
            integrated_lufs,
            short_term_lufs,
            true_peak_dbtp,
        }
    }

    pub fn validate(&self) -> Result<(), SlotCompareError> {
        if !self.integrated_lufs.is_finite()
            || !self.short_term_lufs.is_finite()
            || !self.true_peak_dbtp.is_finite()
        {
            return Err(SlotCompareError::NonFiniteValue {
                context: "槽位响度配置参数".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginChainSnapshot {
    pub snapshot_name: String,
    pub revision: u64,
    pub plugins: Vec<PluginNodeSnapshot>,
    pub loudness: Option<SlotLoudnessProfile>,
    pub tags: BTreeSet<String>,
}

impl PluginChainSnapshot {
    #[must_use]
    pub fn new(snapshot_name: impl Into<String>, plugins: Vec<PluginNodeSnapshot>) -> Self {
        Self {
            snapshot_name: snapshot_name.into(),
            revision: 0,
            plugins,
            loudness: None,
            tags: BTreeSet::new(),
        }
    }

    pub fn validate(&self) -> Result<(), SlotCompareError> {
        let mut seen = BTreeSet::new();
        for plugin in &self.plugins {
            plugin.validate()?;
            if !seen.insert(plugin.plugin_id.clone()) {
                return Err(SlotCompareError::DuplicatePluginId(
                    plugin.plugin_id.clone(),
                ));
            }
        }
        if let Some(loudness) = &self.loudness {
            loudness.validate()?;
        }
        Ok(())
    }

    #[must_use]
    pub fn total_latency_samples(&self, policy: BypassLatencyPolicy) -> u64 {
        self.plugins
            .iter()
            .map(|node| u64::from(node.effective_latency(policy)))
            .sum()
    }

    #[must_use]
    pub fn plugin_index_map(&self) -> BTreeMap<String, usize> {
        let mut map = BTreeMap::new();
        for (idx, plugin) in self.plugins.iter().enumerate() {
            map.insert(plugin.plugin_id.clone(), idx);
        }
        map
    }

    #[must_use]
    pub fn active_plugin_count(&self) -> usize {
        self.plugins.iter().filter(|node| !node.bypassed).count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiffConfig {
    pub param_epsilon: f64,
    pub mix_epsilon: f64,
    pub latency_policy: BypassLatencyPolicy,
    pub include_unchanged_plugins: bool,
}

impl Default for DiffConfig {
    fn default() -> Self {
        Self {
            param_epsilon: 1e-6,
            mix_epsilon: 1e-6,
            latency_policy: BypassLatencyPolicy::ZeroWhenBypassed,
            include_unchanged_plugins: false,
        }
    }
}

impl DiffConfig {
    pub fn validate(&self) -> Result<(), SlotCompareError> {
        if !self.param_epsilon.is_finite() || self.param_epsilon < 0.0 {
            return Err(SlotCompareError::InvalidTolerance(self.param_epsilon));
        }
        if !self.mix_epsilon.is_finite() || self.mix_epsilon < 0.0 {
            return Err(SlotCompareError::InvalidTolerance(self.mix_epsilon));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParamDiffKind {
    Added {
        to_value: f64,
        unit: String,
    },
    Removed {
        from_value: f64,
        unit: String,
    },
    Modified {
        from_value: f64,
        to_value: f64,
        delta: f64,
        abs_delta: f64,
        normalized_delta: f64,
        unit: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParamDiffEntry {
    pub param_name: String,
    pub kind: ParamDiffKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginDiffStatus {
    Added,
    Removed,
    Modified,
    Unchanged,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginNodeDiff {
    pub plugin_id: String,
    pub plugin_type: String,
    pub display_name: String,
    pub status: PluginDiffStatus,
    pub from_index: Option<usize>,
    pub to_index: Option<usize>,
    pub reordered: bool,
    pub bypass_change: Option<(bool, bool)>,
    pub wet_dry_change: Option<(f64, f64)>,
    pub latency_change: Option<(u32, u32)>,
    pub preset_hash_change: Option<(u64, u64)>,
    pub param_diffs: Vec<ParamDiffEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainDiffSummary {
    pub total_plugins_compared: usize,
    pub added_plugins: usize,
    pub removed_plugins: usize,
    pub modified_plugins: usize,
    pub reordered_plugins: usize,
    pub bypass_toggled_plugins: usize,
    pub added_params: usize,
    pub removed_params: usize,
    pub modified_params: usize,
    pub max_abs_param_delta: f64,
    pub baseline_latency_samples: u64,
    pub candidate_latency_samples: u64,
    pub latency_delta_samples: i64,
    pub loudness_delta_lufs: Option<f64>,
}

impl ChainDiffSummary {
    #[must_use]
    pub fn is_identical(&self) -> bool {
        self.added_plugins == 0
            && self.removed_plugins == 0
            && self.modified_plugins == 0
            && self.reordered_plugins == 0
            && self.added_params == 0
            && self.removed_params == 0
            && self.modified_params == 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainSnapshotDiff {
    pub baseline_slot: CompareSlot,
    pub candidate_slot: CompareSlot,
    pub plugin_diffs: Vec<PluginNodeDiff>,
    pub summary: ChainDiffSummary,
}

impl ChainSnapshotDiff {
    #[must_use]
    pub fn changed_plugin_ids(&self) -> BTreeSet<String> {
        self.plugin_diffs
            .iter()
            .filter(|entry| entry.status != PluginDiffStatus::Unchanged)
            .map(|entry| entry.plugin_id.clone())
            .collect()
    }

    #[must_use]
    pub fn changed_param_keys(&self) -> BTreeSet<(String, String)> {
        let mut keys = BTreeSet::new();
        for plugin in &self.plugin_diffs {
            for param in &plugin.param_diffs {
                keys.insert((plugin.plugin_id.clone(), param.param_name.clone()));
            }
        }
        keys
    }
}

pub fn diff_chain_snapshots(
    baseline_slot: CompareSlot,
    baseline: &PluginChainSnapshot,
    candidate_slot: CompareSlot,
    candidate: &PluginChainSnapshot,
    config: &DiffConfig,
) -> Result<ChainSnapshotDiff, SlotCompareError> {
    config.validate()?;
    baseline.validate()?;
    candidate.validate()?;

    let base_map = baseline.plugin_index_map();
    let cand_map = candidate.plugin_index_map();

    let mut all_ids = BTreeSet::new();
    for id in base_map.keys() {
        all_ids.insert(id.clone());
    }
    for id in cand_map.keys() {
        all_ids.insert(id.clone());
    }

    let mut plugin_diffs = Vec::new();
    let mut added_plugins = 0usize;
    let mut removed_plugins = 0usize;
    let mut modified_plugins = 0usize;
    let mut reordered_plugins = 0usize;
    let mut bypass_toggled_plugins = 0usize;
    let mut added_params = 0usize;
    let mut removed_params = 0usize;
    let mut modified_params = 0usize;
    let mut max_abs_param_delta = 0.0f64;

    for plugin_id in &all_ids {
        let base_idx = base_map.get(plugin_id).copied();
        let cand_idx = cand_map.get(plugin_id).copied();

        match (base_idx, cand_idx) {
            (None, Some(ci)) => {
                let node = &candidate.plugins[ci];
                let mut param_diffs = Vec::new();
                for (pname, pval) in &node.params {
                    added_params += 1;
                    param_diffs.push(ParamDiffEntry {
                        param_name: pname.clone(),
                        kind: ParamDiffKind::Added {
                            to_value: pval.value,
                            unit: pval.unit.clone(),
                        },
                    });
                }
                added_plugins += 1;
                plugin_diffs.push(PluginNodeDiff {
                    plugin_id: node.plugin_id.clone(),
                    plugin_type: node.plugin_type.clone(),
                    display_name: node.display_name.clone(),
                    status: PluginDiffStatus::Added,
                    from_index: None,
                    to_index: Some(ci),
                    reordered: false,
                    bypass_change: None,
                    wet_dry_change: None,
                    latency_change: None,
                    preset_hash_change: None,
                    param_diffs,
                });
            }
            (Some(bi), None) => {
                let node = &baseline.plugins[bi];
                let mut param_diffs = Vec::new();
                for (pname, pval) in &node.params {
                    removed_params += 1;
                    param_diffs.push(ParamDiffEntry {
                        param_name: pname.clone(),
                        kind: ParamDiffKind::Removed {
                            from_value: pval.value,
                            unit: pval.unit.clone(),
                        },
                    });
                }
                removed_plugins += 1;
                plugin_diffs.push(PluginNodeDiff {
                    plugin_id: node.plugin_id.clone(),
                    plugin_type: node.plugin_type.clone(),
                    display_name: node.display_name.clone(),
                    status: PluginDiffStatus::Removed,
                    from_index: Some(bi),
                    to_index: None,
                    reordered: false,
                    bypass_change: None,
                    wet_dry_change: None,
                    latency_change: None,
                    preset_hash_change: None,
                    param_diffs,
                });
            }
            (Some(bi), Some(ci)) => {
                let base_node = &baseline.plugins[bi];
                let cand_node = &candidate.plugins[ci];
                let reordered = bi != ci;
                if reordered {
                    reordered_plugins += 1;
                }

                let bypass_change = if base_node.bypassed != cand_node.bypassed {
                    bypass_toggled_plugins += 1;
                    Some((base_node.bypassed, cand_node.bypassed))
                } else {
                    None
                };

                let wet_dry_change =
                    if (cand_node.wet_dry_mix - base_node.wet_dry_mix).abs() > config.mix_epsilon {
                        Some((base_node.wet_dry_mix, cand_node.wet_dry_mix))
                    } else {
                        None
                    };

                let base_eff_lat = base_node.effective_latency(config.latency_policy);
                let cand_eff_lat = cand_node.effective_latency(config.latency_policy);
                let latency_change = if base_eff_lat != cand_eff_lat {
                    Some((base_eff_lat, cand_eff_lat))
                } else {
                    None
                };

                let preset_hash_change = if base_node.preset_hash != cand_node.preset_hash {
                    Some((base_node.preset_hash, cand_node.preset_hash))
                } else {
                    None
                };

                let mut param_names = BTreeSet::new();
                for name in base_node.params.keys() {
                    param_names.insert(name.clone());
                }
                for name in cand_node.params.keys() {
                    param_names.insert(name.clone());
                }

                let mut param_diffs = Vec::new();
                for pname in &param_names {
                    match (base_node.params.get(pname), cand_node.params.get(pname)) {
                        (None, Some(cp)) => {
                            added_params += 1;
                            param_diffs.push(ParamDiffEntry {
                                param_name: pname.clone(),
                                kind: ParamDiffKind::Added {
                                    to_value: cp.value,
                                    unit: cp.unit.clone(),
                                },
                            });
                        }
                        (Some(bp), None) => {
                            removed_params += 1;
                            param_diffs.push(ParamDiffEntry {
                                param_name: pname.clone(),
                                kind: ParamDiffKind::Removed {
                                    from_value: bp.value,
                                    unit: bp.unit.clone(),
                                },
                            });
                        }
                        (Some(bp), Some(cp)) => {
                            let delta = cp.value - bp.value;
                            let abs_delta = delta.abs();
                            if abs_delta > config.param_epsilon {
                                modified_params += 1;
                                if abs_delta > max_abs_param_delta {
                                    max_abs_param_delta = abs_delta;
                                }
                                let normalized_delta = cp.normalized() - bp.normalized();
                                param_diffs.push(ParamDiffEntry {
                                    param_name: pname.clone(),
                                    kind: ParamDiffKind::Modified {
                                        from_value: bp.value,
                                        to_value: cp.value,
                                        delta,
                                        abs_delta,
                                        normalized_delta,
                                        unit: cp.unit.clone(),
                                    },
                                });
                            }
                        }
                        (None, None) => {}
                    }
                }

                let has_change = reordered
                    || bypass_change.is_some()
                    || wet_dry_change.is_some()
                    || latency_change.is_some()
                    || preset_hash_change.is_some()
                    || !param_diffs.is_empty();

                let status = if has_change {
                    modified_plugins += 1;
                    PluginDiffStatus::Modified
                } else {
                    PluginDiffStatus::Unchanged
                };

                if has_change || config.include_unchanged_plugins {
                    plugin_diffs.push(PluginNodeDiff {
                        plugin_id: cand_node.plugin_id.clone(),
                        plugin_type: cand_node.plugin_type.clone(),
                        display_name: cand_node.display_name.clone(),
                        status,
                        from_index: Some(bi),
                        to_index: Some(ci),
                        reordered,
                        bypass_change,
                        wet_dry_change,
                        latency_change,
                        preset_hash_change,
                        param_diffs,
                    });
                }
            }
            (None, None) => {}
        }
    }

    let baseline_latency_samples = baseline.total_latency_samples(config.latency_policy);
    let candidate_latency_samples = candidate.total_latency_samples(config.latency_policy);
    let latency_delta_samples =
        (candidate_latency_samples as i64) - (baseline_latency_samples as i64);

    let loudness_delta_lufs = match (&baseline.loudness, &candidate.loudness) {
        (Some(b), Some(c)) => Some(c.integrated_lufs - b.integrated_lufs),
        _ => None,
    };

    let summary = ChainDiffSummary {
        total_plugins_compared: all_ids.len(),
        added_plugins,
        removed_plugins,
        modified_plugins,
        reordered_plugins,
        bypass_toggled_plugins,
        added_params,
        removed_params,
        modified_params,
        max_abs_param_delta,
        baseline_latency_samples,
        candidate_latency_samples,
        latency_delta_samples,
        loudness_delta_lufs,
    };

    Ok(ChainSnapshotDiff {
        baseline_slot,
        candidate_slot,
        plugin_diffs,
        summary,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessMatchConfig {
    pub mode: LoudnessMatchMode,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub use_short_term_lufs: bool,
}

impl Default for LoudnessMatchConfig {
    fn default() -> Self {
        Self {
            mode: LoudnessMatchMode::MatchSourceSlot,
            max_boost_db: 12.0,
            max_cut_db: -18.0,
            true_peak_ceiling_dbtp: -1.0,
            use_short_term_lufs: false,
        }
    }
}

impl LoudnessMatchConfig {
    pub fn validate(&self) -> Result<(), SlotCompareError> {
        if !self.max_boost_db.is_finite()
            || !self.max_cut_db.is_finite()
            || !self.true_peak_ceiling_dbtp.is_finite()
        {
            return Err(SlotCompareError::NonFiniteValue {
                context: "响度匹配配置参数".to_owned(),
            });
        }
        if let LoudnessMatchMode::MatchReferenceLufs(ref_lufs) = self.mode {
            if !ref_lufs.is_finite() {
                return Err(SlotCompareError::NonFiniteValue {
                    context: "参考响度目标值".to_owned(),
                });
            }
        }
        if self.max_cut_db > self.max_boost_db {
            return Err(SlotCompareError::InvalidLoudnessBounds {
                min_gain_db: self.max_cut_db,
                max_gain_db: self.max_boost_db,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessCompensation {
    pub raw_gain_db: f64,
    pub applied_gain_db: f64,
    pub linear_gain: f64,
    pub clamped_by_bounds: bool,
    pub limited_by_true_peak: bool,
    pub projected_true_peak_dbtp: Option<f64>,
}

#[must_use]
pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn compute_loudness_compensation(
    source: Option<&SlotLoudnessProfile>,
    target: Option<&SlotLoudnessProfile>,
    config: &LoudnessMatchConfig,
) -> Result<LoudnessCompensation, SlotCompareError> {
    config.validate()?;
    if let Some(s) = source {
        s.validate()?;
    }
    if let Some(t) = target {
        t.validate()?;
    }

    let select_lufs = |profile: &SlotLoudnessProfile| -> f64 {
        if config.use_short_term_lufs {
            profile.short_term_lufs
        } else {
            profile.integrated_lufs
        }
    };

    let raw_gain_db = match config.mode {
        LoudnessMatchMode::Disabled => 0.0,
        LoudnessMatchMode::MatchSourceSlot => match (source, target) {
            (Some(s), Some(t)) => select_lufs(s) - select_lufs(t),
            _ => 0.0,
        },
        LoudnessMatchMode::MatchReferenceLufs(ref_lufs) => match target {
            Some(t) => ref_lufs - select_lufs(t),
            None => 0.0,
        },
    };

    let mut applied_gain_db = raw_gain_db.clamp(config.max_cut_db, config.max_boost_db);
    let clamped_by_bounds = (applied_gain_db - raw_gain_db).abs() > f64::EPSILON;

    let mut limited_by_true_peak = false;
    let projected_true_peak_dbtp = match target {
        Some(t) => {
            let projected = t.true_peak_dbtp + applied_gain_db;
            if projected > config.true_peak_ceiling_dbtp {
                applied_gain_db = config.true_peak_ceiling_dbtp - t.true_peak_dbtp;
                limited_by_true_peak = true;
                Some(config.true_peak_ceiling_dbtp)
            } else {
                Some(projected)
            }
        }
        None => None,
    };

    Ok(LoudnessCompensation {
        raw_gain_db,
        applied_gain_db,
        linear_gain: db_to_linear(applied_gain_db),
        clamped_by_bounds,
        limited_by_true_peak,
        projected_true_peak_dbtp,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwitchTransitionConfig {
    pub sample_rate_hz: u32,
    pub crossfade_duration_ms: f64,
    pub curve: CrossfadeCurve,
    pub latency_policy: BypassLatencyPolicy,
    pub loudness_match: LoudnessMatchConfig,
}

impl Default for SwitchTransitionConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            crossfade_duration_ms: 15.0,
            curve: CrossfadeCurve::EqualPower,
            latency_policy: BypassLatencyPolicy::ZeroWhenBypassed,
            loudness_match: LoudnessMatchConfig::default(),
        }
    }
}

impl SwitchTransitionConfig {
    pub fn validate(&self) -> Result<(), SlotCompareError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(SlotCompareError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.crossfade_duration_ms.is_finite()
            || !(MIN_CROSSFADE_MS..=MAX_CROSSFADE_MS).contains(&self.crossfade_duration_ms)
        {
            return Err(SlotCompareError::InvalidCrossfadeDurationMs(
                self.crossfade_duration_ms,
            ));
        }
        self.loudness_match.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZeroPopSwitchPlan {
    pub from_slot: CompareSlot,
    pub to_slot: CompareSlot,
    pub sample_rate_hz: u32,
    pub source_latency_samples: u64,
    pub target_latency_samples: u64,
    pub latency_delta_samples: i64,
    pub source_alignment_delay_samples: u64,
    pub target_alignment_delay_samples: u64,
    pub aligned_total_latency_samples: u64,
    pub crossfade_samples: usize,
    pub curve: CrossfadeCurve,
    pub source_gain_linear: f64,
    pub target_compensation: LoudnessCompensation,
}

impl ZeroPopSwitchPlan {
    #[must_use]
    pub fn evaluate_weights(&self, sample_index: usize) -> (f64, f64) {
        if self.crossfade_samples <= 1 {
            return if sample_index == 0 {
                (1.0, 0.0)
            } else {
                (0.0, 1.0)
            };
        }
        if sample_index >= self.crossfade_samples - 1 {
            return (0.0, 1.0);
        }
        let t = (sample_index as f64) / ((self.crossfade_samples - 1) as f64);
        match self.curve {
            CrossfadeCurve::EqualPower => ((t * FRAC_PI_2).cos(), (t * FRAC_PI_2).sin()),
            CrossfadeCurve::Linear => (1.0 - t, t),
            CrossfadeCurve::RaisedCosine => {
                let fade_out = 0.5 * (1.0 + (PI * t).cos());
                let fade_in = 1.0 - fade_out;
                (fade_out, fade_in)
            }
        }
    }
}

pub fn build_zero_pop_switch_plan(
    from_slot: CompareSlot,
    source: &PluginChainSnapshot,
    to_slot: CompareSlot,
    target: &PluginChainSnapshot,
    config: &SwitchTransitionConfig,
) -> Result<ZeroPopSwitchPlan, SlotCompareError> {
    if from_slot == to_slot {
        return Err(SlotCompareError::SameSlotOperation(from_slot));
    }
    config.validate()?;
    source.validate()?;
    target.validate()?;

    let source_latency_samples = source.total_latency_samples(config.latency_policy);
    let target_latency_samples = target.total_latency_samples(config.latency_policy);
    let latency_delta_samples = (target_latency_samples as i64) - (source_latency_samples as i64);

    let (source_alignment_delay_samples, target_alignment_delay_samples) =
        if target_latency_samples >= source_latency_samples {
            (target_latency_samples - source_latency_samples, 0)
        } else {
            (0, source_latency_samples - target_latency_samples)
        };

    let aligned_total_latency_samples = source_latency_samples.max(target_latency_samples);
    let raw_fade_samples =
        ((f64::from(config.sample_rate_hz) * config.crossfade_duration_ms) / 1000.0).round();
    let crossfade_samples = (raw_fade_samples as usize).max(2);

    let target_compensation = compute_loudness_compensation(
        source.loudness.as_ref(),
        target.loudness.as_ref(),
        &config.loudness_match,
    )?;

    Ok(ZeroPopSwitchPlan {
        from_slot,
        to_slot,
        sample_rate_hz: config.sample_rate_hz,
        source_latency_samples,
        target_latency_samples,
        latency_delta_samples,
        source_alignment_delay_samples,
        target_alignment_delay_samples,
        aligned_total_latency_samples,
        crossfade_samples,
        curve: config.curve,
        source_gain_linear: 1.0,
        target_compensation,
    })
}

#[derive(Debug, Clone)]
struct SampleDelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
}

impl SampleDelayLine {
    fn new(delay_samples: usize) -> Self {
        Self {
            buffer: vec![0.0; delay_samples],
            write_pos: 0,
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        if self.buffer.is_empty() {
            return input;
        }
        let delayed = self.buffer[self.write_pos];
        self.buffer[self.write_pos] = input;
        self.write_pos = (self.write_pos + 1) % self.buffer.len();
        delayed
    }
}

#[derive(Debug, Clone)]
pub struct ZeroPopSwitchRenderer {
    plan: ZeroPopSwitchPlan,
    source_delay: SampleDelayLine,
    target_delay: SampleDelayLine,
    progress_samples: usize,
}

impl ZeroPopSwitchRenderer {
    #[must_use]
    pub fn new(plan: ZeroPopSwitchPlan) -> Self {
        let source_delay = SampleDelayLine::new(plan.source_alignment_delay_samples as usize);
        let target_delay = SampleDelayLine::new(plan.target_alignment_delay_samples as usize);
        Self {
            plan,
            source_delay,
            target_delay,
            progress_samples: 0,
        }
    }

    #[must_use]
    pub fn plan(&self) -> &ZeroPopSwitchPlan {
        &self.plan
    }

    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.progress_samples >= self.plan.crossfade_samples
    }

    #[must_use]
    pub fn progress_ratio(&self) -> f64 {
        if self.plan.crossfade_samples == 0 {
            return 1.0;
        }
        ((self.progress_samples as f64) / (self.plan.crossfade_samples as f64)).clamp(0.0, 1.0)
    }

    pub fn process_mono_block(
        &mut self,
        source_in: &[f64],
        target_in: &[f64],
    ) -> Result<Vec<f64>, SlotCompareError> {
        if source_in.len() != target_in.len() {
            return Err(SlotCompareError::InvalidBlockLength {
                source_len: source_in.len(),
                target_len: target_in.len(),
            });
        }
        if source_in.is_empty() {
            return Err(SlotCompareError::EmptyAudioBlock);
        }
        for &sample in source_in.iter().chain(target_in.iter()) {
            if !sample.is_finite() {
                return Err(SlotCompareError::NonFiniteValue {
                    context: "音频采样缓冲".to_owned(),
                });
            }
        }

        let mut output = Vec::with_capacity(source_in.len());
        let target_gain = self.plan.target_compensation.linear_gain;
        let source_gain = self.plan.source_gain_linear;

        for (&src_raw, &tgt_raw) in source_in.iter().zip(target_in.iter()) {
            let aligned_src = self.source_delay.process(src_raw);
            let aligned_tgt = self.target_delay.process(tgt_raw);
            let (w_src, w_tgt) = self.plan.evaluate_weights(self.progress_samples);
            let mixed = (aligned_src * source_gain * w_src) + (aligned_tgt * target_gain * w_tgt);
            output.push(mixed);
            if self.progress_samples < self.plan.crossfade_samples {
                self.progress_samples += 1;
            }
        }

        Ok(output)
    }
}

#[must_use]
pub fn max_adjacent_sample_delta(samples: &[f64]) -> f64 {
    let mut max_delta = 0.0f64;
    for pair in samples.windows(2) {
        let delta = (pair[1] - pair[0]).abs();
        if delta > max_delta {
            max_delta = delta;
        }
    }
    max_delta
}

#[derive(Debug, Clone)]
pub struct PluginChainCompareBank {
    slots: BTreeMap<CompareSlot, PluginChainSnapshot>,
    active_slot: CompareSlot,
    locked_slots: BTreeSet<CompareSlot>,
    next_revision: u64,
}

impl PluginChainCompareBank {
    #[must_use]
    pub fn new(initial_active: CompareSlot) -> Self {
        Self {
            slots: BTreeMap::new(),
            active_slot: initial_active,
            locked_slots: BTreeSet::new(),
            next_revision: 1,
        }
    }

    #[must_use]
    pub fn active_slot(&self) -> CompareSlot {
        self.active_slot
    }

    #[must_use]
    pub fn snapshot(&self, slot: CompareSlot) -> Option<&PluginChainSnapshot> {
        self.slots.get(&slot)
    }

    #[must_use]
    pub fn active_snapshot(&self) -> Option<&PluginChainSnapshot> {
        self.slots.get(&self.active_slot)
    }

    #[must_use]
    pub fn populated_slots(&self) -> BTreeSet<CompareSlot> {
        self.slots.keys().copied().collect()
    }

    pub fn set_locked(&mut self, slot: CompareSlot, locked: bool) {
        if locked {
            self.locked_slots.insert(slot);
        } else {
            self.locked_slots.remove(&slot);
        }
    }

    #[must_use]
    pub fn is_locked(&self, slot: CompareSlot) -> bool {
        self.locked_slots.contains(&slot)
    }

    pub fn save_snapshot(
        &mut self,
        slot: CompareSlot,
        mut snapshot: PluginChainSnapshot,
    ) -> Result<u64, SlotCompareError> {
        if self.is_locked(slot) {
            return Err(SlotCompareError::LockedSlot(slot));
        }
        snapshot.validate()?;
        let rev = self.next_revision;
        self.next_revision += 1;
        snapshot.revision = rev;
        self.slots.insert(slot, snapshot);
        Ok(rev)
    }

    pub fn copy_slot(
        &mut self,
        from: CompareSlot,
        to: CompareSlot,
        new_name: Option<String>,
    ) -> Result<u64, SlotCompareError> {
        if from == to {
            return Err(SlotCompareError::SameSlotOperation(from));
        }
        if self.is_locked(to) {
            return Err(SlotCompareError::LockedSlot(to));
        }
        let mut cloned = match self.slots.get(&from) {
            Some(snap) => snap.clone(),
            None => return Err(SlotCompareError::EmptySlot(from)),
        };
        if let Some(name) = new_name {
            cloned.snapshot_name = name;
        }
        let rev = self.next_revision;
        self.next_revision += 1;
        cloned.revision = rev;
        self.slots.insert(to, cloned);
        Ok(rev)
    }

    pub fn copy_active_to_all_unlocked(
        &mut self,
    ) -> Result<BTreeSet<CompareSlot>, SlotCompareError> {
        let source = match self.slots.get(&self.active_slot) {
            Some(snap) => snap.clone(),
            None => return Err(SlotCompareError::EmptySlot(self.active_slot)),
        };
        let mut copied = BTreeSet::new();
        for slot in CompareSlot::all() {
            if slot == self.active_slot || self.is_locked(slot) {
                continue;
            }
            let mut cloned = source.clone();
            let rev = self.next_revision;
            self.next_revision += 1;
            cloned.revision = rev;
            self.slots.insert(slot, cloned);
            copied.insert(slot);
        }
        Ok(copied)
    }

    pub fn swap_slots(
        &mut self,
        left: CompareSlot,
        right: CompareSlot,
    ) -> Result<(), SlotCompareError> {
        if left == right {
            return Err(SlotCompareError::SameSlotOperation(left));
        }
        if self.is_locked(left) {
            return Err(SlotCompareError::LockedSlot(left));
        }
        if self.is_locked(right) {
            return Err(SlotCompareError::LockedSlot(right));
        }
        let left_snap = self.slots.remove(&left);
        let right_snap = self.slots.remove(&right);
        if let Some(snap) = left_snap {
            self.slots.insert(right, snap);
        }
        if let Some(snap) = right_snap {
            self.slots.insert(left, snap);
        }
        Ok(())
    }

    pub fn clear_slot(&mut self, slot: CompareSlot) -> Result<bool, SlotCompareError> {
        if self.is_locked(slot) {
            return Err(SlotCompareError::LockedSlot(slot));
        }
        Ok(self.slots.remove(&slot).is_some())
    }

    pub fn diff_slots(
        &self,
        baseline: CompareSlot,
        candidate: CompareSlot,
        config: &DiffConfig,
    ) -> Result<ChainSnapshotDiff, SlotCompareError> {
        let base_snap = match self.slots.get(&baseline) {
            Some(snap) => snap,
            None => return Err(SlotCompareError::EmptySlot(baseline)),
        };
        let cand_snap = match self.slots.get(&candidate) {
            Some(snap) => snap,
            None => return Err(SlotCompareError::EmptySlot(candidate)),
        };
        diff_chain_snapshots(baseline, base_snap, candidate, cand_snap, config)
    }

    pub fn switch_to_slot(
        &mut self,
        target: CompareSlot,
        config: &SwitchTransitionConfig,
    ) -> Result<ZeroPopSwitchPlan, SlotCompareError> {
        let from = self.active_slot;
        if from == target {
            return Err(SlotCompareError::SameSlotOperation(from));
        }
        let source_snap = match self.slots.get(&from) {
            Some(snap) => snap,
            None => return Err(SlotCompareError::EmptySlot(from)),
        };
        let target_snap = match self.slots.get(&target) {
            Some(snap) => snap,
            None => return Err(SlotCompareError::EmptySlot(target)),
        };
        let plan = build_zero_pop_switch_plan(from, source_snap, target, target_snap, config)?;
        self.active_slot = target;
        Ok(plan)
    }
}

#[cfg(test)]
mod tests;
