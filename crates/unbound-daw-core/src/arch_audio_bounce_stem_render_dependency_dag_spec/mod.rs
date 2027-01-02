use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_TAIL_MS_LIMIT: u64 = 120_000;
const MIN_FILENAME_LEN: usize = 16;
const MAX_FILENAME_LEN: usize = 240;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StemRenderDagError {
    InvalidNodeId(String),
    DuplicateNodeId(String),
    MissingDependency {
        node_id: String,
        dependency_id: String,
    },
    SelfDependency(String),
    CycleDetected(Vec<String>),
    InvalidAudioParam(&'static str),
    InvalidNamingTemplate(String),
    NamingCollision {
        stem_id: String,
        resolved_path: String,
    },
    PathTraversalDetected {
        stem_id: String,
        segment: String,
    },
    InvalidOutputFormat(&'static str),
    EmptyRenderPlan,
    TailExceedsLimit {
        node_id: String,
        requested_frames: u64,
        max_frames: u64,
    },
}

impl fmt::Display for StemRenderDagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNodeId(id) => write!(f, "无效的分轨节点标识: {id}"),
            Self::DuplicateNodeId(id) => write!(f, "重复的分轨节点标识: {id}"),
            Self::MissingDependency {
                node_id,
                dependency_id,
            } => write!(f, "节点 {node_id} 引用了不存在的上游依赖: {dependency_id}"),
            Self::SelfDependency(id) => write!(f, "节点 {id} 存在非法自依赖"),
            Self::CycleDetected(cycle) => {
                write!(f, "渲染依赖图检测到循环依赖: {}", cycle.join(" -> "))
            }
            Self::InvalidAudioParam(msg) => write!(f, "无效的音频渲染参数: {msg}"),
            Self::InvalidNamingTemplate(msg) => write!(f, "无效的命名模板: {msg}"),
            Self::NamingCollision {
                stem_id,
                resolved_path,
            } => write!(f, "分轨 {stem_id} 输出路径发生冲突: {resolved_path}"),
            Self::PathTraversalDetected { stem_id, segment } => {
                write!(f, "分轨 {stem_id} 输出路径包含非法跳转片段: {segment}")
            }
            Self::InvalidOutputFormat(msg) => write!(f, "无效的输出格式参数: {msg}"),
            Self::EmptyRenderPlan => write!(f, "渲染计划中没有任何被选中的导出分轨"),
            Self::TailExceedsLimit {
                node_id,
                requested_frames,
                max_frames,
            } => write!(
                f,
                "节点 {node_id} 尾音延伸采样帧 {requested_frames} 超出上限 {max_frames}"
            ),
        }
    }
}

impl Error for StemRenderDagError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemNodeKind {
    AudioTrack,
    InstrumentTrack,
    Bus,
    SendFx,
    SidechainSource,
    Master,
}

impl StemNodeKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::AudioTrack => "audio",
            Self::InstrumentTrack => "inst",
            Self::Bus => "bus",
            Self::SendFx => "fx",
            Self::SidechainSource => "sc",
            Self::Master => "master",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputBitDepth {
    Pcm16,
    Pcm24,
    Float32,
}

