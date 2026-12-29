use std::collections::{BTreeMap, BTreeSet};

use crate::views::content_browser::types::{
    BrowserItem, BrowserRootKind, TreeNavDirection, TreeNodeKey,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserTreeNode {
    pub key: TreeNodeKey,
    pub label: String,
    pub depth: usize,
    pub item_count: usize,
    pub children: Vec<BrowserTreeNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleTreeRow {
    pub key: TreeNodeKey,
    pub parent: Option<TreeNodeKey>,
    pub label: String,
    pub depth: usize,
    pub item_count: usize,
    pub has_children: bool,
    pub expanded: bool,
}

pub fn build_category_tree(
    items: &[BrowserItem],
    favorites: &BTreeSet<String>,
) -> Vec<BrowserTreeNode> {
    BrowserRootKind::ALL
        .iter()
        .copied()
        .map(|root| build_root_node(root, items, favorites))
        .collect()
}

fn build_root_node(
    root: BrowserRootKind,
    items: &[BrowserItem],
    favorites: &BTreeSet<String>,
) -> BrowserTreeNode {
    let matching: Vec<&BrowserItem> = items
        .iter()
        .filter(|item| match root {
            BrowserRootKind::All => true,
            BrowserRootKind::Favorites => favorites.contains(&item.id),
            _ => root.matches_kind(item.kind),
        })
        .collect();

    let children = if matches!(root, BrowserRootKind::All | BrowserRootKind::Favorites) {
        Vec::new()
    } else {
        build_category_children(root, &matching, "", 1)
    };

    BrowserTreeNode {
        key: TreeNodeKey::Root(root),
        label: root.label().to_string(),
        depth: 0,
        item_count: matching.len(),
        children,
    }
}

fn build_category_children(
    root: BrowserRootKind,
    items: &[&BrowserItem],
    prefix: &str,
    depth: usize,
) -> Vec<BrowserTreeNode> {
    let mut grouped: BTreeMap<String, Vec<&BrowserItem>> = BTreeMap::new();
    for item in items {
        let rest = if prefix.is_empty() {
            item.category_path.as_str()
        } else {
            match item.category_path.strip_prefix(prefix) {
                Some(rem) => match rem.strip_prefix('/') {
                    Some(after) => after,
                    None => continue,
                },
                None => continue,
            }
        };
        let mut parts = rest.split('/');
        if let Some(seg) = parts.next() {
            let clean = seg.trim();
            if !clean.is_empty() {
                grouped
                    .entry(clean.to_string())
                    .or_default()
                    .push(item);
            }
        }
    }

    grouped
        .into_iter()
        .map(|(segment, sub_items)| {
            let full_path = if prefix.is_empty() {
                segment.clone()
            } else {
                format!("{prefix}/{segment}")
            };
            let children = build_category_children(root, &sub_items, &full_path, depth + 1);
            BrowserTreeNode {
                key: TreeNodeKey::Category {
                    root,
                    path: full_path,
                },
                label: localize_category_segment(&segment),
                depth,
                item_count: sub_items.len(),
                children,
            }
        })
        .collect()
}

pub fn localize_category_segment(segment: &str) -> String {
    match segment {
        "synth" => "合成器".to_string(),
        "lead" => "主奏音色".to_string(),
        "bass" => "贝斯低音".to_string(),
        "pad" => "铺底音垫".to_string(),
        "keys" => "键盘音色".to_string(),
        "drums" => "鼓组".to_string(),
        "acoustic" => "原声".to_string(),
        "electronic" => "电子".to_string(),
        "percussion" => "打击乐".to_string(),
        "fx" | "effects" => "效果链".to_string(),
        "reverb" => "混响空间".to_string(),
        "delay" => "延迟回声".to_string(),
        "vocal" => "人声处理".to_string(),
        "mastering" => "母带处理".to_string(),
        "streaming" => "流媒体母带".to_string(),
        "warm" => "模拟温暖".to_string(),
        "demo" => "示范工程".to_string(),
        "pop" => "流行".to_string(),
        "synthwave" => "合成波".to_string(),
        "lofi" => "低保真".to_string(),
        "ambient" => "氛围".to_string(),
        other => other.to_string(),
    }
}

pub fn flatten_visible_tree(
    roots: &[BrowserTreeNode],
    expanded: &BTreeSet<TreeNodeKey>,
) -> Vec<VisibleTreeRow> {
    let mut rows = Vec::new();
    for root in roots {
        flatten_node(root, None, expanded, &mut rows);
    }
    rows
}

fn flatten_node(
    node: &BrowserTreeNode,
    parent: Option<TreeNodeKey>,
    expanded: &BTreeSet<TreeNodeKey>,
    out: &mut Vec<VisibleTreeRow>,
) {
    let has_children = !node.children.is_empty();
    let is_expanded = has_children && expanded.contains(&node.key);
    out.push(VisibleTreeRow {
        key: node.key.clone(),
        parent,
        label: node.label.clone(),
        depth: node.depth,
        item_count: node.item_count,
        has_children,
        expanded: is_expanded,
    });
    if is_expanded {
        for child in &node.children {
            flatten_node(child, Some(node.key.clone()), expanded, out);
        }
    }
}

pub fn navigate_tree(
    rows: &[VisibleTreeRow],
    selected: &TreeNodeKey,
    expanded: &mut BTreeSet<TreeNodeKey>,
    direction: TreeNavDirection,
) -> Option<TreeNodeKey> {
    if rows.is_empty() {
        return None;
    }
    let idx = rows
        .iter()
        .position(|r| &r.key == selected)
        .unwrap_or(0);
    let current = &rows[idx];
    match direction {
        TreeNavDirection::Up => {
            let next_idx = idx.saturating_sub(1);
            Some(rows[next_idx].key.clone())
        }
        TreeNavDirection::Down => {
            let next_idx = (idx + 1).min(rows.len() - 1);
            Some(rows[next_idx].key.clone())
        }
        TreeNavDirection::Right => {
            if current.has_children {
                if !current.expanded {
                    expanded.insert(current.key.clone());
                    Some(current.key.clone())
                } else if idx + 1 < rows.len() {
                    Some(rows[idx + 1].key.clone())
                } else {
                    Some(current.key.clone())
                }
            } else {
                Some(current.key.clone())
            }
        }
        TreeNavDirection::Left => {
            if current.has_children && current.expanded {
                expanded.remove(&current.key);
                Some(current.key.clone())
            } else if let Some(parent_key) = &current.parent {
                Some(parent_key.clone())
            } else {
                Some(current.key.clone())
            }
        }
    }
}
