use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

type Res<T> = Result<T, FreezeSpecError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreezeSpecError {
    TrackNotFound(String),
    InvalidSampleRate(u32),
    InvalidSlotCutoff {
        cutoff: usize,
        slot_count: usize,
    },
    TransactionAlreadyActive {
        track_id: String,
        active_tx_id: u64,
    },
    ArtifactChecksumMismatch {
        artifact_id: String,
        stored_checksum: u64,
        actual_checksum: u64,
    },
    ContractViolation(String),
    InvariantViolation(String),
}

use FreezeSpecError as E;
fn cv(m: impl Into<String>) -> E {
    E::ContractViolation(m.into())
}
fn iv(m: impl Into<String>) -> E {
    E::InvariantViolation(m.into())
}

impl fmt::Display for FreezeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道 {}", id),
            Self::InvalidSampleRate(sr) => write!(f, "采样率 {} 超出允许范围", sr),
            Self::InvalidSlotCutoff {
                cutoff: c,
                slot_count: n,
            } => write!(f, "冻结切分点 {} 超出插件链长度 {}", c, n),
            Self::TransactionAlreadyActive {
                track_id: t,
                active_tx_id: tx,
            } => {
                write!(f, "轨道 {} 存在进行中的事务 {}，请先提交或回滚", t, tx)
            }
            Self::ArtifactChecksumMismatch {
                artifact_id: a,
                stored_checksum: s,
                actual_checksum: c,
            } => {
                write!(f, "冻结资产 {} 校验和不一致：记录 {}，实际 {}", a, s, c)
            }
            Self::ContractViolation(m) | Self::InvariantViolation(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for FreezeSpecError {}

fn check_audio_fmt(sr: u32, ch: u16, bits: u16) -> Res<()> {
    if !(8_000..=768_000).contains(&sr) {
        return Err(E::InvalidSampleRate(sr));
    }
    if ch == 0 || ch > 64 {
        return Err(cv(format!("声道数 {} 非法", ch)));
    }
    if !matches!(bits, 16 | 24 | 32) {
        return Err(cv(format!("位深 {} 不受支持", bits)));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreezeSlotPoint {
    PreFader {
        insert_cutoff_index: usize,
    },
    PostFx {
        include_post_fader_sends: bool,
    },
    FullChain {
        include_bus_returns: bool,
        include_master_trim: bool,
    },
}

impl FreezeSlotPoint {
    pub fn encode_u64(&self) -> u64 {
        match *self {
            Self::PreFader {
                insert_cutoff_index: i,
            } => (1_u64 << 56) | (i as u64 & 0x00ff_ffff_ffff_ffff),
            Self::PostFx {
                include_post_fader_sends: p,
            } => (2_u64 << 56) | u64::from(p),
            Self::FullChain {
                include_bus_returns: b,
                include_master_trim: m,
            } => (3_u64 << 56) | (u64::from(b) << 1) | u64::from(m),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BounceMode {
    TrackFreeze,
    BounceInPlaceReplace,
    BounceInPlaceNewTrack,
    StemConsolidate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum FreezeState {
    #[default]
    Live,
    PreparingRender,
    Rendering,
    Frozen,
    StaleFrozen,
    BouncedInPlace,
    Unfreezing,
    RollingBack,
}

impl FreezeState {
    pub fn can_transition_to(&self, next: Self) -> bool {
        use FreezeState as S;
        matches!(
            (*self, next),
            (S::Live, S::PreparingRender)
                | (S::PreparingRender, S::Rendering | S::RollingBack)
                | (S::Rendering, S::Frozen | S::BouncedInPlace | S::RollingBack)
                | (
                    S::Frozen,
                    S::StaleFrozen | S::Unfreezing | S::PreparingRender
                )
                | (S::StaleFrozen, S::PreparingRender | S::Unfreezing)
                | (S::BouncedInPlace, S::Unfreezing | S::RollingBack)
                | (S::Unfreezing, S::Live | S::RollingBack)
                | (S::RollingBack, S::Live | S::Frozen | S::StaleFrozen)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SampleRange {
    pub start_sample: u64,
    pub end_sample: u64,
}

impl SampleRange {
    pub fn new(start_sample: u64, end_sample: u64) -> Res<Self> {
        if start_sample > end_sample {
            return Err(cv(format!(
                "采样区间无效：{} > {}",
                start_sample, end_sample
            )));
        }
        Ok(Self {
            start_sample,
            end_sample,
        })
    }
    pub fn len_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }
    pub fn merge(&self, o: &Self) -> Self {
        Self {
            start_sample: self.start_sample.min(o.start_sample),
            end_sample: self.end_sample.max(o.end_sample),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSlotDescriptor {
    pub slot_index: usize,
    pub plugin_uid: String,
    pub preset_hash: u64,
    pub parameter_digest: u64,
    pub bypassed: bool,
    pub latency_samples: u32,
    pub is_instrument: bool,
    pub has_sidechain_input: bool,
    pub tail_hint_ms: u32,
    pub estimated_cpu_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendRouteDescriptor {
    pub send_id: String,
    pub destination_bus_id: String,
    pub pre_fader: bool,
    pub gain_millidb: i32,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainPartitionPlan {
    pub slot_point: FreezeSlotPoint,
    pub frozen_slot_indices: Vec<usize>,
    pub live_slot_indices: Vec<usize>,
    pub frozen_send_ids: Vec<String>,
    pub live_send_ids: Vec<String>,
    pub released_cpu_permille: u32,
    pub compensated_latency_samples: u64,
    pub recommended_min_tail_ms: u32,
}

pub fn build_chain_partition_plan(
    slots: &[PluginSlotDescriptor],
    sends: &[SendRouteDescriptor],
    slot_point: FreezeSlotPoint,
) -> Res<ChainPartitionPlan> {
    let mut ordered: Vec<&PluginSlotDescriptor> = slots.iter().collect();
    ordered.sort_by_key(|s| s.slot_index);
    for pair in ordered.windows(2) {
        if pair[0].slot_index == pair[1].slot_index {
            return Err(cv(format!("插件链存在重复槽位 {}", pair[0].slot_index)));
        }
    }
    use FreezeSlotPoint as SP;
    let cutoff = match slot_point {
        SP::PreFader {
            insert_cutoff_index: c,
        } if c > ordered.len() => {
            return Err(E::InvalidSlotCutoff {
                cutoff: c,
                slot_count: ordered.len(),
            });
        }
        SP::PreFader {
            insert_cutoff_index: c,
        } => c,
        _ => ordered.len(),
    };

    let (mut frozen_slot_indices, mut live_slot_indices) = (Vec::new(), Vec::new());
    let (mut cpu, mut latency, mut min_tail) = (0_u32, 0_u64, 0_u32);
    for (pos, s) in ordered.iter().enumerate() {
        if pos < cutoff {
            frozen_slot_indices.push(s.slot_index);
            if !s.bypassed {
                cpu = cpu.saturating_add(u32::from(s.estimated_cpu_permille));
                latency = latency.saturating_add(u64::from(s.latency_samples));
                min_tail = min_tail.max(s.tail_hint_ms);
            }
        } else {
            live_slot_indices.push(s.slot_index);
        }
    }

    let (mut frozen_send_ids, mut live_send_ids) = (Vec::new(), Vec::new());
    for s in sends {
        let freeze = matches!(
            (slot_point, s.pre_fader),
            (SP::FullChain { .. }, _)
                | (
                    SP::PostFx {
                        include_post_fader_sends: true
                    },
                    false
                )
        );
        if freeze {
            frozen_send_ids.push(s.send_id.clone());
        } else {
            live_send_ids.push(s.send_id.clone());
        }
    }
    frozen_send_ids.sort();
    live_send_ids.sort();

    Ok(ChainPartitionPlan {
        slot_point,
        frozen_slot_indices,
        live_slot_indices,
        frozen_send_ids,
        live_send_ids,
        released_cpu_permille: cpu,
        compensated_latency_samples: latency,
        recommended_min_tail_ms: min_tail,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DependencyKind {
    SourceClipRegion,
    UpstreamPluginState,
    AutomationLane,
    SidechainFeed,
    TempoTimeSignatureMap,
    SampleRateBitDepth,
    BusReturnFeed,
    MasterTrimState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DependencyScope {
    Always,
    InsertSlotIndex(usize),
    FaderAndPan,
    PostFaderSends,
    BusReturns,
    MasterTrim,
}

impl DependencyScope {
    pub fn applies_to(&self, sp: FreezeSlotPoint) -> bool {
        use DependencyScope as DS;
        use FreezeSlotPoint as SP;
        match (*self, sp) {
            (DS::Always, _)
            | (
                DS::InsertSlotIndex(_) | DS::FaderAndPan,
                SP::PostFx { .. } | SP::FullChain { .. },
            )
            | (DS::PostFaderSends, SP::FullChain { .. }) => true,
            (
                DS::InsertSlotIndex(i),
                SP::PreFader {
                    insert_cutoff_index: c,
                },
            ) => i < c,
            (
                DS::PostFaderSends,
                SP::PostFx {
                    include_post_fader_sends: p,
                },
            ) => p,
            (
                DS::BusReturns,
                SP::FullChain {
                    include_bus_returns: b,
                    ..
                },
            ) => b,
            (
                DS::MasterTrim,
                SP::FullChain {
                    include_master_trim: m,
                    ..
                },
            ) => m,
            _ => false,
        }
    }

    fn encode(&self) -> u64 {
        match self {
            Self::Always => 1,
            Self::InsertSlotIndex(i) => (2_u64 << 48) | (*i as u64 & 0xffff_ffff_ffff),
            Self::FaderAndPan => 3,
            Self::PostFaderSends => 4,
            Self::BusReturns => 5,
            Self::MasterTrim => 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyNode {
    pub node_id: String,
    pub kind: DependencyKind,
    pub source_track_id: Option<String>,
    pub content_fingerprint: u64,
    pub schema_epoch: u64,
    pub scope: DependencyScope,
    pub affected_range: Option<SampleRange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DependencyGraphSnapshot {
    pub nodes: BTreeMap<String, DependencyNode>,
}

impl DependencyGraphSnapshot {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert(&mut self, node: DependencyNode) -> Res<()> {
        if node.node_id.trim().is_empty() {
            return Err(E::ContractViolation("依赖节点标识不能为空".to_string()));
        }
        self.nodes.insert(node.node_id.clone(), node);
        Ok(())
    }

    pub fn compute_composite_hash(&self, sp: FreezeSlotPoint, sr: u32, ch: u16, bits: u16) -> u64 {
        let mut h = Fnv1a::new();
        h.u64s(&[
            sp.encode_u64(),
            u64::from(sr),
            u64::from(ch),
            u64::from(bits),
        ]);
        for n in self.nodes.values().filter(|n| n.scope.applies_to(sp)) {
            h.str(&n.node_id);
            if let Some(ref s) = n.source_track_id {
                h.str(s);
            }
            h.u64s(&[
                n.kind as u64,
                n.content_fingerprint,
                n.schema_epoch,
                n.scope.encode(),
            ]);
            if let Some(ref r) = n.affected_range {
                h.u64s(&[1, r.start_sample, r.end_sample]);
            }
        }
        h.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InvalidationSeverity {
    Unaffected,
    SoftWarning,
    HardInvalidation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidationDelta {
    NodeChanged(String, DependencyKind, bool),
    FingerprintChanged(String, u64, u64),
    SidechainSourceChanged {
        node_id: String,
        previous_source: Option<String>,
        current_source: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationReport {
    pub slot_point: FreezeSlotPoint,
    pub previous_hash: u64,
    pub current_hash: u64,
    pub severity: InvalidationSeverity,
    pub deltas: Vec<InvalidationDelta>,
    pub ignored_out_of_scope_changes: usize,
    pub can_partial_rerender: bool,
    pub dirty_ranges: Vec<SampleRange>,
}

pub fn evaluate_dependency_invalidation(
    baseline: &DependencyGraphSnapshot,
    current: &DependencyGraphSnapshot,
    slot_point: FreezeSlotPoint,
    sr: u32,
    ch: u16,
    bits: u16,
) -> InvalidationReport {
    let previous_hash = baseline.compute_composite_hash(slot_point, sr, ch, bits);
    let current_hash = current.compute_composite_hash(slot_point, sr, ch, bits);
    let all_ids: BTreeSet<&String> = baseline.nodes.keys().chain(current.nodes.keys()).collect();
    let (mut deltas, mut dirty) = (Vec::new(), Vec::new());
    let (mut ignored, mut has_global, mut has_hard) = (0_usize, false, false);

    for id in all_ids {
        match (baseline.nodes.get(id), current.nodes.get(id)) {
            (None, Some(n)) | (Some(n), None) => {
                if !n.scope.applies_to(slot_point) {
                    ignored += 1;
                    continue;
                }
                has_hard = true;
                deltas.push(InvalidationDelta::NodeChanged(
                    id.clone(),
                    n.kind,
                    current.nodes.contains_key(id),
                ));
                match &n.affected_range {
                    Some(r) => dirty.push(r.clone()),
                    None => has_global = true,
                }
            }
            (Some(p), Some(c)) if p != c => {
                if !p.scope.applies_to(slot_point) && !c.scope.applies_to(slot_point) {
                    ignored += 1;
                    continue;
                }
                has_hard = true;
                if p.source_track_id != c.source_track_id
                    && (p.kind == DependencyKind::SidechainFeed
                        || c.kind == DependencyKind::SidechainFeed)
                {
                    deltas.push(InvalidationDelta::SidechainSourceChanged {
                        node_id: id.clone(),
                        previous_source: p.source_track_id.clone(),
                        current_source: c.source_track_id.clone(),
                    });
                    has_global = true;
                }
                if p.content_fingerprint != c.content_fingerprint
                    || p.schema_epoch != c.schema_epoch
                {
                    deltas.push(InvalidationDelta::FingerprintChanged(
                        id.clone(),
                        p.content_fingerprint,
                        c.content_fingerprint,
                    ));
                    has_global |= p.schema_epoch != c.schema_epoch;
                }
                if matches!(
                    c.kind,
                    DependencyKind::SourceClipRegion | DependencyKind::AutomationLane
                ) {
                    match (&p.affected_range, &c.affected_range) {
                        (Some(a), Some(b)) => dirty.push(a.merge(b)),
                        (Some(r), None) | (None, Some(r)) => dirty.push(r.clone()),
                        (None, None) => has_global = true,
                    }
                } else {
                    has_global = true;
                }
            }
            _ => {}
        }
    }

    dirty.sort_by_key(|r| (r.start_sample, r.end_sample));
    let mut merged: Vec<SampleRange> = Vec::with_capacity(dirty.len());
    for r in dirty {
        match merged.last_mut() {
            Some(l) if r.start_sample <= l.end_sample => {
                l.end_sample = l.end_sample.max(r.end_sample)
            }
            _ => merged.push(r),
        }
    }

    let severity = if has_hard || previous_hash != current_hash {
        InvalidationSeverity::HardInvalidation
    } else if ignored > 0 {
        InvalidationSeverity::SoftWarning
    } else {
        InvalidationSeverity::Unaffected
    };

    InvalidationReport {
        slot_point,
        previous_hash,
        current_hash,
        severity,
        deltas,
        ignored_out_of_scope_changes: ignored,
        can_partial_rerender: severity == InvalidationSeverity::HardInvalidation
            && !has_global
            && !merged.is_empty(),
        dirty_ranges: merged,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailChannelPolicy {
    PeakAcrossAllChannels,
    RmsWindowed,
    TruePeakGuard,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailRetentionPolicy {
    pub silence_threshold_dbfs: f64,
    pub hold_window_ms: u32,
    pub min_tail_ms: u32,
    pub max_tail_ms: u32,
    pub fade_out_ms: u32,
    pub channel_policy: TailChannelPolicy,
    pub allow_infinite_ring_clamp: bool,
    pub dc_offset_threshold_linear: f64,
}

impl TailRetentionPolicy {
    pub fn standard_reverb_default() -> Self {
        Self {
            silence_threshold_dbfs: -80.0,
            hold_window_ms: 250,
            min_tail_ms: 100,
            max_tail_ms: 15_000,
            fade_out_ms: 30,
            channel_policy: TailChannelPolicy::PeakAcrossAllChannels,
            allow_infinite_ring_clamp: true,
            dc_offset_threshold_linear: 0.005,
        }
    }

    pub fn validate(&self) -> Res<()> {
        if !self.silence_threshold_dbfs.is_finite()
            || !(-144.0..=-12.0).contains(&self.silence_threshold_dbfs)
        {
            return Err(cv("静音阈值超出合法范围"));
        }
        if self.max_tail_ms == 0 || self.max_tail_ms > 120_000 {
            return Err(cv("最大尾音上限超出合法范围"));
        }
        if self.min_tail_ms > self.max_tail_ms || self.fade_out_ms > self.max_tail_ms {
            return Err(cv("保底尾音或淡出超出最大尾音上限"));
        }
        if !self.dc_offset_threshold_linear.is_finite()
            || !(0.0..=1.0).contains(&self.dc_offset_threshold_linear)
        {
            return Err(cv("直流偏置阈值非法"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailBlockMetric {
    pub block_start_sample: u64,
    pub block_len_samples: u64,
    pub peak_linear: f64,
    pub rms_linear: f64,
    pub true_peak_linear: f64,
    pub dc_offset_linear: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailTruncationOutcome {
    ZeroTailContentOnly,
    MinTailApplied,
    SilenceThresholdReached,
    ClampedToMaxTail,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TailMeasurementResult {
    pub content_end_sample: u64,
    pub detected_tail_samples: u64,
    pub effective_end_sample: u64,
    pub fade_start_sample: u64,
    pub fade_len_samples: u64,
    pub truncation_outcome: TailTruncationOutcome,
    pub peak_tail_dbfs: f64,
    pub last_audible_sample: u64,
    pub dc_offset_warning: bool,
}

pub fn linear_to_dbfs(amp: f64) -> f64 {
    let a = amp.abs();
    if !a.is_finite() || a <= 1.0e-12 {
        -240.0
    } else {
        20.0 * a.log10()
    }
}

pub fn ms_to_samples(ms: u32, sr: u32) -> u64 {
    (u64::from(ms) * u64::from(sr)) / 1000
}

pub fn analyze_tail_truncation(
    content_end_sample: u64,
    sr: u32,
    policy: &TailRetentionPolicy,
    blocks: &[TailBlockMetric],
) -> Res<TailMeasurementResult> {
    if !(8_000..=768_000).contains(&sr) {
        return Err(E::InvalidSampleRate(sr));
    }
    policy.validate()?;
    let (min_tail, max_tail) = (
        ms_to_samples(policy.min_tail_ms, sr),
        ms_to_samples(policy.max_tail_ms, sr),
    );
    let (hold, fade) = (
        ms_to_samples(policy.hold_window_ms, sr),
        ms_to_samples(policy.fade_out_ms, sr),
    );
    let (min_end, max_end) = (
        content_end_sample.saturating_add(min_tail),
        content_end_sample.saturating_add(max_tail),
    );

    let mut ordered: Vec<&TailBlockMetric> = blocks.iter().collect();
    ordered.sort_by_key(|b| b.block_start_sample);
    let (mut silent_run, mut last_audible) = (0_u64, content_end_sample);
    let (mut peak_tail_dbfs, mut dc_warn, mut silence_at) = (-240.0_f64, false, None);

    for b in ordered {
        let blk_end = b.block_start_sample.saturating_add(b.block_len_samples);
        if blk_end <= content_end_sample {
            continue;
        }
        if b.block_start_sample >= max_end {
            break;
        }
        let eff_end = blk_end.min(max_end);
        let eff_len = eff_end.saturating_sub(b.block_start_sample.max(content_end_sample));
        if eff_len == 0 {
            continue;
        }
        dc_warn |= policy.dc_offset_threshold_linear > 0.0
            && b.dc_offset_linear.abs() >= policy.dc_offset_threshold_linear;
        let m = match policy.channel_policy {
            TailChannelPolicy::PeakAcrossAllChannels => b.peak_linear,
            TailChannelPolicy::RmsWindowed => b.rms_linear,
            TailChannelPolicy::TruePeakGuard => b.true_peak_linear.max(b.peak_linear),
        };
        let dbfs = linear_to_dbfs(m);
        peak_tail_dbfs = peak_tail_dbfs.max(dbfs);
        if dbfs >= policy.silence_threshold_dbfs {
            silent_run = 0;
            last_audible = eff_end;
        } else {
            silent_run = silent_run.saturating_add(eff_len);
            if silent_run >= hold {
                silence_at = Some(last_audible.saturating_add(hold).min(eff_end));
                break;
            }
        }
    }

    let min_out = if min_tail == 0 && last_audible == content_end_sample {
        TailTruncationOutcome::ZeroTailContentOnly
    } else {
        TailTruncationOutcome::MinTailApplied
    };
    let (raw_end, outcome) = match silence_at {
        Some(pos) if pos <= min_end => (min_end, min_out),
        Some(pos) => (pos, TailTruncationOutcome::SilenceThresholdReached),
        None if last_audible <= content_end_sample => (min_end, min_out),
        None if last_audible >= max_end && policy.allow_infinite_ring_clamp => {
            (max_end, TailTruncationOutcome::ClampedToMaxTail)
        }
        None => {
            let clamped = last_audible.saturating_add(hold).min(max_end).max(min_end);
            let out = if clamped >= max_end {
                TailTruncationOutcome::ClampedToMaxTail
            } else {
                TailTruncationOutcome::SilenceThresholdReached
            };
            (clamped, out)
        }
    };

    let detected_tail_samples = raw_end.saturating_sub(content_end_sample);
    let actual_fade = fade.min(detected_tail_samples);
    Ok(TailMeasurementResult {
        content_end_sample,
        detected_tail_samples,
        effective_end_sample: raw_end,
        fade_start_sample: raw_end.saturating_sub(actual_fade),
        fade_len_samples: actual_fade,
        truncation_outcome: outcome,
        peak_tail_dbfs,
        last_audible_sample: last_audible,
        dc_offset_warning: dc_warn,
    })
}

pub fn compute_fade_out_gain(
    sample_index: u64,
    fade_start_sample: u64,
    fade_len_samples: u64,
) -> f64 {
    if fade_len_samples == 0 || sample_index < fade_start_sample {
        return 1.0;
    }
    let off = sample_index.saturating_sub(fade_start_sample);
    if off >= fade_len_samples {
        return 0.0;
    }
    0.5 * (1.0 + (std::f64::consts::PI * (off as f64) / (fade_len_samples as f64)).cos())
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FreezeArtifactRecord {
    pub artifact_id: String,
    pub file_path: String,
    pub total_samples: u64,
    pub dependency_hash: u64,
    pub checksum_fnv64: u64,
    pub byte_size: u64,
    pub ref_count: usize,
    pub holders: BTreeSet<String>,
    pub undo_pin_count: usize,
    pub gc_eligible_after_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GcSweepReport {
    pub collected_artifact_ids: Vec<String>,
    pub reclaimed_bytes: u64,
    pub skipped_referenced_count: usize,
    pub skipped_undo_pinned_count: usize,
    pub skipped_grace_period_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArtifactRefPool {
    pub artifacts: BTreeMap<String, FreezeArtifactRecord>,
    pub hash_index: BTreeMap<u64, String>,
    pub current_epoch: u64,
    pub gc_grace_epochs: u64,
}

impl ArtifactRefPool {
    pub fn new(gc_grace_epochs: u64) -> Self {
        Self {
            current_epoch: 1,
            gc_grace_epochs,
            ..Default::default()
        }
    }

    pub fn advance_epoch(&mut self, delta: u64) -> u64 {
        self.current_epoch = self.current_epoch.saturating_add(delta);
        self.current_epoch
    }

    fn rec_mut(&mut self, id: &str) -> Res<&mut FreezeArtifactRecord> {
        self.artifacts
            .get_mut(id)
            .ok_or_else(|| cv(format!("未找到冻结缓存资产 {}", id)))
    }

    pub fn register_and_acquire(
        &mut self,
        mut rec: FreezeArtifactRecord,
        holder: &str,
    ) -> Res<String> {
        if rec.artifact_id.trim().is_empty() || rec.file_path.trim().is_empty() {
            return Err(cv("缓存资产标识与路径不能为空"));
        }
        if let Some(eid) = self.hash_index.get(&rec.dependency_hash).cloned()
            && let Some(ex) = self.artifacts.get_mut(&eid)
        {
            if ex.checksum_fnv64 != rec.checksum_fnv64 {
                return Err(E::ArtifactChecksumMismatch {
                    artifact_id: eid,
                    stored_checksum: ex.checksum_fnv64,
                    actual_checksum: rec.checksum_fnv64,
                });
            }
            if ex.holders.insert(holder.to_string()) {
                ex.ref_count = ex.ref_count.saturating_add(1);
            }
            return Ok(eid);
        }
        let (id, dh) = (rec.artifact_id.clone(), rec.dependency_hash);
        rec.holders = BTreeSet::from([holder.to_string()]);
        rec.ref_count = 1;
        rec.gc_eligible_after_epoch = self.current_epoch.saturating_add(self.gc_grace_epochs);
        self.artifacts.insert(id.clone(), rec);
        self.hash_index.insert(dh, id.clone());
        Ok(id)
    }

    pub fn release(&mut self, id: &str, holder: &str) -> Res<usize> {
        let grace = self.current_epoch.saturating_add(self.gc_grace_epochs);
        let r = self.rec_mut(id)?;
        if !r.holders.remove(holder) || r.ref_count == 0 {
            return Err(cv(format!("冻结资产 {} 引用计数下溢", id)));
        }
        r.ref_count -= 1;
        if r.ref_count == 0 {
            r.gc_eligible_after_epoch = grace;
        }
        Ok(r.ref_count)
    }

    pub fn pin_for_undo(&mut self, id: &str) -> Res<usize> {
        let r = self.rec_mut(id)?;
        r.undo_pin_count = r.undo_pin_count.saturating_add(1);
        Ok(r.undo_pin_count)
    }

    pub fn unpin_from_undo(&mut self, id: &str) -> Res<usize> {
        let grace = self.current_epoch.saturating_add(self.gc_grace_epochs);
        let r = self.rec_mut(id)?;
        if r.undo_pin_count == 0 {
            return Err(cv(format!("冻结资产 {} 撤销锁定下溢", id)));
        }
        r.undo_pin_count -= 1;
        if r.ref_count == 0 && r.undo_pin_count == 0 {
            r.gc_eligible_after_epoch = grace;
        }
        Ok(r.undo_pin_count)
    }

    pub fn collect_unreferenced(&mut self) -> GcSweepReport {
        let (mut drop_list, mut rpt) = (Vec::new(), GcSweepReport::default());
        for (id, r) in &self.artifacts {
            if r.ref_count > 0 || !r.holders.is_empty() {
                rpt.skipped_referenced_count += 1;
            } else if r.undo_pin_count > 0 {
                rpt.skipped_undo_pinned_count += 1;
            } else if self.current_epoch < r.gc_eligible_after_epoch {
                rpt.skipped_grace_period_count += 1;
            } else {
                drop_list.push((id.clone(), r.dependency_hash, r.byte_size));
            }
        }
        for (id, dh, bytes) in drop_list {
            self.artifacts.remove(&id);
            if self.hash_index.get(&dh).map(String::as_str) == Some(id.as_str()) {
                self.hash_index.remove(&dh);
            }
            rpt.reclaimed_bytes = rpt.reclaimed_bytes.saturating_add(bytes);
            rpt.collected_artifact_ids.push(id);
        }
        rpt
    }

    pub fn verify_pool_invariants(&self) -> Res<()> {
        for (id, r) in &self.artifacts {
            if id != &r.artifact_id || r.ref_count != r.holders.len() {
                return Err(iv(format!("资产 {} 引用计数或键映射不一致", id)));
            }
        }
        for (dh, aid) in &self.hash_index {
            if !matches!(self.artifacts.get(aid), Some(r) if r.dependency_hash == *dh) {
                return Err(iv(format!("哈希索引 {} 指向无效资产 {}", dh, aid)));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackStateSnapshot {
    pub track_id: String,
    pub original_plugins: Vec<PluginSlotDescriptor>,
    pub original_sends: Vec<SendRouteDescriptor>,
    pub original_dependency_graph: DependencyGraphSnapshot,
    pub original_content_range: SampleRange,
    pub mix_state: (i32, i16, bool),
    pub snapshot_digest: u64,
}

impl TrackStateSnapshot {
    pub fn compute_digest(&self) -> u64 {
        let mut h = Fnv1a::new();
        h.str(&self.track_id);
        for p in &self.original_plugins {
            h.str(&p.plugin_uid);
            h.u64s(&[
                p.slot_index as u64,
                p.preset_hash,
                p.parameter_digest,
                u64::from(p.bypassed),
                u64::from(p.latency_samples),
            ]);
        }
        for s in &self.original_sends {
            h.str(&s.send_id);
            h.str(&s.destination_bus_id);
            h.u64s(&[
                u64::from(s.pre_fader),
                s.gain_millidb as i64 as u64,
                u64::from(s.muted),
            ]);
        }
        let (fader, pan, muted) = self.mix_state;
        h.u64s(&[
            self.original_content_range.start_sample,
            self.original_content_range.end_sample,
            fader as i64 as u64,
            pan as i64 as u64,
            u64::from(muted),
        ]);
        h.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransactionPhase {
    SnapshotCaptured,
    ArtifactCommitted,
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeTransaction {
    pub tx_id: u64,
    pub track_id: String,
    pub mode: BounceMode,
    pub slot_point: FreezeSlotPoint,
    pub previous_state: FreezeState,
    pub staged_artifact_id: Option<String>,
    pub phase: TransactionPhase,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrackFreezeRecord {
    pub track_id: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bit_depth: u16,
    pub state: FreezeState,
    pub active_mode: Option<BounceMode>,
    pub active_slot_point: Option<FreezeSlotPoint>,
    pub plugins: Vec<PluginSlotDescriptor>,
    pub sends: Vec<SendRouteDescriptor>,
    pub suspended_plugin_slots: BTreeSet<usize>,
    pub content_range: SampleRange,
    pub fader_millidb: i32,
    pub pan_permille: i16,
    pub muted: bool,
    pub current_dependencies: DependencyGraphSnapshot,
    pub frozen_dependency_baseline: Option<DependencyGraphSnapshot>,
    pub frozen_dependency_hash: Option<u64>,
    pub active_artifact_id: Option<String>,
    pub lossless_snapshot: Option<TrackStateSnapshot>,
    pub last_tail_measurement: Option<TailMeasurementResult>,
    pub active_tx_id: Option<u64>,
}

impl TrackFreezeRecord {
    pub fn new(
        track_id: String,
        sr: u32,
        ch: u16,
        bits: u16,
        content_range: SampleRange,
    ) -> Res<Self> {
        if track_id.trim().is_empty() {
            return Err(cv("轨道标识不能为空"));
        }
        check_audio_fmt(sr, ch, bits)?;
        Ok(Self {
            track_id,
            sample_rate_hz: sr,
            channels: ch,
            bit_depth: bits,
            content_range,
            ..Default::default()
        })
    }

    fn transition_to(&mut self, next: FreezeState) -> Res<()> {
        if !self.state.can_transition_to(next) {
            return Err(cv(format!("轨道 {} 状态机禁止迁移", self.track_id)));
        }
        self.state = next;
        Ok(())
    }

    fn apply_snapshot(&mut self, s: TrackStateSnapshot) {
        self.plugins = s.original_plugins;
        self.sends = s.original_sends;
        self.content_range = s.original_content_range;
        (self.fader_millidb, self.pan_permille, self.muted) = s.mix_state;
        self.suspended_plugin_slots.clear();
        self.active_mode = None;
        self.active_slot_point = None;
        self.frozen_dependency_baseline = None;
        self.frozen_dependency_hash = None;
        self.active_artifact_id = None;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderCommitPayload {
    pub artifact_id: String,
    pub file_path: String,
    pub checksum_fnv64: u64,
    pub byte_size: u64,
    pub tail_policy: TailRetentionPolicy,
    pub tail_blocks: Vec<TailBlockMetric>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FreezeCompletionOutcome {
    pub tx_id: u64,
    pub track_id: String,
    pub artifact_id: String,
    pub reused_cached_artifact: bool,
    pub dependency_hash: u64,
    pub partition_plan: ChainPartitionPlan,
    pub tail_measurement: TailMeasurementResult,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnfreezeOutcome {
    pub tx_id: u64,
    pub track_id: String,
    pub restored_plugin_count: usize,
    pub restored_send_count: usize,
    pub released_artifact_id: Option<String>,
    pub snapshot_digest_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiagnosticsSummary {
    pub total_tracks: usize,
    pub live_tracks: usize,
    pub frozen_tracks: usize,
    pub stale_tracks: usize,
    pub bounced_tracks: usize,
    pub total_artifacts: usize,
    pub rolled_back_transactions: usize,
}

#[derive(Debug, Clone, Default)]
pub struct FreezeBounceOrchestrator {
    pub tracks: BTreeMap<String, TrackFreezeRecord>,
    pub pool: ArtifactRefPool,
    pub transactions: BTreeMap<u64, FreezeTransaction>,
    next_tx_id: u64,
}

impl FreezeBounceOrchestrator {
    pub fn new(gc_grace_epochs: u64) -> Self {
        Self {
            pool: ArtifactRefPool::new(gc_grace_epochs),
            next_tx_id: 1,
            ..Default::default()
        }
    }

    fn track_mut(&mut self, id: &str) -> Res<&mut TrackFreezeRecord> {
        self.tracks
            .get_mut(id)
            .ok_or_else(|| E::TrackNotFound(id.to_string()))
    }

    fn get_tx(&self, tx_id: u64) -> Res<FreezeTransaction> {
        self.transactions
            .get(&tx_id)
            .cloned()
            .ok_or_else(|| cv(format!("未找到事务编号 {}", tx_id)))
    }

    pub fn register_track(&mut self, rec: TrackFreezeRecord) -> Res<()> {
        if self.tracks.contains_key(&rec.track_id) {
            return Err(cv(format!("轨道 {} 已注册", rec.track_id)));
        }
        self.tracks.insert(rec.track_id.clone(), rec);
        Ok(())
    }

    pub fn begin_operation(
        &mut self,
        track_id: &str,
        mode: BounceMode,
        slot_point: FreezeSlotPoint,
    ) -> Res<(u64, ChainPartitionPlan)> {
        let tx_id = self.next_tx_id;
        let (plan, prev_state) = {
            let t = self.track_mut(track_id)?;
            if let Some(active_tx_id) = t.active_tx_id {
                return Err(E::TransactionAlreadyActive {
                    track_id: track_id.to_string(),
                    active_tx_id,
                });
            }
            let plan = build_chain_partition_plan(&t.plugins, &t.sends, slot_point)?;
            let ps = t.state;
            t.transition_to(FreezeState::PreparingRender)?;
            if t.lossless_snapshot.is_none() && !matches!(mode, BounceMode::StemConsolidate) {
                let mut snap = TrackStateSnapshot {
                    track_id: t.track_id.clone(),
                    original_plugins: t.plugins.clone(),
                    original_sends: t.sends.clone(),
                    original_dependency_graph: t.current_dependencies.clone(),
                    original_content_range: t.content_range.clone(),
                    mix_state: (t.fader_millidb, t.pan_permille, t.muted),
                    snapshot_digest: 0,
                };
                snap.snapshot_digest = snap.compute_digest();
                t.lossless_snapshot = Some(snap);
            }
            t.active_tx_id = Some(tx_id);
            t.transition_to(FreezeState::Rendering)?;
            (plan, ps)
        };
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        self.transactions.insert(
            tx_id,
            FreezeTransaction {
                tx_id,
                track_id: track_id.to_string(),
                mode,
                slot_point,
                previous_state: prev_state,
                staged_artifact_id: None,
                phase: TransactionPhase::SnapshotCaptured,
            },
        );
        Ok((tx_id, plan))
    }

    pub fn complete_operation(
        &mut self,
        track_id: &str,
        tx_id: u64,
        p: RenderCommitPayload,
    ) -> Res<FreezeCompletionOutcome> {
        let tx = self.get_tx(tx_id)?;
        let ro = self
            .tracks
            .get(track_id)
            .ok_or_else(|| E::TrackNotFound(track_id.to_string()))?;
        if tx.track_id != track_id || ro.active_tx_id != Some(tx_id) {
            return Err(cv(format!("轨道 {} 事务 {} 不匹配", track_id, tx_id)));
        }
        let partition_plan = build_chain_partition_plan(&ro.plugins, &ro.sends, tx.slot_point)?;
        let tail = analyze_tail_truncation(
            ro.content_range.end_sample,
            ro.sample_rate_hz,
            &p.tail_policy,
            &p.tail_blocks,
        )?;
        let dep_graph = ro.current_dependencies.clone();
        let dep_hash = dep_graph.compute_composite_hash(
            tx.slot_point,
            ro.sample_rate_hz,
            ro.channels,
            ro.bit_depth,
        );
        let reused = self.pool.hash_index.contains_key(&dep_hash);
        let prev_art = ro.active_artifact_id.clone();
        let total_samples = ro
            .content_range
            .len_samples()
            .saturating_add(tail.detected_tail_samples);
        let committed_id = self.pool.register_and_acquire(
            FreezeArtifactRecord {
                artifact_id: p.artifact_id,
                file_path: p.file_path,
                total_samples,
                dependency_hash: dep_hash,
                checksum_fnv64: p.checksum_fnv64,
                byte_size: p.byte_size,
                ..Default::default()
            },
            track_id,
        )?;
        if let Some(old) = prev_art.filter(|o| o != &committed_id) {
            let _ = self.pool.release(&old, track_id);
        }
        let target = if tx.mode == BounceMode::TrackFreeze {
            FreezeState::Frozen
        } else {
            FreezeState::BouncedInPlace
        };
        let t = self.track_mut(track_id)?;
        t.transition_to(target)?;
        t.active_mode = Some(tx.mode);
        t.active_slot_point = Some(tx.slot_point);
        t.suspended_plugin_slots = partition_plan.frozen_slot_indices.iter().copied().collect();
        t.frozen_dependency_baseline = Some(dep_graph);
        t.frozen_dependency_hash = Some(dep_hash);
        t.active_artifact_id = Some(committed_id.clone());
        t.last_tail_measurement = Some(tail.clone());
        t.active_tx_id = None;
        if let Some(m) = self.transactions.get_mut(&tx_id) {
            m.staged_artifact_id = Some(committed_id.clone());
            m.phase = TransactionPhase::Committed;
        }
        Ok(FreezeCompletionOutcome {
            tx_id,
            track_id: track_id.to_string(),
            artifact_id: committed_id,
            reused_cached_artifact: reused,
            dependency_hash: dep_hash,
            partition_plan,
            tail_measurement: tail,
        })
    }

    pub fn abort_and_rollback(&mut self, track_id: &str, tx_id: u64, _reason: &str) -> Res<()> {
        let tx = self.get_tx(tx_id)?;
        let t = self.track_mut(track_id)?;
        if t.active_tx_id != Some(tx_id) {
            return Err(cv(format!("轨道 {} 事务 {} 不匹配", track_id, tx_id)));
        }
        t.transition_to(FreezeState::RollingBack)?;
        if tx.previous_state == FreezeState::Live {
            if let Some(snap) = t.lossless_snapshot.take() {
                t.current_dependencies = snap.original_dependency_graph.clone();
                t.apply_snapshot(snap);
            }
        }
        t.transition_to(tx.previous_state)?;
        t.active_tx_id = None;
        if let Some(ref sid) = tx.staged_artifact_id {
            let _ = self.pool.release(sid, track_id);
        }
        if let Some(m) = self.transactions.get_mut(&tx_id) {
            m.phase = TransactionPhase::RolledBack;
        }
        Ok(())
    }

    pub fn evaluate_track_invalidation(&mut self, track_id: &str) -> Res<InvalidationReport> {
        let t = self
            .tracks
            .get(track_id)
            .ok_or_else(|| E::TrackNotFound(track_id.to_string()))?;
        let def_sp = FreezeSlotPoint::PostFx {
            include_post_fader_sends: false,
        };
        let sp = t.active_slot_point.map_or(def_sp, |s| s);
        let base = t
            .frozen_dependency_baseline
            .as_ref()
            .map_or(&t.current_dependencies, |b| b);
        let rpt = evaluate_dependency_invalidation(
            base,
            &t.current_dependencies,
            sp,
            t.sample_rate_hz,
            t.channels,
            t.bit_depth,
        );
        if rpt.severity == InvalidationSeverity::HardInvalidation {
            let tm = self.track_mut(track_id)?;
            if tm.state == FreezeState::Frozen {
                tm.transition_to(FreezeState::StaleFrozen)?;
            }
        }
        Ok(rpt)
    }

    pub fn unfreeze_lossless(
        &mut self,
        track_id: &str,
        keep_undo_pin: bool,
    ) -> Res<UnfreezeOutcome> {
        let tx_id = self.next_tx_id;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        let (prev_state, prev_art, snap) = {
            let t = self.track_mut(track_id)?;
            if let Some(active_tx_id) = t.active_tx_id {
                return Err(E::TransactionAlreadyActive {
                    track_id: track_id.to_string(),
                    active_tx_id,
                });
            }
            let snap = t
                .lossless_snapshot
                .clone()
                .ok_or_else(|| cv(format!("轨道 {} 缺少无损快照", track_id)))?;
            let (ps, pa) = (t.state, t.active_artifact_id.clone());
            t.transition_to(FreezeState::Unfreezing)?;
            t.active_tx_id = Some(tx_id);
            (ps, pa, snap)
        };
        if snap.compute_digest() != snap.snapshot_digest {
            let t = self.track_mut(track_id)?;
            t.transition_to(FreezeState::RollingBack)?;
            t.transition_to(prev_state)?;
            t.active_tx_id = None;
            return Err(iv(format!("轨道 {} 无损快照校验失败", track_id)));
        }
        if let Some(ref aid) = prev_art {
            if keep_undo_pin {
                self.pool.pin_for_undo(aid)?;
            }
            self.pool.release(aid, track_id)?;
        }
        let (pc, sc) = (snap.original_plugins.len(), snap.original_sends.len());
        let t = self.track_mut(track_id)?;
        t.apply_snapshot(snap);
        t.lossless_snapshot = None;
        t.transition_to(FreezeState::Live)?;
        t.active_tx_id = None;
        Ok(UnfreezeOutcome {
            tx_id,
            track_id: track_id.to_string(),
            restored_plugin_count: pc,
            restored_send_count: sc,
            released_artifact_id: prev_art,
            snapshot_digest_verified: true,
        })
    }

    pub fn verify_global_invariants(&self) -> Res<()> {
        self.pool.verify_pool_invariants()?;
        for (id, t) in &self.tracks {
            if id != &t.track_id {
                return Err(iv(format!("轨道键 {} 不一致", id)));
            }
            match t.state {
                FreezeState::Frozen | FreezeState::StaleFrozen => {
                    let ok = matches!(t.active_artifact_id.as_ref().and_then(|a| self.pool.artifacts.get(a)), Some(r) if r.holders.contains(id) && t.lossless_snapshot.is_some());
                    if !ok {
                        return Err(iv(format!("轨道 {} 冻结引用或快照缺失", id)));
                    }
                }
                FreezeState::Live
                    if t.active_artifact_id.is_some() || !t.suspended_plugin_slots.is_empty() =>
                {
                    return Err(iv(format!("实时轨道 {} 残留冻结状态", id)));
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn diagnostics_summary(&self) -> DiagnosticsSummary {
        let mut s = DiagnosticsSummary {
            total_tracks: self.tracks.len(),
            total_artifacts: self.pool.artifacts.len(),
            rolled_back_transactions: self
                .transactions
                .values()
                .filter(|t| t.phase == TransactionPhase::RolledBack)
                .count(),
            ..Default::default()
        };
        for t in self.tracks.values() {
            match t.state {
                FreezeState::Live => s.live_tracks += 1,
                FreezeState::Frozen => s.frozen_tracks += 1,
                FreezeState::StaleFrozen => s.stale_tracks += 1,
                FreezeState::BouncedInPlace => s.bounced_tracks += 1,
                _ => {}
            }
        }
        s
    }
}

struct Fnv1a(u64);

impl Fnv1a {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
    fn bytes(&mut self, data: &[u8]) {
        for &b in data {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    fn u64s(&mut self, vs: &[u64]) {
        for &v in vs {
            self.bytes(&v.to_le_bytes());
        }
    }
    fn str(&mut self, s: &str) {
        self.bytes(&(s.len() as u64).to_le_bytes());
        self.bytes(s.as_bytes());
    }
}

#[cfg(test)]
mod tests;
