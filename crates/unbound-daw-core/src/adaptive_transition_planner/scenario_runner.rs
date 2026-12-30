use crate::adaptive_transition_planner::bridge_splicer::{
    PlannedSegmentTransition, TransitionPlanRequest, plan_horizontal_transition,
    validate_segment_summary,
};
use crate::adaptive_transition_planner::error::TransitionPlannerError;
use crate::adaptive_transition_planner::export::compute_scenario_timeline_checksum;
use crate::adaptive_transition_planner::fade_window::PlannerFadeConfig;
use crate::adaptive_transition_planner::graph_audit::{
    PlannerRuleSummary, PlannerSegmentMatcher, PlannerSegmentSummary,
};
use crate::adaptive_transition_planner::sync_resolver::{
    SYNC_POLICY_CUSTOM_CUE, SYNC_POLICY_IMMEDIATE, resolve_next_sync_tick, samples_to_ticks,
    ticks_to_samples,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannerStateSwitchRoute {
    pub state_conditions: BTreeMap<u32, u32>,
    pub switch_conditions: BTreeMap<u32, u32>,
    pub target_segment_id: u32,
    pub priority: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlannerStingerSummary {
    pub stinger_id: u32,
    pub name_zh: String,
    pub sync_policy_code: u8,
    pub grid_ticks: u64,
    pub target_custom_cue_tag: Option<u32>,
    pub duck_main_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlannerGraphSnapshot {
    pub initial_segment_id: Option<u32>,
    pub segments: BTreeMap<u32, PlannerSegmentSummary>,
    pub routes: Vec<PlannerStateSwitchRoute>,
    pub rules: Vec<PlannerRuleSummary>,
    pub stingers: BTreeMap<u32, PlannerStingerSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ScenarioEventAction {
    SetState { group_id: u32, value_id: u32 },
    SetSwitch { group_id: u32, value_id: u32 },
    SetRtpc { rtpc_id: u32, value: f64 },
    TriggerStinger { stinger_id: u32 },
    ForceSegment { segment_id: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioScriptEvent {
    pub time_samples: u64,
    pub action: ScenarioEventAction,
    pub note_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioReplayRecord {
    pub sequence_index: u32,
    pub trigger_sample: u64,
    pub executed_sample: u64,
    pub event_kind_zh: String,
    pub from_segment_id: Option<u32>,
    pub to_segment_id: Option<u32>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioReplayTimeline {
    pub sample_rate_hz: u32,
    pub total_duration_samples: u64,
    pub transitions: Vec<PlannedSegmentTransition>,
    pub records: Vec<ScenarioReplayRecord>,
    pub checksum_fnv1a: u64,
}

fn resolve_target_segment(
    routes: &[PlannerStateSwitchRoute],
    active_states: &BTreeMap<u32, u32>,
    active_switches: &BTreeMap<u32, u32>,
) -> Option<u32> {
    let mut best: Option<(u16, usize, u32)> = None;
    for route in routes {
        let state_ok = route
            .state_conditions
            .iter()
            .all(|(k, v)| active_states.get(k) == Some(v));
        if !state_ok {
            continue;
        }
        let switch_ok = route
            .switch_conditions
            .iter()
            .all(|(k, v)| active_switches.get(k) == Some(v));
        if !switch_ok {
            continue;
        }
        let specificity = route.state_conditions.len() + route.switch_conditions.len();
        let candidate = (route.priority, specificity, route.target_segment_id);
        let replace = match best {
            None => true,
            Some((best_prio, best_spec, best_target)) => {
                candidate.0 > best_prio
                    || (candidate.0 == best_prio && candidate.1 > best_spec)
                    || (candidate.0 == best_prio
                        && candidate.1 == best_spec
                        && candidate.2 < best_target)
            }
        };
        if replace {
            best = Some(candidate);
        }
    }
    best.map(|(_, _, target_id)| target_id)
}

fn match_rule_specificity(matcher: PlannerSegmentMatcher, id: u32) -> Option<u8> {
    match matcher {
        PlannerSegmentMatcher::Specific(expected) if expected == id => Some(2),
        PlannerSegmentMatcher::Any => Some(1),
        PlannerSegmentMatcher::Specific(_) => None,
    }
}

fn match_transition_rule(
    rules: &[PlannerRuleSummary],
    src_id: u32,
    dst_id: u32,
) -> Option<&PlannerRuleSummary> {
    let mut best: Option<(u16, u8, u32, &PlannerRuleSummary)> = None;
    for rule in rules {
        let Some(src_spec) = match_rule_specificity(rule.source, src_id) else {
            continue;
        };
        let Some(dst_spec) = match_rule_specificity(rule.destination, dst_id) else {
            continue;
        };
        let spec_score = src_spec + dst_spec;
        let replace = match best {
            None => true,
            Some((best_prio, best_spec, best_id, _)) => {
                rule.priority > best_prio
                    || (rule.priority == best_prio && spec_score > best_spec)
                    || (rule.priority == best_prio
                        && spec_score == best_spec
                        && rule.rule_id < best_id)
            }
        };
        if replace {
            best = Some((rule.priority, spec_score, rule.rule_id, rule));
        }
    }
    best.map(|(_, _, _, rule)| rule)
}

fn compute_segment_now_tick(
    segment: &PlannerSegmentSummary,
    trigger_sample: u64,
    segment_origin_sample: u64,
    sample_rate_hz: u32,
) -> Result<(u64, u64), TransitionPlannerError> {
    let elapsed_samples = trigger_sample.saturating_sub(segment_origin_sample);
    let raw_tick = samples_to_ticks(elapsed_samples, segment.bpm_milli, sample_rate_hz)?;
    if segment.loop_enabled && raw_tick >= segment.exit_cue_tick {
        let body_ticks = segment.exit_cue_tick - segment.entry_cue_tick;
        let past_entry = raw_tick - segment.entry_cue_tick;
        let loops_completed = past_entry / body_ticks;
        let wrapped_tick = segment.entry_cue_tick + (past_entry % body_ticks);
        let loop_advance_ticks = loops_completed.checked_mul(body_ticks).ok_or(
            TransitionPlannerError::ArithmeticOverflow {
                context: "loop_advance_ticks",
            },
        )?;
        let loop_advance_samples =
            ticks_to_samples(loop_advance_ticks, segment.bpm_milli, sample_rate_hz)?;
        let effective_origin = segment_origin_sample.saturating_add(loop_advance_samples);
        Ok((wrapped_tick, effective_origin))
    } else {
        Ok((raw_tick, segment_origin_sample))
    }
}

struct ReplayContext {
    active_segment_id: Option<u32>,
    segment_origin_sample: u64,
    active_states: BTreeMap<u32, u32>,
    active_switches: BTreeMap<u32, u32>,
    rtpc_values: BTreeMap<u32, f64>,
    transitions: Vec<PlannedSegmentTransition>,
    records: Vec<ScenarioReplayRecord>,
    sequence_index: u32,
}

impl ReplayContext {
    fn push_record(
        &mut self,
        trigger_sample: u64,
        executed_sample: u64,
        event_kind_zh: &str,
        from_segment_id: Option<u32>,
        to_segment_id: Option<u32>,
        detail_zh: String,
    ) {
        self.records.push(ScenarioReplayRecord {
            sequence_index: self.sequence_index,
            trigger_sample,
            executed_sample,
            event_kind_zh: event_kind_zh.to_owned(),
            from_segment_id,
            to_segment_id,
            detail_zh,
        });
        self.sequence_index = self.sequence_index.saturating_add(1);
    }

    fn execute_segment_switch(
        &mut self,
        graph: &PlannerGraphSnapshot,
        target_id: u32,
        trigger_sample: u64,
        sample_rate_hz: u32,
        reason_zh: &str,
    ) -> Result<(), TransitionPlannerError> {
        let Some(dst_seg) = graph.segments.get(&target_id) else {
            return Err(TransitionPlannerError::SegmentNotFound {
                segment_id: target_id,
            });
        };

        let Some(src_id) = self.active_segment_id else {
            self.active_segment_id = Some(target_id);
            let dst_entry_samples =
                ticks_to_samples(dst_seg.entry_cue_tick, dst_seg.bpm_milli, sample_rate_hz)?;
            self.segment_origin_sample = trigger_sample.saturating_sub(dst_entry_samples);
            self.push_record(
                trigger_sample,
                trigger_sample,
                "段落激活",
                None,
                Some(target_id),
                format!("{reason_zh}：激活初始段落 {}", dst_seg.name_zh),
            );
            return Ok(());
        };

        if src_id == target_id {
            return Ok(());
        }

        let Some(src_seg) = graph.segments.get(&src_id) else {
            return Err(TransitionPlannerError::SegmentNotFound { segment_id: src_id });
        };

        let (now_tick, effective_origin) = compute_segment_now_tick(
            src_seg,
            trigger_sample,
            self.segment_origin_sample,
            sample_rate_hz,
        )?;

        let matched_rule = match_transition_rule(&graph.rules, src_id, target_id);
        let (sync_policy_code, grid_ticks, target_custom_cue_tag, fade, bridge) = match matched_rule
        {
            Some(rule) => {
                let bridge_seg = match rule.bridge_segment_id {
                    Some(bridge_id) => {
                        let Some(seg) = graph.segments.get(&bridge_id) else {
                            return Err(TransitionPlannerError::InvalidBridgeSegment {
                                bridge_segment_id: bridge_id,
                                reason_zh: String::from("规则引用的桥段不存在"),
                            });
                        };
                        Some(seg.clone())
                    }
                    None => None,
                };
                (
                    rule.sync_policy_code,
                    rule.grid_ticks,
                    rule.target_custom_cue_tag,
                    rule.fade,
                    bridge_seg,
                )
            }
            None => (
                SYNC_POLICY_IMMEDIATE,
                0,
                None,
                PlannerFadeConfig::default(),
                None,
            ),
        };

        let req = TransitionPlanRequest {
            source: src_seg.clone(),
            destination: dst_seg.clone(),
            bridge,
            now_tick,
            timeline_origin_sample: effective_origin,
            sample_rate_hz,
            sync_policy_code,
            grid_ticks,
            target_custom_cue_tag,
            fade,
        };
        let planned = plan_horizontal_transition(&req)?;
        let executed_sample = planned.sync_sample;
        let dest_align_sample = planned.bridge_exit_sample.unwrap_or(planned.sync_sample);
        let dst_entry_samples =
            ticks_to_samples(dst_seg.entry_cue_tick, dst_seg.bpm_milli, sample_rate_hz)?;

        let bridge_desc = match planned.bridge_segment_id {
            Some(bid) => format!("（经桥段 {bid}）"),
            None => String::new(),
        };
        self.push_record(
            trigger_sample,
            executed_sample,
            "水平过渡",
            Some(src_id),
            Some(target_id),
            format!(
                "{reason_zh}：{} -> {}{bridge_desc}，sync_tick={}",
                src_seg.name_zh, dst_seg.name_zh, planned.sync_tick
            ),
        );
        self.transitions.push(planned);
        self.active_segment_id = Some(target_id);
        self.segment_origin_sample = dest_align_sample.saturating_sub(dst_entry_samples);
        Ok(())
    }
}

pub fn run_deterministic_scenario_script(
    graph: &PlannerGraphSnapshot,
    events: &[ScenarioScriptEvent],
    sample_rate_hz: u32,
    total_duration_samples: u64,
) -> Result<ScenarioReplayTimeline, TransitionPlannerError> {
    if sample_rate_hz == 0 {
        return Err(TransitionPlannerError::InvalidSampleRate { sample_rate_hz });
    }
    for segment in graph.segments.values() {
        validate_segment_summary(segment)?;
    }
    if let Some(init_id) = graph.initial_segment_id
        && !graph.segments.contains_key(&init_id)
    {
        return Err(TransitionPlannerError::SegmentNotFound {
            segment_id: init_id,
        });
    }

    let mut indexed_events: Vec<(u64, usize, &ScenarioScriptEvent)> = events
        .iter()
        .enumerate()
        .filter(|(_, ev)| ev.time_samples <= total_duration_samples)
        .map(|(idx, ev)| (ev.time_samples, idx, ev))
        .collect();
    indexed_events.sort_by_key(|&(time, idx, _)| (time, idx));

    let mut ctx = ReplayContext {
        active_segment_id: graph.initial_segment_id,
        segment_origin_sample: 0,
        active_states: BTreeMap::new(),
        active_switches: BTreeMap::new(),
        rtpc_values: BTreeMap::new(),
        transitions: Vec::new(),
        records: Vec::new(),
        sequence_index: 0,
    };

    for (trigger_sample, _, event) in indexed_events {
        match &event.action {
            ScenarioEventAction::SetState { group_id, value_id } => {
                ctx.active_states.insert(*group_id, *value_id);
                let note = if event.note_zh.is_empty() {
                    format!("状态组 {group_id} 切换为 {value_id}")
                } else {
                    format!("状态组 {group_id}={value_id}（{}）", event.note_zh)
                };
                let curr = ctx.active_segment_id;
                ctx.push_record(trigger_sample, trigger_sample, "状态切换", curr, curr, note);
                if let Some(target_id) =
                    resolve_target_segment(&graph.routes, &ctx.active_states, &ctx.active_switches)
                {
                    ctx.execute_segment_switch(
                        graph,
                        target_id,
                        trigger_sample,
                        sample_rate_hz,
                        "状态路由触发",
                    )?;
                }
            }
            ScenarioEventAction::SetSwitch { group_id, value_id } => {
                ctx.active_switches.insert(*group_id, *value_id);
                let note = if event.note_zh.is_empty() {
                    format!("开关组 {group_id} 切换为 {value_id}")
                } else {
                    format!("开关组 {group_id}={value_id}（{}）", event.note_zh)
                };
                let curr = ctx.active_segment_id;
                ctx.push_record(trigger_sample, trigger_sample, "开关切换", curr, curr, note);
                if let Some(target_id) =
                    resolve_target_segment(&graph.routes, &ctx.active_states, &ctx.active_switches)
                {
                    ctx.execute_segment_switch(
                        graph,
                        target_id,
                        trigger_sample,
                        sample_rate_hz,
                        "开关路由触发",
                    )?;
                }
            }
            ScenarioEventAction::SetRtpc { rtpc_id, value } => {
                if !value.is_finite() {
                    return Err(TransitionPlannerError::InvalidRtpcValue { rtpc_id: *rtpc_id });
                }
                ctx.rtpc_values.insert(*rtpc_id, *value);
                let detail = if event.note_zh.is_empty() {
                    format!("RTPC {rtpc_id} = {value:.4}")
                } else {
                    format!("RTPC {rtpc_id} = {value:.4}（{}）", event.note_zh)
                };
                let curr = ctx.active_segment_id;
                ctx.push_record(
                    trigger_sample,
                    trigger_sample,
                    "参数更新",
                    curr,
                    curr,
                    detail,
                );
            }
            ScenarioEventAction::TriggerStinger { stinger_id } => {
                let mut executed_sample = trigger_sample;
                let mut stinger_name = format!("提示音#{stinger_id}");
                if let Some(stinger) = graph.stingers.get(stinger_id) {
                    stinger_name = stinger.name_zh.clone();
                    if let Some(active_id) = ctx.active_segment_id
                        && let Some(active_seg) = graph.segments.get(&active_id)
                    {
                        let (now_tick, effective_origin) = compute_segment_now_tick(
                            active_seg,
                            trigger_sample,
                            ctx.segment_origin_sample,
                            sample_rate_hz,
                        )?;
                        let custom_ticks: Vec<u64> =
                            if stinger.sync_policy_code == SYNC_POLICY_CUSTOM_CUE {
                                match stinger.target_custom_cue_tag {
                                    Some(tag) => active_seg
                                        .custom_cues
                                        .iter()
                                        .filter(|c| c.cue_tag_id == tag)
                                        .map(|c| c.tick)
                                        .collect(),
                                    None => active_seg.custom_cues.iter().map(|c| c.tick).collect(),
                                }
                            } else {
                                Vec::new()
                            };
                        let sync_tick = resolve_next_sync_tick(
                            now_tick,
                            active_seg.entry_cue_tick,
                            active_seg.exit_cue_tick,
                            active_seg.beats_per_bar,
                            active_seg.beat_unit_den,
                            stinger.sync_policy_code,
                            stinger.grid_ticks,
                            &custom_ticks,
                        )?;
                        let sync_offset =
                            ticks_to_samples(sync_tick, active_seg.bpm_milli, sample_rate_hz)?;
                        executed_sample = effective_origin.saturating_add(sync_offset);
                    }
                }
                let detail = if event.note_zh.is_empty() {
                    format!("量化叠加 {stinger_name}")
                } else {
                    format!("量化叠加 {stinger_name}（{}）", event.note_zh)
                };
                let curr = ctx.active_segment_id;
                ctx.push_record(
                    trigger_sample,
                    executed_sample,
                    "触发提示音",
                    curr,
                    curr,
                    detail,
                );
            }
            ScenarioEventAction::ForceSegment { segment_id } => {
                let reason = if event.note_zh.is_empty() {
                    String::from("强制切段")
                } else {
                    format!("强制切段（{}）", event.note_zh)
                };
                ctx.execute_segment_switch(
                    graph,
                    *segment_id,
                    trigger_sample,
                    sample_rate_hz,
                    &reason,
                )?;
            }
        }
    }

    let mut timeline = ScenarioReplayTimeline {
        sample_rate_hz,
        total_duration_samples,
        transitions: ctx.transitions,
        records: ctx.records,
        checksum_fnv1a: 0,
    };
    timeline.checksum_fnv1a = compute_scenario_timeline_checksum(&timeline)?;
    Ok(timeline)
}
