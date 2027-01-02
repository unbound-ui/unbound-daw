use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerCategory {
    Section,
    Cue,
    Tempo,
    Lyrics,
    TakeNote,
    Custom,
}

impl MarkerCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Section => "段落",
            Self::Cue => "提示点",
            Self::Tempo => "速度",
            Self::Lyrics => "歌词",
            Self::TakeNote => "录音备注",
            Self::Custom => "自定义",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerColorTag {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl MarkerColorTag {
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn hex_code(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn matches(self, other: Self, tolerance: u8) -> bool {
        let dr = self.r.abs_diff(other.r);
        let dg = self.g.abs_diff(other.g);
        let db = self.b.abs_diff(other.b);
        dr <= tolerance && dg <= tolerance && db <= tolerance
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: u64,
    pub tick: u64,
    pub name: String,
    pub category: MarkerCategory,
    pub color: MarkerColorTag,
    pub pinned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    ShowAll,
    IncludeSelected,
    ExcludeSelected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerFilterState {
    category_mode: FilterMode,
    selected_categories: BTreeSet<MarkerCategory>,
    color_filter: Option<MarkerColorTag>,
    color_tolerance: u8,
    pinned_only: bool,
    search_query: String,
}

impl Default for MarkerFilterState {
    fn default() -> Self {
        Self::new()
    }
}

impl MarkerFilterState {
    pub fn new() -> Self {
        Self {
            category_mode: FilterMode::ShowAll,
            selected_categories: BTreeSet::new(),
            color_filter: None,
            color_tolerance: 0,
            pinned_only: false,
            search_query: String::new(),
        }
    }

    pub fn category_mode(&self) -> FilterMode {
        self.category_mode
    }

    pub fn set_category_mode(&mut self, mode: FilterMode) {
        self.category_mode = mode;
    }

    pub fn selected_categories(&self) -> &BTreeSet<MarkerCategory> {
        &self.selected_categories
    }

    pub fn toggle_category(&mut self, category: MarkerCategory) -> bool {
        if self.selected_categories.contains(&category) {
            self.selected_categories.remove(&category);
            false
        } else {
            self.selected_categories.insert(category);
            true
        }
    }

    pub fn clear_categories(&mut self) {
        self.selected_categories.clear();
        self.category_mode = FilterMode::ShowAll;
    }

    pub fn set_color_filter(
        &mut self,
        color: MarkerColorTag,
        tolerance: u8,
    ) -> Result<(), MarkerNavError> {
        if tolerance > 64 {
            return Err(MarkerNavError::InvalidColorTolerance(tolerance));
        }
        self.color_filter = Some(color);
        self.color_tolerance = tolerance;
        Ok(())
    }

    pub fn clear_color_filter(&mut self) {
        self.color_filter = None;
        self.color_tolerance = 0;
    }

    pub fn color_filter(&self) -> Option<(MarkerColorTag, u8)> {
        self.color_filter.map(|c| (c, self.color_tolerance))
    }

    pub fn set_pinned_only(&mut self, pinned_only: bool) {
        self.pinned_only = pinned_only;
    }

    pub fn pinned_only(&self) -> bool {
        self.pinned_only
    }

    pub fn set_search_query(&mut self, query: impl Into<String>) {
        self.search_query = query.into().trim().to_ascii_lowercase();
    }

    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn matches(&self, marker: &TimelineMarker) -> bool {
        let cat_ok = match self.category_mode {
            FilterMode::ShowAll => true,
            FilterMode::IncludeSelected => self.selected_categories.contains(&marker.category),
            FilterMode::ExcludeSelected => !self.selected_categories.contains(&marker.category),
        };
        if !cat_ok {
            return false;
        }
        if let Some(target_color) = self.color_filter
            && !marker.color.matches(target_color, self.color_tolerance)
        {
            return false;
        }
        if self.pinned_only && !marker.pinned {
            return false;
        }
        if !self.search_query.is_empty() {
            let lowered = marker.name.to_ascii_lowercase();
            if !lowered.contains(&self.search_query) {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ShortcutKey {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: String,
}

impl ShortcutKey {
    pub fn new(ctrl: bool, shift: bool, alt: bool, key: impl Into<String>) -> Self {
        Self {
            ctrl,
            shift,
            alt,
            key: key.into().to_ascii_uppercase(),
        }
    }

    pub fn display_label(&self) -> String {
        let mut parts = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.alt {
            parts.push("Alt");
        }
        parts.push(self.key.as_str());
        parts.join("+")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavDirection {
    Next,
    Previous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpScope {
    Filtered,
    SameColor,
    SameCategory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShortcutAction {
    JumpNextFiltered,
    JumpPrevFiltered,
    JumpNextSameColor,
    JumpPrevSameColor,
    JumpNextSameCategory,
    JumpPrevSameCategory,
    ToggleLoopWrap,
    ResetFilter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerNavError {
    DuplicateMarkerId(u64),
    MarkerNotFound(u64),
    EmptyMarkerName(u64),
    InvalidColorTolerance(u8),
    NoMatchingMarkers,
    NoReferenceMarker,
    DuplicateShortcut(String),
    UnknownShortcut(String),
}

impl fmt::Display for MarkerNavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateMarkerId(id) => write!(f, "标记点编号重复: {id}"),
            Self::MarkerNotFound(id) => write!(f, "未找到标记点: {id}"),
            Self::EmptyMarkerName(id) => write!(f, "标记点名称不能为空: {id}"),
            Self::InvalidColorTolerance(tol) => {
                write!(f, "颜色容差超出允许范围 0..=64: {tol}")
            }
            Self::NoMatchingMarkers => write!(f, "当前过滤条件下没有匹配的标记点"),
            Self::NoReferenceMarker => write!(f, "缺少用于同色或同类跳转的参考标记点"),
            Self::DuplicateShortcut(label) => write!(f, "快捷键已被占用: {label}"),
            Self::UnknownShortcut(label) => write!(f, "未绑定该快捷键: {label}"),
        }
    }
}

impl std::error::Error for MarkerNavError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerJumpResult {
    pub target_id: u64,
    pub target_tick: u64,
    pub wrapped: bool,
    pub match_index: usize,
    pub total_matches: usize,
    pub category: MarkerCategory,
    pub color: MarkerColorTag,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutBindingRegistry {
    bindings: BTreeMap<ShortcutKey, ShortcutAction>,
}

impl Default for ShortcutBindingRegistry {
    fn default() -> Self {
        Self::with_defaults()
    }
}

impl ShortcutBindingRegistry {
    pub fn with_defaults() -> Self {
        let mut bindings = BTreeMap::new();
        bindings.insert(
            ShortcutKey::new(false, false, false, "M"),
            ShortcutAction::JumpNextFiltered,
        );
        bindings.insert(
            ShortcutKey::new(false, true, false, "M"),
            ShortcutAction::JumpPrevFiltered,
        );
        bindings.insert(
            ShortcutKey::new(true, false, false, "M"),
            ShortcutAction::JumpNextSameColor,
        );
        bindings.insert(
            ShortcutKey::new(true, true, false, "M"),
            ShortcutAction::JumpPrevSameColor,
        );
        bindings.insert(
            ShortcutKey::new(false, false, true, "M"),
            ShortcutAction::JumpNextSameCategory,
        );
        bindings.insert(
            ShortcutKey::new(false, true, true, "M"),
            ShortcutAction::JumpPrevSameCategory,
        );
        bindings.insert(
            ShortcutKey::new(true, false, true, "L"),
            ShortcutAction::ToggleLoopWrap,
        );
        bindings.insert(
            ShortcutKey::new(true, true, true, "R"),
            ShortcutAction::ResetFilter,
        );
        Self { bindings }
    }

    pub fn bind(&mut self, key: ShortcutKey, action: ShortcutAction) -> Result<(), MarkerNavError> {
        if self.bindings.contains_key(&key) {
            return Err(MarkerNavError::DuplicateShortcut(key.display_label()));
        }
        self.bindings.insert(key, action);
        Ok(())
    }

    pub fn unbind(&mut self, key: &ShortcutKey) -> Option<ShortcutAction> {
        self.bindings.remove(key)
    }

    pub fn resolve(&self, key: &ShortcutKey) -> Result<ShortcutAction, MarkerNavError> {
        self.bindings
            .get(key)
            .copied()
            .ok_or_else(|| MarkerNavError::UnknownShortcut(key.display_label()))
    }

    pub fn bindings(&self) -> &BTreeMap<ShortcutKey, ShortcutAction> {
        &self.bindings
    }
}

#[derive(Debug, Clone)]
pub struct MarkerNavigator {
    markers: BTreeMap<u64, TimelineMarker>,
    filter: MarkerFilterState,
    wrap_around: bool,
    active_marker_id: Option<u64>,
    shortcuts: ShortcutBindingRegistry,
    history: Vec<u64>,
    max_history: usize,
}

impl Default for MarkerNavigator {
    fn default() -> Self {
        Self::new()
    }
}

impl MarkerNavigator {
    pub fn new() -> Self {
        Self {
            markers: BTreeMap::new(),
            filter: MarkerFilterState::new(),
            wrap_around: true,
            active_marker_id: None,
            shortcuts: ShortcutBindingRegistry::with_defaults(),
            history: Vec::new(),
            max_history: 32,
        }
    }

    pub fn insert_marker(&mut self, marker: TimelineMarker) -> Result<(), MarkerNavError> {
        if marker.name.trim().is_empty() {
            return Err(MarkerNavError::EmptyMarkerName(marker.id));
        }
        if self.markers.contains_key(&marker.id) {
            return Err(MarkerNavError::DuplicateMarkerId(marker.id));
        }
        self.markers.insert(marker.id, marker);
        Ok(())
    }

    pub fn remove_marker(&mut self, id: u64) -> Result<TimelineMarker, MarkerNavError> {
        let removed = self
            .markers
            .remove(&id)
            .ok_or(MarkerNavError::MarkerNotFound(id))?;
        if self.active_marker_id == Some(id) {
            self.active_marker_id = None;
        }
        self.history.retain(|item| *item != id);
        Ok(removed)
    }

    pub fn marker(&self, id: u64) -> Option<&TimelineMarker> {
        self.markers.get(&id)
    }

    pub fn filter(&self) -> &MarkerFilterState {
        &self.filter
    }

    pub fn filter_mut(&mut self) -> &mut MarkerFilterState {
        &mut self.filter
    }

    pub fn set_wrap_around(&mut self, wrap: bool) {
        self.wrap_around = wrap;
    }

    pub fn wrap_around(&self) -> bool {
        self.wrap_around
    }

    pub fn set_active_marker(&mut self, id: u64) -> Result<(), MarkerNavError> {
        if !self.markers.contains_key(&id) {
            return Err(MarkerNavError::MarkerNotFound(id));
        }
        self.active_marker_id = Some(id);
        Ok(())
    }

    pub fn active_marker_id(&self) -> Option<u64> {
        self.active_marker_id
    }

    pub fn shortcuts(&self) -> &ShortcutBindingRegistry {
        &self.shortcuts
    }

    pub fn shortcuts_mut(&mut self) -> &mut ShortcutBindingRegistry {
        &mut self.shortcuts
    }

    pub fn history(&self) -> &[u64] {
        &self.history
    }

    pub fn sorted_markers(&self) -> Vec<&TimelineMarker> {
        let mut items: Vec<&TimelineMarker> = self.markers.values().collect();
        items.sort_by_key(|m| (m.tick, m.id));
        items
    }

    pub fn filtered_markers(&self) -> Vec<&TimelineMarker> {
        self.sorted_markers()
            .into_iter()
            .filter(|m| self.filter.matches(m))
            .collect()
    }

    pub fn same_color_markers(
        &self,
        reference_id: u64,
    ) -> Result<Vec<&TimelineMarker>, MarkerNavError> {
        let reference = self
            .markers
            .get(&reference_id)
            .ok_or(MarkerNavError::MarkerNotFound(reference_id))?;
        let target_color = reference.color;
        let tolerance = self.filter.color_tolerance;
        let items = self
            .sorted_markers()
            .into_iter()
            .filter(|m| m.color.matches(target_color, tolerance))
            .collect();
        Ok(items)
    }

    pub fn same_category_markers(
        &self,
        reference_id: u64,
    ) -> Result<Vec<&TimelineMarker>, MarkerNavError> {
        let reference = self
            .markers
            .get(&reference_id)
            .ok_or(MarkerNavError::MarkerNotFound(reference_id))?;
        let target_category = reference.category;
        let items = self
            .sorted_markers()
            .into_iter()
            .filter(|m| m.category == target_category)
            .collect();
        Ok(items)
    }

    pub fn category_counts(&self) -> BTreeMap<MarkerCategory, usize> {
        let mut counts = BTreeMap::new();
        for marker in self.markers.values() {
            *counts.entry(marker.category).or_insert(0) += 1;
        }
        counts
    }

    pub fn color_counts(&self) -> BTreeMap<MarkerColorTag, usize> {
        let mut counts = BTreeMap::new();
        for marker in self.markers.values() {
            *counts.entry(marker.color).or_insert(0) += 1;
        }
        counts
    }

    fn record_history(&mut self, id: u64) {
        if self.history.len() >= self.max_history {
            self.history.remove(0);
        }
        self.history.push(id);
    }

    pub fn jump(
        &mut self,
        current_tick: u64,
        scope: JumpScope,
        direction: NavDirection,
    ) -> Result<MarkerJumpResult, MarkerNavError> {
        let candidates = match scope {
            JumpScope::Filtered => self.filtered_markers(),
            JumpScope::SameColor => {
                let ref_id = self
                    .active_marker_id
                    .ok_or(MarkerNavError::NoReferenceMarker)?;
                self.same_color_markers(ref_id)?
            }
            JumpScope::SameCategory => {
                let ref_id = self
                    .active_marker_id
                    .ok_or(MarkerNavError::NoReferenceMarker)?;
                self.same_category_markers(ref_id)?
            }
        };

        if candidates.is_empty() {
            return Err(MarkerNavError::NoMatchingMarkers);
        }

        let (selected_index, wrapped) = match direction {
            NavDirection::Next => {
                if let Some(idx) = candidates.iter().position(|m| m.tick > current_tick) {
                    (idx, false)
                } else if self.wrap_around {
                    (0, true)
                } else {
                    return Err(MarkerNavError::NoMatchingMarkers);
                }
            }
            NavDirection::Previous => {
                if let Some(idx) = candidates.iter().rposition(|m| m.tick < current_tick) {
                    (idx, false)
                } else if self.wrap_around {
                    (candidates.len() - 1, true)
                } else {
                    return Err(MarkerNavError::NoMatchingMarkers);
                }
            }
        };

        let target = candidates[selected_index];
        let result = MarkerJumpResult {
            target_id: target.id,
            target_tick: target.tick,
            wrapped,
            match_index: selected_index,
            total_matches: candidates.len(),
            category: target.category,
            color: target.color,
        };
        self.active_marker_id = Some(result.target_id);
        self.record_history(result.target_id);
        Ok(result)
    }

    pub fn execute_shortcut(
        &mut self,
        current_tick: u64,
        key: &ShortcutKey,
    ) -> Result<Option<MarkerJumpResult>, MarkerNavError> {
        let action = self.shortcuts.resolve(key)?;
        match action {
            ShortcutAction::JumpNextFiltered => self
                .jump(current_tick, JumpScope::Filtered, NavDirection::Next)
                .map(Some),
            ShortcutAction::JumpPrevFiltered => self
                .jump(current_tick, JumpScope::Filtered, NavDirection::Previous)
                .map(Some),
            ShortcutAction::JumpNextSameColor => self
                .jump(current_tick, JumpScope::SameColor, NavDirection::Next)
                .map(Some),
            ShortcutAction::JumpPrevSameColor => self
                .jump(current_tick, JumpScope::SameColor, NavDirection::Previous)
                .map(Some),
            ShortcutAction::JumpNextSameCategory => self
                .jump(current_tick, JumpScope::SameCategory, NavDirection::Next)
                .map(Some),
            ShortcutAction::JumpPrevSameCategory => self
                .jump(
                    current_tick,
                    JumpScope::SameCategory,
                    NavDirection::Previous,
                )
                .map(Some),
            ShortcutAction::ToggleLoopWrap => {
                self.wrap_around = !self.wrap_around;
                Ok(None)
            }
            ShortcutAction::ResetFilter => {
                self.filter.reset();
                Ok(None)
            }
        }
    }
}

#[cfg(test)]
mod tests;
