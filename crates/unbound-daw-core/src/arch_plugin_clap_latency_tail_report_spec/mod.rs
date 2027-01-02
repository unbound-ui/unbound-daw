use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClapExtensionKind {
    Latency,
    Tail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClapThreadKind {
    MainThread,
    AudioThread,
    BackgroundThread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClapActivationState {
    Inactive,
    ActiveIdle,
    ActiveProcessing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailKind {
    Finite { samples: u32 },
    Infinite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecalcTriggerReason {
    LatencyChanged,
    TailChanged,
    SampleRateChanged,
    PluginBypassToggled,
    PluginActivated,
    PluginDeactivated,
    TopologyChanged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecalcDispatchMode {
    ImmediateOnMainThread,
    DeferredToMainThread,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecPolicy {
    pub min_sample_rate_hz: u32,
    pub max_sample_rate_hz: u32,
    pub max_latency_samples: u32,
    pub max_finite_tail_samples: u32,
    pub sentinel_guard_band: u32,
    pub min_debounce_us: u64,
    pub offline_bounce_mode: bool,
    pub forbid_infinite_tail_in_bounce: bool,
    pub bounce_tail_cap_samples: u32,
}

impl Default for SpecPolicy {
    fn default() -> Self {
        Self {
            min_sample_rate_hz: 8_000,
            max_sample_rate_hz: 768_000,
            max_latency_samples: 480_000,
            max_finite_tail_samples: 14_400_000,
            sentinel_guard_band: 1_024,
            min_debounce_us: 1_000,
            offline_bounce_mode: false,
            forbid_infinite_tail_in_bounce: true,
            bounce_tail_cap_samples: 960_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyReport {
    pub plugin_id: String,
    pub reported_samples: u32,
    pub sample_rate_hz: u32,
    pub thread: ClapThreadKind,
    pub activation_state: ClapActivationState,
    pub host_changed_notified: bool,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailReport {
    pub plugin_id: String,
    pub raw_tail_samples: u32,
    pub sample_rate_hz: u32,
    pub thread: ClapThreadKind,
    pub activation_state: ClapActivationState,
    pub host_changed_notified: bool,
    pub has_feedback_or_reverb: bool,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecalcTriggerRequest {
    pub plugin_id: String,
    pub reason: RecalcTriggerReason,
    pub origin_thread: ClapThreadKind,
    pub target_thread: ClapThreadKind,
    pub old_latency_samples: u32,
    pub new_latency_samples: u32,
    pub old_tail_samples: u32,
    pub new_tail_samples: u32,
    pub is_audio_thread_realtime: bool,
    pub debounce_elapsed_us: u64,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginLatencyTailState {
    pub plugin_id: String,
    pub latency_samples: u32,
    pub tail_kind: TailKind,
    pub sample_rate_hz: u32,
    pub last_latency_seq: Option<u64>,
    pub last_tail_seq: Option<u64>,
    pub last_recalc_seq: Option<u64>,
    pub needs_main_thread_recalc: bool,
    pub pending_reasons: BTreeSet<RecalcTriggerReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyEvalOutcome {
    pub plugin_id: String,
    pub previous_samples: Option<u32>,
    pub current_samples: u32,
    pub changed: bool,
    pub latency_ms_scaled_1000: u64,
    pub recalc_required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailEvalOutcome {
    pub plugin_id: String,
    pub previous_tail: Option<TailKind>,
    pub current_tail: TailKind,
    pub changed: bool,
    pub effective_bounce_tail_samples: u32,
    pub recalc_required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecalcPlan {
    pub plugin_id: String,
    pub reason: RecalcTriggerReason,
    pub dispatch_mode: RecalcDispatchMode,
    pub latency_delta: i64,
    pub tail_became_infinite: bool,
    pub tail_cleared_infinite: bool,
    pub needs_graph_pdc_rebuild: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainCompensationSummary {
    pub plugin_count: usize,
    pub total_latency_samples: u64,
    pub max_finite_tail_samples: u32,
    pub has_infinite_tail: bool,
    pub dirty_plugins: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistrySummary {
    pub tracked_plugins: usize,
    pub dirty_plugins: usize,
    pub infinite_tail_plugins: usize,
    pub total_latency_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    EmptyPluginId,
    InvalidPluginIdChar {
        plugin_id: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
        min: u32,
        max: u32,
    },
    LatencyExceedsLimit {
        plugin_id: String,
        reported: u32,
        max: u32,
    },
    TailExceedsFiniteLimit {
        plugin_id: String,
        reported: u32,
        max: u32,
    },
    SuspiciousTailSentinel {
        plugin_id: String,
        reported: u32,
    },
    InfiniteTailForbiddenInBounce {
        plugin_id: String,
    },
    NonMainThreadHostNotify {
        plugin_id: String,
        extension: ClapExtensionKind,
        thread: ClapThreadKind,
    },
    UnnotifiedLatencyChange {
        plugin_id: String,
        old_samples: u32,
        new_samples: u32,
    },
    UnnotifiedTailChange {
        plugin_id: String,
        old_raw: u32,
        new_raw: u32,
    },
    NonMonotonicSequence {
        plugin_id: String,
        last_seq: u64,
        new_seq: u64,
    },
    InvalidRecalcTargetThread {
        plugin_id: String,
        target_thread: ClapThreadKind,
    },
    RedundantRecalcTrigger {
        plugin_id: String,
        reason: RecalcTriggerReason,
    },
    DebounceWindowNotElapsed {
        plugin_id: String,
        elapsed_us: u64,
        min_us: u64,
    },
    PluginNotTracked {
        plugin_id: String,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::InvalidPluginIdChar { plugin_id } => {
                write!(f, "插件标识包含非法控制字符或首尾空白：{plugin_id}")
            }
            Self::InvalidSampleRate {
                sample_rate_hz,
                min,
                max,
            } => write!(
                f,
                "采样率超出合法范围：{sample_rate_hz} Hz（允许 {min}..={max} Hz）"
            ),
            Self::LatencyExceedsLimit {
                plugin_id,
                reported,
                max,
            } => write!(
                f,
                "插件 {plugin_id} 上报采样延迟超限：{reported} 采样（上限 {max}）"
            ),
            Self::TailExceedsFiniteLimit {
                plugin_id,
                reported,
                max,
            } => write!(
                f,
                "插件 {plugin_id} 上报有限尾音超限：{reported} 采样（上限 {max}）"
            ),
            Self::SuspiciousTailSentinel {
                plugin_id,
                reported,
            } => write!(
                f,
                "插件 {plugin_id} 尾音值 {reported} 异常接近无限尾音哨兵值"
            ),
            Self::InfiniteTailForbiddenInBounce { plugin_id } => {
                write!(f, "离线并轨模式下禁止插件 {plugin_id} 标记无限尾音")
            }
            Self::NonMainThreadHostNotify {
                plugin_id,
                extension,
                thread,
            } => write!(
                f,
                "插件 {plugin_id} 在非主线程 {thread:?} 调用 {extension:?} 变更通知"
            ),
            Self::UnnotifiedLatencyChange {
                plugin_id,
                old_samples,
                new_samples,
            } => write!(
                f,
                "插件 {plugin_id} 延迟从 {old_samples} 变为 {new_samples} 但未触发宿主延迟变更通知"
            ),
            Self::UnnotifiedTailChange {
                plugin_id,
                old_raw,
                new_raw,
            } => write!(
                f,
                "插件 {plugin_id} 尾音从 {old_raw} 变为 {new_raw} 但未触发宿主尾音变更通知"
            ),
            Self::NonMonotonicSequence {
                plugin_id,
                last_seq,
                new_seq,
            } => write!(
                f,
                "插件 {plugin_id} 序列号未严格递增：上次 {last_seq}，本次 {new_seq}"
            ),
            Self::InvalidRecalcTargetThread {
                plugin_id,
                target_thread,
            } => write!(
                f,
                "插件 {plugin_id} 重算目标线程必须为主线程，当前为 {target_thread:?}"
            ),
            Self::RedundantRecalcTrigger { plugin_id, reason } => {
                write!(f, "插件 {plugin_id} 触发了无实质变更的冗余重算：{reason:?}")
            }
            Self::DebounceWindowNotElapsed {
                plugin_id,
                elapsed_us,
                min_us,
            } => write!(
                f,
                "插件 {plugin_id} 重算触发未满防抖窗口：{elapsed_us} us（最小 {min_us} us）"
            ),
            Self::PluginNotTracked { plugin_id } => {
                write!(f, "未找到已登记的插件状态：{plugin_id}")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算发生整数溢出：{context}")
            }
        }
    }
}

impl std::error::Error for SpecError {}

pub fn classify_tail(raw_tail_samples: u32) -> TailKind {
    if raw_tail_samples == u32::MAX {
        TailKind::Infinite
    } else {
        TailKind::Finite {
            samples: raw_tail_samples,
        }
    }
}

pub fn tail_to_raw(tail: TailKind) -> u32 {
    match tail {
        TailKind::Finite { samples } => samples,
        TailKind::Infinite => u32::MAX,
    }
}

fn validate_plugin_id(plugin_id: &str) -> Result<(), SpecError> {
    if plugin_id.trim().is_empty() {
        return Err(SpecError::EmptyPluginId);
    }
    if plugin_id.trim() != plugin_id || plugin_id.chars().any(char::is_control) {
        return Err(SpecError::InvalidPluginIdChar {
            plugin_id: plugin_id.to_owned(),
        });
    }
    Ok(())
}

fn validate_sample_rate(policy: &SpecPolicy, sample_rate_hz: u32) -> Result<(), SpecError> {
    if sample_rate_hz < policy.min_sample_rate_hz || sample_rate_hz > policy.max_sample_rate_hz {
        return Err(SpecError::InvalidSampleRate {
            sample_rate_hz,
            min: policy.min_sample_rate_hz,
            max: policy.max_sample_rate_hz,
        });
    }
    Ok(())
}

fn validate_sequence(
    plugin_id: &str,
    last_seq: Option<u64>,
    new_seq: u64,
) -> Result<(), SpecError> {
    if let Some(prev) = last_seq
        && new_seq <= prev
    {
        return Err(SpecError::NonMonotonicSequence {
            plugin_id: plugin_id.to_owned(),
            last_seq: prev,
            new_seq,
        });
    }
    Ok(())
}

fn samples_to_micros(samples: u32, sample_rate_hz: u32) -> Result<u64, SpecError> {
    let numerator =
        u64::from(samples)
            .checked_mul(1_000_000)
            .ok_or(SpecError::ArithmeticOverflow {
                context: "延迟毫秒缩放计算",
            })?;
    Ok(numerator / u64::from(sample_rate_hz))
}

#[derive(Debug, Clone)]
pub struct LatencyTailValidator {
    policy: SpecPolicy,
    states: BTreeMap<String, PluginLatencyTailState>,
    dirty_plugins: BTreeSet<String>,
}

impl LatencyTailValidator {
    pub fn new(policy: SpecPolicy) -> Self {
        Self {
            policy,
            states: BTreeMap::new(),
            dirty_plugins: BTreeSet::new(),
        }
    }

    pub fn policy(&self) -> &SpecPolicy {
        &self.policy
    }

    pub fn state(&self, plugin_id: &str) -> Option<&PluginLatencyTailState> {
        self.states.get(plugin_id)
    }

    pub fn apply_latency_report(
        &mut self,
        report: &LatencyReport,
    ) -> Result<LatencyEvalOutcome, SpecError> {
        validate_plugin_id(&report.plugin_id)?;
        validate_sample_rate(&self.policy, report.sample_rate_hz)?;

        if report.host_changed_notified && report.thread != ClapThreadKind::MainThread {
            return Err(SpecError::NonMainThreadHostNotify {
                plugin_id: report.plugin_id.clone(),
                extension: ClapExtensionKind::Latency,
                thread: report.thread,
            });
        }

        if report.reported_samples > self.policy.max_latency_samples {
            return Err(SpecError::LatencyExceedsLimit {
                plugin_id: report.plugin_id.clone(),
                reported: report.reported_samples,
                max: self.policy.max_latency_samples,
            });
        }

        let latency_ms_scaled_1000 =
            samples_to_micros(report.reported_samples, report.sample_rate_hz)?;

        let existing = self.states.get(&report.plugin_id);
        let previous_samples = existing.map(|s| s.latency_samples);
        let last_seq = existing.and_then(|s| s.last_latency_seq);
        validate_sequence(&report.plugin_id, last_seq, report.sequence)?;

        let changed = match previous_samples {
            Some(prev) => prev != report.reported_samples,
            None => report.reported_samples > 0,
        };

        if changed
            && report.activation_state == ClapActivationState::ActiveProcessing
            && !report.host_changed_notified
        {
            return Err(SpecError::UnnotifiedLatencyChange {
                plugin_id: report.plugin_id.clone(),
                old_samples: previous_samples.map_or(0, |v| v),
                new_samples: report.reported_samples,
            });
        }

        let recalc_required = changed || report.host_changed_notified;

        let entry = self
            .states
            .entry(report.plugin_id.clone())
            .or_insert_with(|| PluginLatencyTailState {
                plugin_id: report.plugin_id.clone(),
                latency_samples: 0,
                tail_kind: TailKind::Finite { samples: 0 },
                sample_rate_hz: report.sample_rate_hz,
                last_latency_seq: None,
                last_tail_seq: None,
                last_recalc_seq: None,
                needs_main_thread_recalc: false,
                pending_reasons: BTreeSet::new(),
            });

        let sample_rate_changed = entry.sample_rate_hz != report.sample_rate_hz;
        entry.latency_samples = report.reported_samples;
        entry.sample_rate_hz = report.sample_rate_hz;
        entry.last_latency_seq = Some(report.sequence);

        if recalc_required {
            entry.needs_main_thread_recalc = true;
            entry
                .pending_reasons
                .insert(RecalcTriggerReason::LatencyChanged);
            self.dirty_plugins.insert(report.plugin_id.clone());
        }
        if sample_rate_changed {
            entry.needs_main_thread_recalc = true;
            entry
                .pending_reasons
                .insert(RecalcTriggerReason::SampleRateChanged);
            self.dirty_plugins.insert(report.plugin_id.clone());
        }

        Ok(LatencyEvalOutcome {
            plugin_id: report.plugin_id.clone(),
            previous_samples,
            current_samples: report.reported_samples,
            changed,
            latency_ms_scaled_1000,
            recalc_required: recalc_required || sample_rate_changed,
        })
    }

    pub fn apply_tail_report(&mut self, report: &TailReport) -> Result<TailEvalOutcome, SpecError> {
        validate_plugin_id(&report.plugin_id)?;
        validate_sample_rate(&self.policy, report.sample_rate_hz)?;

        if report.host_changed_notified && report.thread != ClapThreadKind::MainThread {
            return Err(SpecError::NonMainThreadHostNotify {
                plugin_id: report.plugin_id.clone(),
                extension: ClapExtensionKind::Tail,
                thread: report.thread,
            });
        }

        let current_tail = classify_tail(report.raw_tail_samples);
        match current_tail {
            TailKind::Infinite => {
                if self.policy.offline_bounce_mode && self.policy.forbid_infinite_tail_in_bounce {
                    return Err(SpecError::InfiniteTailForbiddenInBounce {
                        plugin_id: report.plugin_id.clone(),
                    });
                }
            }
            TailKind::Finite { samples } => {
                let guard_threshold = u32::MAX.saturating_sub(self.policy.sentinel_guard_band);
                if samples >= guard_threshold {
                    return Err(SpecError::SuspiciousTailSentinel {
                        plugin_id: report.plugin_id.clone(),
                        reported: samples,
                    });
                }
                if samples > self.policy.max_finite_tail_samples {
                    return Err(SpecError::TailExceedsFiniteLimit {
                        plugin_id: report.plugin_id.clone(),
                        reported: samples,
                        max: self.policy.max_finite_tail_samples,
                    });
                }
            }
        }

        let existing = self.states.get(&report.plugin_id);
        let previous_tail = existing.map(|s| s.tail_kind);
        let last_seq = existing.and_then(|s| s.last_tail_seq);
        validate_sequence(&report.plugin_id, last_seq, report.sequence)?;

        let changed = match previous_tail {
            Some(prev) => prev != current_tail,
            None => report.raw_tail_samples > 0,
        };

        if changed
            && report.activation_state == ClapActivationState::ActiveProcessing
            && !report.host_changed_notified
        {
            return Err(SpecError::UnnotifiedTailChange {
                plugin_id: report.plugin_id.clone(),
                old_raw: previous_tail.map_or(0, tail_to_raw),
                new_raw: report.raw_tail_samples,
            });
        }

        let effective_bounce_tail_samples = match current_tail {
            TailKind::Infinite => self.policy.bounce_tail_cap_samples,
            TailKind::Finite { samples } => samples.min(self.policy.bounce_tail_cap_samples),
        };

        let recalc_required = changed || report.host_changed_notified;

        let entry = self
            .states
            .entry(report.plugin_id.clone())
            .or_insert_with(|| PluginLatencyTailState {
                plugin_id: report.plugin_id.clone(),
                latency_samples: 0,
                tail_kind: TailKind::Finite { samples: 0 },
                sample_rate_hz: report.sample_rate_hz,
                last_latency_seq: None,
                last_tail_seq: None,
                last_recalc_seq: None,
                needs_main_thread_recalc: false,
                pending_reasons: BTreeSet::new(),
            });

        entry.tail_kind = current_tail;
        entry.sample_rate_hz = report.sample_rate_hz;
        entry.last_tail_seq = Some(report.sequence);

        if recalc_required {
            entry.needs_main_thread_recalc = true;
            entry
                .pending_reasons
                .insert(RecalcTriggerReason::TailChanged);
            self.dirty_plugins.insert(report.plugin_id.clone());
        }

        Ok(TailEvalOutcome {
            plugin_id: report.plugin_id.clone(),
            previous_tail,
            current_tail,
            changed,
            effective_bounce_tail_samples,
            recalc_required,
        })
    }

    pub fn validate_recalc_trigger(
        &mut self,
        req: &RecalcTriggerRequest,
    ) -> Result<RecalcPlan, SpecError> {
        validate_plugin_id(&req.plugin_id)?;

        if req.target_thread != ClapThreadKind::MainThread {
            return Err(SpecError::InvalidRecalcTargetThread {
                plugin_id: req.plugin_id.clone(),
                target_thread: req.target_thread,
            });
        }

        if let Some(existing) = self.states.get(&req.plugin_id) {
            validate_sequence(&req.plugin_id, existing.last_recalc_seq, req.sequence)?;
        }

        if req.reason == RecalcTriggerReason::LatencyChanged
            && req.old_latency_samples == req.new_latency_samples
        {
            return Err(SpecError::RedundantRecalcTrigger {
                plugin_id: req.plugin_id.clone(),
                reason: req.reason,
            });
        }

        if req.reason == RecalcTriggerReason::TailChanged
            && req.old_tail_samples == req.new_tail_samples
        {
            return Err(SpecError::RedundantRecalcTrigger {
                plugin_id: req.plugin_id.clone(),
                reason: req.reason,
            });
        }

        let requires_debounce = matches!(
            req.reason,
            RecalcTriggerReason::LatencyChanged | RecalcTriggerReason::TailChanged
        );
        if requires_debounce && req.debounce_elapsed_us < self.policy.min_debounce_us {
            return Err(SpecError::DebounceWindowNotElapsed {
                plugin_id: req.plugin_id.clone(),
                elapsed_us: req.debounce_elapsed_us,
                min_us: self.policy.min_debounce_us,
            });
        }

        let dispatch_mode =
            if req.origin_thread == ClapThreadKind::MainThread && !req.is_audio_thread_realtime {
                RecalcDispatchMode::ImmediateOnMainThread
            } else {
                RecalcDispatchMode::DeferredToMainThread
            };

        let latency_delta = i64::from(req.new_latency_samples) - i64::from(req.old_latency_samples);
        let old_tail = classify_tail(req.old_tail_samples);
        let new_tail = classify_tail(req.new_tail_samples);
        let tail_became_infinite = old_tail != TailKind::Infinite && new_tail == TailKind::Infinite;
        let tail_cleared_infinite =
            old_tail == TailKind::Infinite && new_tail != TailKind::Infinite;

        let needs_graph_pdc_rebuild = latency_delta != 0
            || matches!(
                req.reason,
                RecalcTriggerReason::SampleRateChanged
                    | RecalcTriggerReason::PluginBypassToggled
                    | RecalcTriggerReason::PluginActivated
                    | RecalcTriggerReason::PluginDeactivated
                    | RecalcTriggerReason::TopologyChanged
            );

        if let Some(entry) = self.states.get_mut(&req.plugin_id) {
            entry.last_recalc_seq = Some(req.sequence);
            entry.needs_main_thread_recalc = true;
            entry.pending_reasons.insert(req.reason);
            self.dirty_plugins.insert(req.plugin_id.clone());
        }

        Ok(RecalcPlan {
            plugin_id: req.plugin_id.clone(),
            reason: req.reason,
            dispatch_mode,
            latency_delta,
            tail_became_infinite,
            tail_cleared_infinite,
            needs_graph_pdc_rebuild,
        })
    }

    pub fn compute_chain_compensation(
        &self,
        ordered_plugin_ids: &[&str],
    ) -> Result<ChainCompensationSummary, SpecError> {
        let mut total_latency_samples = 0u64;
        let mut max_finite_tail_samples = 0u32;
        let mut has_infinite_tail = false;
        let mut dirty_plugins = BTreeSet::new();

        for plugin_id in ordered_plugin_ids {
            let state = self
                .states
                .get(*plugin_id)
                .ok_or_else(|| SpecError::PluginNotTracked {
                    plugin_id: (*plugin_id).to_owned(),
                })?;

            total_latency_samples = total_latency_samples
                .checked_add(u64::from(state.latency_samples))
                .ok_or(SpecError::ArithmeticOverflow {
                    context: "插件链总延迟累加",
                })?;

            match state.tail_kind {
                TailKind::Infinite => {
                    has_infinite_tail = true;
                }
                TailKind::Finite { samples } => {
                    if samples > max_finite_tail_samples {
                        max_finite_tail_samples = samples;
                    }
                }
            }

            if state.needs_main_thread_recalc {
                dirty_plugins.insert(state.plugin_id.clone());
            }
        }

        Ok(ChainCompensationSummary {
            plugin_count: ordered_plugin_ids.len(),
            total_latency_samples,
            max_finite_tail_samples,
            has_infinite_tail,
            dirty_plugins,
        })
    }

    pub fn acknowledge_recalc(&mut self, plugin_id: &str) -> Result<(), SpecError> {
        let state = self
            .states
            .get_mut(plugin_id)
            .ok_or_else(|| SpecError::PluginNotTracked {
                plugin_id: plugin_id.to_owned(),
            })?;
        state.needs_main_thread_recalc = false;
        state.pending_reasons.clear();
        self.dirty_plugins.remove(plugin_id);
        Ok(())
    }

    pub fn summary(&self) -> RegistrySummary {
        let mut infinite_tail_plugins = 0usize;
        let mut total_latency_samples = 0u64;
        for state in self.states.values() {
            if state.tail_kind == TailKind::Infinite {
                infinite_tail_plugins += 1;
            }
            total_latency_samples =
                total_latency_samples.saturating_add(u64::from(state.latency_samples));
        }
        RegistrySummary {
            tracked_plugins: self.states.len(),
            dirty_plugins: self.dirty_plugins.len(),
            infinite_tail_plugins,
            total_latency_samples,
        }
    }
}

#[cfg(test)]
mod tests;
