use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const DEFAULT_MAX_DEPTH: usize = 8;
const DEFAULT_EXPANDED_HEIGHT_PX: u32 = 64;
const DEFAULT_MINIMIZED_HEIGHT_PX: u32 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrackKind {
    Folder,
    Audio,
    Midi,
    Instrument,
    Bus,
    Vca,
    Aux,
}

impl TrackKind {
    pub fn is_folder(self) -> bool {
        matches!(self, Self::Folder)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FolderCollapseState {
    Expanded,
    Collapsed,
    Minimized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionLinkMode {
    Independent,
    LinkedToChildren,
    LinkedToFolder,
    Bidirectional,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderSpecError {
    EmptyTrackName,
    DuplicateTrackId(u64),
    TrackNotFound(u64),
    ParentNotFound(u64),
    ParentNotFolder(u64),
    NotAFolder(u64),
    SelfParent(u64),
    CycleDetected {
        track_id: u64,
        parent_id: u64,
    },
    InvalidDepth {
        track_id: u64,
        depth: usize,
        max_depth: usize,
    },
    InvalidTrackHeight {
        track_id: u64,
        height_px: u32,
    },
    FolderNotEmpty(u64),
    SiblingMismatch {
        parent_id: Option<u64>,
    },
}

impl fmt::Display for FolderSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackName => write!(f, "轨道名称不能为空"),
            Self::DuplicateTrackId(id) => write!(f, "轨道编号重复: {id}"),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道: {id}"),
            Self::ParentNotFound(id) => write!(f, "未找到父文件夹轨道: {id}"),
            Self::ParentNotFolder(id) => write!(f, "目标父轨道不是文件夹类型: {id}"),
            Self::NotAFolder(id) => write!(f, "目标轨道不是文件夹类型: {id}"),
            Self::SelfParent(id) => write!(f, "轨道不能将自身设为父文件夹: {id}"),
            Self::CycleDetected {
                track_id,
                parent_id,
            } => write!(
                f,
                "检测到循环嵌套: 轨道 {track_id} 不能挂载到后代文件夹 {parent_id}"
            ),
            Self::InvalidDepth {
                track_id,
                depth,
                max_depth,
            } => write!(
                f,
                "轨道 {track_id} 的嵌套层级 {depth} 超出最大限制 {max_depth}"
            ),
            Self::InvalidTrackHeight {
                track_id,
                height_px,
            } => write!(f, "轨道 {track_id} 的高度参数无效: {height_px}px"),
            Self::FolderNotEmpty(id) => {
                write!(f, "文件夹轨道 {id} 仍包含子轨道，无法非级联移除")
            }
            Self::SiblingMismatch { parent_id } => match parent_id {
                Some(id) => {
                    write!(f, "文件夹 {id} 下的重排轨道集合与现有子轨道不一致")
                }
                None => write!(f, "顶层重排轨道集合与现有顶层轨道不一致"),
            },
        }
    }
}

impl std::error::Error for FolderSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFolderNode {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub parent_id: Option<TrackId>,
    pub order_index: u32,
    pub collapse_state: FolderCollapseState,
    pub selection_link: SelectionLinkMode,
    pub expanded_height_px: u32,
    pub minimized_height_px: u32,
    pub selected: bool,
    pub muted: bool,
    pub solo: bool,
    pub armed: bool,
}

impl TrackFolderNode {
    pub fn new(id: TrackId, name: impl Into<String>, kind: TrackKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            parent_id: None,
            order_index: 0,
            collapse_state: FolderCollapseState::Expanded,
            selection_link: SelectionLinkMode::Bidirectional,
            expanded_height_px: DEFAULT_EXPANDED_HEIGHT_PX,
            minimized_height_px: DEFAULT_MINIMIZED_HEIGHT_PX,
            selected: false,
            muted: false,
            solo: false,
            armed: false,
        }
    }

    pub fn with_parent(mut self, parent_id: TrackId) -> Self {
        self.parent_id = Some(parent_id);
        self
    }

