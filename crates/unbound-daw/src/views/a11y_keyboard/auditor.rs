use std::collections::BTreeSet;

use crate::views::a11y_keyboard::copy::UI_COPY_CATALOG;
use crate::views::a11y_keyboard::focus_ring::{
    A11yContrastMode, FocusRingNavigator, FocusRingPalette, FocusZone,
};
use crate::views::a11y_keyboard::semantic_catalog::{
    A11yNodeSpec, CORE_A11Y_CATALOG, MIN_REQUIRED_SEMANTIC_ENTRIES,
};
use crate::views::studio_theme::contrast::contrast_ratio;

pub const MIN_AA_FOCUS_RING_CONTRAST: f64 = 3.0;
pub const MIN_HIGH_CONTRAST_FOCUS_RING_RATIO: f64 = 7.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A11yAuditIssueKind {
    MissingAccessibleName,
    DuplicateNodeKey,
    UnreachableFocusNode,
    EmptyFocusZone,
    InvalidRoleForTextInput,
    ForbiddenInternalJargon,
    InsufficientCatalogSize,
    LowFocusRingContrast,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A11yAuditIssue {
    pub kind: A11yAuditIssueKind,
    pub target: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct A11yAuditReport {
    pub catalog_entries: usize,
    pub covered_zones: usize,
    pub reachable_nodes: usize,
    pub issues: Vec<A11yAuditIssue>,
}

impl A11yAuditReport {
    pub fn passed(&self) -> bool {
        self.issues.is_empty()
    }
}

const FORBIDDEN_INTERNAL_TERMS: &[&str] = &[
    concat!("A", "DR"),
    concat!("Iss", "ue"),
    concat!("P", "R"),
    concat!("unbound", "-", "ui"),
    concat!("unbound", "-", "webview"),
    concat!("Vul", "kan"),
    concat!("F", "FI"),
    concat!("M", "CP"),
    concat!("Consoli", "dator"),
    concat!("Patch", "Graph"),
    concat!("Bpm", "Milli"),
    concat!("Sample", "Frame"),
    concat!("P", "PQ"),
    concat!("Engine", "Snapshot"),
    concat!("View", "Builder"),
    concat!("Offscreen", "TestHarness"),
    concat!("Lava", "pipe"),
    concat!("Win", "VDD"),
];

fn contains_han(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn find_forbidden_term(text: &str) -> Option<&'static str> {
    FORBIDDEN_INTERNAL_TERMS
        .iter()
        .copied()
        .find(|term| text.contains(term))
}

pub fn audit_semantic_catalog(specs: &[A11yNodeSpec]) -> Vec<A11yAuditIssue> {
    let mut issues = Vec::new();
    if specs.len() < MIN_REQUIRED_SEMANTIC_ENTRIES {
        issues.push(A11yAuditIssue {
            kind: A11yAuditIssueKind::InsufficientCatalogSize,
            target: "semantic_catalog".to_string(),
            detail: format!(
                "语义条目不足：当前 {} 条，至少需要 {} 条",
                specs.len(),
                MIN_REQUIRED_SEMANTIC_ENTRIES
            ),
        });
    }

    let mut seen_keys = BTreeSet::new();
    let mut seen_zones = BTreeSet::new();

    for spec in specs {
        seen_zones.insert(spec.zone);
        if !seen_keys.insert(spec.key) {
            issues.push(A11yAuditIssue {
                kind: A11yAuditIssueKind::DuplicateNodeKey,
                target: spec.key.to_string(),
                detail: "存在重复语义节点标识".to_string(),
            });
        }
        if spec.accessible_name.trim().is_empty() || !contains_han(spec.accessible_name) {
            issues.push(A11yAuditIssue {
                kind: A11yAuditIssueKind::MissingAccessibleName,
                target: spec.key.to_string(),
                detail: "缺少自然中文无障碍名称".to_string(),
            });
        }
        if spec.is_text_input != spec.role.is_text_entry() {
            issues.push(A11yAuditIssue {
                kind: A11yAuditIssueKind::InvalidRoleForTextInput,
                target: spec.key.to_string(),
                detail: "文本输入标记与控件角色不一致".to_string(),
            });
        }
        if let Some(term) =
            find_forbidden_term(spec.accessible_name).or_else(|| find_forbidden_term(spec.hint))
        {
            issues.push(A11yAuditIssue {
                kind: A11yAuditIssueKind::ForbiddenInternalJargon,
                target: spec.key.to_string(),
                detail: format!("文案包含禁用术语：{term}"),
            });
        }
    }

    for zone in FocusZone::ALL {
        if !seen_zones.contains(&zone) {
            issues.push(A11yAuditIssue {
                kind: A11yAuditIssueKind::EmptyFocusZone,
                target: zone.label().to_string(),
                detail: "工作区缺少可聚焦语义控件".to_string(),
            });
        }
    }

    for &copy_entry in UI_COPY_CATALOG {
        if copy_entry.trim().is_empty() || !contains_han(copy_entry) {
            issues.push(A11yAuditIssue {
                kind: A11yAuditIssueKind::MissingAccessibleName,
                target: copy_entry.to_string(),
                detail: "界面文案缺少自然中文内容".to_string(),
            });
        }
        if let Some(term) = find_forbidden_term(copy_entry) {
            issues.push(A11yAuditIssue {
                kind: A11yAuditIssueKind::ForbiddenInternalJargon,
                target: copy_entry.to_string(),
                detail: format!("界面文案包含禁用术语：{term}"),
            });
        }
    }

    issues
}

pub fn audit_focus_ring_contrast() -> Vec<A11yAuditIssue> {
    let mut issues = Vec::new();
    let checks = [
        (A11yContrastMode::Dark, MIN_AA_FOCUS_RING_CONTRAST),
        (A11yContrastMode::Light, MIN_AA_FOCUS_RING_CONTRAST),
        (
            A11yContrastMode::HighContrast,
            MIN_HIGH_CONTRAST_FOCUS_RING_RATIO,
        ),
    ];

    for (mode, min_ratio) in checks {
        let palette = FocusRingPalette::for_mode(mode);
        let outer_vs_surface = contrast_ratio(palette.outer_ring, palette.surface_bg);
        let outer_vs_inner = contrast_ratio(palette.outer_ring, palette.inner_ring);
        if outer_vs_surface < min_ratio || outer_vs_inner < min_ratio {
            issues.push(A11yAuditIssue {
                kind: A11yAuditIssueKind::LowFocusRingContrast,
                target: mode.label().to_string(),
                detail: format!(
                    "焦点环对比度不足：外环对底色 {outer_vs_surface:.2}，内外环 {outer_vs_inner:.2}，要求 >= {min_ratio:.1}"
                ),
            });
        }
    }
    issues
}

pub fn audit_focus_navigator(navigator: &FocusRingNavigator) -> Vec<A11yAuditIssue> {
    let mut issues = Vec::new();
    let reachable: BTreeSet<String> = navigator.reachable_node_ids().into_iter().collect();

    for zone in FocusZone::ALL {
        let has_enabled = navigator
            .nodes()
            .iter()
            .any(|node| node.zone == zone && node.enabled);
        if !has_enabled {
            issues.push(A11yAuditIssue {
                kind: A11yAuditIssueKind::EmptyFocusZone,
                target: zone.label().to_string(),
                detail: "导航器中该工作区无启用节点".to_string(),
            });
        }
    }

    for node in navigator.nodes() {
        if node.enabled && !reachable.contains(&node.id) {
            issues.push(A11yAuditIssue {
                kind: A11yAuditIssueKind::UnreachableFocusNode,
                target: node.id.clone(),
                detail: "启用节点无法通过键盘顺序访问".to_string(),
            });
        }
    }

    issues
}

pub fn audit_full_a11y_suite(navigator: &FocusRingNavigator) -> A11yAuditReport {
    let mut issues = audit_semantic_catalog(CORE_A11Y_CATALOG);
    issues.extend(audit_focus_ring_contrast());
    issues.extend(audit_focus_navigator(navigator));

    let covered_zones = FocusZone::ALL
        .iter()
        .filter(|&&zone| {
            CORE_A11Y_CATALOG
                .iter()
                .any(|spec| spec.zone == zone && spec.focusable)
        })
        .count();

    A11yAuditReport {
        catalog_entries: CORE_A11Y_CATALOG.len(),
        covered_zones,
        reachable_nodes: navigator.reachable_node_ids().len(),
        issues,
    }
}
