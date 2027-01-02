use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandCategory {
    Transport,
    Edit,
    Track,
    Mixer,
    Plugin,
    Midi,
    Automation,
    Export,
    View,
    System,
}

impl CommandCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Transport => "走带",
            Self::Edit => "编辑",
            Self::Track => "轨道",
            Self::Mixer => "混音",
            Self::Plugin => "插件",
            Self::Midi => "MIDI",
            Self::Automation => "自动化",
            Self::Export => "导出",
            Self::View => "视图",
            Self::System => "系统",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            Self::Transport => "transport",
            Self::Edit => "edit",
            Self::Track => "track",
            Self::Mixer => "mixer",
            Self::Plugin => "plugin",
            Self::Midi => "midi",
            Self::Automation => "automation",
            Self::Export => "export",
            Self::View => "view",
            Self::System => "system",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchFieldKind {
    Title,
    Alias,
    Keyword,
    Category,
    Shortcut,
}

impl MatchFieldKind {
    fn priority_rank(self) -> u8 {
        match self {
            Self::Title => 0,
            Self::Alias => 1,
            Self::Keyword => 2,
            Self::Category => 3,
            Self::Shortcut => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandContext {
    Global,
    Arrangement,
    PianoRoll,
    Mixer,
    Score,
    AudioEditor,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteError {
    EmptyCommandId,
    DuplicateCommandId(String),
    EmptyTitle(String),
    InvalidWeight(String),
    InvalidDecayHalfLife,
    InvalidQueryLimit,
    InvalidQueryLength { max_chars: usize, actual: usize },
    CommandNotFound(String),
    ClockRegression { previous_ms: u64, current_ms: u64 },
    CapacityExceeded { kind: &'static str, max: usize },
}

impl fmt::Display for PaletteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCommandId => write!(f, "命令标识不能为空"),
            Self::DuplicateCommandId(id) => write!(f, "命令标识重复：{id}"),
            Self::EmptyTitle(id) => write!(f, "命令标题不能为空：{id}"),
            Self::InvalidWeight(reason) => write!(f, "权重配置无效：{reason}"),
            Self::InvalidDecayHalfLife => write!(f, "衰减半衰期必须大于零"),
            Self::InvalidQueryLimit => write!(f, "查询返回上限必须大于零"),
            Self::InvalidQueryLength { max_chars, actual } => {
                write!(
                    f,
                    "查询长度超出上限：最多 {max_chars} 字符，实际 {actual} 字符"
                )
            }
            Self::CommandNotFound(id) => write!(f, "未找到指定命令：{id}"),
            Self::ClockRegression {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "时间戳倒退：上次 {previous_ms} 毫秒，当前 {current_ms} 毫秒"
            ),
            Self::CapacityExceeded { kind, max } => {
                write!(f, "{kind}超出容量上限：{max}")
            }
        }
    }
}

impl std::error::Error for PaletteError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandEntry {
    pub id: String,
    pub title: String,
    pub category: CommandCategory,
    pub aliases: Vec<String>,
    pub keywords: Vec<String>,
    pub shortcut: Option<String>,
    pub contexts: BTreeSet<CommandContext>,
    pub available: bool,
    pub pinned: bool,
    pub base_priority: i64,
}

impl CommandEntry {
    pub fn new(id: impl Into<String>, title: impl Into<String>, category: CommandCategory) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            category,
            aliases: Vec::new(),
            keywords: Vec::new(),
            shortcut: None,
            contexts: BTreeSet::new(),
            available: true,
            pinned: false,
            base_priority: 0,
        }
    }

