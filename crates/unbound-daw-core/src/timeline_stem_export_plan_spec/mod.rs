use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StemGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusNodeKind {
    AudioTrack,
    InstrumentTrack,
    GroupBus,
    AuxSendBus,
    VcaGroup,
    MasterBus,
}

impl BusNodeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频轨",
            Self::InstrumentTrack => "乐器轨",
            Self::GroupBus => "编组总线",
            Self::AuxSendBus => "辅助发送总线",
            Self::VcaGroup => "压控编组",
            Self::MasterBus => "主总线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoutingEdgeKind {
    MainOutput,
    PreFaderSend,
    PostFaderSend,
    SidechainKey,
    VcaControl,
}

impl RoutingEdgeKind {
    pub fn is_audio_signal(self) -> bool {
        !matches!(self, Self::VcaControl)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MainOutput => "主输出",
            Self::PreFaderSend => "推子前发送",
            Self::PostFaderSend => "推子后发送",
            Self::SidechainKey => "侧链触发",
            Self::VcaControl => "压控联动",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportNode {
    pub id: NodeId,
    pub name: String,
    pub track_index: u32,
    pub kind: BusNodeKind,
    pub muted: bool,
    pub soloed: bool,
    pub channel_count: u8,
    pub tail_ms: u32,
    pub included_in_export: bool,
    pub parent_group: Option<StemGroupId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingEdge {
    pub source: NodeId,
    pub target: NodeId,
    pub kind: RoutingEdgeKind,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StemExportGraph {
    pub nodes: BTreeMap<NodeId, ExportNode>,
    pub edges: Vec<RoutingEdge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemRenderMode {
    RawDry,
    PreFader,
    PostFader,
    PostGroupBus,
    PostMasterChain,
}

impl StemRenderMode {
    pub fn slug(self) -> &'static str {
        match self {
            Self::RawDry => "raw",
            Self::PreFader => "prefader",
            Self::PostFader => "postfader",
            Self::PostGroupBus => "postgroup",
            Self::PostMasterChain => "postmaster",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemTailPolicy {
    HardCut,
    FixedMs(u32),
    AutoMaxDependency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemScope {
    SelectedOnly,
    UnmutedTracks,
    GroupBuses,
    MasterPlusStems,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemChannelLayout {
    Mono,
    Stereo,
    PreserveSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamingCollisionPolicy {
    Reject,
    SuffixIndex,
    HashSuffix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamingToken {
    Literal(String),
    Index { width: usize },
    Track,
    Bus,
    Group,
    Mode,
    Date,
    Bpm,
    SampleRate,
    BitDepth,
    Ext,
    Channels,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingTemplate {
    raw: String,
    tokens: Vec<NamingToken>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingContext {
    pub index: usize,
    pub track_name: String,
    pub bus_name: String,
    pub group_name: String,
    pub mode: StemRenderMode,
    pub date: String,
    pub bpm: u32,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub ext: String,
    pub channels: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemExportOptions {
    pub scope: StemScope,
    pub render_mode: StemRenderMode,
    pub tail_policy: StemTailPolicy,
    pub channel_layout: StemChannelLayout,
    pub collision_policy: NamingCollisionPolicy,
    pub template: NamingTemplate,
    pub group_names: BTreeMap<StemGroupId, String>,
    pub date: String,
    pub bpm: u32,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub ext: String,
    pub max_filename_len: usize,
    pub include_sidechain_deps: bool,
    pub include_aux_deps: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemExportStep {
    pub order_index: usize,
    pub node_id: NodeId,
    pub resolved_filename: String,
    pub render_mode: StemRenderMode,
    pub dependencies: BTreeSet<NodeId>,
    pub active_contributors: BTreeSet<NodeId>,
    pub effective_tail_ms: u32,
    pub effective_channels: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemExportPlan {
    pub steps: Vec<StemExportStep>,
    pub execution_layers: Vec<Vec<NodeId>>,
    pub skipped_nodes: BTreeSet<NodeId>,
    pub total_estimated_tail_ms: u32,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StemExportPlanError {
    EmptyGraph,
    DuplicateNodeId(NodeId),
    DanglingEdge { source: NodeId, target: NodeId },
    SelfLoop(NodeId),
    CycleDetected { nodes: Vec<NodeId> },
    InvalidChannelCount { node: NodeId, channels: u8 },
    NoNodesSelected,
    EmptyTemplate,
    UnclosedTemplatePlaceholder(usize),
    UnmatchedClosingBrace(usize),
    UnknownTemplateToken(String),
    InvalidIndexFormat(String),
    FilenameCollision { filename: String, node: NodeId },
    EmptyResolvedFilename(NodeId),
    InvalidMaxFilenameLen(usize),
}

impl StemExportPlanError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyGraph => "分轨导出路由图为空，无法构建导出计划".to_string(),
            Self::DuplicateNodeId(id) => format!("检测到重复的节点编号：{}", id.0),
            Self::DanglingEdge { source, target } => {
                format!(
                    "路由连线引用了不存在的节点：源 {} -> 目标 {}",
                    source.0, target.0
                )
            }
            Self::SelfLoop(id) => format!("节点 {} 存在自环路由连线", id.0),
            Self::CycleDetected { nodes } => {
                let ids: Vec<String> = nodes.iter().map(|n| n.0.to_string()).collect();
                format!("检测到总线依赖环路，涉及节点：{}", ids.join(", "))
            }
            Self::InvalidChannelCount { node, channels } => {
                format!("节点 {} 的通道数 {} 无效，必须大于 0", node.0, channels)
            }
            Self::NoNodesSelected => "当前导出范围未选中任何可导出节点".to_string(),
            Self::EmptyTemplate => "命名模板不能为空".to_string(),
            Self::UnclosedTemplatePlaceholder(pos) => {
                format!("命名模板在字符位置 {} 处存在未闭合的占位符", pos)
            }
            Self::UnmatchedClosingBrace(pos) => {
                format!("命名模板在字符位置 {} 处存在多余的右花括号", pos)
            }
            Self::UnknownTemplateToken(tok) => format!("命名模板包含未知占位符：{{{}}}", tok),
            Self::InvalidIndexFormat(spec) => {
                format!("命名模板中的序号格式无效：{}", spec)
            }
            Self::FilenameCollision { filename, node } => {
                format!("节点 {} 解析出的文件名发生冲突：{}", node.0, filename)
            }
            Self::EmptyResolvedFilename(node) => {
                format!("节点 {} 解析出的文件名为空", node.0)
            }
            Self::InvalidMaxFilenameLen(len) => {
                format!("最大文件名长度 {} 无效，必须至少为 16", len)
            }
        }
    }
}

impl fmt::Display for StemExportPlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl Error for StemExportPlanError {}

impl StemExportGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_node(&mut self, node: ExportNode) -> Result<(), StemExportPlanError> {
        if node.channel_count == 0 {
            return Err(StemExportPlanError::InvalidChannelCount {
                node: node.id,
                channels: node.channel_count,
            });
        }
        if self.nodes.contains_key(&node.id) {
            return Err(StemExportPlanError::DuplicateNodeId(node.id));
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: RoutingEdge) -> Result<(), StemExportPlanError> {
        if edge.source == edge.target {
            return Err(StemExportPlanError::SelfLoop(edge.source));
        }
        if !self.nodes.contains_key(&edge.source) || !self.nodes.contains_key(&edge.target) {
            return Err(StemExportPlanError::DanglingEdge {
                source: edge.source,
                target: edge.target,
            });
        }
        self.edges.push(edge);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), StemExportPlanError> {
        if self.nodes.is_empty() {
            return Err(StemExportPlanError::EmptyGraph);
        }
        for node in self.nodes.values() {
            if node.channel_count == 0 {
                return Err(StemExportPlanError::InvalidChannelCount {
                    node: node.id,
                    channels: node.channel_count,
                });
            }
        }
        for edge in &self.edges {
            if edge.source == edge.target {
                return Err(StemExportPlanError::SelfLoop(edge.source));
            }
            if !self.nodes.contains_key(&edge.source) || !self.nodes.contains_key(&edge.target) {
                return Err(StemExportPlanError::DanglingEdge {
                    source: edge.source,
                    target: edge.target,
                });
            }
        }
        let _ = topological_sort_layers(self, true, true)?;
        Ok(())
    }
}

pub fn topological_sort_layers(
    graph: &StemExportGraph,
    include_sidechain_deps: bool,
    include_aux_deps: bool,
) -> Result<Vec<Vec<NodeId>>, StemExportPlanError> {
    if graph.nodes.is_empty() {
        return Err(StemExportPlanError::EmptyGraph);
    }

    let mut in_degree: BTreeMap<NodeId, usize> = BTreeMap::new();
    let mut forward: BTreeMap<NodeId, BTreeSet<NodeId>> = BTreeMap::new();
    for id in graph.nodes.keys() {
        in_degree.insert(*id, 0);
        forward.insert(*id, BTreeSet::new());
    }

    for edge in &graph.edges {
        if !edge.enabled
            || !edge_counts_as_dependency(edge.kind, include_sidechain_deps, include_aux_deps)
        {
            continue;
        }
        if !graph.nodes.contains_key(&edge.source) || !graph.nodes.contains_key(&edge.target) {
            return Err(StemExportPlanError::DanglingEdge {
                source: edge.source,
                target: edge.target,
            });
        }
        if edge.source == edge.target {
            return Err(StemExportPlanError::SelfLoop(edge.source));
        }
        if let Some(targets) = forward.get_mut(&edge.source)
            && targets.insert(edge.target)
            && let Some(deg) = in_degree.get_mut(&edge.target)
        {
            *deg += 1;
        }
    }

    let mut ready: BTreeSet<NodeId> = BTreeSet::new();
    for (id, deg) in &in_degree {
        if *deg == 0 {
            ready.insert(*id);
        }
    }

    let mut layers: Vec<Vec<NodeId>> = Vec::new();
    let mut visited_count = 0usize;

    while !ready.is_empty() {
        let current_layer: Vec<NodeId> = ready.iter().copied().collect();
        ready.clear();
        let mut next_ready: BTreeSet<NodeId> = BTreeSet::new();

        for node in &current_layer {
            visited_count += 1;
            if let Some(targets) = forward.get(node) {
                for target in targets {
                    if let Some(deg) = in_degree.get_mut(target) {
                        *deg -= 1;
                        if *deg == 0 {
                            next_ready.insert(*target);
                        }
                    }
                }
            }
        }

        layers.push(current_layer);
        ready = next_ready;
    }

    if visited_count != graph.nodes.len() {
        let cycle_nodes: Vec<NodeId> = in_degree
            .into_iter()
            .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
            .collect();
        return Err(StemExportPlanError::CycleDetected { nodes: cycle_nodes });
    }

    Ok(layers)
}

fn edge_counts_as_dependency(
    kind: RoutingEdgeKind,
    include_sidechain_deps: bool,
    include_aux_deps: bool,
) -> bool {
    match kind {
        RoutingEdgeKind::MainOutput => true,
        RoutingEdgeKind::PreFaderSend | RoutingEdgeKind::PostFaderSend => include_aux_deps,
        RoutingEdgeKind::SidechainKey => include_sidechain_deps,
        RoutingEdgeKind::VcaControl => false,
    }
}

pub fn transitive_dependencies(
    graph: &StemExportGraph,
    node_id: NodeId,
    include_sidechain_deps: bool,
    include_aux_deps: bool,
) -> BTreeSet<NodeId> {
    let mut reverse: BTreeMap<NodeId, BTreeSet<NodeId>> = BTreeMap::new();
    for edge in &graph.edges {
        if !edge.enabled
            || !edge_counts_as_dependency(edge.kind, include_sidechain_deps, include_aux_deps)
        {
            continue;
        }
        reverse.entry(edge.target).or_default().insert(edge.source);
    }

    let mut visited: BTreeSet<NodeId> = BTreeSet::new();
    let mut queue: VecDeque<NodeId> = VecDeque::new();
    queue.push_back(node_id);

    while let Some(cur) = queue.pop_front() {
        if let Some(deps) = reverse.get(&cur) {
            for dep in deps {
                if visited.insert(*dep) {
                    queue.push_back(*dep);
                }
            }
        }
    }

    visited
}

impl NamingTemplate {
    pub fn parse(raw: &str) -> Result<Self, StemExportPlanError> {
        if raw.trim().is_empty() {
            return Err(StemExportPlanError::EmptyTemplate);
        }

        let mut tokens: Vec<NamingToken> = Vec::new();
        let mut literal = String::new();
        let chars: Vec<(usize, char)> = raw.char_indices().collect();
        let mut i = 0usize;

        while i < chars.len() {
            let (byte_pos, ch) = chars[i];
            if ch == '{' {
                if !literal.is_empty() {
                    tokens.push(NamingToken::Literal(std::mem::take(&mut literal)));
                }
                let start = i + 1;
                let mut end = None;
                let mut j = start;
                while j < chars.len() {
                    if chars[j].1 == '}' {
                        end = Some(j);
                        break;
                    }
                    j += 1;
                }
                let Some(close_idx) = end else {
                    return Err(StemExportPlanError::UnclosedTemplatePlaceholder(byte_pos));
                };
                let inner: String = chars[start..close_idx].iter().map(|(_, c)| *c).collect();
                let tok = parse_token(inner.trim())?;
                tokens.push(tok);
                i = close_idx + 1;
            } else if ch == '}' {
                return Err(StemExportPlanError::UnmatchedClosingBrace(byte_pos));
            } else {
                literal.push(ch);
                i += 1;
            }
        }

        if !literal.is_empty() {
            tokens.push(NamingToken::Literal(literal));
        }

        Ok(Self {
            raw: raw.to_string(),
            tokens,
        })
    }

    pub fn raw(&self) -> &str {
        &self.raw
    }

    pub fn tokens(&self) -> &[NamingToken] {
        &self.tokens
    }

    pub fn render(
        &self,
        ctx: &NamingContext,
        max_len: usize,
    ) -> Result<String, StemExportPlanError> {
        if max_len < 16 {
            return Err(StemExportPlanError::InvalidMaxFilenameLen(max_len));
        }
        let mut raw_out = String::new();
        for token in &self.tokens {
            match token {
                NamingToken::Literal(text) => raw_out.push_str(text),
                NamingToken::Index { width } => {
                    raw_out.push_str(&format!("{:0width$}", ctx.index, width = *width));
                }
                NamingToken::Track => raw_out.push_str(&ctx.track_name),
                NamingToken::Bus => raw_out.push_str(&ctx.bus_name),
                NamingToken::Group => raw_out.push_str(&ctx.group_name),
                NamingToken::Mode => raw_out.push_str(ctx.mode.slug()),
                NamingToken::Date => raw_out.push_str(&ctx.date),
                NamingToken::Bpm => raw_out.push_str(&ctx.bpm.to_string()),
                NamingToken::SampleRate => raw_out.push_str(&ctx.sample_rate.to_string()),
                NamingToken::BitDepth => raw_out.push_str(&ctx.bit_depth.to_string()),
                NamingToken::Ext => raw_out.push_str(ctx.ext.trim_start_matches('.')),
                NamingToken::Channels => raw_out.push_str(&format!("{}ch", ctx.channels)),
            }
        }

        Ok(sanitize_filename(&raw_out, max_len))
    }
}

fn parse_token(name: &str) -> Result<NamingToken, StemExportPlanError> {
    if name == "index" {
        return Ok(NamingToken::Index { width: 1 });
    }
    if let Some(spec) = name.strip_prefix("index:") {
        let trimmed = spec.trim();
        if trimmed.is_empty() || !trimmed.chars().all(|c| c.is_ascii_digit()) {
            return Err(StemExportPlanError::InvalidIndexFormat(trimmed.to_string()));
        }
        let Ok(width) = trimmed.parse::<usize>() else {
            return Err(StemExportPlanError::InvalidIndexFormat(trimmed.to_string()));
        };
        if width == 0 || width > 8 {
            return Err(StemExportPlanError::InvalidIndexFormat(trimmed.to_string()));
        }
        return Ok(NamingToken::Index { width });
    }
    match name {
        "track" => Ok(NamingToken::Track),
        "bus" => Ok(NamingToken::Bus),
        "group" => Ok(NamingToken::Group),
        "mode" => Ok(NamingToken::Mode),
        "date" => Ok(NamingToken::Date),
        "bpm" => Ok(NamingToken::Bpm),
        "sample_rate" => Ok(NamingToken::SampleRate),
        "bit_depth" => Ok(NamingToken::BitDepth),
        "ext" => Ok(NamingToken::Ext),
        "channels" => Ok(NamingToken::Channels),
        _ => Err(StemExportPlanError::UnknownTemplateToken(name.to_string())),
    }
}

pub fn sanitize_filename(input: &str, max_len: usize) -> String {
    let mut cleaned = String::with_capacity(input.len());
    for ch in input.chars() {
        let illegal =
            matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control();
        if illegal {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }

    let trimmed = cleaned.trim().trim_end_matches('.');
    let normalized = collapse_underscores(trimmed);
    let (stem, ext) = split_stem_ext(&normalized);

    let safe_stem = if is_windows_reserved_name(stem) {
        format!("{}_stem", stem)
    } else {
        stem.to_string()
    };

    let combined = if let Some(e) = ext {
        format!("{}.{}", safe_stem, e)
    } else {
        safe_stem
    };

    truncate_preserving_ext(&combined, max_len)
}

fn collapse_underscores(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_underscore = false;
    for ch in input.chars() {
        if ch == '_' {
            if !prev_underscore {
                out.push('_');
            }
            prev_underscore = true;
        } else {
            out.push(ch);
            prev_underscore = false;
        }
    }
    out
}

fn split_stem_ext(name: &str) -> (&str, Option<&str>) {
    if let Some(pos) = name.rfind('.')
        && pos > 0
        && pos + 1 < name.len()
    {
        return (&name[..pos], Some(&name[pos + 1..]));
    }
    (name, None)
}

fn is_windows_reserved_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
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

fn truncate_preserving_ext(name: &str, max_len: usize) -> String {
    if name.chars().count() <= max_len {
        return name.to_string();
    }
    let (stem, ext) = split_stem_ext(name);
    if let Some(e) = ext {
        let ext_len = e.chars().count() + 1;
        if ext_len < max_len {
            let keep = max_len - ext_len;
            let short_stem: String = stem.chars().take(keep).collect();
            return format!("{}.{}", short_stem, e);
        }
    }
    name.chars().take(max_len).collect()
}

fn stable_hash_hex(text: &str) -> String {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in text.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    format!("{:06x}", hash & 0x00ff_ffff)
}

fn resolve_collision(
    candidate: String,
    node_id: NodeId,
    policy: NamingCollisionPolicy,
    used: &mut BTreeSet<String>,
    max_len: usize,
) -> Result<String, StemExportPlanError> {
    let key = candidate.to_ascii_lowercase();
    if !used.contains(&key) {
        used.insert(key);
        return Ok(candidate);
    }

    match policy {
        NamingCollisionPolicy::Reject => Err(StemExportPlanError::FilenameCollision {
            filename: candidate,
            node: node_id,
        }),
        NamingCollisionPolicy::SuffixIndex => {
            let (stem, ext) = split_stem_ext(&candidate);
            let mut n = 2usize;
            loop {
                let suffix = format!("_{}", n);
                let next = match ext {
                    Some(e) => {
                        let budget = max_len.saturating_sub(suffix.len() + e.len() + 1);
                        let short: String = stem.chars().take(budget).collect();
                        format!("{}{}.{}", short, suffix, e)
                    }
                    None => {
                        let budget = max_len.saturating_sub(suffix.len());
                        let short: String = stem.chars().take(budget).collect();
                        format!("{}{}", short, suffix)
                    }
                };
                let next_key = next.to_ascii_lowercase();
                if used.insert(next_key) {
                    return Ok(next);
                }
                n += 1;
            }
        }
        NamingCollisionPolicy::HashSuffix => {
            let (stem, ext) = split_stem_ext(&candidate);
            let tag = stable_hash_hex(&format!("{}:{}", node_id.0, candidate));
            let suffix = format!("_{}", tag);
            let next = match ext {
                Some(e) => {
                    let budget = max_len.saturating_sub(suffix.len() + e.len() + 1);
                    let short: String = stem.chars().take(budget).collect();
                    format!("{}{}.{}", short, suffix, e)
                }
                None => {
                    let budget = max_len.saturating_sub(suffix.len());
                    let short: String = stem.chars().take(budget).collect();
                    format!("{}{}", short, suffix)
                }
            };
            let next_key = next.to_ascii_lowercase();
            if used.insert(next_key) {
                Ok(next)
            } else {
                resolve_collision(
                    next,
                    node_id,
                    NamingCollisionPolicy::SuffixIndex,
                    used,
                    max_len,
                )
            }
        }
    }
}

pub fn build_stem_export_plan(
    graph: &StemExportGraph,
    options: &StemExportOptions,
) -> Result<StemExportPlan, StemExportPlanError> {
    if options.max_filename_len < 16 {
        return Err(StemExportPlanError::InvalidMaxFilenameLen(
            options.max_filename_len,
        ));
    }
    graph.validate()?;

    let full_layers = topological_sort_layers(
        graph,
        options.include_sidechain_deps,
        options.include_aux_deps,
    )?;

    let any_solo = graph.nodes.values().any(|n| n.soloed);
    let mut selected: BTreeSet<NodeId> = BTreeSet::new();
    let mut skipped_nodes: BTreeSet<NodeId> = BTreeSet::new();
    let mut warnings_zh: Vec<String> = Vec::new();

    for node in graph.nodes.values() {
        let solo_allowed = !any_solo || node.soloed;
        let active_by_state = solo_allowed && !node.muted;

        let pick = match options.scope {
            StemScope::SelectedOnly => node.included_in_export,
            StemScope::UnmutedTracks => {
                matches!(
                    node.kind,
                    BusNodeKind::AudioTrack | BusNodeKind::InstrumentTrack
                ) && active_by_state
            }
            StemScope::GroupBuses => {
                matches!(node.kind, BusNodeKind::GroupBus | BusNodeKind::AuxSendBus)
                    && active_by_state
            }
            StemScope::MasterPlusStems => {
                node.kind == BusNodeKind::MasterBus || (node.included_in_export && active_by_state)
            }
        };

        if pick {
            selected.insert(node.id);
        } else {
            skipped_nodes.insert(node.id);
        }
    }

    if selected.is_empty() {
        return Err(StemExportPlanError::NoNodesSelected);
    }

    if any_solo {
        warnings_zh.push("工程存在独奏节点，已按独奏隔离规则筛选有效贡献源".to_string());
    }

    let mut ordered_nodes: Vec<NodeId> = Vec::new();
    let mut execution_layers: Vec<Vec<NodeId>> = Vec::new();

    for layer in full_layers {
        let filtered: Vec<NodeId> = layer
            .into_iter()
            .filter(|id| selected.contains(id))
            .collect();
        if !filtered.is_empty() {
            for id in &filtered {
                ordered_nodes.push(*id);
            }
            execution_layers.push(filtered);
        }
    }

    let mut used_names: BTreeSet<String> = BTreeSet::new();
    let mut steps: Vec<StemExportStep> = Vec::with_capacity(ordered_nodes.len());
    let mut total_estimated_tail_ms = 0u32;

    for (idx, node_id) in ordered_nodes.into_iter().enumerate() {
        let Some(node) = graph.nodes.get(&node_id) else {
            continue;
        };

        let deps = transitive_dependencies(
            graph,
            node_id,
            options.include_sidechain_deps,
            options.include_aux_deps,
        );

        let mut active_contributors: BTreeSet<NodeId> = BTreeSet::new();
        for dep_id in &deps {
            if let Some(dep_node) = graph.nodes.get(dep_id)
                && !dep_node.muted
                && (!any_solo || dep_node.soloed)
            {
                active_contributors.insert(*dep_id);
            }
        }

        let effective_tail_ms = match options.tail_policy {
            StemTailPolicy::HardCut => 0,
            StemTailPolicy::FixedMs(ms) => ms,
            StemTailPolicy::AutoMaxDependency => {
                let mut max_tail = node.tail_ms;
                for dep_id in &active_contributors {
                    if let Some(dep_node) = graph.nodes.get(dep_id)
                        && dep_node.tail_ms > max_tail
                    {
                        max_tail = dep_node.tail_ms;
                    }
                }
                max_tail
            }
        };

        if effective_tail_ms > total_estimated_tail_ms {
            total_estimated_tail_ms = effective_tail_ms;
        }

        let effective_channels = match options.channel_layout {
            StemChannelLayout::Mono => 1,
            StemChannelLayout::Stereo => 2,
            StemChannelLayout::PreserveSource => node.channel_count,
        };

        let group_name = node
            .parent_group
            .and_then(|gid| options.group_names.get(&gid))
            .cloned()
            .unwrap_or_else(|| "default".to_string());

        let ctx = NamingContext {
            index: idx + 1,
            track_name: node.name.clone(),
            bus_name: node.kind.label_zh().to_string(),
            group_name,
            mode: options.render_mode,
            date: options.date.clone(),
            bpm: options.bpm,
            sample_rate: options.sample_rate,
            bit_depth: options.bit_depth,
            ext: options.ext.clone(),
            channels: effective_channels,
        };

        let rendered = options.template.render(&ctx, options.max_filename_len)?;
        if rendered.trim().is_empty() {
            return Err(StemExportPlanError::EmptyResolvedFilename(node_id));
        }

        let resolved_filename = resolve_collision(
            rendered,
            node_id,
            options.collision_policy,
            &mut used_names,
            options.max_filename_len,
        )?;

        steps.push(StemExportStep {
            order_index: idx,
            node_id,
            resolved_filename,
            render_mode: options.render_mode,
            dependencies: deps,
            active_contributors,
            effective_tail_ms,
            effective_channels,
        });
    }

    Ok(StemExportPlan {
        steps,
        execution_layers,
        skipped_nodes,
        total_estimated_tail_ms,
        warnings_zh,
    })
}
