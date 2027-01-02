use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RenderNodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExportTaskId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BatchJobId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleRateHz(pub u32);

impl SampleRateHz {
    pub fn ms_to_frames(self, ms: u32) -> u64 {
        (self.0 as u64)
            .saturating_mul(ms as u64)
            .saturating_add(999)
            / 1_000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderNodeKind {
    Track = 1,
    GroupBus = 2,
    FxReturnBus = 3,
    MasterBus = 4,
}

impl RenderNodeKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::GroupBus => "group",
            Self::FxReturnBus => "fx",
            Self::MasterBus => "master",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BitDepth {
    Int16 = 2,
    Int24 = 3,
    Float32 = 4,
}

impl BitDepth {
    pub fn code(self) -> &'static str {
        match self {
            Self::Int16 => "16bit",
            Self::Int24 => "24bit",
            Self::Float32 => "32f",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioContainerFormat {
    Wav = 1,
    Flac = 2,
    Aiff = 3,
    OggVorbis = 4,
}

impl AudioContainerFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Aiff => "aiff",
            Self::OggVorbis => "ogg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportRangeFrames {
    pub start_frame: u64,
    pub end_frame: u64,
}

impl ExportRangeFrames {
    pub fn new(start_frame: u64, end_frame: u64) -> Result<Self, StemExportError> {
        if end_frame <= start_frame {
            return Err(cfg_err("导出帧区间无效：结束帧必须大于起始帧"));
        }
        Ok(Self {
            start_frame,
            end_frame,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum StemExportError {
    InvalidConfig(String),
    UnknownRenderNode(RenderNodeId),
    TopologyCycleDetected(RenderNodeId),
    InvalidTailBlock {
        expected_min_frame: u64,
        actual_start_frame: u64,
    },
    FilenameCollisionRejected(String),
    UnknownTaskId(ExportTaskId),
    TaskDagCycleDetected(Vec<ExportTaskId>),
    InvalidTaskTransition(ExportTaskId, String),
    ConcurrencyLimitReached {
        running: usize,
        limit: usize,
        heavy_bus: bool,
    },
    CircuitBreakerOpen(u32),
    CheckpointMismatch(String),
}

fn cfg_err(msg: impl Into<String>) -> StemExportError {
    StemExportError::InvalidConfig(msg.into())
}

fn tr_err(id: ExportTaskId, msg: &str) -> StemExportError {
    StemExportError::InvalidTaskTransition(id, msg.to_string())
}

impl fmt::Display for StemExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(r) => write!(f, "导出配置无效：{}", r),
            Self::UnknownRenderNode(id) => write!(f, "未找到渲染节点：{}", id.0),
            Self::TopologyCycleDetected(id) => write!(f, "渲染拓扑存在环路：{}", id.0),
            Self::InvalidTailBlock {
                expected_min_frame: e,
                actual_start_frame: a,
            } => {
                write!(f, "尾音块起始帧无效：期望 >= {}，实际 {}", e, a)
            }
            Self::FilenameCollisionRejected(n) => write!(f, "文件名冲突且禁止改名：{}", n),
            Self::UnknownTaskId(id) => write!(f, "未找到导出任务：{}", id.0),
            Self::TaskDagCycleDetected(ids) => {
                write!(f, "任务依赖图存在环路（{} 个任务）", ids.len())
            }
            Self::InvalidTaskTransition(t, r) => write!(f, "任务 {} 状态流转非法：{}", t.0, r),
            Self::ConcurrencyLimitReached {
                running,
                limit,
                heavy_bus,
            } => {
                let kind = if *heavy_bus { "重负载总线" } else { "总" };
                write!(f, "达到{}并发上限：{}/{}", kind, running, limit)
            }
            Self::CircuitBreakerOpen(n) => write!(f, "已触发连续失败熔断（连续失败 {} 次）", n),
            Self::CheckpointMismatch(r) => write!(f, "断点续传校验失败：{}", r),
        }
    }
}

impl Error for StemExportError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderNodeSnapshot {
    pub id: RenderNodeId,
    pub name: String,
    pub kind: RenderNodeKind,
    pub parent_bus: Option<RenderNodeId>,
    pub send_targets: Vec<RenderNodeId>,
    pub channel_count: u8,
    pub plugin_latency_samples: u32,
    pub muted: bool,
    pub soloed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderTopologySnapshot {
    pub project_name: String,
    pub sample_rate: SampleRateHz,
    pub range: ExportRangeFrames,
    pub nodes: BTreeMap<RenderNodeId, RenderNodeSnapshot>,
    pub snapshot_digest: u64,
}

impl RenderTopologySnapshot {
    pub fn build(
        project_name: impl Into<String>,
        sample_rate: SampleRateHz,
        range: ExportRangeFrames,
        node_list: Vec<RenderNodeSnapshot>,
    ) -> Result<Self, StemExportError> {
        let project_name = project_name.into();
        if project_name.trim().is_empty() || node_list.is_empty() || sample_rate.0 == 0 {
            return Err(cfg_err("工程名称、采样率与渲染拓扑节点均须有效且非空"));
        }
        let mut nodes = BTreeMap::new();
        for mut n in node_list {
            n.send_targets.sort();
            n.send_targets.dedup();
            let id = n.id;
            if nodes.insert(id, n).is_some() {
                return Err(cfg_err(format!("渲染拓扑存在重复节点：{}", id.0)));
            }
        }
        for n in nodes.values() {
            if let Some(pid) = n.parent_bus {
                let p = nodes
                    .get(&pid)
                    .ok_or(StemExportError::UnknownRenderNode(pid))?;
                if pid == n.id || p.kind == RenderNodeKind::Track {
                    return Err(cfg_err(format!(
                        "节点 {} 的上级母线 {} 无效",
                        n.id.0, pid.0
                    )));
                }
            }
            for &sid in &n.send_targets {
                if sid == n.id {
                    return Err(StemExportError::TopologyCycleDetected(n.id));
                }
                if !nodes.contains_key(&sid) {
                    return Err(StemExportError::UnknownRenderNode(sid));
                }
            }
        }
        let mut state = BTreeMap::new();
        for &id in nodes.keys() {
            if state.get(&id).copied().unwrap_or(0) == 0 {
                Self::detect_cycle(id, &nodes, &mut state)?;
            }
        }
        let mut h = Fnv1a64::new();
        h.str(&project_name);
        h.u64s(&[sample_rate.0 as u64, range.start_frame, range.end_frame]);
        for n in nodes.values() {
            h.str(&n.name);
            h.u64s(&[
                n.id.0,
                n.kind as u64,
                n.parent_bus.map_or(0, |p| p.0),
                n.channel_count as u64,
                n.plugin_latency_samples as u64,
                u64::from(n.muted) | (u64::from(n.soloed) << 1),
            ]);
            for s in &n.send_targets {
                h.u64(s.0);
            }
        }
        Ok(Self {
            project_name,
            sample_rate,
            range,
            nodes,
            snapshot_digest: h.0,
        })
    }

    fn detect_cycle(
        curr: RenderNodeId,
        nodes: &BTreeMap<RenderNodeId, RenderNodeSnapshot>,
        state: &mut BTreeMap<RenderNodeId, u8>,
    ) -> Result<(), StemExportError> {
        state.insert(curr, 1);
        if let Some(n) = nodes.get(&curr) {
            for next in n
                .parent_bus
                .into_iter()
                .chain(n.send_targets.iter().copied())
            {
                match state.get(&next).copied().unwrap_or(0) {
                    1 => return Err(StemExportError::TopologyCycleDetected(next)),
                    0 => Self::detect_cycle(next, nodes, state)?,
                    _ => {}
                }
            }
        }
        state.insert(curr, 2);
        Ok(())
    }

    fn all_feeders(&self) -> BTreeMap<RenderNodeId, Vec<RenderNodeId>> {
        let mut map: BTreeMap<RenderNodeId, Vec<RenderNodeId>> = BTreeMap::new();
        for n in self.nodes.values() {
            for dst in n
                .parent_bus
                .into_iter()
                .chain(n.send_targets.iter().copied())
            {
                map.entry(dst).or_default().push(n.id);
            }
        }
        map
    }

    pub fn resolve_render_subgraph(
        &self,
        target: RenderNodeId,
    ) -> Result<BTreeSet<RenderNodeId>, StemExportError> {
        if !self.nodes.contains_key(&target) {
            return Err(StemExportError::UnknownRenderNode(target));
        }
        let any_solo = self
            .nodes
            .values()
            .any(|n| n.kind == RenderNodeKind::Track && n.soloed);
        let feeders = self.all_feeders();
        let (mut vis, mut q) = (BTreeSet::from([target]), VecDeque::from([target]));
        while let Some(curr) = q.pop_front() {
            for &uid in feeders.get(&curr).into_iter().flatten() {
                if let Some(u) = self.nodes.get(&uid)
                    && !u.muted
                    && (u.kind != RenderNodeKind::Track || !any_solo || u.soloed)
                    && vis.insert(uid)
                {
                    q.push_back(uid);
                }
            }
        }
        Ok(vis)
    }

    pub fn cumulative_latency_samples(&self, target: RenderNodeId) -> Result<u32, StemExportError> {
        let sub = self.resolve_render_subgraph(target)?;
        let feeders = self.all_feeders();
        Ok(self.max_latency(target, &sub, &feeders, &mut BTreeMap::new()))
    }

    fn max_latency(
        &self,
        id: RenderNodeId,
        sub: &BTreeSet<RenderNodeId>,
        feeders: &BTreeMap<RenderNodeId, Vec<RenderNodeId>>,
        memo: &mut BTreeMap<RenderNodeId, u32>,
    ) -> u32 {
        if let Some(&c) = memo.get(&id) {
            return c;
        }
        let own = self.nodes.get(&id).map_or(0, |n| n.plugin_latency_samples);
        let up = feeders
            .get(&id)
            .into_iter()
            .flatten()
            .filter(|u| sub.contains(u))
            .map(|&u| self.max_latency(u, sub, feeders, memo))
            .max()
            .unwrap_or(0);
        let tot = own.saturating_add(up);
        memo.insert(id, tot);
        tot
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailTrimPolicy {
    pub enabled: bool,
    pub silence_threshold_dbfs: f64,
    pub min_consecutive_silence_ms: u32,
    pub max_tail_ms: u32,
    pub fade_out_ms: u32,
    pub safety_pad_ms: u32,
}

impl TailTrimPolicy {
    pub fn validate(&self) -> Result<(), StemExportError> {
        if !self.silence_threshold_dbfs.is_finite()
            || !(-144.0..=-6.0).contains(&self.silence_threshold_dbfs)
            || (self.enabled && (self.min_consecutive_silence_ms == 0 || self.max_tail_ms == 0))
            || (self.max_tail_ms > 0
                && (self.fade_out_ms > self.max_tail_ms || self.safety_pad_ms > self.max_tail_ms))
        {
            return Err(cfg_err("尾音裁切策略参数越界或冲突"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailAnalysisBlock {
    pub start_frame: u64,
    pub frame_count: u32,
    pub peak_linear: f64,
    pub rms_linear: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TailTrimOutcomeKind {
    Disabled,
    TrimmedAtSilence,
    ClampedAtMaxTail,
    NoTailNeeded,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailTrimDecision {
    pub outcome: TailTrimOutcomeKind,
    pub final_end_frame: u64,
    pub effective_tail_frames: u64,
    pub fade_frames: u64,
    pub detected_silence_start_frame: Option<u64>,
    pub clamped_by_max_tail: bool,
}

pub struct TailTrimAnalyzer;

impl TailTrimAnalyzer {
    pub fn linear_to_dbfs(linear: f64) -> f64 {
        if !linear.is_finite() || linear <= 1e-12 {
            -144.0
        } else {
            (20.0 * linear.abs().log10()).clamp(-144.0, 24.0)
        }
    }

    pub fn dbfs_to_linear(dbfs: f64) -> f64 {
        if !dbfs.is_finite() || dbfs <= -144.0 {
            0.0
        } else {
            10.0_f64.powf(dbfs / 20.0)
        }
    }

    fn make(
        o: TailTrimOutcomeKind,
        base: u64,
        fin: u64,
        fade: u64,
        s: Option<u64>,
    ) -> TailTrimDecision {
        let tail = fin.saturating_sub(base);
        TailTrimDecision {
            outcome: o,
            final_end_frame: fin,
            effective_tail_frames: tail,
            fade_frames: fade.min(tail),
            detected_silence_start_frame: s,
            clamped_by_max_tail: o == TailTrimOutcomeKind::ClampedAtMaxTail,
        }
    }

    pub fn analyze(
        range: ExportRangeFrames,
        sr: SampleRateHz,
        policy: &TailTrimPolicy,
        blocks: &[TailAnalysisBlock],
    ) -> Result<TailTrimDecision, StemExportError> {
        use TailTrimOutcomeKind as K;
        policy.validate()?;
        let base = range.end_frame;
        let mk = |o, fin, f, s| Self::make(o, base, fin, f, s);
        if !policy.enabled {
            return Ok(mk(K::Disabled, base, 0, None));
        }
        let max_end = base.saturating_add(sr.ms_to_frames(policy.max_tail_ms));
        let win = sr.ms_to_frames(policy.min_consecutive_silence_ms);
        let pad = sr.ms_to_frames(policy.safety_pad_ms);
        let fade = sr.ms_to_frames(policy.fade_out_ms);
        let (mut cursor, mut s_start, mut s_frames, mut audible, mut last_end) =
            (base, None, 0u64, false, base);

        for b in blocks {
            if b.start_frame < cursor {
                return Err(StemExportError::InvalidTailBlock {
                    expected_min_frame: cursor,
                    actual_start_frame: b.start_frame,
                });
            }
            let b_end = b.start_frame.saturating_add(b.frame_count as u64);
            cursor = b_end;
            if b.start_frame >= max_end {
                break;
            }
            let clamped = b_end.min(max_end);
            last_end = clamped;
            if Self::linear_to_dbfs(b.peak_linear.max(b.rms_linear))
                <= policy.silence_threshold_dbfs
            {
                let st = *s_start.get_or_insert(b.start_frame);
                s_frames = s_frames.saturating_add(clamped.saturating_sub(b.start_frame));
                if s_frames >= win {
                    if !audible && st == base {
                        return Ok(mk(K::NoTailNeeded, base, 0, Some(base)));
                    }
                    let fin = st.saturating_add(pad).min(max_end);
                    return Ok(mk(K::TrimmedAtSilence, fin, fade, Some(st)));
                }
            } else {
                audible = true;
                s_start = None;
                s_frames = 0;
            }
        }
        if !audible {
            return Ok(mk(K::NoTailNeeded, base, 0, s_start));
        }
        Ok(mk(
            K::ClampedAtMaxTail,
            last_end.min(max_end),
            fade,
            s_start,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamingToken {
    Project,
    StemName,
    NodeKind,
    Index,
    SampleRate,
    BitDepth,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateSegment {
    Literal(String),
    Token(NamingToken),
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionStrategy {
    NumericSuffix = 1,
    TaskIdSuffix = 2,
    Reject = 3,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingTemplateSpec {
    pub raw_template: String,
    pub segments: Vec<TemplateSegment>,
    pub collision_strategy: CollisionStrategy,
    pub lowercase: bool,
    pub max_stem_len: usize,
}

impl NamingTemplateSpec {
    pub fn parse(
        raw: impl Into<String>,
        collision_strategy: CollisionStrategy,
        lowercase: bool,
        max_stem_len: usize,
    ) -> Result<Self, StemExportError> {
        let raw_template = raw.into();
        if raw_template.trim().is_empty() || !(16..=200).contains(&max_stem_len) {
            return Err(cfg_err(
                "命名模板不能为空且主体最大长度须在 16 至 200 字符之间",
            ));
        }
        let (mut segments, mut has_tok, mut rest) = (Vec::new(), false, raw_template.as_str());
        while let Some(open) = rest.find('{') {
            if rest[..open].contains('}') {
                return Err(cfg_err("命名模板存在多余的右花括号"));
            }
            if open > 0 {
                segments.push(TemplateSegment::Literal(rest[..open].to_string()));
            }
            let after = &rest[open + 1..];
            let Some(close) = after.find('}') else {
                return Err(cfg_err("命名模板存在未闭合的变量占位符"));
            };
            let key = &after[..close];
            if key.contains('{') {
                return Err(cfg_err("命名模板不允许嵌套花括号"));
            }
            let tok = match key.trim() {
                "project" => NamingToken::Project,
                "stem" => NamingToken::StemName,
                "kind" => NamingToken::NodeKind,
                "index" => NamingToken::Index,
                "sr" => NamingToken::SampleRate,
                "bit" => NamingToken::BitDepth,
                _ => return Err(cfg_err(format!("未知命名变量占位符：{{{}}}", key))),
            };
            has_tok = true;
            segments.push(TemplateSegment::Token(tok));
            rest = &after[close + 1..];
        }
        if rest.contains('}') {
            return Err(cfg_err("命名模板存在多余的右花括号"));
        }
        if !rest.is_empty() {
            segments.push(TemplateSegment::Literal(rest.to_string()));
        }
        if !has_tok {
            return Err(cfg_err("命名模板至少需要包含一个有效变量占位符"));
        }
        Ok(Self {
            raw_template,
            segments,
            collision_strategy,
            lowercase,
            max_stem_len,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamingContext {
    pub task_id: ExportTaskId,
    pub batch_index: usize,
    pub project_name: String,
    pub stem_name: String,
    pub node_kind: RenderNodeKind,
    pub sample_rate: SampleRateHz,
    pub bit_depth: BitDepth,
    pub format: AudioContainerFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedExportFilename {
    pub task_id: ExportTaskId,
    pub final_filename: String,
    pub collision_resolved: bool,
    pub collision_attempt: u32,
}

pub struct NamingTemplateEngine;

impl NamingTemplateEngine {
    pub fn sanitize_component(raw: &str, lowercase: bool) -> String {
        let mut out = String::with_capacity(raw.len());
        let mut prev_sep = false;
        for ch in raw.chars() {
            if matches!(
                ch,
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
            ) || ch.is_control()
                || ch.is_whitespace()
            {
                if !prev_sep && !out.is_empty() {
                    out.push('_');
                    prev_sep = true;
                }
            } else {
                if lowercase {
                    out.extend(ch.to_lowercase());
                } else {
                    out.push(ch);
                }
                prev_sep = ch == '_';
            }
        }
        let mut out = out
            .trim_start_matches('.')
            .trim_end_matches(['_', '.', ' '])
            .to_string();
        if out.is_empty() {
            out.push_str("stem");
        }
        let u = out.to_ascii_uppercase();
        let is_win_dev = matches!(u.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((u.starts_with("COM") || u.starts_with("LPT"))
                && u.len() == 4
                && u.as_bytes()[3].is_ascii_digit()
                && u.as_bytes()[3] != b'0');
        if is_win_dev {
            out.push_str("_stem");
        }
        out
    }

    pub fn resolve_batch(
        spec: &NamingTemplateSpec,
        contexts: &[NamingContext],
        pre_existing: &BTreeSet<String>,
    ) -> Result<BTreeMap<ExportTaskId, ResolvedExportFilename>, StemExportError> {
        let mut used: BTreeSet<String> = pre_existing.iter().map(|s| s.to_lowercase()).collect();
        let mut out = BTreeMap::new();
        let clip = |s: &str, max_c: usize| {
            let t: String = s.chars().take(max_c).collect();
            let t = t.trim_end_matches(['_', '.']);
            if t.is_empty() {
                "stem".to_string()
            } else {
                t.to_string()
            }
        };
        for c in contexts {
            let mut raw = String::new();
            use NamingToken as T;
            use TemplateSegment as S;
            for seg in &spec.segments {
                match seg {
                    S::Literal(l) => raw.push_str(l),
                    S::Token(T::Project) => raw.push_str(&c.project_name),
                    S::Token(T::StemName) => raw.push_str(&c.stem_name),
                    S::Token(T::NodeKind) => raw.push_str(c.node_kind.code()),
                    S::Token(T::Index) => raw.push_str(&format!("{:03}", c.batch_index + 1)),
                    S::Token(T::SampleRate) => raw.push_str(&format!("{}hz", c.sample_rate.0)),
                    S::Token(T::BitDepth) => raw.push_str(c.bit_depth.code()),
                }
            }
            let mk = |f, r, a| ResolvedExportFilename {
                task_id: c.task_id,
                final_filename: f,
                collision_resolved: r,
                collision_attempt: a,
            };
            let base = clip(
                &Self::sanitize_component(&raw, spec.lowercase),
                spec.max_stem_len,
            );
            let ext = c.format.extension();
            let init = format!("{}.{}", base, ext);
            if used.insert(init.to_lowercase()) {
                out.insert(c.task_id, mk(init, false, 0));
                continue;
            }
            if spec.collision_strategy == CollisionStrategy::Reject {
                return Err(StemExportError::FilenameCollisionRejected(init));
            }
            for attempt in 1u32.. {
                let sfx = match spec.collision_strategy {
                    CollisionStrategy::NumericSuffix => format!("_{:02}", attempt),
                    CollisionStrategy::TaskIdSuffix if attempt == 1 => format!("_t{}", c.task_id.0),
                    CollisionStrategy::TaskIdSuffix => format!("_t{}_{}", c.task_id.0, attempt),
                    CollisionStrategy::Reject => String::new(),
                };
                let cut = spec.max_stem_len.saturating_sub(sfx.len()).max(4);
                let cand = format!("{}{}.{}", clip(&base, cut), sfx, ext);
                if used.insert(cand.to_lowercase()) {
                    out.insert(c.task_id, mk(cand, true, attempt));
                    break;
                }
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportTaskSpec {
    pub id: ExportTaskId,
    pub target_node: RenderNodeId,
    pub stem_label: String,
    pub depends_on: BTreeSet<ExportTaskId>,
    pub bit_depth: BitDepth,
    pub format: AudioContainerFormat,
    pub priority: u16,
    pub estimated_cost_units: u32,
    pub max_retries: u8,
    pub heavy_bus_render: bool,
}

impl ExportTaskSpec {
    pub fn spec_digest(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.str(&self.stem_label);
        h.u64s(&[
            self.id.0,
            self.target_node.0,
            self.bit_depth as u64,
            self.format as u64,
            self.priority as u64,
            self.estimated_cost_units as u64,
            self.max_retries as u64,
            u64::from(self.heavy_bus_render),
        ]);
        for d in &self.depends_on {
            h.u64(d.0);
        }
        h.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConcurrencyPolicy {
    pub max_parallel_tasks: usize,
    pub max_heavy_bus_tasks: usize,
    pub max_consecutive_failures: u32,
    pub halt_on_circuit_break: bool,
}

impl ConcurrencyPolicy {
    pub fn validate(&self) -> Result<(), StemExportError> {
        if !(1..=64).contains(&self.max_parallel_tasks)
            || self.max_heavy_bus_tasks == 0
            || self.max_heavy_bus_tasks > self.max_parallel_tasks
            || (self.halt_on_circuit_break && self.max_consecutive_failures == 0)
        {
            return Err(cfg_err("并发上限与熔断参数不满足约束条件"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExportTaskStatus {
    Pending,
    Running {
        attempt: u8,
        started_tick: u64,
    },
    Completed {
        attempt: u8,
        output_filename: String,
        written_frames: u64,
        output_digest: u64,
        tail_decision: TailTrimDecision,
    },
    Failed {
        attempts: u8,
        reason: String,
    },
    Skipped {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportTaskRuntime {
    pub spec: ExportTaskSpec,
    pub resolved_filename: ResolvedExportFilename,
    pub status: ExportTaskStatus,
    pub retry_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DagSchedulePlan {
    pub topological_order: Vec<ExportTaskId>,
    pub depth_by_task: BTreeMap<ExportTaskId, u32>,
    pub critical_path_cost: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckpointTaskState {
    Pending = 1,
    Completed = 2,
    Failed = 3,
    Skipped = 4,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointTaskRecord {
    pub task_id: ExportTaskId,
    pub output_filename: String,
    pub state: CheckpointTaskState,
    pub written_frames: u64,
    pub output_digest: u64,
    pub expected_spec_digest: u64,
    pub retry_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueCheckpointSnapshot {
    pub job_id: BatchJobId,
    pub topology_digest: u64,
    pub policy_digest: u64,
    pub checkpoint_tick: u64,
    pub records: BTreeMap<ExportTaskId, CheckpointTaskRecord>,
    pub snapshot_checksum: u64,
}

impl QueueCheckpointSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.u64s(&[
            self.job_id.0,
            self.topology_digest,
            self.policy_digest,
            self.checkpoint_tick,
        ]);
        for r in self.records.values() {
            h.str(&r.output_filename);
            h.u64s(&[
                r.task_id.0,
                r.state as u64,
                r.written_frames,
                r.output_digest,
                r.expected_spec_digest,
                r.retry_count as u64,
            ]);
        }
        h.0
    }

    pub fn verify_checksum(&self) -> bool {
        self.snapshot_checksum == self.compute_checksum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeTaskAction {
    ReuseCompleted,
    ReplayPending,
    RetryFailed,
    ResetCorrupted(String),
    SkipIsolated(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResumeVerificationReport {
    pub reused_completed: usize,
    pub replayed_pending: usize,
    pub reset_corrupted: usize,
    pub actions: BTreeMap<ExportTaskId, ResumeTaskAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureIsolationOutcome {
    pub task_id: ExportTaskId,
    pub retry_scheduled: bool,
    pub permanently_failed: bool,
    pub isolated_dependents: Vec<ExportTaskId>,
    pub circuit_breaker_tripped: bool,
}

pub struct StemBatchExportQueue {
    job_id: BatchJobId,
    topology: RenderTopologySnapshot,
    tail_policy: TailTrimPolicy,
    concurrency_policy: ConcurrencyPolicy,
    policy_digest: u64,
    dag_plan: DagSchedulePlan,
    dependents_map: BTreeMap<ExportTaskId, Vec<ExportTaskId>>,
    runtimes: BTreeMap<ExportTaskId, ExportTaskRuntime>,
    consecutive_failures: u32,
    circuit_breaker_open: bool,
}

impl StemBatchExportQueue {
    pub fn new(
        job_id: BatchJobId,
        topology: RenderTopologySnapshot,
        naming_spec: &NamingTemplateSpec,
        tail_policy: TailTrimPolicy,
        concurrency_policy: ConcurrencyPolicy,
        tasks: Vec<ExportTaskSpec>,
        pre_existing: &BTreeSet<String>,
    ) -> Result<Self, StemExportError> {
        tail_policy.validate()?;
        concurrency_policy.validate()?;
        if tasks.is_empty() {
            return Err(cfg_err("批量导出队列不能为空"));
        }
        let mut specs = BTreeMap::new();
        for t in tasks {
            if !topology.nodes.contains_key(&t.target_node) {
                return Err(StemExportError::UnknownRenderNode(t.target_node));
            }
            let id = t.id;
            if specs.insert(id, t).is_some() {
                return Err(cfg_err(format!("存在重复任务编号：{}", id.0)));
            }
        }
        let mut dependents_map: BTreeMap<ExportTaskId, Vec<ExportTaskId>> = BTreeMap::new();
        let mut indegree = BTreeMap::new();
        for (&id, spec) in &specs {
            indegree.insert(id, spec.depends_on.len());
            for &dep in &spec.depends_on {
                if !specs.contains_key(&dep) {
                    return Err(cfg_err(format!(
                        "任务 {} 依赖的前置任务 {} 不存在",
                        id.0, dep.0
                    )));
                }
                dependents_map.entry(dep).or_default().push(id);
            }
        }
        let dag_plan = Self::build_dag_plan(&specs, &dependents_map, &mut indegree)?;
        let contexts: Vec<NamingContext> = dag_plan
            .topological_order
            .iter()
            .enumerate()
            .filter_map(|(batch_index, &task_id)| {
                let s = specs.get(&task_id)?;
                let n = topology.nodes.get(&s.target_node)?;
                let stem_name = if s.stem_label.trim().is_empty() {
                    n.name.clone()
                } else {
                    s.stem_label.clone()
                };
                Some(NamingContext {
                    task_id,
                    batch_index,
                    project_name: topology.project_name.clone(),
                    stem_name,
                    node_kind: n.kind,
                    sample_rate: topology.sample_rate,
                    bit_depth: s.bit_depth,
                    format: s.format,
                })
            })
            .collect();
        let mut names = NamingTemplateEngine::resolve_batch(naming_spec, &contexts, pre_existing)?;
        let mut runtimes = BTreeMap::new();
        for (id, spec) in specs {
            let resolved_filename = names
                .remove(&id)
                .ok_or(StemExportError::UnknownTaskId(id))?;
            runtimes.insert(
                id,
                ExportTaskRuntime {
                    spec,
                    resolved_filename,
                    status: ExportTaskStatus::Pending,
                    retry_count: 0,
                },
            );
        }
        let mut h = Fnv1a64::new();
        h.str(&naming_spec.raw_template);
        h.u64s(&[
            naming_spec.collision_strategy as u64,
            u64::from(naming_spec.lowercase),
            naming_spec.max_stem_len as u64,
            u64::from(tail_policy.enabled),
            tail_policy.silence_threshold_dbfs.to_bits(),
            tail_policy.min_consecutive_silence_ms as u64,
            tail_policy.max_tail_ms as u64,
            tail_policy.fade_out_ms as u64,
            tail_policy.safety_pad_ms as u64,
            concurrency_policy.max_parallel_tasks as u64,
            concurrency_policy.max_heavy_bus_tasks as u64,
            concurrency_policy.max_consecutive_failures as u64,
            u64::from(concurrency_policy.halt_on_circuit_break),
        ]);
        Ok(Self {
            job_id,
            topology,
            tail_policy,
            concurrency_policy,
            policy_digest: h.0,
            dag_plan,
            dependents_map,
            runtimes,
            consecutive_failures: 0,
            circuit_breaker_open: false,
        })
    }

    fn build_dag_plan(
        specs: &BTreeMap<ExportTaskId, ExportTaskSpec>,
        dependents_map: &BTreeMap<ExportTaskId, Vec<ExportTaskId>>,
        indegree: &mut BTreeMap<ExportTaskId, usize>,
    ) -> Result<DagSchedulePlan, StemExportError> {
        let mut ready: BTreeSet<ExportTaskId> = indegree
            .iter()
            .filter_map(|(&id, &d)| (d == 0).then_some(id))
            .collect();
        let (mut order, mut depths, mut costs) = (
            Vec::with_capacity(specs.len()),
            BTreeMap::<ExportTaskId, u32>::new(),
            BTreeMap::<ExportTaskId, u64>::new(),
        );
        while let Some(curr) = ready.pop_first() {
            order.push(curr);
            if let Some(s) = specs.get(&curr) {
                let (mut d_max, mut c_max) = (0u32, 0u64);
                for dep in &s.depends_on {
                    d_max = d_max.max(depths.get(dep).map_or(0, |d| d + 1));
                    c_max = c_max.max(costs.get(dep).copied().unwrap_or(0));
                }
                depths.insert(curr, d_max);
                costs.insert(
                    curr,
                    c_max.saturating_add(s.estimated_cost_units.max(1) as u64),
                );
            }
            for &next in dependents_map.get(&curr).into_iter().flatten() {
                if let Some(deg) = indegree.get_mut(&next) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(next);
                    }
                }
            }
        }
        if order.len() != specs.len() {
            return Err(StemExportError::TaskDagCycleDetected(
                indegree
                    .iter()
                    .filter_map(|(&id, &d)| (d > 0).then_some(id))
                    .collect(),
            ));
        }
        Ok(DagSchedulePlan {
            topological_order: order,
            depth_by_task: depths,
            critical_path_cost: costs.values().copied().max().unwrap_or(0),
        })
    }

    pub fn dag_plan(&self) -> &DagSchedulePlan {
        &self.dag_plan
    }
    pub fn task_runtime(&self, id: ExportTaskId) -> Option<&ExportTaskRuntime> {
        self.runtimes.get(&id)
    }
    pub fn is_circuit_breaker_open(&self) -> bool {
        self.circuit_breaker_open
    }
    pub fn reset_circuit_breaker(&mut self) {
        self.circuit_breaker_open = false;
        self.consecutive_failures = 0;
    }

    fn running_counts(&self) -> (usize, usize) {
        self.runtimes.values().fold((0, 0), |(r, h), rt| {
            if matches!(rt.status, ExportTaskStatus::Running { .. }) {
                (r + 1, h + usize::from(rt.spec.heavy_bus_render))
            } else {
                (r, h)
            }
        })
    }

    fn deps_done(&self, spec: &ExportTaskSpec) -> bool {
        spec.depends_on.iter().all(|d| {
            self.runtimes
                .get(d)
                .is_some_and(|rt| matches!(rt.status, ExportTaskStatus::Completed { .. }))
        })
    }

    pub fn next_dispatchable_tasks(&self) -> Vec<ExportTaskId> {
        if self.circuit_breaker_open {
            return Vec::new();
        }
        let (mut running, mut heavy) = self.running_counts();
        let mut cands = Vec::new();
        for rt in self.runtimes.values() {
            if matches!(rt.status, ExportTaskStatus::Pending) && self.deps_done(&rt.spec) {
                let depth = self
                    .dag_plan
                    .depth_by_task
                    .get(&rt.spec.id)
                    .copied()
                    .unwrap_or(0);
                cands.push((
                    rt.spec.priority,
                    depth,
                    rt.spec.id,
                    rt.spec.heavy_bus_render,
                ));
            }
        }
        cands.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut out = Vec::new();
        for (_, _, id, is_heavy) in cands {
            if running >= self.concurrency_policy.max_parallel_tasks {
                break;
            }
            if is_heavy && heavy >= self.concurrency_policy.max_heavy_bus_tasks {
                continue;
            }
            running += 1;
            heavy += usize::from(is_heavy);
            out.push(id);
        }
        out
    }

    pub fn start_task(&mut self, id: ExportTaskId, tick: u64) -> Result<(), StemExportError> {
        if self.circuit_breaker_open {
            return Err(StemExportError::CircuitBreakerOpen(
                self.consecutive_failures,
            ));
        }
        let (running, heavy) = self.running_counts();
        let (max_p, max_h) = (
            self.concurrency_policy.max_parallel_tasks,
            self.concurrency_policy.max_heavy_bus_tasks,
        );
        let lim = |running, limit, heavy_bus| {
            Err(StemExportError::ConcurrencyLimitReached {
                running,
                limit,
                heavy_bus,
            })
        };
        if running >= max_p {
            return lim(running, max_p, false);
        }
        let rt = self
            .runtimes
            .get(&id)
            .ok_or(StemExportError::UnknownTaskId(id))?;
        if !matches!(rt.status, ExportTaskStatus::Pending) {
            return Err(tr_err(id, "仅待执行状态的任务允许启动"));
        }
        if !self.deps_done(&rt.spec) {
            return Err(tr_err(id, "前置依赖任务尚未全部完成"));
        }
        if rt.spec.heavy_bus_render && heavy >= max_h {
            return lim(heavy, max_h, true);
        }
        if let Some(m) = self.runtimes.get_mut(&id) {
            m.status = ExportTaskStatus::Running {
                attempt: m.retry_count.saturating_add(1),
                started_tick: tick,
            };
        }
        Ok(())
    }

    pub fn complete_task(
        &mut self,
        id: ExportTaskId,
        tail_blocks: &[TailAnalysisBlock],
        output_digest: u64,
    ) -> Result<TailTrimDecision, StemExportError> {
        if output_digest == 0 {
            return Err(cfg_err(format!("任务 {} 的输出产物校验摘要不能为零", id.0)));
        }
        let rt = self
            .runtimes
            .get_mut(&id)
            .ok_or(StemExportError::UnknownTaskId(id))?;
        let ExportTaskStatus::Running { attempt, .. } = rt.status else {
            return Err(tr_err(id, "仅运行中的任务允许标记完成"));
        };
        let tail_decision = TailTrimAnalyzer::analyze(
            self.topology.range,
            self.topology.sample_rate,
            &self.tail_policy,
            tail_blocks,
        )?;
        rt.status = ExportTaskStatus::Completed {
            attempt,
            output_filename: rt.resolved_filename.final_filename.clone(),
            written_frames: tail_decision
                .final_end_frame
                .saturating_sub(self.topology.range.start_frame),
            output_digest,
            tail_decision,
        };
        self.consecutive_failures = 0;
        Ok(tail_decision)
    }

    pub fn fail_task(
        &mut self,
        id: ExportTaskId,
        reason: impl Into<String>,
    ) -> Result<FailureIsolationOutcome, StemExportError> {
        let reason = reason.into();
        let rt = self
            .runtimes
            .get_mut(&id)
            .ok_or(StemExportError::UnknownTaskId(id))?;
        let ExportTaskStatus::Running { attempt, .. } = rt.status else {
            return Err(tr_err(id, "仅运行中的任务允许上报失败"));
        };
        if rt.retry_count < rt.spec.max_retries {
            rt.retry_count = rt.retry_count.saturating_add(1);
            rt.status = ExportTaskStatus::Pending;
            return Ok(FailureIsolationOutcome {
                task_id: id,
                retry_scheduled: true,
                permanently_failed: false,
                isolated_dependents: Vec::new(),
                circuit_breaker_tripped: false,
            });
        }
        rt.status = ExportTaskStatus::Failed {
            attempts: attempt,
            reason: reason.clone(),
        };
        let (mut isolated, mut q, mut vis) =
            (Vec::new(), VecDeque::from([id]), BTreeSet::from([id]));
        while let Some(curr) = q.pop_front() {
            for &child in self.dependents_map.get(&curr).into_iter().flatten() {
                if vis.insert(child) {
                    q.push_back(child);
                    if let Some(c) = self.runtimes.get_mut(&child)
                        && matches!(c.status, ExportTaskStatus::Pending)
                    {
                        c.status = ExportTaskStatus::Skipped {
                            reason: format!("前置任务 {} 失败已隔离跳过（根因：{}）", id.0, reason),
                        };
                        isolated.push(child);
                    }
                }
            }
        }
        isolated.sort();
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        let tripped = self.concurrency_policy.halt_on_circuit_break
            && self.consecutive_failures >= self.concurrency_policy.max_consecutive_failures;
        self.circuit_breaker_open |= tripped;
        Ok(FailureIsolationOutcome {
            task_id: id,
            retry_scheduled: false,
            permanently_failed: true,
            isolated_dependents: isolated,
            circuit_breaker_tripped: tripped,
        })
    }

    pub fn export_checkpoint(&self, checkpoint_tick: u64) -> QueueCheckpointSnapshot {
        let mut records = BTreeMap::new();
        for (&task_id, rt) in &self.runtimes {
            let (state, written_frames, output_digest) = match &rt.status {
                ExportTaskStatus::Completed {
                    written_frames,
                    output_digest,
                    ..
                } => (
                    CheckpointTaskState::Completed,
                    *written_frames,
                    *output_digest,
                ),
                ExportTaskStatus::Failed { .. } => (CheckpointTaskState::Failed, 0, 0),
                ExportTaskStatus::Skipped { .. } => (CheckpointTaskState::Skipped, 0, 0),
                _ => (CheckpointTaskState::Pending, 0, 0),
            };
            records.insert(
                task_id,
                CheckpointTaskRecord {
                    task_id,
                    output_filename: rt.resolved_filename.final_filename.clone(),
                    state,
                    written_frames,
                    output_digest,
                    expected_spec_digest: rt.spec.spec_digest(),
                    retry_count: rt.retry_count,
                },
            );
        }
        let mut snap = QueueCheckpointSnapshot {
            job_id: self.job_id,
            topology_digest: self.topology.snapshot_digest,
            policy_digest: self.policy_digest,
            checkpoint_tick,
            records,
            snapshot_checksum: 0,
        };
        snap.snapshot_checksum = snap.compute_checksum();
        snap
    }

    pub fn verify_and_apply_resume(
        &mut self,
        cp: &QueueCheckpointSnapshot,
        disk: &BTreeMap<String, u64>,
    ) -> Result<ResumeVerificationReport, StemExportError> {
        if cp.job_id != self.job_id
            || cp.topology_digest != self.topology.snapshot_digest
            || cp.policy_digest != self.policy_digest
            || !cp.verify_checksum()
        {
            return Err(StemExportError::CheckpointMismatch(
                "断点快照批次、拓扑、策略或校验和不匹配".to_string(),
            ));
        }
        let mut rep = ResumeVerificationReport::default();
        let range = self.topology.range;
        for (&tid, rt) in &mut self.runtimes {
            rt.status = ExportTaskStatus::Pending;
            let Some(rec) = cp.records.get(&tid) else {
                rep.replayed_pending += 1;
                rep.actions.insert(tid, ResumeTaskAction::ReplayPending);
                continue;
            };
            if rec.expected_spec_digest != rt.spec.spec_digest()
                || rec.output_filename != rt.resolved_filename.final_filename
            {
                rt.retry_count = 0;
                rep.reset_corrupted += 1;
                let msg = "任务配置或文件名变更，已重置重跑".to_string();
                rep.actions
                    .insert(tid, ResumeTaskAction::ResetCorrupted(msg));
                continue;
            }
            rt.retry_count = rec.retry_count;
            use CheckpointTaskState as S;
            use ResumeTaskAction as A;
            let action = match rec.state {
                S::Completed
                    if rec.output_digest != 0
                        && disk.get(&rec.output_filename).copied() == Some(rec.output_digest) =>
                {
                    let fin = range.start_frame.saturating_add(rec.written_frames);
                    let o = if fin > range.end_frame {
                        TailTrimOutcomeKind::TrimmedAtSilence
                    } else {
                        TailTrimOutcomeKind::NoTailNeeded
                    };
                    let td = TailTrimAnalyzer::make(o, range.end_frame, fin, 0, None);
                    rt.status = ExportTaskStatus::Completed {
                        attempt: rec.retry_count.saturating_add(1),
                        output_filename: rec.output_filename.clone(),
                        written_frames: rec.written_frames,
                        output_digest: rec.output_digest,
                        tail_decision: td,
                    };
                    rep.reused_completed += 1;
                    A::ReuseCompleted
                }
                S::Completed => {
                    rep.reset_corrupted += 1;
                    A::ResetCorrupted("磁盘产物缺失或校验和不一致，已重置待重跑".to_string())
                }
                S::Pending => {
                    rep.replayed_pending += 1;
                    A::ReplayPending
                }
                S::Failed if rec.retry_count < rt.spec.max_retries => A::RetryFailed,
                S::Failed => {
                    rt.status = ExportTaskStatus::Failed {
                        attempts: rec.retry_count.saturating_add(1),
                        reason: "断点记录已达最大重试次数，保持失败隔离".to_string(),
                    };
                    A::SkipIsolated("失败任务已耗尽重试额度".to_string())
                }
                S::Skipped => {
                    rt.status = ExportTaskStatus::Skipped {
                        reason: "续传恢复：前置依赖任务失败已隔离跳过".to_string(),
                    };
                    A::SkipIsolated("上游依赖失败维持隔离".to_string())
                }
            };
            rep.actions.insert(tid, action);
        }
        self.reset_circuit_breaker();
        Ok(rep)
    }
}

struct Fnv1a64(u64);

impl Fnv1a64 {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
    fn bytes(&mut self, data: &[u8]) {
        for &b in data {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
    fn u64s(&mut self, vs: &[u64]) {
        for &v in vs {
            self.u64(v);
        }
    }
    fn str(&mut self, s: &str) {
        self.u64(s.len() as u64);
        self.bytes(s.as_bytes());
    }
}

#[cfg(test)]
mod tests;