    pub fn with_alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
        self
    }

    pub fn with_keyword(mut self, keyword: impl Into<String>) -> Self {
        self.keywords.push(keyword.into());
        self
    }

    pub fn with_shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn with_context(mut self, context: CommandContext) -> Self {
        self.contexts.insert(context);
        self
    }

    pub fn with_pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    pub fn with_available(mut self, available: bool) -> Self {
        self.available = available;
        self
    }

    pub fn with_base_priority(mut self, base_priority: i64) -> Self {
        self.base_priority = base_priority;
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuzzyWeightConfig {
    pub exact_match_bonus: i64,
    pub prefix_match_bonus: i64,
    pub consecutive_bonus: i64,
    pub word_boundary_bonus: i64,
    pub camel_boundary_bonus: i64,
    pub first_char_bonus: i64,
    pub leading_gap_penalty: i64,
    pub inner_gap_penalty: i64,
    pub max_leading_gap_penalty: i64,
    pub field_multiplier_title_pct: i64,
    pub field_multiplier_alias_pct: i64,
    pub field_multiplier_keyword_pct: i64,
    pub field_multiplier_category_pct: i64,
    pub field_multiplier_shortcut_pct: i64,
    pub pinned_bonus: i64,
    pub context_match_bonus: i64,
    pub context_mismatch_penalty: i64,
    pub frecency_weight_pct: i64,
    pub fuzzy_weight_pct: i64,
    pub half_life_ms: u64,
    pub max_events_per_command: usize,
    pub max_query_chars: usize,
    pub max_results: usize,
    pub max_commands: usize,
}

impl Default for FuzzyWeightConfig {
    fn default() -> Self {
        Self {
            exact_match_bonus: 1200,
            prefix_match_bonus: 450,
            consecutive_bonus: 140,
            word_boundary_bonus: 120,
            camel_boundary_bonus: 90,
            first_char_bonus: 160,
            leading_gap_penalty: 8,
            inner_gap_penalty: 24,
            max_leading_gap_penalty: 80,
            field_multiplier_title_pct: 100,
            field_multiplier_alias_pct: 92,
            field_multiplier_keyword_pct: 80,
            field_multiplier_category_pct: 65,
            field_multiplier_shortcut_pct: 85,
            pinned_bonus: 900,
            context_match_bonus: 220,
            context_mismatch_penalty: 120,
            frecency_weight_pct: 100,
            fuzzy_weight_pct: 100,
            half_life_ms: 86_400_000,
            max_events_per_command: 64,
            max_query_chars: 128,
            max_results: 30,
            max_commands: 4096,
        }
    }
}

impl FuzzyWeightConfig {
    pub fn validate(&self) -> Result<(), PaletteError> {
        if self.half_life_ms == 0 {
            return Err(PaletteError::InvalidDecayHalfLife);
        }
        if self.max_results == 0 {
            return Err(PaletteError::InvalidQueryLimit);
        }
        if self.max_events_per_command == 0 {
            return Err(PaletteError::InvalidWeight(
                "单命令历史事件上限必须大于零".to_string(),
            ));
        }
        if self.max_query_chars == 0 {
            return Err(PaletteError::InvalidWeight(
                "查询最大字符数必须大于零".to_string(),
            ));
        }
        if self.max_commands == 0 {
            return Err(PaletteError::InvalidWeight(
                "命令表最大容量必须大于零".to_string(),
            ));
        }
        if self.exact_match_bonus < 0
            || self.prefix_match_bonus < 0
            || self.consecutive_bonus < 0
            || self.word_boundary_bonus < 0
            || self.camel_boundary_bonus < 0
            || self.first_char_bonus < 0
        {
            return Err(PaletteError::InvalidWeight(
                "模糊匹配奖励分值不能为负数".to_string(),
            ));
        }
        if self.leading_gap_penalty < 0
            || self.inner_gap_penalty < 0
            || self.max_leading_gap_penalty < 0
        {
            return Err(PaletteError::InvalidWeight(
                "间隙惩罚分值不能为负数".to_string(),
            ));
        }
        if self.field_multiplier_title_pct <= 0
            || self.field_multiplier_alias_pct <= 0
            || self.field_multiplier_keyword_pct <= 0
            || self.field_multiplier_category_pct <= 0
            || self.field_multiplier_shortcut_pct <= 0
        {
            return Err(PaletteError::InvalidWeight(
                "字段权重百分比必须大于零".to_string(),
            ));
        }
        if self.frecency_weight_pct < 0 || self.fuzzy_weight_pct < 0 {
            return Err(PaletteError::InvalidWeight(
                "综合排序权重百分比不能为负数".to_string(),
            ));
        }
        if self.pinned_bonus < 0
            || self.context_match_bonus < 0
            || self.context_mismatch_penalty < 0
        {
            return Err(PaletteError::InvalidWeight(
                "置顶或上下文修正分值不能为负数".to_string(),
            ));
        }
        Ok(())
    }

    fn field_multiplier_pct(&self, field: MatchFieldKind) -> i64 {
        match field {
            MatchFieldKind::Title => self.field_multiplier_title_pct,
            MatchFieldKind::Alias => self.field_multiplier_alias_pct,
            MatchFieldKind::Keyword => self.field_multiplier_keyword_pct,
            MatchFieldKind::Category => self.field_multiplier_category_pct,
            MatchFieldKind::Shortcut => self.field_multiplier_shortcut_pct,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageEvent {
    pub timestamp_ms: u64,
    pub context: CommandContext,
    pub weight_points: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrecencyRecord {
    pub total_count: u64,
    pub last_used_ms: u64,
    pub recent_events: Vec<UsageEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuzzyMatchResult {
    pub score: i64,
    pub positions: Vec<usize>,
    pub exact: bool,
    pub prefix: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankedCommand {
    pub id: String,
    pub title: String,
    pub category: CommandCategory,
    pub total_score: i64,
    pub fuzzy_score: i64,
    pub frecency_score: i64,
    pub context_bonus: i64,
    pub matched_field: Option<MatchFieldKind>,
    pub match_positions: Vec<usize>,
    pub pinned: bool,
    pub available: bool,
    pub usage_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteQuery {
    pub raw_query: String,
    pub active_context: CommandContext,
    pub now_ms: u64,
    pub limit: Option<usize>,
    pub include_unavailable: bool,
    pub category_filter: Option<CommandCategory>,
}

impl PaletteQuery {
    pub fn new(raw_query: impl Into<String>, now_ms: u64) -> Self {
        Self {
            raw_query: raw_query.into(),
            active_context: CommandContext::Global,
            now_ms,
            limit: None,
            include_unavailable: false,
            category_filter: None,
        }
    }

    pub fn with_context(mut self, context: CommandContext) -> Self {
        self.active_context = context;
        self
    }

    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn with_include_unavailable(mut self, include: bool) -> Self {
        self.include_unavailable = include;
        self
    }

    pub fn with_category_filter(mut self, category: CommandCategory) -> Self {
        self.category_filter = Some(category);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RankingDiagnostics {
    pub scanned_commands: usize,
    pub filtered_unavailable: usize,
    pub filtered_category: usize,
    pub matched_commands: usize,
    pub truncated_by_limit: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteQueryReport {
    pub normalized_query: String,
    pub results: Vec<RankedCommand>,
    pub diagnostics: RankingDiagnostics,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteSnapshot {
    pub config: FuzzyWeightConfig,
    pub commands: BTreeMap<String, CommandEntry>,
    pub usage: BTreeMap<String, FrecencyRecord>,
    pub last_clock_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandPaletteRanker {
    config: FuzzyWeightConfig,
    commands: BTreeMap<String, CommandEntry>,
    usage: BTreeMap<String, FrecencyRecord>,
    last_clock_ms: u64,
}

impl CommandPaletteRanker {
    pub fn new(config: FuzzyWeightConfig) -> Result<Self, PaletteError> {
        config.validate()?;
        Ok(Self {
            config,
            commands: BTreeMap::new(),
            usage: BTreeMap::new(),
            last_clock_ms: 0,
        })
    }

    pub fn config(&self) -> &FuzzyWeightConfig {
        &self.config
    }

    pub fn command_count(&self) -> usize {
        self.commands.len()
    }

    pub fn tracked_usage_count(&self) -> usize {
        self.usage.len()
    }

    pub fn register_command(&mut self, entry: CommandEntry) -> Result<(), PaletteError> {
        let id = entry.id.trim();
        if id.is_empty() {
            return Err(PaletteError::EmptyCommandId);
        }
        if entry.title.trim().is_empty() {
            return Err(PaletteError::EmptyTitle(id.to_string()));
        }
        if self.commands.contains_key(id) {
            return Err(PaletteError::DuplicateCommandId(id.to_string()));
        }
        if self.commands.len() >= self.config.max_commands {
            return Err(PaletteError::CapacityExceeded {
                kind: "命令数量",
                max: self.config.max_commands,
            });
        }
        self.commands.insert(id.to_string(), entry);
        Ok(())
    }

    pub fn unregister_command(&mut self, id: &str) -> Result<CommandEntry, PaletteError> {
        let entry = self
            .commands
            .remove(id)
            .ok_or_else(|| PaletteError::CommandNotFound(id.to_string()))?;
        self.usage.remove(id);
        Ok(entry)
    }

    pub fn set_availability(&mut self, id: &str, available: bool) -> Result<(), PaletteError> {
        let entry = self
            .commands
            .get_mut(id)
            .ok_or_else(|| PaletteError::CommandNotFound(id.to_string()))?;
        entry.available = available;
        Ok(())
    }

    pub fn set_pinned(&mut self, id: &str, pinned: bool) -> Result<(), PaletteError> {
        let entry = self
            .commands
            .get_mut(id)
            .ok_or_else(|| PaletteError::CommandNotFound(id.to_string()))?;
        entry.pinned = pinned;
        Ok(())
    }

    pub fn record_execution(
        &mut self,
        id: &str,
        timestamp_ms: u64,
        context: CommandContext,
        weight_points: u32,
    ) -> Result<i64, PaletteError> {
        if !self.commands.contains_key(id) {
            return Err(PaletteError::CommandNotFound(id.to_string()));
        }
        if timestamp_ms < self.last_clock_ms {
            return Err(PaletteError::ClockRegression {
                previous_ms: self.last_clock_ms,
                current_ms: timestamp_ms,
            });
        }
        let points = weight_points.max(1);
        self.last_clock_ms = timestamp_ms;
        let max_events = self.config.max_events_per_command;
        let record = self
            .usage
            .entry(id.to_string())
            .or_insert_with(|| FrecencyRecord {
                total_count: 0,
                last_used_ms: timestamp_ms,
                recent_events: Vec::new(),
            });
        record.total_count = record.total_count.saturating_add(1);
        record.last_used_ms = timestamp_ms;
        record.recent_events.push(UsageEvent {
            timestamp_ms,
            context,
            weight_points: points,
        });
        if record.recent_events.len() > max_events {
            let overflow = record.recent_events.len() - max_events;
            record.recent_events.drain(0..overflow);
        }
        Ok(self.compute_frecency(id, timestamp_ms, context))
    }

    pub fn prune_history(&mut self, cutoff_ms: u64) -> usize {
        let mut removed = 0usize;
        let mut empty_keys = Vec::new();
        for (id, record) in &mut self.usage {
            let before = record.recent_events.len();
            record
                .recent_events
                .retain(|event| event.timestamp_ms >= cutoff_ms);
            removed = removed.saturating_add(before.saturating_sub(record.recent_events.len()));
            if record.recent_events.is_empty() && record.last_used_ms < cutoff_ms {
                empty_keys.push(id.clone());
            }
        }
        for key in empty_keys {
            self.usage.remove(&key);
        }
        removed
    }

    pub fn compute_frecency(&self, id: &str, now_ms: u64, active_context: CommandContext) -> i64 {
        let Some(record) = self.usage.get(id) else {
            return 0;
        };
        let mut acc: i64 = 0;
        for event in &record.recent_events {
            let elapsed_ms = now_ms.saturating_sub(event.timestamp_ms);
            let decay_pm = decay_factor_permille(elapsed_ms, self.config.half_life_ms);
            if decay_pm == 0 {
                continue;
            }
            let base = i64::from(event.weight_points).saturating_mul(100);
            let context_pm: i64 =
                if active_context != CommandContext::Global && event.context == active_context {
                    1250
                } else {
                    1000
                };
            let decayed = base
                .saturating_mul(decay_pm)
                .saturating_div(1000)
                .saturating_mul(context_pm)
                .saturating_div(1000);
            acc = acc.saturating_add(decayed);
        }
        let frequency_bonus = integer_log2_u64(record.total_count).saturating_mul(18);
        acc.saturating_add(frequency_bonus)
    }

    pub fn query(&self, req: &PaletteQuery) -> Result<PaletteQueryReport, PaletteError> {
        if let Some(limit) = req.limit
            && limit == 0
        {
            return Err(PaletteError::InvalidQueryLimit);
        }
        let normalized = normalize_query(&req.raw_query);
        let query_chars: Vec<char> = normalized.chars().collect();
        if query_chars.len() > self.config.max_query_chars {
            return Err(PaletteError::InvalidQueryLength {
                max_chars: self.config.max_query_chars,
                actual: query_chars.len(),
            });
        }
        let effective_limit = req
            .limit
            .map_or(self.config.max_results, |v| v.min(self.config.max_results));

        let mut diagnostics = RankingDiagnostics {
            scanned_commands: 0,
            filtered_unavailable: 0,
            filtered_category: 0,
            matched_commands: 0,
            truncated_by_limit: 0,
        };
        let mut ranked = Vec::new();

        for entry in self.commands.values() {
            diagnostics.scanned_commands = diagnostics.scanned_commands.saturating_add(1);
            if !req.include_unavailable && !entry.available {
                diagnostics.filtered_unavailable =
                    diagnostics.filtered_unavailable.saturating_add(1);
                continue;
            }
            if let Some(category) = req.category_filter
                && entry.category != category
            {
                diagnostics.filtered_category = diagnostics.filtered_category.saturating_add(1);
                continue;
            }

            let frecency_score = self.compute_frecency(&entry.id, req.now_ms, req.active_context);
            let context_bonus = self.compute_context_bonus(entry, req.active_context);
            let pinned_bonus = if entry.pinned {
                self.config.pinned_bonus
            } else {
                0
            };
            let usage_count = self
                .usage
                .get(&entry.id)
                .map_or(0, |record| record.total_count);

            if query_chars.is_empty() {
                let weighted_frecency = frecency_score
                    .saturating_mul(self.config.frecency_weight_pct)
                    .saturating_div(100);
                let total_score = weighted_frecency
                    .saturating_add(context_bonus)
                    .saturating_add(pinned_bonus)
                    .saturating_add(entry.base_priority);
                ranked.push(RankedCommand {
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    category: entry.category,
                    total_score,
                    fuzzy_score: 0,
                    frecency_score,
                    context_bonus,
                    matched_field: None,
                    match_positions: Vec::new(),
                    pinned: entry.pinned,
                    available: entry.available,
                    usage_count,
                });
                continue;
            }

            let Some((field, matched)) = self.best_field_match(entry, &query_chars) else {
                continue;
            };
            let weighted_fuzzy = matched
                .score
                .saturating_mul(self.config.fuzzy_weight_pct)
                .saturating_div(100);
            let weighted_frecency = frecency_score
                .saturating_mul(self.config.frecency_weight_pct)
                .saturating_div(100);
            let total_score = weighted_fuzzy
                .saturating_add(weighted_frecency)
                .saturating_add(context_bonus)
                .saturating_add(pinned_bonus)
                .saturating_add(entry.base_priority);
            ranked.push(RankedCommand {
                id: entry.id.clone(),
                title: entry.title.clone(),
                category: entry.category,
                total_score,
                fuzzy_score: matched.score,
                frecency_score,
                context_bonus,
                matched_field: Some(field),
                match_positions: matched.positions,
                pinned: entry.pinned,
                available: entry.available,
                usage_count,
            });
        }

        ranked.sort_by(|left, right| {
            right
                .total_score
                .cmp(&left.total_score)
                .then_with(|| right.fuzzy_score.cmp(&left.fuzzy_score))
                .then_with(|| right.frecency_score.cmp(&left.frecency_score))
                .then_with(|| right.usage_count.cmp(&left.usage_count))
                .then_with(|| left.id.cmp(&right.id))
        });

        diagnostics.matched_commands = ranked.len();
        if ranked.len() > effective_limit {
            diagnostics.truncated_by_limit = ranked.len() - effective_limit;
            ranked.truncate(effective_limit);
        }

        Ok(PaletteQueryReport {
            normalized_query: normalized,
            results: ranked,
            diagnostics,
        })
    }

    pub fn export_snapshot(&self) -> PaletteSnapshot {
        PaletteSnapshot {
            config: self.config.clone(),
            commands: self.commands.clone(),
            usage: self.usage.clone(),
            last_clock_ms: self.last_clock_ms,
        }
    }

    pub fn from_snapshot(snapshot: PaletteSnapshot) -> Result<Self, PaletteError> {
        snapshot.config.validate()?;
        if snapshot.commands.len() > snapshot.config.max_commands {
            return Err(PaletteError::CapacityExceeded {
                kind: "命令数量",
                max: snapshot.config.max_commands,
            });
        }
        for (id, entry) in &snapshot.commands {
            if id.trim().is_empty() {
                return Err(PaletteError::EmptyCommandId);
            }
            if entry.title.trim().is_empty() {
                return Err(PaletteError::EmptyTitle(id.clone()));
            }
        }
        Ok(Self {
            config: snapshot.config,
            commands: snapshot.commands,
            usage: snapshot.usage,
            last_clock_ms: snapshot.last_clock_ms,
        })
    }

    fn compute_context_bonus(&self, entry: &CommandEntry, active_context: CommandContext) -> i64 {
        if active_context == CommandContext::Global || entry.contexts.is_empty() {
            return 0;
        }
        if entry.contexts.contains(&active_context)
            || entry.contexts.contains(&CommandContext::Global)
        {
            self.config.context_match_bonus
        } else {
            -self.config.context_mismatch_penalty
        }
    }

    fn best_field_match(
        &self,
        entry: &CommandEntry,
        query_chars: &[char],
    ) -> Option<(MatchFieldKind, FuzzyMatchResult)> {
        let mut best: Option<(MatchFieldKind, FuzzyMatchResult)> = None;

        let mut consider = |field: MatchFieldKind, text: &str| {
            let Some(mut result) = fuzzy_score_candidate(text, query_chars, &self.config) else {
                return;
            };
            let mult = self.config.field_multiplier_pct(field);
            result.score = result.score.saturating_mul(mult).saturating_div(100);
            let replace = match &best {
                None => true,
                Some((best_field, best_result)) => {
                    result.score > best_result.score
                        || (result.score == best_result.score
                            && field.priority_rank() < best_field.priority_rank())
                }
            };
            if replace {
                best = Some((field, result));
            }
        };

        consider(MatchFieldKind::Title, &entry.title);
        for alias in &entry.aliases {
            consider(MatchFieldKind::Alias, alias);
        }
        for keyword in &entry.keywords {
            consider(MatchFieldKind::Keyword, keyword);
        }
        consider(MatchFieldKind::Category, entry.category.label_zh());
        consider(MatchFieldKind::Category, entry.category.label_en());
        if let Some(shortcut) = &entry.shortcut {
            consider(MatchFieldKind::Shortcut, shortcut);
        }

        best
    }
}

pub fn normalize_query(raw: &str) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for ch in raw.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() {
                pending_space = true;
            }
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        for lower in ch.to_lowercase() {
            out.push(lower);
        }
    }
    out
}

pub fn decay_factor_permille(elapsed_ms: u64, half_life_ms: u64) -> i64 {
    if half_life_ms == 0 {
        return 0;
    }
    let whole_halves = elapsed_ms / half_life_ms;
    if whole_halves >= 10 {
        return 0;
    }
    let remainder = elapsed_ms % half_life_ms;
    let frac_pm = u128::from(remainder)
        .saturating_mul(1000)
        .saturating_div(u128::from(half_life_ms));
    let sub_factor_pm = 1000u64.saturating_sub(frac_pm.min(1000) as u64 / 2);
    let shifted = sub_factor_pm >> whole_halves;
    i64::try_from(shifted).unwrap_or(0)
}

fn integer_log2_u64(value: u64) -> i64 {
    if value <= 1 {
        return 0;
    }
    i64::from(63u32.saturating_sub(value.leading_zeros()))
}

fn is_word_separator(ch: char) -> bool {
    ch.is_whitespace() || matches!(ch, '_' | '-' | '/' | ':' | '.' | '(' | ')' | '+' | ',')
}

fn is_word_boundary(orig: &[char], idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    orig.get(idx - 1)
        .is_some_and(|prev| is_word_separator(*prev))
}

fn is_camel_boundary(orig: &[char], idx: usize) -> bool {
    if idx == 0 {
        return false;
    }
    let Some(curr) = orig.get(idx) else {
        return false;
    };
    let Some(prev) = orig.get(idx - 1) else {
        return false;
    };
    prev.is_lowercase() && curr.is_uppercase()
}

pub fn fuzzy_score_candidate(
    candidate: &str,
    query_chars: &[char],
    config: &FuzzyWeightConfig,
) -> Option<FuzzyMatchResult> {
    if query_chars.is_empty() {
        return None;
    }
    let orig: Vec<char> = candidate.chars().collect();
    if orig.is_empty() || query_chars.len() > orig.len() {
        return None;
    }
    let lowered: Vec<char> = orig
        .iter()
        .map(|ch| ch.to_lowercase().next().unwrap_or(*ch))
        .collect();

    let n = query_chars.len();
    let m = lowered.len();
    let neg_inf = i64::MIN / 4;

    let mut dp = vec![vec![neg_inf; m]; n];
    let mut prev_idx: Vec<Vec<Option<usize>>> = vec![vec![None; m]; n];

    let mut best_in_prev = vec![neg_inf; m];
    let mut best_pos_in_prev: Vec<Option<usize>> = vec![None; m];

    for j in 0..m {
        if lowered[j] == query_chars[0] {
            let leading_pen = i64::try_from(j)
                .unwrap_or(0)
                .saturating_mul(config.leading_gap_penalty)
                .min(config.max_leading_gap_penalty);
            let mut score = 100i64.saturating_sub(leading_pen);
            if j == 0 {
                score = score.saturating_add(config.first_char_bonus);
            } else if is_word_boundary(&orig, j) {
                score = score.saturating_add(config.word_boundary_bonus);
            } else if is_camel_boundary(&orig, j) {
                score = score.saturating_add(config.camel_boundary_bonus);
            }
            dp[0][j] = score;
        }
    }

    for i in 1..n {
        let mut running_best = neg_inf;
        let mut running_pos: Option<usize> = None;
        for j in 0..m {
            if j >= 1 {
                let candidate_prev = dp[i - 1][j - 1];
                if candidate_prev > neg_inf / 2 {
                    let gap_adjusted = candidate_prev.saturating_add(
                        i64::try_from(j - 1)
                            .unwrap_or(0)
                            .saturating_mul(config.inner_gap_penalty),
                    );
                    if gap_adjusted > running_best {
                        running_best = gap_adjusted;
                        running_pos = Some(j - 1);
                    }
                }
            }
            best_in_prev[j] = running_best;
            best_pos_in_prev[j] = running_pos;
        }

        for j in i..m {
            if lowered[j] != query_chars[i] {
                continue;
            }
            let mut char_bonus = 100i64;
            if is_word_boundary(&orig, j) {
                char_bonus = char_bonus.saturating_add(config.word_boundary_bonus);
            } else if is_camel_boundary(&orig, j) {
                char_bonus = char_bonus.saturating_add(config.camel_boundary_bonus);
            }

            let mut best_score = neg_inf;
            let mut chosen_prev: Option<usize> = None;

            if dp[i - 1][j - 1] > neg_inf / 2 {
                let consec = dp[i - 1][j - 1]
                    .saturating_add(char_bonus)
                    .saturating_add(config.consecutive_bonus);
                best_score = consec;
                chosen_prev = Some(j - 1);
            }

            if let Some(p) = best_pos_in_prev[j]
                && p + 1 < j
            {
                let gap = i64::try_from(j - p - 1).unwrap_or(0);
                let gapped = dp[i - 1][p]
                    .saturating_add(char_bonus)
                    .saturating_sub(gap.saturating_mul(config.inner_gap_penalty));
                if gapped > best_score {
                    best_score = gapped;
                    chosen_prev = Some(p);
                }
            }

            if best_score > neg_inf / 2 {
                dp[i][j] = best_score;
                prev_idx[i][j] = chosen_prev;
            }
        }
    }

    let mut end_score = neg_inf;
    let mut end_pos: Option<usize> = None;
    for j in (n - 1)..m {
        if dp[n - 1][j] > end_score {
            end_score = dp[n - 1][j];
            end_pos = Some(j);
        }
    }

    let mut curr = end_pos?;
    let mut positions = Vec::with_capacity(n);
    positions.push(curr);
    for i in (1..n).rev() {
        let prev = prev_idx[i][curr]?;
        positions.push(prev);
        curr = prev;
    }
    positions.reverse();

    let exact = n == m && positions.first().copied() == Some(0);
    let prefix = positions.len() == n && positions.iter().enumerate().all(|(idx, p)| *p == idx);

    let mut final_score = end_score;
    if exact {
        final_score = final_score.saturating_add(config.exact_match_bonus);
    } else if prefix {
        final_score = final_score.saturating_add(config.prefix_match_bonus);
    }

    Some(FuzzyMatchResult {
        score: final_score,
        positions,
        exact,
        prefix,
    })
}

#[cfg(test)]
mod tests;