    pub fn with_order(mut self, order_index: u32) -> Self {
        self.order_index = order_index;
        self
    }

    pub fn with_selection_link(mut self, mode: SelectionLinkMode) -> Self {
        self.selection_link = mode;
        self
    }

    pub fn with_heights(mut self, expanded_height_px: u32, minimized_height_px: u32) -> Self {
        self.expanded_height_px = expanded_height_px;
        self.minimized_height_px = minimized_height_px;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleTrackRow {
    pub track_id: TrackId,
    pub depth: usize,
    pub kind: TrackKind,
    pub collapse_state: FolderCollapseState,
    pub effective_height_px: u32,
    pub y_offset_px: u32,
    pub selected: bool,
    pub effective_muted: bool,
    pub effective_solo: bool,
    pub has_children: bool,
    pub hidden_descendant_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionSummary {
    pub selected_ids: Vec<TrackId>,
    pub visible_selected_count: usize,
    pub hidden_selected_count: usize,
    pub fully_selected_folders: Vec<TrackId>,
    pub partially_selected_folders: Vec<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackFolderSpec {
    nodes: BTreeMap<TrackId, TrackFolderNode>,
    max_depth: usize,
}

impl Default for TrackFolderSpec {
    fn default() -> Self {
        Self::new()
    }
}

impl TrackFolderSpec {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }

    pub fn with_max_depth(max_depth: usize) -> Self {
        Self {
            nodes: BTreeMap::new(),
            max_depth,
        }
    }

    pub fn max_depth(&self) -> usize {
        self.max_depth
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, id: TrackId) -> Option<&TrackFolderNode> {
        self.nodes.get(&id)
    }

    pub fn add_track(&mut self, node: TrackFolderNode) -> Result<(), FolderSpecError> {
        if node.name.trim().is_empty() {
            return Err(FolderSpecError::EmptyTrackName);
        }
        if self.nodes.contains_key(&node.id) {
            return Err(FolderSpecError::DuplicateTrackId(node.id.0));
        }
        if node.expanded_height_px == 0 {
            return Err(FolderSpecError::InvalidTrackHeight {
                track_id: node.id.0,
                height_px: node.expanded_height_px,
            });
        }
        if node.minimized_height_px == 0 || node.minimized_height_px > node.expanded_height_px {
            return Err(FolderSpecError::InvalidTrackHeight {
                track_id: node.id.0,
                height_px: node.minimized_height_px,
            });
        }

        let depth = match node.parent_id {
            None => 0,
            Some(parent_id) => {
                if parent_id == node.id {
                    return Err(FolderSpecError::SelfParent(node.id.0));
                }
                let parent = self
                    .nodes
                    .get(&parent_id)
                    .ok_or(FolderSpecError::ParentNotFound(parent_id.0))?;
                if !parent.kind.is_folder() {
                    return Err(FolderSpecError::ParentNotFolder(parent_id.0));
                }
                self.depth_of(parent_id)? + 1
            }
        };

        if depth > self.max_depth {
            return Err(FolderSpecError::InvalidDepth {
                track_id: node.id.0,
                depth,
                max_depth: self.max_depth,
            });
        }

        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn remove_track(
        &mut self,
        id: TrackId,
        cascade: bool,
    ) -> Result<Vec<TrackId>, FolderSpecError> {
        if !self.nodes.contains_key(&id) {
            return Err(FolderSpecError::TrackNotFound(id.0));
        }
        let descendants = self.descendants_of(id)?;
        if !cascade && !descendants.is_empty() {
            return Err(FolderSpecError::FolderNotEmpty(id.0));
        }
        let mut removed = Vec::with_capacity(descendants.len() + 1);
        for desc_id in descendants.into_iter().rev() {
            self.nodes.remove(&desc_id);
            removed.push(desc_id);
        }
        self.nodes.remove(&id);
        removed.push(id);
        Ok(removed)
    }

    pub fn reparent_track(
        &mut self,
        id: TrackId,
        new_parent: Option<TrackId>,
    ) -> Result<(), FolderSpecError> {
        if !self.nodes.contains_key(&id) {
            return Err(FolderSpecError::TrackNotFound(id.0));
        }
        let new_depth = match new_parent {
            None => 0,
            Some(parent_id) => {
                if parent_id == id {
                    return Err(FolderSpecError::SelfParent(id.0));
                }
                let parent = self
                    .nodes
                    .get(&parent_id)
                    .ok_or(FolderSpecError::ParentNotFound(parent_id.0))?;
                if !parent.kind.is_folder() {
                    return Err(FolderSpecError::ParentNotFolder(parent_id.0));
                }
                let descendants = self.descendants_of(id)?;
                if descendants.contains(&parent_id) {
                    return Err(FolderSpecError::CycleDetected {
                        track_id: id.0,
                        parent_id: parent_id.0,
                    });
                }
                self.depth_of(parent_id)? + 1
            }
        };

        let subtree_span = self.max_relative_depth(id);
        let deepest = new_depth + subtree_span;
        if deepest > self.max_depth {
            return Err(FolderSpecError::InvalidDepth {
                track_id: id.0,
                depth: deepest,
                max_depth: self.max_depth,
            });
        }

        if let Some(node) = self.nodes.get_mut(&id) {
            node.parent_id = new_parent;
        }
        Ok(())
    }

    pub fn reorder_siblings(
        &mut self,
        parent_id: Option<TrackId>,
        ordered_ids: &[TrackId],
    ) -> Result<(), FolderSpecError> {
        if let Some(pid) = parent_id {
            let parent = self
                .nodes
                .get(&pid)
                .ok_or(FolderSpecError::ParentNotFound(pid.0))?;
            if !parent.kind.is_folder() {
                return Err(FolderSpecError::ParentNotFolder(pid.0));
            }
        }
        let current: BTreeSet<TrackId> = self.children_of(parent_id).into_iter().collect();
        let requested: BTreeSet<TrackId> = ordered_ids.iter().copied().collect();
        if current != requested || ordered_ids.len() != requested.len() {
            return Err(FolderSpecError::SiblingMismatch {
                parent_id: parent_id.map(|id| id.0),
            });
        }
        for (idx, track_id) in ordered_ids.iter().enumerate() {
            if let Some(node) = self.nodes.get_mut(track_id) {
                node.order_index = idx as u32;
            }
        }
        Ok(())
    }

    pub fn set_collapse_state(
        &mut self,
        id: TrackId,
        state: FolderCollapseState,
    ) -> Result<(), FolderSpecError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(FolderSpecError::TrackNotFound(id.0))?;
        if !node.kind.is_folder() {
            return Err(FolderSpecError::NotAFolder(id.0));
        }
        node.collapse_state = state;
        Ok(())
    }

    pub fn toggle_collapse(&mut self, id: TrackId) -> Result<FolderCollapseState, FolderSpecError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(FolderSpecError::TrackNotFound(id.0))?;
        if !node.kind.is_folder() {
            return Err(FolderSpecError::NotAFolder(id.0));
        }
        let next = match node.collapse_state {
            FolderCollapseState::Expanded => FolderCollapseState::Collapsed,
            FolderCollapseState::Collapsed | FolderCollapseState::Minimized => {
                FolderCollapseState::Expanded
            }
        };
        node.collapse_state = next;
        Ok(next)
    }

    pub fn collapse_all(&mut self) {
        for node in self.nodes.values_mut() {
            if node.kind.is_folder() {
                node.collapse_state = FolderCollapseState::Collapsed;
            }
        }
    }

    pub fn expand_all(&mut self) {
        for node in self.nodes.values_mut() {
            if node.kind.is_folder() {
                node.collapse_state = FolderCollapseState::Expanded;
            }
        }
    }

    pub fn set_selection_link(
        &mut self,
        id: TrackId,
        mode: SelectionLinkMode,
    ) -> Result<(), FolderSpecError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(FolderSpecError::TrackNotFound(id.0))?;
        node.selection_link = mode;
        Ok(())
    }

    pub fn set_track_selected(
        &mut self,
        id: TrackId,
        selected: bool,
    ) -> Result<Vec<TrackId>, FolderSpecError> {
        let (is_folder, link_mode) = {
            let node = self
                .nodes
                .get(&id)
                .ok_or(FolderSpecError::TrackNotFound(id.0))?;
            (node.kind.is_folder(), node.selection_link)
        };

        let mut affected = BTreeSet::new();
        self.apply_selected_flag(id, selected, &mut affected);

        let propagate_down = is_folder
            && matches!(
                link_mode,
                SelectionLinkMode::LinkedToChildren | SelectionLinkMode::Bidirectional
            );
        if propagate_down {
            let descendants = self.descendants_of(id)?;
            for desc_id in descendants {
                self.apply_selected_flag(desc_id, selected, &mut affected);
            }
        }

        let propagate_up = matches!(
            link_mode,
            SelectionLinkMode::LinkedToFolder | SelectionLinkMode::Bidirectional
        );
        if propagate_up {
            let ancestors = self.ancestors_of(id)?;
            for anc_id in ancestors {
                let anc_mode = match self.nodes.get(&anc_id) {
                    Some(node) => node.selection_link,
                    None => continue,
                };
                if !matches!(
                    anc_mode,
                    SelectionLinkMode::LinkedToFolder | SelectionLinkMode::Bidirectional
                ) {
                    continue;
                }
                let children = self.children_of(Some(anc_id));
                let any_child_selected = children
                    .iter()
                    .any(|cid| self.nodes.get(cid).is_some_and(|n| n.selected));
                let all_children_selected = !children.is_empty()
                    && children
                        .iter()
                        .all(|cid| self.nodes.get(cid).is_some_and(|n| n.selected));
                if selected && all_children_selected {
                    self.apply_selected_flag(anc_id, true, &mut affected);
                } else if !selected && !any_child_selected {
                    self.apply_selected_flag(anc_id, false, &mut affected);
                }
            }
        }

        Ok(affected.into_iter().collect())
    }

    pub fn select_exclusive(&mut self, id: TrackId) -> Result<Vec<TrackId>, FolderSpecError> {
        if !self.nodes.contains_key(&id) {
            return Err(FolderSpecError::TrackNotFound(id.0));
        }
        let mut affected: BTreeSet<TrackId> = self.clear_selection().into_iter().collect();
        for changed in self.set_track_selected(id, true)? {
            affected.insert(changed);
        }
        Ok(affected.into_iter().collect())
    }

    pub fn clear_selection(&mut self) -> Vec<TrackId> {
        let mut cleared = Vec::new();
        for node in self.nodes.values_mut() {
            if node.selected {
                node.selected = false;
                cleared.push(node.id);
            }
        }
        cleared
    }

    pub fn set_track_muted(&mut self, id: TrackId, muted: bool) -> Result<(), FolderSpecError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(FolderSpecError::TrackNotFound(id.0))?;
        node.muted = muted;
        Ok(())
    }

