use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const DEFAULT_MAX_DEPTH: usize = 16;
const DEFAULT_MAX_UNITS: usize = 4096;
const DEFAULT_ROOT_UNIT_ID: i32 = 0;
const RAW_NO_PARENT_ID: i32 = -1;
const RAW_NO_PROGRAM_LIST_ID: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UnitId(pub i32);

impl UnitId {
    pub fn root() -> Self {
        Self(DEFAULT_ROOT_UNIT_ID)
    }

    pub fn raw(self) -> i32 {
        self.0
    }

    pub fn is_root(self) -> bool {
        self.0 == DEFAULT_ROOT_UNIT_ID
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitNodeSpec {
    pub id: UnitId,
    pub parent_id: Option<UnitId>,
    pub name: String,
    pub program_list_id: Option<i32>,
}

impl UnitNodeSpec {
    pub fn new(id: i32, parent_id: Option<i32>, name: &str, program_list_id: Option<i32>) -> Self {
        Self {
            id: UnitId(id),
            parent_id: parent_id.map(UnitId),
            name: name.to_string(),
            program_list_id,
        }
    }

    pub fn from_vst3_raw(
        id: i32,
        raw_parent_id: i32,
        name: &str,
        raw_program_list_id: i32,
    ) -> Self {
        let parent_id = if raw_parent_id == RAW_NO_PARENT_ID {
            None
        } else {
            Some(UnitId(raw_parent_id))
        };
        let program_list_id = if raw_program_list_id == RAW_NO_PROGRAM_LIST_ID {
            None
        } else {
            Some(raw_program_list_id)
        };
        Self {
            id: UnitId(id),
            parent_id,
            name: name.to_string(),
            program_list_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HierarchyConfig {
    pub max_depth: usize,
    pub max_units: usize,
    pub path_separator: String,
    pub require_root_unit_id_zero: bool,
    pub reject_multiple_roots: bool,
    pub reject_empty_name: bool,
    pub require_unique_sibling_names: bool,
}

impl Default for HierarchyConfig {
    fn default() -> Self {
        Self {
            max_depth: DEFAULT_MAX_DEPTH,
            max_units: DEFAULT_MAX_UNITS,
            path_separator: " / ".to_string(),
            require_root_unit_id_zero: true,
            reject_multiple_roots: true,
            reject_empty_name: true,
            require_unique_sibling_names: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitHierarchyError {
    EmptyUnitList,
    EmptyPathSeparator,
    TooManyUnits {
        count: usize,
        max: usize,
    },
    InvalidUnitId {
        id: i32,
    },
    InvalidProgramListId {
        id: i32,
        program_list_id: i32,
    },
    DuplicateUnitId {
        id: i32,
    },
    EmptyUnitName {
        id: i32,
    },
    RootUnitMissing,
    RootHasParent {
        id: i32,
        parent_id: i32,
    },
    MultipleRoots {
        root_ids: Vec<i32>,
    },
    OrphanParent {
        id: i32,
        parent_id: i32,
    },
    SelfParentCycle {
        id: i32,
    },
    CycleDetected {
        cycle: Vec<i32>,
    },
    MaxDepthExceeded {
        id: i32,
        depth: usize,
        max_depth: usize,
    },
    DuplicateSiblingName {
        parent_id: Option<i32>,
        name: String,
        first_id: i32,
        second_id: i32,
    },
    UnitNotFound {
        id: i32,
    },
}

impl fmt::Display for UnitHierarchyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyUnitList => write!(f, "参数单元列表不能为空"),
            Self::EmptyPathSeparator => write!(f, "折叠路径分隔符不能为空"),
            Self::TooManyUnits { count, max } => {
                write!(f, "参数单元数量 {count} 超过上限 {max}")
            }
            Self::InvalidUnitId { id } => {
                write!(f, "参数单元标识非法：{id}（不能为负数）")
            }
            Self::InvalidProgramListId {
                id,
                program_list_id,
            } => {
                write!(
                    f,
                    "参数单元 {id} 的程序列表标识非法：{program_list_id}（不能为负数）"
                )
            }
            Self::DuplicateUnitId { id } => write!(f, "检测到重复的参数单元标识：{id}"),
            Self::EmptyUnitName { id } => write!(f, "参数单元 {id} 的名称不能为空"),
            Self::RootUnitMissing => write!(f, "缺少规定的根参数单元（标识为 0）"),
            Self::RootHasParent { id, parent_id } => {
                write!(f, "根参数单元 {id} 不能声明父单元 {parent_id}")
            }
            Self::MultipleRoots { root_ids } => {
                write!(f, "检测到多个根参数单元：{root_ids:?}")
            }
            Self::OrphanParent { id, parent_id } => {
                write!(f, "参数单元 {id} 引用的父单元 {parent_id} 不存在")
            }
            Self::SelfParentCycle { id } => {
                write!(f, "检测到自环：参数单元 {id} 将自身设为父单元")
            }
            Self::CycleDetected { cycle } => {
                write!(f, "检测到参数单元父子层级环路：{cycle:?}")
            }
            Self::MaxDepthExceeded {
                id,
                depth,
                max_depth,
            } => {
                write!(f, "参数单元 {id} 层级深度 {depth} 超过上限 {max_depth}")
            }
            Self::DuplicateSiblingName {
                parent_id,
                name,
                first_id,
                second_id,
            } => {
                let parent_desc = match parent_id {
                    Some(pid) => format!("父单元 {pid}"),
                    None => "根节点层级".to_string(),
                };
                write!(
                    f,
                    "{parent_desc} 下存在重名参数单元“{name}”（标识 {first_id} 与 {second_id}）"
                )
            }
            Self::UnitNotFound { id } => write!(f, "未找到指定的参数单元：{id}"),
        }
    }
}

impl Error for UnitHierarchyError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitPathEntry {
    pub id: UnitId,
    pub parent_id: Option<UnitId>,
    pub depth: usize,
    pub ancestor_ids: Vec<UnitId>,
    pub segment_names: Vec<String>,
    pub folded_path: String,
    pub children_ids: Vec<UnitId>,
    pub subtree_size: usize,
    pub is_leaf: bool,
    pub program_list_id: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleUnitRow {
    pub id: UnitId,
    pub depth: usize,
    pub has_children: bool,
    pub is_collapsed: bool,
    pub folded_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitHierarchyIndex {
    root_id: UnitId,
    config: HierarchyConfig,
    entries: BTreeMap<UnitId, UnitPathEntry>,
    path_to_id: BTreeMap<String, Vec<UnitId>>,
    preorder: Vec<UnitId>,
    max_observed_depth: usize,
}

impl UnitHierarchyIndex {
    pub fn build_default(nodes: &[UnitNodeSpec]) -> Result<Self, UnitHierarchyError> {
        Self::build(nodes, HierarchyConfig::default())
    }

    pub fn build(
        nodes: &[UnitNodeSpec],
        config: HierarchyConfig,
    ) -> Result<Self, UnitHierarchyError> {
        if nodes.is_empty() {
            return Err(UnitHierarchyError::EmptyUnitList);
        }
        if config.path_separator.is_empty() {
            return Err(UnitHierarchyError::EmptyPathSeparator);
        }
        if nodes.len() > config.max_units {
            return Err(UnitHierarchyError::TooManyUnits {
                count: nodes.len(),
                max: config.max_units,
            });
        }

        let mut by_id: BTreeMap<UnitId, UnitNodeSpec> = BTreeMap::new();
        for node in nodes {
            if node.id.raw() < 0 {
                return Err(UnitHierarchyError::InvalidUnitId { id: node.id.raw() });
            }
            if let Some(pid) = node.parent_id
                && pid.raw() < 0
            {
                return Err(UnitHierarchyError::InvalidUnitId { id: pid.raw() });
            }
            if let Some(program_list_id) = node.program_list_id
                && program_list_id < 0
            {
                return Err(UnitHierarchyError::InvalidProgramListId {
                    id: node.id.raw(),
                    program_list_id,
                });
            }
            let trimmed_name = node.name.trim().to_string();
            if config.reject_empty_name && trimmed_name.is_empty() {
                return Err(UnitHierarchyError::EmptyUnitName { id: node.id.raw() });
            }
            if by_id.contains_key(&node.id) {
                return Err(UnitHierarchyError::DuplicateUnitId { id: node.id.raw() });
            }
            by_id.insert(
                node.id,
                UnitNodeSpec {
                    id: node.id,
                    parent_id: node.parent_id,
                    name: trimmed_name,
                    program_list_id: node.program_list_id,
                },
            );
        }

        let mut root_ids: Vec<UnitId> = Vec::new();
        for (id, node) in &by_id {
            match node.parent_id {
                None => root_ids.push(*id),
                Some(pid) => {
                    if pid == *id {
                        return Err(UnitHierarchyError::SelfParentCycle { id: id.raw() });
                    }
                    if !by_id.contains_key(&pid) {
                        return Err(UnitHierarchyError::OrphanParent {
                            id: id.raw(),
                            parent_id: pid.raw(),
                        });
                    }
                }
            }
        }

        if config.require_root_unit_id_zero {
            let root_zero = UnitId::root();
            match by_id.get(&root_zero) {
                None => return Err(UnitHierarchyError::RootUnitMissing),
                Some(root_node) => {
                    if let Some(pid) = root_node.parent_id {
                        return Err(UnitHierarchyError::RootHasParent {
                            id: root_zero.raw(),
                            parent_id: pid.raw(),
                        });
                    }
                }
            }
        }

        if config.reject_multiple_roots && root_ids.len() > 1 {
            return Err(UnitHierarchyError::MultipleRoots {
                root_ids: root_ids.iter().map(|id| id.raw()).collect(),
            });
        }

        detect_cycles(&by_id)?;

        let primary_root = if config.require_root_unit_id_zero {
            UnitId::root()
        } else {
            match root_ids.first() {
                Some(id) => *id,
                None => return Err(UnitHierarchyError::RootUnitMissing),
            }
        };

        let mut children_map: BTreeMap<UnitId, Vec<UnitId>> = BTreeMap::new();
        for id in by_id.keys() {
            children_map.insert(*id, Vec::new());
        }
        for (id, node) in &by_id {
            if let Some(pid) = node.parent_id
                && let Some(children) = children_map.get_mut(&pid)
            {
                children.push(*id);
            }
        }

        if config.require_unique_sibling_names {
            for (parent_id, children) in &children_map {
                let mut seen_names: BTreeMap<String, UnitId> = BTreeMap::new();
                for child_id in children {
                    if let Some(child_node) = by_id.get(child_id) {
                        if let Some(first_id) = seen_names.get(&child_node.name) {
                            return Err(UnitHierarchyError::DuplicateSiblingName {
                                parent_id: Some(parent_id.raw()),
                                name: child_node.name.clone(),
                                first_id: first_id.raw(),
                                second_id: child_id.raw(),
                            });
                        }
                        seen_names.insert(child_node.name.clone(), *child_id);
                    }
                }
            }
            if root_ids.len() > 1 {
                let mut seen_root_names: BTreeMap<String, UnitId> = BTreeMap::new();
                for rid in &root_ids {
                    if let Some(root_node) = by_id.get(rid) {
                        if let Some(first_id) = seen_root_names.get(&root_node.name) {
                            return Err(UnitHierarchyError::DuplicateSiblingName {
                                parent_id: None,
                                name: root_node.name.clone(),
                                first_id: first_id.raw(),
                                second_id: rid.raw(),
                            });
                        }
                        seen_root_names.insert(root_node.name.clone(), *rid);
                    }
                }
            }
        }

        let mut entries: BTreeMap<UnitId, UnitPathEntry> = BTreeMap::new();
        let mut path_to_id: BTreeMap<String, Vec<UnitId>> = BTreeMap::new();
        let mut preorder: Vec<UnitId> = Vec::with_capacity(by_id.len());
        let mut max_observed_depth: usize = 0;

        for rid in &root_ids {
            let mut stack: Vec<(UnitId, Vec<UnitId>, Vec<String>)> =
                vec![(*rid, Vec::new(), Vec::new())];
            while let Some((curr_id, mut parent_ancestors, mut parent_segments)) = stack.pop() {
                let curr_node = match by_id.get(&curr_id) {
                    Some(node) => node,
                    None => continue,
                };
                let depth = parent_ancestors.len();
                if depth > config.max_depth {
                    return Err(UnitHierarchyError::MaxDepthExceeded {
                        id: curr_id.raw(),
                        depth,
                        max_depth: config.max_depth,
                    });
                }
                if depth > max_observed_depth {
                    max_observed_depth = depth;
                }

                parent_ancestors.push(curr_id);
                parent_segments.push(curr_node.name.clone());
                let folded_path = parent_segments.join(&config.path_separator);
                let children_ids = children_map.get(&curr_id).cloned().unwrap_or_default();
                let is_leaf = children_ids.is_empty();

                path_to_id
                    .entry(folded_path.clone())
                    .or_default()
                    .push(curr_id);
                preorder.push(curr_id);

                entries.insert(
                    curr_id,
                    UnitPathEntry {
                        id: curr_id,
                        parent_id: curr_node.parent_id,
                        depth,
                        ancestor_ids: parent_ancestors.clone(),
                        segment_names: parent_segments.clone(),
                        folded_path,
                        children_ids: children_ids.clone(),
                        subtree_size: 1,
                        is_leaf,
                        program_list_id: curr_node.program_list_id,
                    },
                );

                for child_id in children_ids.into_iter().rev() {
                    stack.push((child_id, parent_ancestors.clone(), parent_segments.clone()));
                }
            }
        }

        for id in preorder.iter().rev() {
            let children_ids = match entries.get(id) {
                Some(entry) => entry.children_ids.clone(),
                None => continue,
            };
            let mut size = 1usize;
            for child_id in children_ids {
                if let Some(child_entry) = entries.get(&child_id) {
                    size = size.saturating_add(child_entry.subtree_size);
                }
            }
            if let Some(entry) = entries.get_mut(id) {
                entry.subtree_size = size;
            }
        }

        for ids in path_to_id.values_mut() {
            ids.sort();
        }

        Ok(Self {
            root_id: primary_root,
            config,
            entries,
            path_to_id,
            preorder,
            max_observed_depth,
        })
    }

    pub fn root_id(&self) -> UnitId {
        self.root_id
    }

    pub fn config(&self) -> &HierarchyConfig {
        &self.config
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn max_observed_depth(&self) -> usize {
        self.max_observed_depth
    }

    pub fn entry(&self, id: UnitId) -> Option<&UnitPathEntry> {
        self.entries.get(&id)
    }

    pub fn folded_path(&self, id: UnitId) -> Option<&str> {
        self.entries
            .get(&id)
            .map(|entry| entry.folded_path.as_str())
    }

    pub fn ids_by_folded_path(&self, path: &str) -> &[UnitId] {
        self.path_to_id.get(path).map_or(&[], Vec::as_slice)
    }

    pub fn preorder(&self) -> &[UnitId] {
        &self.preorder
    }

    pub fn ancestors(&self, id: UnitId) -> Result<&[UnitId], UnitHierarchyError> {
        self.entries
            .get(&id)
            .map(|entry| entry.ancestor_ids.as_slice())
            .ok_or(UnitHierarchyError::UnitNotFound { id: id.raw() })
    }

    pub fn children(&self, id: UnitId) -> Result<&[UnitId], UnitHierarchyError> {
        self.entries
            .get(&id)
            .map(|entry| entry.children_ids.as_slice())
            .ok_or(UnitHierarchyError::UnitNotFound { id: id.raw() })
    }

    pub fn subtree_size(&self, id: UnitId) -> Result<usize, UnitHierarchyError> {
        self.entries
            .get(&id)
            .map(|entry| entry.subtree_size)
            .ok_or(UnitHierarchyError::UnitNotFound { id: id.raw() })
    }

    pub fn descendants(&self, id: UnitId) -> Result<Vec<UnitId>, UnitHierarchyError> {
        let root_entry = self
            .entries
            .get(&id)
            .ok_or(UnitHierarchyError::UnitNotFound { id: id.raw() })?;
        let mut out = Vec::with_capacity(root_entry.subtree_size.saturating_sub(1));
        let mut stack: Vec<UnitId> = root_entry.children_ids.iter().rev().copied().collect();
        while let Some(curr) = stack.pop() {
            out.push(curr);
            if let Some(entry) = self.entries.get(&curr) {
                for child_id in entry.children_ids.iter().rev() {
                    stack.push(*child_id);
                }
            }
        }
        Ok(out)
    }

    pub fn is_ancestor_of(
        &self,
        ancestor: UnitId,
        target: UnitId,
    ) -> Result<bool, UnitHierarchyError> {
        if !self.entries.contains_key(&ancestor) {
            return Err(UnitHierarchyError::UnitNotFound { id: ancestor.raw() });
        }
        let target_entry = self
            .entries
            .get(&target)
            .ok_or(UnitHierarchyError::UnitNotFound { id: target.raw() })?;
        Ok(target_entry.ancestor_ids.contains(&ancestor))
    }

    pub fn lowest_common_ancestor(
        &self,
        first: UnitId,
        second: UnitId,
    ) -> Result<Option<UnitId>, UnitHierarchyError> {
        let first_entry = self
            .entries
            .get(&first)
            .ok_or(UnitHierarchyError::UnitNotFound { id: first.raw() })?;
        let second_entry = self
            .entries
            .get(&second)
            .ok_or(UnitHierarchyError::UnitNotFound { id: second.raw() })?;
        let mut lca: Option<UnitId> = None;
        for (a, b) in first_entry
            .ancestor_ids
            .iter()
            .zip(second_entry.ancestor_ids.iter())
        {
            if a == b {
                lca = Some(*a);
            } else {
                break;
            }
        }
        Ok(lca)
    }

    pub fn leaf_ids(&self) -> Vec<UnitId> {
        self.preorder
            .iter()
            .copied()
            .filter(|id| self.entries.get(id).is_some_and(|entry| entry.is_leaf))
            .collect()
    }

    pub fn fold_visible_rows(&self, collapsed_ids: &BTreeSet<UnitId>) -> Vec<VisibleUnitRow> {
        let mut rows: Vec<VisibleUnitRow> = Vec::new();
        let mut hidden_depth: Option<usize> = None;
        for id in &self.preorder {
            let entry = match self.entries.get(id) {
                Some(e) => e,
                None => continue,
            };
            if let Some(depth_threshold) = hidden_depth {
                if entry.depth > depth_threshold {
                    continue;
                }
                hidden_depth = None;
            }
            let has_children = !entry.children_ids.is_empty();
            let is_collapsed = has_children && collapsed_ids.contains(id);
            if is_collapsed {
                hidden_depth = Some(entry.depth);
            }
            rows.push(VisibleUnitRow {
                id: *id,
                depth: entry.depth,
                has_children,
                is_collapsed,
                folded_path: entry.folded_path.clone(),
            });
        }
        rows
    }
}

fn detect_cycles(by_id: &BTreeMap<UnitId, UnitNodeSpec>) -> Result<(), UnitHierarchyError> {
    let mut verified_acyclic: BTreeSet<UnitId> = BTreeSet::new();
    for start_id in by_id.keys().copied() {
        if verified_acyclic.contains(&start_id) {
            continue;
        }
        let mut trail: Vec<UnitId> = Vec::new();
        let mut trail_index: BTreeMap<UnitId, usize> = BTreeMap::new();
        let mut curr: Option<UnitId> = Some(start_id);
        while let Some(node_id) = curr {
            if verified_acyclic.contains(&node_id) {
                break;
            }
            if let Some(pos) = trail_index.get(&node_id).copied() {
                let mut cycle: Vec<i32> = trail[pos..].iter().map(|id| id.raw()).collect();
                cycle.push(node_id.raw());
                return Err(UnitHierarchyError::CycleDetected { cycle });
            }
            trail_index.insert(node_id, trail.len());
            trail.push(node_id);
            curr = by_id.get(&node_id).and_then(|node| node.parent_id);
        }
        for visited in trail {
            verified_acyclic.insert(visited);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
