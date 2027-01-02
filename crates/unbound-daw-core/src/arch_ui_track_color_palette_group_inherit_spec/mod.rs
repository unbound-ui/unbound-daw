use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackKind {
    Audio,
    Midi,
    Instrument,
    Bus,
    Folder,
    Master,
    Return,
    Vca,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ColorTargetKind {
    Folder,
    Track,
    Clip,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteError {
    EmptyId(String),
    MissingFolder(String),
    MissingTrack(String),
    MissingClip(String),
    CycleDetected(String),
    DuplicateId(String),
    InvalidHexColor(String),
    InvalidContrastThreshold(String),
    SnapshotNotFound(String),
    DuplicateSnapshotId(String),
}

impl fmt::Display for PaletteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyId(kind) => write!(f, "标识符不能为空：{kind}"),
            Self::MissingFolder(id) => write!(f, "未找到文件夹：{id}"),
            Self::MissingTrack(id) => write!(f, "未找到轨道：{id}"),
            Self::MissingClip(id) => write!(f, "未找到片段：{id}"),
            Self::CycleDetected(id) => write!(f, "检测到文件夹继承环：{id}"),
            Self::DuplicateId(id) => write!(f, "重复的标识符：{id}"),
            Self::InvalidHexColor(raw) => write!(f, "无效的十六进制颜色：{raw}"),
            Self::InvalidContrastThreshold(raw) => write!(f, "无效的对比度阈值：{raw}"),
            Self::SnapshotNotFound(id) => write!(f, "未找到撤销快照：{id}"),
            Self::DuplicateSnapshotId(id) => write!(f, "重复的撤销快照标识：{id}"),
        }
    }
}