impl OutputBitDepth {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pcm16 => "16bit",
            Self::Pcm24 => "24bit",
            Self::Float32 => "32f",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NormalizationMode {
    None,
    PeakDbfs(f64),
    IntegratedLufs(f64),
}

impl NormalizationMode {
    pub fn validate(self) -> Result<(), StemRenderDagError> {
        match self {
            Self::None => Ok(()),
            Self::PeakDbfs(db) => {
                if !db.is_finite() || !(-60.0..=0.0).contains(&db) {
                    return Err(StemRenderDagError::InvalidAudioParam(
                        "峰值归一化目标必须位于 [-60.0, 0.0] dBFS",
                    ));
                }
                Ok(())
            }
            Self::IntegratedLufs(lufs) => {
                if !lufs.is_finite() || !(-70.0..=-5.0).contains(&lufs) {
                    return Err(StemRenderDagError::InvalidAudioParam(
                        "响度归一化目标必须位于 [-70.0, -5.0] LUFS",
                    ));
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TailPolicy {
    StrictTrim,
    FixedMs(u64),
    ThresholdDecay {
        threshold_db: f64,
        silence_window_ms: u64,
        max_tail_ms: u64,
    },
    AutoFromEffects {
        min_tail_ms: u64,
        max_tail_ms: u64,
    },
}

impl TailPolicy {
    pub fn validate(self) -> Result<(), StemRenderDagError> {
        match self {
            Self::StrictTrim => Ok(()),
            Self::FixedMs(ms) => {
                if ms > MAX_TAIL_MS_LIMIT {
                    return Err(StemRenderDagError::InvalidAudioParam(
                        "固定尾音长度超出最大允许毫秒数",
                    ));
                }
                Ok(())
            }
            Self::ThresholdDecay {
                threshold_db,
                silence_window_ms,
                max_tail_ms,
            } => {
                if !threshold_db.is_finite() || !(-120.0..=0.0).contains(&threshold_db) {
                    return Err(StemRenderDagError::InvalidAudioParam(
                        "尾音衰减阈值必须位于 [-120.0, 0.0] dB",
                    ));
                }
                if silence_window_ms == 0 || max_tail_ms == 0 || max_tail_ms > MAX_TAIL_MS_LIMIT {
                    return Err(StemRenderDagError::InvalidAudioParam(
                        "尾音静音窗口与上限必须大于 0 且不超过最大允许毫秒数",
                    ));
                }
                Ok(())
            }
            Self::AutoFromEffects {
                min_tail_ms,
                max_tail_ms,
            } => {
                if min_tail_ms > max_tail_ms || max_tail_ms > MAX_TAIL_MS_LIMIT {
                    return Err(StemRenderDagError::InvalidAudioParam("自动尾音范围无效"));
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemRenderNode {
    pub id: String,
    pub display_name: String,
    pub kind: StemNodeKind,
    pub dependencies: BTreeSet<String>,
    pub effect_tail_ms: u64,
    pub selected_for_export: bool,
    pub channel_count: u8,
    pub group_name: String,
    pub track_index: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderRange {
    pub start_frame: u64,
    pub end_frame: u64,
    pub sample_rate_hz: u32,
}

impl RenderRange {
    pub fn validate(self) -> Result<(), StemRenderDagError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(StemRenderDagError::InvalidAudioParam("采样率超出支持范围"));
        }
        if self.end_frame <= self.start_frame {
            return Err(StemRenderDagError::InvalidAudioParam(
                "渲染结束采样帧必须大于起始采样帧",
            ));
        }
        Ok(())
    }

    pub fn ms_to_frames(self, ms: u64) -> u64 {
        let rate = u128::from(self.sample_rate_hz);
        let millis = u128::from(ms);
        let frames = (millis.saturating_mul(rate)).saturating_add(999) / 1_000;
        u64::try_from(frames).unwrap_or(u64::MAX)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailExtensionResult {
    pub node_id: String,
    pub intrinsic_tail_frames: u64,
    pub propagated_tail_frames: u64,
    pub policy_cap_frames: u64,
    pub effective_end_frame: u64,
    pub total_render_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionWave {
    pub wave_index: usize,
    pub node_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionStrategy {
    Reject,
    AppendCounter,
    AppendStemId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingTemplate {
    pub pattern: String,
    pub extension: String,
    pub lowercase_only: bool,
    pub max_filename_len: usize,
    pub collision_strategy: CollisionStrategy,
}

impl NamingTemplate {
    pub fn validate(&self) -> Result<(), StemRenderDagError> {
        if self.pattern.trim().is_empty() {
            return Err(StemRenderDagError::InvalidNamingTemplate(
                "模板表达式不能为空".to_string(),
            ));
        }
        let ext = self.extension.trim().trim_start_matches('.');
        if ext.is_empty()
            || !ext
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(StemRenderDagError::InvalidOutputFormat(
                "输出文件扩展名必须为非空字母数字",
            ));
        }
        if !(MIN_FILENAME_LEN..=MAX_FILENAME_LEN).contains(&self.max_filename_len) {
            return Err(StemRenderDagError::InvalidNamingTemplate(
                "最大文件名长度必须在有效区间内".to_string(),
            ));
        }
        let _ = parse_template_tokens(&self.pattern)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderConfig {
    pub project_name: String,
    pub output_dir: String,
    pub range: RenderRange,
    pub tail_policy: TailPolicy,
    pub bit_depth: OutputBitDepth,
    pub normalization: NormalizationMode,
    pub bpm: u32,
    pub naming: NamingTemplate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStemOutput {
    pub stem_id: String,
    pub wave_index: usize,
    pub filename: String,
    pub relative_path: String,
    pub collision_disambiguated: bool,
    pub effective_end_frame: u64,
    pub total_render_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemRenderPlan {
    pub nodes: BTreeMap<String, StemRenderNode>,
    pub waves: Vec<ExecutionWave>,
    pub topo_order: Vec<String>,
    pub tail_results: BTreeMap<String, TailExtensionResult>,
    pub outputs: Vec<ResolvedStemOutput>,
    pub required_closure: BTreeSet<String>,
    pub total_unique_files: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TemplateSegment {
    Literal(String),
    Token(String),
}

fn is_valid_node_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
        && id != "."
        && id != ".."
}

fn validate_nodes(
    nodes: &[StemRenderNode],
) -> Result<BTreeMap<String, StemRenderNode>, StemRenderDagError> {
    let mut map: BTreeMap<String, StemRenderNode> = BTreeMap::new();
    for node in nodes {
        if !is_valid_node_id(&node.id) {
            return Err(StemRenderDagError::InvalidNodeId(node.id.clone()));
        }
        if node.channel_count == 0 || node.channel_count > 64 {
            return Err(StemRenderDagError::InvalidAudioParam(
                "分轨声道数必须位于 [1, 64]",
            ));
        }
        if node.effect_tail_ms > MAX_TAIL_MS_LIMIT {
            return Err(StemRenderDagError::InvalidAudioParam(
                "节点自身尾音毫秒数超出上限",
            ));
        }
        if map.contains_key(&node.id) {
            return Err(StemRenderDagError::DuplicateNodeId(node.id.clone()));
        }
        map.insert(node.id.clone(), node.clone());
    }
    for (id, node) in &map {
        for dep in &node.dependencies {
            if dep == id {
                return Err(StemRenderDagError::SelfDependency(id.clone()));
            }
            if !map.contains_key(dep) {
                return Err(StemRenderDagError::MissingDependency {
                    node_id: id.clone(),
                    dependency_id: dep.clone(),
                });
            }
        }
    }
    Ok(map)
}

fn find_cycle_path(nodes: &BTreeMap<String, StemRenderNode>) -> Vec<String> {
    let mut color: BTreeMap<String, u8> = BTreeMap::new();
    let mut stack: Vec<String> = Vec::new();

    for id in nodes.keys() {
        if color.get(id).copied().unwrap_or(0) != 0 {
            continue;
        }
        if let Some(cycle) = dfs_cycle(id, nodes, &mut color, &mut stack) {
            return cycle;
        }
    }
    Vec::new()
}

fn dfs_cycle(
    current: &str,
    nodes: &BTreeMap<String, StemRenderNode>,
    color: &mut BTreeMap<String, u8>,
    stack: &mut Vec<String>,
) -> Option<Vec<String>> {
    color.insert(current.to_string(), 1);
    stack.push(current.to_string());

    if let Some(node) = nodes.get(current) {
        for dep in &node.dependencies {
            let state = color.get(dep).copied().unwrap_or(0);
            if state == 1 {
                let mut cycle = Vec::new();
                if let Some(pos) = stack.iter().position(|item| item == dep) {
                    cycle.extend(stack[pos..].iter().cloned());
                }
                cycle.push(dep.clone());
                return Some(cycle);
            }
            if state == 0
                && let Some(found) = dfs_cycle(dep, nodes, color, stack)
            {
                return Some(found);
            }
        }
    }

    stack.pop();
    color.insert(current.to_string(), 2);
    None
}

pub fn build_execution_waves(
    nodes: &BTreeMap<String, StemRenderNode>,
) -> Result<(Vec<ExecutionWave>, Vec<String>, BTreeMap<String, usize>), StemRenderDagError> {
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for id in nodes.keys() {
        in_degree.insert(id.clone(), 0);
        dependents.insert(id.clone(), BTreeSet::new());
    }

    for (id, node) in nodes {
        for dep in &node.dependencies {
            if let Some(deg) = in_degree.get_mut(id) {
                *deg += 1;
            }
            if let Some(set) = dependents.get_mut(dep) {
                set.insert(id.clone());
            }
        }
    }

    let mut ready: BTreeSet<String> = BTreeSet::new();
    for (id, &deg) in &in_degree {
        if deg == 0 {
            ready.insert(id.clone());
        }
    }

    let mut waves: Vec<ExecutionWave> = Vec::new();
    let mut topo_order: Vec<String> = Vec::new();
    let mut node_wave: BTreeMap<String, usize> = BTreeMap::new();

    while !ready.is_empty() {
        let wave_index = waves.len();
        let current_ids: Vec<String> = ready.iter().cloned().collect();
        ready.clear();

        let mut next_ready: BTreeSet<String> = BTreeSet::new();
        for id in &current_ids {
            topo_order.push(id.clone());
            node_wave.insert(id.clone(), wave_index);
            if let Some(children) = dependents.get(id) {
                for child in children {
                    if let Some(deg) = in_degree.get_mut(child) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            next_ready.insert(child.clone());
                        }
                    }
                }
            }
        }

        waves.push(ExecutionWave {
            wave_index,
            node_ids: current_ids,
        });
        ready = next_ready;
    }

    if topo_order.len() != nodes.len() {
        return Err(StemRenderDagError::CycleDetected(find_cycle_path(nodes)));
    }

    Ok((waves, topo_order, node_wave))
}

pub fn compute_minimal_render_closure(
    nodes: &BTreeMap<String, StemRenderNode>,
    target_ids: &BTreeSet<String>,
) -> Result<BTreeSet<String>, StemRenderDagError> {
    let mut closure: BTreeSet<String> = BTreeSet::new();
    let mut stack: Vec<String> = Vec::new();

    for target in target_ids {
        if !nodes.contains_key(target) {
            return Err(StemRenderDagError::MissingDependency {
                node_id: "export".to_string(),
                dependency_id: target.clone(),
            });
        }
        if closure.insert(target.clone()) {
            stack.push(target.clone());
        }
    }

    while let Some(current) = stack.pop() {
        if let Some(node) = nodes.get(&current) {
            for dep in &node.dependencies {
                if closure.insert(dep.clone()) {
                    stack.push(dep.clone());
                }
            }
        }
    }

    Ok(closure)
}

pub fn compute_tail_extensions(
    nodes: &BTreeMap<String, StemRenderNode>,
    topo_order: &[String],
    range: RenderRange,
    policy: TailPolicy,
) -> Result<BTreeMap<String, TailExtensionResult>, StemRenderDagError> {
    range.validate()?;
    policy.validate()?;

    let max_limit_frames = range.ms_to_frames(MAX_TAIL_MS_LIMIT);
    let mut raw_tails: BTreeMap<String, u64> = BTreeMap::new();
    let mut results: BTreeMap<String, TailExtensionResult> = BTreeMap::new();

    for id in topo_order {
        let Some(node) = nodes.get(id) else {
            return Err(StemRenderDagError::InvalidNodeId(id.clone()));
        };
        let intrinsic_tail_frames = range.ms_to_frames(node.effect_tail_ms);
        let mut upstream_max_tail: u64 = 0;
        for dep in &node.dependencies {
            if let Some(&dep_raw) = raw_tails.get(dep)
                && dep_raw > upstream_max_tail
            {
                upstream_max_tail = dep_raw;
            }
        }

        let raw_propagated = upstream_max_tail.saturating_add(intrinsic_tail_frames);
        raw_tails.insert(id.clone(), raw_propagated);
        let (propagated_tail_frames, policy_cap_frames) = match policy {
            TailPolicy::StrictTrim => (0, 0),
            TailPolicy::FixedMs(ms) => {
                let fixed_frames = range.ms_to_frames(ms);
                if fixed_frames > max_limit_frames {
                    return Err(StemRenderDagError::TailExceedsLimit {
                        node_id: id.clone(),
                        requested_frames: fixed_frames,
                        max_frames: max_limit_frames,
                    });
                }
                (fixed_frames, fixed_frames)
            }
            TailPolicy::ThresholdDecay { max_tail_ms, .. } => {
                let cap_frames = range.ms_to_frames(max_tail_ms);
                (raw_propagated.min(cap_frames), cap_frames)
            }
            TailPolicy::AutoFromEffects {
                min_tail_ms,
                max_tail_ms,
            } => {
                let min_frames = range.ms_to_frames(min_tail_ms);
                let cap_frames = range.ms_to_frames(max_tail_ms);
                (raw_propagated.max(min_frames).min(cap_frames), cap_frames)
            }
        };

        let effective_end_frame = range.end_frame.saturating_add(propagated_tail_frames);
        let total_render_frames = effective_end_frame.saturating_sub(range.start_frame);

        results.insert(
            id.clone(),
            TailExtensionResult {
                node_id: id.clone(),
                intrinsic_tail_frames,
                propagated_tail_frames,
                policy_cap_frames,
                effective_end_frame,
                total_render_frames,
            },
        );
    }

    Ok(results)
}

fn parse_template_tokens(pattern: &str) -> Result<Vec<TemplateSegment>, StemRenderDagError> {
    let mut segments: Vec<TemplateSegment> = Vec::new();
    let mut literal = String::new();
    let mut chars = pattern.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            '{' => {
                if !literal.is_empty() {
                    segments.push(TemplateSegment::Literal(std::mem::take(&mut literal)));
                }
                let mut token = String::new();
                let mut closed = false;
                for inner in chars.by_ref() {
                    if inner == '}' {
                        closed = true;
                        break;
                    }
                    if inner == '{' {
                        return Err(StemRenderDagError::InvalidNamingTemplate(
                            "命名模板存在嵌套左花括号".to_string(),
                        ));
                    }
                    token.push(inner);
                }
                if !closed {
                    return Err(StemRenderDagError::InvalidNamingTemplate(
                        "命名模板存在未闭合的占位符".to_string(),
                    ));
                }
                if !is_supported_token(&token) {
                    return Err(StemRenderDagError::InvalidNamingTemplate(format!(
                        "不支持的模板占位符: {{{token}}}"
                    )));
                }
                segments.push(TemplateSegment::Token(token));
            }
            '}' => {
                return Err(StemRenderDagError::InvalidNamingTemplate(
                    "命名模板存在多余的右花括号".to_string(),
                ));
            }
            other => literal.push(other),
        }
    }

    if !literal.is_empty() {
        segments.push(TemplateSegment::Literal(literal));
    }

    Ok(segments)
}

fn is_supported_token(token: &str) -> bool {
    matches!(
        token,
        "project"
            | "stem_id"
            | "track"
            | "group"
            | "kind"
            | "index"
            | "index2"
            | "index3"
            | "sr"
            | "bit"
            | "bpm"
    )
}

fn is_windows_reserved_name(base: &str) -> bool {
    let upper = base.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn sanitize_filename_component(raw: &str, lowercase_only: bool) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        let forbidden =
            ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*');
        if forbidden {
            out.push('_');
        } else if ch.is_whitespace() {
            out.push('_');
        } else if lowercase_only {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        } else {
            out.push(ch);
        }
    }
    let trimmed = out.trim_matches(|c| c == '.' || c == ' ' || c == '_');
    let base = if trimmed.is_empty() {
        "stem".to_string()
    } else {
        trimmed.to_string()
    };
    if is_windows_reserved_name(&base) {
        format!("{base}_stem")
    } else {
        base
    }
}

fn sanitize_relative_dir(dir: &str, stem_id: &str) -> Result<String, StemRenderDagError> {
    if dir.is_empty() {
        return Ok(String::new());
    }
    let normalized = dir.replace('\\', "/");
    let mut clean_parts: Vec<String> = Vec::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(StemRenderDagError::PathTraversalDetected {
                stem_id: stem_id.to_string(),
                segment: part.to_string(),
            });
        }
        if part.contains(':') {
            return Err(StemRenderDagError::PathTraversalDetected {
                stem_id: stem_id.to_string(),
                segment: part.to_string(),
            });
        }
        clean_parts.push(sanitize_filename_component(part, false));
    }
    Ok(clean_parts.join("/"))
}

fn truncate_to_chars(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

fn render_template_base(
    segments: &[TemplateSegment],
    node: &StemRenderNode,
    config: &RenderConfig,
) -> String {
    let mut raw = String::new();
    for seg in segments {
        match seg {
            TemplateSegment::Literal(lit) => raw.push_str(lit),
            TemplateSegment::Token(tok) => match tok.as_str() {
                "project" => raw.push_str(&config.project_name),
                "stem_id" => raw.push_str(&node.id),
                "track" => raw.push_str(&node.display_name),
                "group" => raw.push_str(&node.group_name),
                "kind" => raw.push_str(node.kind.label()),
                "index" => raw.push_str(&node.track_index.to_string()),
                "index2" => raw.push_str(&format!("{:02}", node.track_index)),
                "index3" => raw.push_str(&format!("{:03}", node.track_index)),
                "sr" => raw.push_str(&config.range.sample_rate_hz.to_string()),
                "bit" => raw.push_str(config.bit_depth.label()),
                "bpm" => raw.push_str(&config.bpm.to_string()),
                _ => {}
            },
        }
    }
    sanitize_filename_component(&raw, config.naming.lowercase_only)
}

fn compose_filename(base: &str, suffix: &str, ext: &str, max_len: usize) -> String {
    let tail_len = suffix.chars().count() + 1 + ext.chars().count();
    let allowed_base = max_len.saturating_sub(tail_len).max(1);
    let trimmed_base = truncate_to_chars(base, allowed_base);
    format!("{trimmed_base}{suffix}.{ext}")
}

fn join_relative_path(dir: &str, filename: &str) -> String {
    if dir.is_empty() {
        filename.to_string()
    } else {
        format!("{dir}/{filename}")
    }
}

pub fn build_stem_render_plan(
    nodes: &[StemRenderNode],
    config: &RenderConfig,
) -> Result<StemRenderPlan, StemRenderDagError> {
    config.range.validate()?;
    config.tail_policy.validate()?;
    config.normalization.validate()?;
    config.naming.validate()?;
    if config.bpm == 0 || config.bpm > 999 {
        return Err(StemRenderDagError::InvalidAudioParam(
            "工程速度 BPM 必须位于 [1, 999]",
        ));
    }

    let node_map = validate_nodes(nodes)?;
    let selected_ids: BTreeSet<String> = node_map
        .values()
        .filter(|n| n.selected_for_export)
        .map(|n| n.id.clone())
        .collect();
    if selected_ids.is_empty() {
        return Err(StemRenderDagError::EmptyRenderPlan);
    }

    let (waves, topo_order, node_wave) = build_execution_waves(&node_map)?;
    let required_closure = compute_minimal_render_closure(&node_map, &selected_ids)?;
    let tail_results =
        compute_tail_extensions(&node_map, &topo_order, config.range, config.tail_policy)?;
    let segments = parse_template_tokens(&config.naming.pattern)?;
    let ext = config.naming.extension.trim().trim_start_matches('.');

    let mut used_paths: BTreeSet<String> = BTreeSet::new();
    let mut outputs: Vec<ResolvedStemOutput> = Vec::new();

    for id in &topo_order {
        let Some(node) = node_map.get(id) else {
            continue;
        };
        if !node.selected_for_export {
            continue;
        }
        let clean_dir = sanitize_relative_dir(&config.output_dir, &node.id)?;
        let base = render_template_base(&segments, node, config);
        let initial_filename = compose_filename(&base, "", ext, config.naming.max_filename_len);
        let initial_path = join_relative_path(&clean_dir, &initial_filename);
        let initial_key = initial_path.to_ascii_lowercase();

        let (final_filename, final_path, disambiguated) = if !used_paths.contains(&initial_key) {
            used_paths.insert(initial_key);
            (initial_filename, initial_path, false)
        } else {
            match config.naming.collision_strategy {
                CollisionStrategy::Reject => {
                    return Err(StemRenderDagError::NamingCollision {
                        stem_id: node.id.clone(),
                        resolved_path: initial_path,
                    });
                }
                CollisionStrategy::AppendCounter => {
                    let mut counter: usize = 2;
                    loop {
                        let suffix = format!("_{counter:02}");
                        let cand_file =
                            compose_filename(&base, &suffix, ext, config.naming.max_filename_len);
                        let cand_path = join_relative_path(&clean_dir, &cand_file);
                        let cand_key = cand_path.to_ascii_lowercase();
                        if !used_paths.contains(&cand_key) {
                            used_paths.insert(cand_key);
                            break (cand_file, cand_path, true);
                        }
                        counter += 1;
                    }
                }
                CollisionStrategy::AppendStemId => {
                    let clean_id =
                        sanitize_filename_component(&node.id, config.naming.lowercase_only);
                    let suffix = format!("_{clean_id}");
                    let mut cand_file =
                        compose_filename(&base, &suffix, ext, config.naming.max_filename_len);
                    let mut cand_path = join_relative_path(&clean_dir, &cand_file);
                    let mut cand_key = cand_path.to_ascii_lowercase();
                    if used_paths.contains(&cand_key) {
                        let mut counter: usize = 2;
                        loop {
                            let retry_suffix = format!("_{clean_id}_{counter:02}");
                            cand_file = compose_filename(
                                &base,
                                &retry_suffix,
                                ext,
                                config.naming.max_filename_len,
                            );
                            cand_path = join_relative_path(&clean_dir, &cand_file);
                            cand_key = cand_path.to_ascii_lowercase();
                            if !used_paths.contains(&cand_key) {
                                break;
                            }
                            counter += 1;
                        }
                    }
                    used_paths.insert(cand_key);
                    (cand_file, cand_path, true)
                }
            }
        };

        let tail = tail_results
            .get(id)
            .ok_or_else(|| StemRenderDagError::InvalidNodeId(id.clone()))?;
        let wave_index = node_wave.get(id).copied().unwrap_or(0);

        outputs.push(ResolvedStemOutput {
            stem_id: node.id.clone(),
            wave_index,
            filename: final_filename,
            relative_path: final_path,
            collision_disambiguated: disambiguated,
            effective_end_frame: tail.effective_end_frame,
            total_render_frames: tail.total_render_frames,
        });
    }

    let total_unique_files = outputs.len();
    Ok(StemRenderPlan {
        nodes: node_map,
        waves,
        topo_order,
        tail_results,
        outputs,
        required_closure,
        total_unique_files,
    })
}

#[cfg(test)]
mod tests;
