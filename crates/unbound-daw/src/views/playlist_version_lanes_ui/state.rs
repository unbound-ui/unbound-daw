use crate::views::playlist_version_lanes_ui::copy::COPY_CLONED_SUFFIX;
use crate::views::studio_theme::ssot::DawThemeId;

pub const MAX_VERSION_LANES_PRIMITIVES: usize = 950;
pub const MAX_VISIBLE_VERSION_ROWS: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionLaneRow {
    pub version_id: u64,
    pub display_name: String,
    pub is_active: bool,
    pub is_pinned: bool,
    pub added_count: usize,
    pub removed_count: usize,
    pub modified_count: usize,
}

impl VersionLaneRow {
    #[must_use]
    pub const fn total_diff_count(&self) -> usize {
        self.added_count
            .saturating_add(self.removed_count)
            .saturating_add(self.modified_count)
    }

    #[must_use]
    pub const fn badge_count(&self) -> usize {
        let mut count = 0;
        if self.is_active {
            count += 1;
        }
        if self.is_pinned {
            count += 1;
        }
        count
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionLanesViewState {
    pub track_name: String,
    pub rows: Vec<VersionLaneRow>,
    pub scroll_offset: usize,
    pub selected_version_id: Option<u64>,
    pub active_theme_index: usize,
}

impl VersionLanesViewState {
    #[must_use]
    pub fn new(track_name: impl Into<String>) -> Self {
        Self {
            track_name: track_name.into(),
            rows: Vec::new(),
            scroll_offset: 0,
            selected_version_id: None,
            active_theme_index: DawThemeId::Dark.index(),
        }
    }

    #[must_use]
    pub const fn active_theme_id(&self) -> DawThemeId {
        match DawThemeId::from_index(self.active_theme_index) {
            Some(id) => id,
            None => DawThemeId::Dark,
        }
    }

    #[must_use]
    pub fn clamped_scroll_offset(&self) -> usize {
        if self.rows.len() <= MAX_VISIBLE_VERSION_ROWS {
            0
        } else {
            let max_offset = self.rows.len().saturating_sub(MAX_VISIBLE_VERSION_ROWS);
            self.scroll_offset.min(max_offset)
        }
    }

    #[must_use]
    pub fn visible_rows(&self) -> &[VersionLaneRow] {
        let start = self.clamped_scroll_offset();
        let end = start
            .saturating_add(MAX_VISIBLE_VERSION_ROWS)
            .min(self.rows.len());
        match self.rows.get(start..end) {
            Some(slice) => slice,
            None => &[],
        }
    }

    pub fn apply_action(&mut self, action: VersionLanesAction) -> bool {
        match action {
            VersionLanesAction::SelectRow(version_id) => {
                if self.rows.iter().any(|row| row.version_id == version_id) {
                    self.selected_version_id = Some(version_id);
                    true
                } else {
                    false
                }
            }
            VersionLanesAction::SwitchActive(version_id) => {
                if !self.rows.iter().any(|row| row.version_id == version_id) {
                    return false;
                }
                for row in &mut self.rows {
                    row.is_active = row.version_id == version_id;
                }
                self.selected_version_id = Some(version_id);
                true
            }
            VersionLanesAction::TogglePin(version_id) => {
                if let Some(row) = self
                    .rows
                    .iter_mut()
                    .find(|row| row.version_id == version_id)
                {
                    row.is_pinned = !row.is_pinned;
                    true
                } else {
                    false
                }
            }
            VersionLanesAction::CloneSelected => {
                let source = match self.selected_version_id {
                    Some(selected_id) => self
                        .rows
                        .iter()
                        .find(|row| row.version_id == selected_id)
                        .cloned(),
                    None => self.rows.iter().find(|row| row.is_active).cloned(),
                };
                let Some(src) = source else {
                    return false;
                };
                let next_id = self
                    .rows
                    .iter()
                    .map(|row| row.version_id)
                    .max()
                    .map_or(1, |id| id.saturating_add(1));
                let cloned = VersionLaneRow {
                    version_id: next_id,
                    display_name: format!("{} {}", src.display_name, COPY_CLONED_SUFFIX),
                    is_active: false,
                    is_pinned: false,
                    added_count: 0,
                    removed_count: 0,
                    modified_count: 0,
                };
                self.rows.push(cloned);
                self.selected_version_id = Some(next_id);
                true
            }
            VersionLanesAction::PromoteWindow(version_id) => {
                if self.rows.iter().any(|row| row.version_id == version_id) {
                    self.selected_version_id = Some(version_id);
                    true
                } else {
                    false
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionLanesAction {
    SelectRow(u64),
    SwitchActive(u64),
    CloneSelected,
    PromoteWindow(u64),
    TogglePin(u64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionLanesRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl VersionLanesRect {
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
    pub fn contains(&self, px: f32, py: f32) -> bool {
        if !px.is_finite() || !py.is_finite() || self.width <= 0.0 || self.height <= 0.0 {
            return false;
        }
        px >= self.x && px <= self.x + self.width && py >= self.y && py <= self.y + self.height
    }

    #[must_use]
    pub fn is_finite_non_negative(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width >= 0.0
            && self.height >= 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VersionLanesRenderStats {
    pub primitive_count: usize,
    pub visible_row_count: usize,
    pub badge_count: usize,
}