impl Error for PaletteError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: &str) -> Result<Self, PaletteError> {
        let trimmed = hex.trim();
        let digits = match trimmed.strip_prefix('#') {
            Some(rest) => rest,
            None => trimmed,
        };
        if digits.len() != 6 || !digits.is_ascii() {
            return Err(PaletteError::InvalidHexColor(trimmed.to_string()));
        }
        let r = u8::from_str_radix(&digits[0..2], 16)
            .map_err(|_| PaletteError::InvalidHexColor(trimmed.to_string()))?;
        let g = u8::from_str_radix(&digits[2..4], 16)
            .map_err(|_| PaletteError::InvalidHexColor(trimmed.to_string()))?;
        let b = u8::from_str_radix(&digits[4..6], 16)
            .map_err(|_| PaletteError::InvalidHexColor(trimmed.to_string()))?;
        Ok(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn relative_luminance(self) -> f64 {
        let r = linearize_channel(self.r);
        let g = linearize_channel(self.g);
        let b = linearize_channel(self.b);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (bright, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (bright + 0.05) / (dark + 0.05)
    }
}

fn linearize_channel(value: u8) -> f64 {
    let srgb = f64::from(value) / 255.0;
    if srgb <= 0.04045 {
        srgb / 12.92
    } else {
        ((srgb + 0.055) / 1.055).powf(2.4)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSource {
    Inherit,
    Custom(RgbColor),
    AutoByKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorOrigin {
    ClipOverride,
    TrackOverride,
    FolderOverride(String),
    FolderInherited(String),
    AutoByTrackKind(TrackKind),
    ThemeDefault(ThemeMode),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderNode {
    pub id: String,
    pub parent_folder_id: Option<String>,
    pub color_source: ColorSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNode {
    pub id: String,
    pub kind: TrackKind,
    pub folder_id: Option<String>,
    pub color_source: ColorSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipNode {
    pub id: String,
    pub track_id: String,
    pub color_source: ColorSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedColor {
    pub background: RgbColor,
    pub foreground: RgbColor,
    pub contrast_ratio: f64,
    pub wcag_aa_passed: bool,
    pub used_fallback: bool,
    pub origin: ColorOrigin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaletteTheme {
    pub mode: ThemeMode,
    pub default_color: RgbColor,
    kind_colors: BTreeMap<TrackKind, RgbColor>,
    pub light_text: RgbColor,
    pub dark_text: RgbColor,
    pub min_contrast: f64,
}

impl PaletteTheme {
    pub fn preset_light() -> Self {
        let mut kind_colors = BTreeMap::new();
        kind_colors.insert(TrackKind::Audio, RgbColor::new(59, 130, 246));
        kind_colors.insert(TrackKind::Midi, RgbColor::new(16, 185, 129));
        kind_colors.insert(TrackKind::Instrument, RgbColor::new(139, 92, 246));
        kind_colors.insert(TrackKind::Bus, RgbColor::new(245, 158, 11));
        kind_colors.insert(TrackKind::Folder, RgbColor::new(100, 116, 139));
        kind_colors.insert(TrackKind::Master, RgbColor::new(220, 38, 38));
        kind_colors.insert(TrackKind::Return, RgbColor::new(20, 184, 166));
        kind_colors.insert(TrackKind::Vca, RgbColor::new(236, 72, 153));
        Self {
            mode: ThemeMode::Light,
            default_color: RgbColor::new(226, 232, 240),
            kind_colors,
            light_text: RgbColor::new(255, 255, 255),
            dark_text: RgbColor::new(15, 23, 42),
            min_contrast: 4.5,
        }
    }

    pub fn preset_dark() -> Self {
        let mut kind_colors = BTreeMap::new();
        kind_colors.insert(TrackKind::Audio, RgbColor::new(37, 99, 235));
        kind_colors.insert(TrackKind::Midi, RgbColor::new(5, 150, 105));
        kind_colors.insert(TrackKind::Instrument, RgbColor::new(109, 40, 217));
        kind_colors.insert(TrackKind::Bus, RgbColor::new(217, 119, 6));
        kind_colors.insert(TrackKind::Folder, RgbColor::new(71, 85, 105));
        kind_colors.insert(TrackKind::Master, RgbColor::new(185, 28, 28));
        kind_colors.insert(TrackKind::Return, RgbColor::new(13, 148, 136));
        kind_colors.insert(TrackKind::Vca, RgbColor::new(190, 24, 93));
        Self {
            mode: ThemeMode::Dark,
            default_color: RgbColor::new(30, 41, 59),
            kind_colors,
            light_text: RgbColor::new(248, 250, 252),
            dark_text: RgbColor::new(15, 23, 42),
            min_contrast: 4.5,
        }
    }

    pub fn with_min_contrast(mut self, threshold: f64) -> Result<Self, PaletteError> {
        if !threshold.is_finite() || !(1.0..=21.0).contains(&threshold) {
            return Err(PaletteError::InvalidContrastThreshold(format!(
                "{threshold}"
            )));
        }
        self.min_contrast = threshold;
        Ok(self)
    }

    pub fn set_kind_color(&mut self, kind: TrackKind, color: RgbColor) {
        self.kind_colors.insert(kind, color);
    }

    pub fn color_for_kind(&self, kind: TrackKind) -> RgbColor {
        match self.kind_colors.get(&kind) {
            Some(color) => *color,
            None => self.default_color,
        }
    }

    pub fn resolve_foreground(&self, background: RgbColor) -> (RgbColor, f64, bool, bool) {
        let (preferred, fallback) = match self.mode {
            ThemeMode::Light => (self.dark_text, self.light_text),
            ThemeMode::Dark => (self.light_text, self.dark_text),
        };
        let preferred_ratio = background.contrast_ratio(preferred);
        if preferred_ratio >= self.min_contrast {
            return (preferred, preferred_ratio, true, false);
        }
        let fallback_ratio = background.contrast_ratio(fallback);
        if fallback_ratio > preferred_ratio {
            (
                fallback,
                fallback_ratio,
                fallback_ratio >= self.min_contrast,
                true,
            )
        } else {
            (preferred, preferred_ratio, false, false)
        }
    }

    fn build_resolved(&self, background: RgbColor, origin: ColorOrigin) -> ResolvedColor {
        let (foreground, contrast_ratio, wcag_aa_passed, used_fallback) =
            self.resolve_foreground(background);
        ResolvedColor {
            background,
            foreground,
            contrast_ratio,
            wcag_aa_passed,
            used_fallback,
            origin,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorChangeEntry {
    pub target_kind: ColorTargetKind,
    pub target_id: String,
    pub previous: ColorSource,
    pub next: ColorSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchRecolorSnapshot {
    pub snapshot_id: String,
    pub label: String,
    pub entries: Vec<ColorChangeEntry>,
}

#[derive(Debug, Clone)]
pub struct TrackColorHierarchy {
    theme: PaletteTheme,
    folders: BTreeMap<String, FolderNode>,
    tracks: BTreeMap<String, TrackNode>,
    clips: BTreeMap<String, ClipNode>,
    snapshots: BTreeMap<String, BatchRecolorSnapshot>,
    snapshot_order: Vec<String>,
}

impl TrackColorHierarchy {
    pub fn new(theme: PaletteTheme) -> Self {
        Self {
            theme,
            folders: BTreeMap::new(),
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            snapshot_order: Vec::new(),
        }
    }

    pub fn theme(&self) -> &PaletteTheme {
        &self.theme
    }

    pub fn set_theme(&mut self, theme: PaletteTheme) {
        self.theme = theme;
    }

    pub fn add_folder(&mut self, folder: FolderNode) -> Result<(), PaletteError> {
        validate_non_empty(&folder.id, "文件夹")?;
        if self.folders.contains_key(&folder.id) {
            return Err(PaletteError::DuplicateId(folder.id));
        }
        if let Some(parent_id) = folder.parent_folder_id.as_deref() {
            validate_non_empty(parent_id, "父文件夹")?;
            if parent_id == folder.id {
                return Err(PaletteError::CycleDetected(folder.id));
            }
            if !self.folders.contains_key(parent_id) {
                return Err(PaletteError::MissingFolder(parent_id.to_string()));
            }
        }
        self.folders.insert(folder.id.clone(), folder);
        Ok(())
    }

    pub fn add_track(&mut self, track: TrackNode) -> Result<(), PaletteError> {
        validate_non_empty(&track.id, "轨道")?;
        if self.tracks.contains_key(&track.id) {
            return Err(PaletteError::DuplicateId(track.id));
        }
        if let Some(folder_id) = track.folder_id.as_deref() {
            validate_non_empty(folder_id, "所属文件夹")?;
            if !self.folders.contains_key(folder_id) {
                return Err(PaletteError::MissingFolder(folder_id.to_string()));
            }
        }
        self.tracks.insert(track.id.clone(), track);
        Ok(())
    }

    pub fn add_clip(&mut self, clip: ClipNode) -> Result<(), PaletteError> {
        validate_non_empty(&clip.id, "片段")?;
        if self.clips.contains_key(&clip.id) {
            return Err(PaletteError::DuplicateId(clip.id));
        }
        validate_non_empty(&clip.track_id, "所属轨道")?;
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(PaletteError::MissingTrack(clip.track_id));
        }
        self.clips.insert(clip.id.clone(), clip);
        Ok(())
    }

    pub fn resolve_folder(&self, folder_id: &str) -> Result<ResolvedColor, PaletteError> {
        let (color, origin) = self.resolve_folder_raw(folder_id, true)?;
        Ok(self.theme.build_resolved(color, origin))
    }

    pub fn resolve_track(&self, track_id: &str) -> Result<ResolvedColor, PaletteError> {
        let (color, origin) = self.resolve_track_raw(track_id)?;
        Ok(self.theme.build_resolved(color, origin))
    }

    pub fn resolve_clip(&self, clip_id: &str) -> Result<ResolvedColor, PaletteError> {
        let clip = self
            .clips
            .get(clip_id)
            .ok_or_else(|| PaletteError::MissingClip(clip_id.to_string()))?;
        match clip.color_source {
            ColorSource::Custom(color) => {
                Ok(self.theme.build_resolved(color, ColorOrigin::ClipOverride))
            }
            ColorSource::AutoByKind => {
                let track = self
                    .tracks
                    .get(&clip.track_id)
                    .ok_or_else(|| PaletteError::MissingTrack(clip.track_id.clone()))?;
                let color = self.theme.color_for_kind(track.kind);
                Ok(self
                    .theme
                    .build_resolved(color, ColorOrigin::AutoByTrackKind(track.kind)))
            }
            ColorSource::Inherit => {
                let (color, origin) = self.resolve_track_raw(&clip.track_id)?;
                Ok(self.theme.build_resolved(color, origin))
            }
        }
    }

    pub fn batch_recolor_tracks(
        &mut self,
        snapshot_id: &str,
        label: &str,
        track_ids: &BTreeSet<String>,
        new_source: ColorSource,
    ) -> Result<usize, PaletteError> {
        validate_non_empty(snapshot_id, "快照")?;
        if self.snapshots.contains_key(snapshot_id) {
            return Err(PaletteError::DuplicateSnapshotId(snapshot_id.to_string()));
        }
        for track_id in track_ids {
            if !self.tracks.contains_key(track_id) {
                return Err(PaletteError::MissingTrack(track_id.clone()));
            }
        }
        let mut entries = Vec::new();
        for track_id in track_ids {
            if let Some(track) = self.tracks.get_mut(track_id) {
                let previous = track.color_source;
                if previous != new_source {
                    track.color_source = new_source;
                    entries.push(ColorChangeEntry {
                        target_kind: ColorTargetKind::Track,
                        target_id: track_id.clone(),
                        previous,
                        next: new_source,
                    });
                }
            }
        }
        let changed = entries.len();
        self.record_snapshot(snapshot_id, label, entries);
        Ok(changed)
    }

    pub fn batch_recolor_folder_subtree(
        &mut self,
        snapshot_id: &str,
        label: &str,
        root_folder_id: &str,
        new_source: ColorSource,
        include_clips: bool,
    ) -> Result<usize, PaletteError> {
        validate_non_empty(snapshot_id, "快照")?;
        if self.snapshots.contains_key(snapshot_id) {
            return Err(PaletteError::DuplicateSnapshotId(snapshot_id.to_string()));
        }
        let subtree_folders = self.collect_subtree_folders(root_folder_id)?;
        let mut entries = Vec::new();

        for folder_id in &subtree_folders {
            if let Some(folder) = self.folders.get_mut(folder_id) {
                let previous = folder.color_source;
                if previous != new_source {
                    folder.color_source = new_source;
                    entries.push(ColorChangeEntry {
                        target_kind: ColorTargetKind::Folder,
                        target_id: folder_id.clone(),
                        previous,
                        next: new_source,
                    });
                }
            }
        }

        let mut affected_tracks = BTreeSet::new();
        for (track_id, track) in &mut self.tracks {
            if let Some(fid) = track.folder_id.as_deref()
                && subtree_folders.contains(fid)
            {
                affected_tracks.insert(track_id.clone());
                let previous = track.color_source;
                if previous != new_source {
                    track.color_source = new_source;
                    entries.push(ColorChangeEntry {
                        target_kind: ColorTargetKind::Track,
                        target_id: track_id.clone(),
                        previous,
                        next: new_source,
                    });
                }
            }
        }

        if include_clips {
            for (clip_id, clip) in &mut self.clips {
                if affected_tracks.contains(&clip.track_id) {
                    let previous = clip.color_source;
                    if previous != new_source {
                        clip.color_source = new_source;
                        entries.push(ColorChangeEntry {
                            target_kind: ColorTargetKind::Clip,
                            target_id: clip_id.clone(),
                            previous,
                            next: new_source,
                        });
                    }
                }
            }
        }

        let changed = entries.len();
        self.record_snapshot(snapshot_id, label, entries);
        Ok(changed)
    }

    pub fn undo_snapshot(&mut self, snapshot_id: &str) -> Result<usize, PaletteError> {
        let snapshot = self
            .snapshots
            .remove(snapshot_id)
            .ok_or_else(|| PaletteError::SnapshotNotFound(snapshot_id.to_string()))?;
        self.snapshot_order.retain(|id| id != snapshot_id);
        let mut restored = 0usize;
        for entry in snapshot.entries.into_iter().rev() {
            match entry.target_kind {
                ColorTargetKind::Folder => {
                    if let Some(folder) = self.folders.get_mut(&entry.target_id) {
                        folder.color_source = entry.previous;
                        restored += 1;
                    }
                }
                ColorTargetKind::Track => {
                    if let Some(track) = self.tracks.get_mut(&entry.target_id) {
                        track.color_source = entry.previous;
                        restored += 1;
                    }
                }
                ColorTargetKind::Clip => {
                    if let Some(clip) = self.clips.get_mut(&entry.target_id) {
                        clip.color_source = entry.previous;
                        restored += 1;
                    }
                }
            }
        }
        Ok(restored)
    }

    pub fn undo_latest(&mut self) -> Result<Option<String>, PaletteError> {
        let Some(latest_id) = self.snapshot_order.last().cloned() else {
            return Ok(None);
        };
        let _ = self.undo_snapshot(&latest_id)?;
        Ok(Some(latest_id))
    }

    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    pub fn snapshot(&self, snapshot_id: &str) -> Option<&BatchRecolorSnapshot> {
        self.snapshots.get(snapshot_id)
    }

    fn record_snapshot(&mut self, snapshot_id: &str, label: &str, entries: Vec<ColorChangeEntry>) {
        let id = snapshot_id.to_string();
        self.snapshots.insert(
            id.clone(),
            BatchRecolorSnapshot {
                snapshot_id: id.clone(),
                label: label.to_string(),
                entries,
            },
        );
        self.snapshot_order.push(id);
    }

    fn collect_subtree_folders(
        &self,
        root_folder_id: &str,
    ) -> Result<BTreeSet<String>, PaletteError> {
        if !self.folders.contains_key(root_folder_id) {
            return Err(PaletteError::MissingFolder(root_folder_id.to_string()));
        }
        let mut visited = BTreeSet::new();
        let mut queue = vec![root_folder_id.to_string()];
        while let Some(current) = queue.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            for (candidate_id, folder) in &self.folders {
                if folder.parent_folder_id.as_deref() == Some(current.as_str())
                    && !visited.contains(candidate_id)
                {
                    queue.push(candidate_id.clone());
                }
            }
        }
        Ok(visited)
    }

    fn resolve_folder_raw(
        &self,
        folder_id: &str,
        is_direct: bool,
    ) -> Result<(RgbColor, ColorOrigin), PaletteError> {
        let mut current_id = folder_id;
        let mut direct_flag = is_direct;
        let mut visited = BTreeSet::new();
        loop {
            if !visited.insert(current_id.to_string()) {
                return Err(PaletteError::CycleDetected(current_id.to_string()));
            }
            let folder = self
                .folders
                .get(current_id)
                .ok_or_else(|| PaletteError::MissingFolder(current_id.to_string()))?;
            match folder.color_source {
                ColorSource::Custom(color) => {
                    let origin = if direct_flag {
                        ColorOrigin::FolderOverride(folder.id.clone())
                    } else {
                        ColorOrigin::FolderInherited(folder.id.clone())
                    };
                    return Ok((color, origin));
                }
                ColorSource::AutoByKind => {
                    return Ok((
                        self.theme.color_for_kind(TrackKind::Folder),
                        ColorOrigin::AutoByTrackKind(TrackKind::Folder),
                    ));
                }
                ColorSource::Inherit => match folder.parent_folder_id.as_deref() {
                    Some(parent_id) => {
                        current_id = parent_id;
                        direct_flag = false;
                    }
                    None => {
                        return Ok((
                            self.theme.default_color,
                            ColorOrigin::ThemeDefault(self.theme.mode),
                        ));
                    }
                },
            }
        }
    }

    fn resolve_track_raw(&self, track_id: &str) -> Result<(RgbColor, ColorOrigin), PaletteError> {
        let track = self
            .tracks
            .get(track_id)
            .ok_or_else(|| PaletteError::MissingTrack(track_id.to_string()))?;
        match track.color_source {
            ColorSource::Custom(color) => Ok((color, ColorOrigin::TrackOverride)),
            ColorSource::AutoByKind => Ok((
                self.theme.color_for_kind(track.kind),
                ColorOrigin::AutoByTrackKind(track.kind),
            )),
            ColorSource::Inherit => match track.folder_id.as_deref() {
                Some(folder_id) => {
                    let (color, origin) = self.resolve_folder_raw(folder_id, false)?;
                    match origin {
                        ColorOrigin::ThemeDefault(_) => Ok((
                            self.theme.color_for_kind(track.kind),
                            ColorOrigin::AutoByTrackKind(track.kind),
                        )),
                        other => Ok((color, other)),
                    }
                }
                None => Ok((
                    self.theme.color_for_kind(track.kind),
                    ColorOrigin::AutoByTrackKind(track.kind),
                )),
            },
        }
    }
}

fn validate_non_empty(value: &str, label: &str) -> Result<(), PaletteError> {
    if value.trim().is_empty() {
        return Err(PaletteError::EmptyId(label.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
