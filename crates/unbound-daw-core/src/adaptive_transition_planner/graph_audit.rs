use crate::adaptive_transition_planner::bridge_splicer::validate_segment_summary;
use crate::adaptive_transition_planner::fade_window::PlannerFadeConfig;
use crate::adaptive_transition_planner::sync_resolver::SYNC_POLICY_IMMEDIATE;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannerCustomCue {
    pub cue_tag_id: u32,
    pub tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannerSegmentSummary {
    pub segment_id: u32,
    pub name_zh: String,
    pub bpm_milli: u32,
    pub beats_per_bar: u8,
    pub beat_unit_den: u8,
    pub total_length_ticks: u64,
    pub entry_cue_tick: u64,
    pub exit_cue_tick: u64,
    pub loop_enabled: bool,
    pub custom_cues: Vec<PlannerCustomCue>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PlannerSegmentMatcher {
    Any,
    Specific(u32),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlannerRuleSummary {
    pub rule_id: u32,
    pub priority: u16,
    pub source: PlannerSegmentMatcher,
    pub destination: PlannerSegmentMatcher,
    pub sync_policy_code: u8,
    pub grid_ticks: u64,
    pub target_custom_cue_tag: Option<u32>,
    pub bridge_segment_id: Option<u32>,
    pub fade: PlannerFadeConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphDiagnosticKind {
    DeadEndSegment,
    ZeroDurationCycle,
    UnreachableSegment,
    AmbiguousTransitionRule,
    InvalidTransitionBridge,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphDiagnostic {
    pub kind: GraphDiagnosticKind,
    pub segment_ids: Vec<u32>,
    pub rule_ids: Vec<u32>,
    pub detail_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DfsColor {
    White,
    Gray,
    Black,
}

fn expand_sources(
    matcher: PlannerSegmentMatcher,
    all_segment_ids: &[u32],
    segment_map: &BTreeMap<u32, &PlannerSegmentSummary>,
) -> Vec<u32> {
    match matcher {
        PlannerSegmentMatcher::Any => all_segment_ids.to_vec(),
        PlannerSegmentMatcher::Specific(id) => {
            if segment_map.contains_key(&id) {
                vec![id]
            } else {
                Vec::new()
            }
        }
    }
}

fn is_zero_duration_transition(
    source: &PlannerSegmentSummary,
    rule: &PlannerRuleSummary,
    segment_map: &BTreeMap<u32, &PlannerSegmentSummary>,
) -> bool {
    let bridge_has_positive_duration = match rule.bridge_segment_id {
        Some(bridge_id) => segment_map
            .get(&bridge_id)
            .is_some_and(|bridge| bridge.exit_cue_tick > bridge.entry_cue_tick),
        None => false,
    };
    if bridge_has_positive_duration {
        return false;
    }
    rule.sync_policy_code == SYNC_POLICY_IMMEDIATE || source.exit_cue_tick <= source.entry_cue_tick
}

fn canonicalize_cycle(cycle: &[u32]) -> Vec<u32> {
    if cycle.is_empty() {
        return Vec::new();
    }
    let mut min_idx = 0usize;
    let mut min_val = cycle[0];
    for (idx, &val) in cycle.iter().enumerate().skip(1) {
        if val < min_val {
            min_val = val;
            min_idx = idx;
        }
    }
    let mut rotated = Vec::with_capacity(cycle.len());
    rotated.extend_from_slice(&cycle[min_idx..]);
    rotated.extend_from_slice(&cycle[..min_idx]);
    rotated
}

fn dfs_zero_duration_cycles(
    node: u32,
    zero_adj: &BTreeMap<u32, Vec<(u32, u32)>>,
    colors: &mut BTreeMap<u32, DfsColor>,
    node_stack: &mut Vec<u32>,
    edge_stack: &mut Vec<u32>,
    seen_cycles: &mut BTreeSet<Vec<u32>>,
    diagnostics: &mut Vec<GraphDiagnostic>,
) {
    colors.insert(node, DfsColor::Gray);
    node_stack.push(node);

    if let Some(neighbors) = zero_adj.get(&node) {
        for &(next, rule_id) in neighbors {
            let next_color = colors.get(&next).copied().unwrap_or(DfsColor::White);
            match next_color {
                DfsColor::White => {
                    edge_stack.push(rule_id);
                    dfs_zero_duration_cycles(
                        next,
                        zero_adj,
                        colors,
                        node_stack,
                        edge_stack,
                        seen_cycles,
                        diagnostics,
                    );
                    edge_stack.pop();
                }
                DfsColor::Gray => {
                    if let Some(pos) = node_stack.iter().position(|&id| id == next) {
                        let raw_cycle = &node_stack[pos..];
                        let canonical = canonicalize_cycle(raw_cycle);
                        if seen_cycles.insert(canonical.clone()) {
                            let mut rule_ids: Vec<u32> = edge_stack[pos..].to_vec();
                            rule_ids.push(rule_id);
                            rule_ids.sort_unstable();
                            rule_ids.dedup();
                            diagnostics.push(GraphDiagnostic {
                                kind: GraphDiagnosticKind::ZeroDurationCycle,
                                segment_ids: canonical,
                                rule_ids,
                                detail_zh: String::from(
                                    "检测到零时长即时过渡闭环，可能导致无限空跳",
                                ),
                            });
                        }
                    }
                }
                DfsColor::Black => {}
            }
        }
    }

    node_stack.pop();
    colors.insert(node, DfsColor::Black);
}

pub fn audit_transition_graph(
    segments: &[PlannerSegmentSummary],
    rules: &[PlannerRuleSummary],
    initial_segment_id: Option<u32>,
) -> Vec<GraphDiagnostic> {
    let mut diagnostics = Vec::new();
    let mut segment_map: BTreeMap<u32, &PlannerSegmentSummary> = BTreeMap::new();
    for seg in segments {
        segment_map.insert(seg.segment_id, seg);
    }
    let all_segment_ids: Vec<u32> = segment_map.keys().copied().collect();

    let mut bridge_used_ids: BTreeSet<u32> = BTreeSet::new();
    let mut rule_group_map: BTreeMap<
        (u16, PlannerSegmentMatcher, PlannerSegmentMatcher),
        Vec<u32>,
    > = BTreeMap::new();

    for rule in rules {
        rule_group_map
            .entry((rule.priority, rule.source, rule.destination))
            .or_default()
            .push(rule.rule_id);

        if let Some(bridge_id) = rule.bridge_segment_id {
            bridge_used_ids.insert(bridge_id);
            match segment_map.get(&bridge_id) {
                None => {
                    diagnostics.push(GraphDiagnostic {
                        kind: GraphDiagnosticKind::InvalidTransitionBridge,
                        segment_ids: vec![bridge_id],
                        rule_ids: vec![rule.rule_id],
                        detail_zh: format!(
                            "过渡规则 {} 引用的桥段 {} 不存在",
                            rule.rule_id, bridge_id
                        ),
                    });
                }
                Some(bridge_seg) => {
                    if let Err(err) = validate_segment_summary(bridge_seg) {
                        diagnostics.push(GraphDiagnostic {
                            kind: GraphDiagnosticKind::InvalidTransitionBridge,
                            segment_ids: vec![bridge_id],
                            rule_ids: vec![rule.rule_id],
                            detail_zh: format!(
                                "过渡规则 {} 引用的桥段 {} 参数非法：{}",
                                rule.rule_id, bridge_id, err
                            ),
                        });
                    } else if rule.source == PlannerSegmentMatcher::Specific(bridge_id)
                        && rule.destination == PlannerSegmentMatcher::Specific(bridge_id)
                    {
                        diagnostics.push(GraphDiagnostic {
                            kind: GraphDiagnosticKind::InvalidTransitionBridge,
                            segment_ids: vec![bridge_id],
                            rule_ids: vec![rule.rule_id],
                            detail_zh: format!(
                                "过渡规则 {} 将桥段 {} 同时用作自环源与目标",
                                rule.rule_id, bridge_id
                            ),
                        });
                    }
                }
            }
        }
    }

    for ((priority, source, destination), mut ids) in rule_group_map {
        if ids.len() >= 2 {
            ids.sort_unstable();
            ids.dedup();
            let mut seg_ids = Vec::new();
            if let PlannerSegmentMatcher::Specific(src_id) = source {
                seg_ids.push(src_id);
            }
            if let PlannerSegmentMatcher::Specific(dst_id) = destination
                && !seg_ids.contains(&dst_id)
            {
                seg_ids.push(dst_id);
            }
            diagnostics.push(GraphDiagnostic {
                kind: GraphDiagnosticKind::AmbiguousTransitionRule,
                segment_ids: seg_ids,
                rule_ids: ids,
                detail_zh: format!("存在相同优先级（{priority}）与匹配条件的冲突过渡规则"),
            });
        }
    }

    let mut adj: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let mut adj_bridges: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    let mut zero_adj: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
    let mut referenced_as_endpoint: BTreeSet<u32> = BTreeSet::new();

    for &seg_id in &all_segment_ids {
        adj.entry(seg_id).or_default();
        zero_adj.entry(seg_id).or_default();
    }

    for rule in rules {
        let srcs = expand_sources(rule.source, &all_segment_ids, &segment_map);
        let dsts = expand_sources(rule.destination, &all_segment_ids, &segment_map);
        let is_wildcard = rule.source == PlannerSegmentMatcher::Any
            || rule.destination == PlannerSegmentMatcher::Any;

        if let PlannerSegmentMatcher::Specific(id) = rule.source {
            referenced_as_endpoint.insert(id);
        }
        if let PlannerSegmentMatcher::Specific(id) = rule.destination {
            referenced_as_endpoint.insert(id);
        }

        for &src in &srcs {
            for &dst in &dsts {
                if is_wildcard && src == dst {
                    continue;
                }
                adj.entry(src).or_default().insert(dst);
                if let Some(bridge_id) = rule.bridge_segment_id
                    && segment_map.contains_key(&bridge_id)
                {
                    adj_bridges.entry(src).or_default().insert(bridge_id);
                }
                if let Some(src_seg) = segment_map.get(&src)
                    && is_zero_duration_transition(src_seg, rule, &segment_map)
                {
                    zero_adj.entry(src).or_default().push((dst, rule.rule_id));
                }
            }
        }
    }

    for neighbors in zero_adj.values_mut() {
        neighbors.sort_unstable();
        neighbors.dedup();
    }

    if let Some(init_id) = initial_segment_id {
        let mut visited: BTreeSet<u32> = BTreeSet::new();
        if segment_map.contains_key(&init_id) {
            let mut queue = VecDeque::new();
            visited.insert(init_id);
            queue.push_back(init_id);
            while let Some(curr) = queue.pop_front() {
                if let Some(bridges) = adj_bridges.get(&curr) {
                    for &bridge_id in bridges {
                        visited.insert(bridge_id);
                    }
                }
                if let Some(nexts) = adj.get(&curr) {
                    for &next in nexts {
                        if visited.insert(next) {
                            queue.push_back(next);
                        }
                    }
                }
            }
        }
        for &seg_id in &all_segment_ids {
            if !visited.contains(&seg_id) {
                diagnostics.push(GraphDiagnostic {
                    kind: GraphDiagnosticKind::UnreachableSegment,
                    segment_ids: vec![seg_id],
                    rule_ids: Vec::new(),
                    detail_zh: format!("段落 {seg_id} 从初始段落 {init_id} 不可达"),
                });
            }
        }
    }

    for &seg_id in &all_segment_ids {
        let is_pure_bridge = bridge_used_ids.contains(&seg_id)
            && !referenced_as_endpoint.contains(&seg_id)
            && initial_segment_id != Some(seg_id);
        if is_pure_bridge {
            continue;
        }
        let has_outbound_exit = adj
            .get(&seg_id)
            .is_some_and(|targets| targets.iter().any(|&dst| dst != seg_id));
        let loop_enabled = segment_map.get(&seg_id).is_some_and(|seg| seg.loop_enabled);
        let is_dead_end = if all_segment_ids.len() > 1 {
            !has_outbound_exit
        } else {
            !has_outbound_exit && !loop_enabled
        };
        if is_dead_end {
            diagnostics.push(GraphDiagnostic {
                kind: GraphDiagnosticKind::DeadEndSegment,
                segment_ids: vec![seg_id],
                rule_ids: Vec::new(),
                detail_zh: format!("段落 {seg_id} 缺少向其他段落的有效出边，存在吸收死锁风险"),
            });
        }
    }

    let mut colors: BTreeMap<u32, DfsColor> = all_segment_ids
        .iter()
        .map(|&id| (id, DfsColor::White))
        .collect();
    let mut node_stack = Vec::new();
    let mut edge_stack = Vec::new();
    let mut seen_cycles = BTreeSet::new();

    for &seg_id in &all_segment_ids {
        if colors.get(&seg_id).copied() == Some(DfsColor::White) {
            dfs_zero_duration_cycles(
                seg_id,
                &zero_adj,
                &mut colors,
                &mut node_stack,
                &mut edge_stack,
                &mut seen_cycles,
                &mut diagnostics,
            );
        }
    }

    diagnostics
}
