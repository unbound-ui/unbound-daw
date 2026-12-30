use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::WindowLayoutError;

pub const MIN_SPLIT_RATIO_MILLI: u16 = 150;
pub const MAX_SPLIT_RATIO_MILLI: u16 = 850;
pub const DEFAULT_SPLIT_RATIO_MILLI: u16 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PaneId(u32);

impl PaneId {
    #[must_use]
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl DockRect {
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    #[must_use]
    pub fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DockNode {
    Split {
        axis: SplitAxis,
        ratio_milli: u16,
        first: Box<DockNode>,
        second: Box<DockNode>,
    },
    TabGroup {
        pane_id: PaneId,
        studio_ids: Vec<String>,
        active_index: usize,
        collapsed: bool,
    },
}

impl DockNode {
    #[must_use]
    pub fn split(axis: SplitAxis, ratio_milli: u16, first: DockNode, second: DockNode) -> Self {
        Self::Split {
            axis,
            ratio_milli: ratio_milli.clamp(MIN_SPLIT_RATIO_MILLI, MAX_SPLIT_RATIO_MILLI),
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    #[must_use]
    pub fn tab_group(pane_id: PaneId, studio_ids: Vec<String>, active_index: usize) -> Self {
        let clamped_idx = if studio_ids.is_empty() {
            0
        } else {
            active_index.min(studio_ids.len() - 1)
        };
        Self::TabGroup {
            pane_id,
            studio_ids,
            active_index: clamped_idx,
            collapsed: false,
        }
    }

    pub fn validate(&self, seen_panes: &mut BTreeSet<PaneId>) -> Result<(), WindowLayoutError> {
        match self {
            Self::Split {
                ratio_milli,
                first,
                second,
                ..
            } => {
                if *ratio_milli < MIN_SPLIT_RATIO_MILLI || *ratio_milli > MAX_SPLIT_RATIO_MILLI {
                    return Err(WindowLayoutError::InvalidDockTree {
                        reason: format!(
                            "split ratio_milli {ratio_milli} out of range [{MIN_SPLIT_RATIO_MILLI}, {MAX_SPLIT_RATIO_MILLI}]"
                        ),
                    });
                }
                first.validate(seen_panes)?;
                second.validate(seen_panes)?;
                Ok(())
            }
            Self::TabGroup {
                pane_id,
                studio_ids,
                active_index,
                ..
            } => {
                if pane_id.get() == 0 {
                    return Err(WindowLayoutError::InvalidDockTree {
                        reason: "pane_id must be non-zero".to_owned(),
                    });
                }
                if !seen_panes.insert(*pane_id) {
                    return Err(WindowLayoutError::InvalidDockTree {
                        reason: format!("duplicate pane_id {}", pane_id.get()),
                    });
                }
                for sid in studio_ids {
                    if sid.trim().is_empty() {
                        return Err(WindowLayoutError::InvalidDockTree {
                            reason: "tab group contains empty studio_id".to_owned(),
                        });
                    }
                }
                if !studio_ids.is_empty() && *active_index >= studio_ids.len() {
                    return Err(WindowLayoutError::InvalidDockTree {
                        reason: format!(
                            "active_index {active_index} out of bounds for {} studios",
                            studio_ids.len()
                        ),
                    });
                }
                Ok(())
            }
        }
    }

    #[must_use]
    pub fn pane_count(&self) -> usize {
        match self {
            Self::Split { first, second, .. } => first.pane_count() + second.pane_count(),
            Self::TabGroup { .. } => 1,
        }
    }

    #[must_use]
    pub fn max_pane_id(&self) -> u32 {
        match self {
            Self::Split { first, second, .. } => first.max_pane_id().max(second.max_pane_id()),
            Self::TabGroup { pane_id, .. } => pane_id.get(),
        }
    }

    pub fn insert_studio_into_first_tab_group(&mut self, studio_id: &str) {
        match self {
            Self::Split { first, .. } => first.insert_studio_into_first_tab_group(studio_id),
            Self::TabGroup {
                studio_ids,
                active_index,
                ..
            } => {
                if let Some(pos) = studio_ids.iter().position(|s| s == studio_id) {
                    *active_index = pos;
                } else {
                    studio_ids.push(studio_id.to_owned());
                    *active_index = studio_ids.len() - 1;
                }
            }
        }
    }
}

#[must_use]
pub fn resolve_dock_rects(
    root: &DockNode,
    bounds: DockRect,
    gap_px: f32,
) -> BTreeMap<PaneId, DockRect> {
    let mut out = BTreeMap::new();
    let safe_bounds = DockRect::new(
        if bounds.x.is_finite() { bounds.x } else { 0.0 },
        if bounds.y.is_finite() { bounds.y } else { 0.0 },
        if bounds.width.is_finite() {
            bounds.width.max(0.0)
        } else {
            0.0
        },
        if bounds.height.is_finite() {
            bounds.height.max(0.0)
        } else {
            0.0
        },
    );
    let safe_gap = if gap_px.is_finite() {
        gap_px.max(0.0)
    } else {
        0.0
    };
    resolve_recursive(root, safe_bounds, safe_gap, &mut out);
    out
}

fn resolve_recursive(
    node: &DockNode,
    bounds: DockRect,
    gap_px: f32,
    out: &mut BTreeMap<PaneId, DockRect>,
) {
    match node {
        DockNode::TabGroup { pane_id, .. } => {
            out.insert(*pane_id, bounds);
        }
        DockNode::Split {
            axis,
            ratio_milli,
            first,
            second,
        } => {
            let ratio =
                f32::from((*ratio_milli).clamp(MIN_SPLIT_RATIO_MILLI, MAX_SPLIT_RATIO_MILLI))
                    / 1000.0;
            match axis {
                SplitAxis::Horizontal => {
                    let eff_gap = gap_px.min(bounds.width);
                    let avail = (bounds.width - eff_gap).max(0.0);
                    let first_w = (avail * ratio).floor().clamp(0.0, avail);
                    let second_w = (avail - first_w).max(0.0);
                    let r1 = DockRect::new(bounds.x, bounds.y, first_w, bounds.height);
                    let r2 = DockRect::new(
                        bounds.x + first_w + eff_gap,
                        bounds.y,
                        second_w,
                        bounds.height,
                    );
                    resolve_recursive(first, r1, gap_px, out);
                    resolve_recursive(second, r2, gap_px, out);
                }
                SplitAxis::Vertical => {
                    let eff_gap = gap_px.min(bounds.height);
                    let avail = (bounds.height - eff_gap).max(0.0);
                    let first_h = (avail * ratio).floor().clamp(0.0, avail);
                    let second_h = (avail - first_h).max(0.0);
                    let r1 = DockRect::new(bounds.x, bounds.y, bounds.width, first_h);
                    let r2 = DockRect::new(
                        bounds.x,
                        bounds.y + first_h + eff_gap,
                        bounds.width,
                        second_h,
                    );
                    resolve_recursive(first, r1, gap_px, out);
                    resolve_recursive(second, r2, gap_px, out);
                }
            }
        }
    }
}