    pub fn set_track_solo(&mut self, id: TrackId, solo: bool) -> Result<(), FolderSpecError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(FolderSpecError::TrackNotFound(id.0))?;
        node.solo = solo;
        Ok(())
    }

    pub fn depth_of(&self, id: TrackId) -> Result<usize, FolderSpecError> {
        let mut depth = 0usize;
        let mut current = id;
        let mut visited = BTreeSet::new();
        loop {
            if !visited.insert(current) {
                return Err(FolderSpecError::CycleDetected {
                    track_id: id.0,
                    parent_id: current.0,
                });
            }
            let node = self
                .nodes
                .get(&current)
                .ok_or(FolderSpecError::TrackNotFound(current.0))?;
            match node.parent_id {
                None => return Ok(depth),
                Some(parent_id) => {
                    if !self.nodes.contains_key(&parent_id) {
                        return Err(FolderSpecError::ParentNotFound(parent_id.0));
                    }
                    depth += 1;
                    current = parent_id;
                }
            }
        }
    }

    pub fn children_of(&self, parent_id: Option<TrackId>) -> Vec<TrackId> {
        let mut children: Vec<(u32, TrackId)> = self
            .nodes
            .values()
            .filter(|node| node.parent_id == parent_id)
            .map(|node| (node.order_index, node.id))
            .collect();
        children.sort();
        children.into_iter().map(|(_, id)| id).collect()
    }

    pub fn descendants_of(&self, id: TrackId) -> Result<Vec<TrackId>, FolderSpecError> {
        if !self.nodes.contains_key(&id) {
            return Err(FolderSpecError::TrackNotFound(id.0));
        }
        let mut result = Vec::new();
        let mut stack = self.children_of(Some(id));
        stack.reverse();
        let mut visited = BTreeSet::new();
        visited.insert(id);
        while let Some(child_id) = stack.pop() {
            if !visited.insert(child_id) {
                return Err(FolderSpecError::CycleDetected {
                    track_id: id.0,
                    parent_id: child_id.0,
                });
            }
            result.push(child_id);
            let mut next = self.children_of(Some(child_id));
            next.reverse();
            stack.extend(next);
        }
        Ok(result)
    }

    pub fn ancestors_of(&self, id: TrackId) -> Result<Vec<TrackId>, FolderSpecError> {
        if !self.nodes.contains_key(&id) {
            return Err(FolderSpecError::TrackNotFound(id.0));
        }
        let mut ancestors = Vec::new();
        let mut current = id;
        let mut visited = BTreeSet::new();
        visited.insert(id);
        while let Some(parent_id) = self.nodes.get(&current).and_then(|node| node.parent_id) {
            if !visited.insert(parent_id) {
                return Err(FolderSpecError::CycleDetected {
                    track_id: id.0,
                    parent_id: parent_id.0,
                });
            }
            if !self.nodes.contains_key(&parent_id) {
                return Err(FolderSpecError::ParentNotFound(parent_id.0));
            }
            ancestors.push(parent_id);
            current = parent_id;
        }
        Ok(ancestors)
    }

    pub fn compute_visible_rows(&self) -> Vec<VisibleTrackRow> {
        let mut rows = Vec::new();
        let mut y_offset = 0u32;
        for root_id in self.children_of(None) {
            self.collect_visible_rows(root_id, 0, false, false, &mut y_offset, &mut rows);
        }
        rows
    }

    pub fn total_visible_height_px(&self) -> u32 {
        self.compute_visible_rows()
            .last()
            .map(|row| row.y_offset_px.saturating_add(row.effective_height_px))
            .unwrap_or(0)
    }

    pub fn selection_summary(&self) -> SelectionSummary {
        let visible_ids: BTreeSet<TrackId> = self
            .compute_visible_rows()
            .into_iter()
            .map(|row| row.track_id)
            .collect();
        let mut selected_ids = Vec::new();
        let mut visible_selected_count = 0usize;
        let mut hidden_selected_count = 0usize;
        let mut fully_selected_folders = Vec::new();
        let mut partially_selected_folders = Vec::new();

        for node in self.nodes.values() {
            if node.selected {
                selected_ids.push(node.id);
                if visible_ids.contains(&node.id) {
                    visible_selected_count += 1;
                } else {
                    hidden_selected_count += 1;
                }
            }
            if node.kind.is_folder() {
                if let Ok(descendants) = self.descendants_of(node.id) {
                    if !descendants.is_empty() {
                        let selected_desc = descendants
                            .iter()
                            .filter(|did| self.nodes.get(did).is_some_and(|n| n.selected))
                            .count();
                        if selected_desc == descendants.len() {
                            fully_selected_folders.push(node.id);
                        } else if selected_desc > 0 {
                            partially_selected_folders.push(node.id);
                        }
                    }
                }
            }
        }

        SelectionSummary {
            selected_ids,
            visible_selected_count,
            hidden_selected_count,
            fully_selected_folders,
            partially_selected_folders,
        }
    }

    pub fn validate_invariants(&self) -> Result<(), FolderSpecError> {
        for node in self.nodes.values() {
            if node.name.trim().is_empty() {
                return Err(FolderSpecError::EmptyTrackName);
            }
            if node.expanded_height_px == 0 {
                return Err(FolderSpecError::InvalidTrackHeight {
                    track_id: node.id.0,
                    height_px: node.expanded_height_px,
                });
            }
            if node.minimized_height_px == 0 || node.minimized_height_px > node.expanded_height_px {
                return Err(FolderSpecError::InvalidTrackHeight {
                    track_id: node.id.0,
                    height_px: node.minimized_height_px,
                });
            }
            if let Some(parent_id) = node.parent_id {
                if parent_id == node.id {
                    return Err(FolderSpecError::SelfParent(node.id.0));
                }
                let parent = self
                    .nodes
                    .get(&parent_id)
                    .ok_or(FolderSpecError::ParentNotFound(parent_id.0))?;
                if !parent.kind.is_folder() {
                    return Err(FolderSpecError::ParentNotFolder(parent_id.0));
                }
            }
            let depth = self.depth_of(node.id)?;
            if depth > self.max_depth {
                return Err(FolderSpecError::InvalidDepth {
                    track_id: node.id.0,
                    depth,
                    max_depth: self.max_depth,
                });
            }
        }
        Ok(())
    }

    fn apply_selected_flag(
        &mut self,
        id: TrackId,
        selected: bool,
        affected: &mut BTreeSet<TrackId>,
    ) {
        if let Some(node) = self.nodes.get_mut(&id) {
            if node.selected != selected {
                node.selected = selected;
                affected.insert(id);
            }
        }
    }

    fn max_relative_depth(&self, id: TrackId) -> usize {
        let mut best = 0usize;
        for child_id in self.children_of(Some(id)) {
            let candidate = 1 + self.max_relative_depth(child_id);
            if candidate > best {
                best = candidate;
            }
        }
        best
    }

    fn collect_visible_rows(
        &self,
        id: TrackId,
        depth: usize,
        parent_muted: bool,
        parent_solo: bool,
        y_offset: &mut u32,
        rows: &mut Vec<VisibleTrackRow>,
    ) {
        let Some(node) = self.nodes.get(&id) else {
            return;
        };
        let children = self.children_of(Some(id));
        let has_children = !children.is_empty();
        let effective_height_px = match node.collapse_state {
            FolderCollapseState::Minimized if node.kind.is_folder() => node.minimized_height_px,
            _ => node.expanded_height_px,
        };
        let effective_muted = parent_muted || node.muted;
        let effective_solo = parent_solo || node.solo;
        let is_collapsed =
            node.kind.is_folder() && node.collapse_state == FolderCollapseState::Collapsed;
        let hidden_descendant_count = if is_collapsed {
            self.descendants_of(id).map(|list| list.len()).unwrap_or(0)
        } else {
            0
        };

        rows.push(VisibleTrackRow {
            track_id: node.id,
            depth,
            kind: node.kind,
            collapse_state: node.collapse_state,
            effective_height_px,
            y_offset_px: *y_offset,
            selected: node.selected,
            effective_muted,
            effective_solo,
            has_children,
            hidden_descendant_count,
        });
        *y_offset = y_offset.saturating_add(effective_height_px);

        if !is_collapsed {
            for child_id in children {
                self.collect_visible_rows(
                    child_id,
                    depth + 1,
                    effective_muted,
                    effective_solo,
                    y_offset,
                    rows,
                );
            }
        }
    }
}
