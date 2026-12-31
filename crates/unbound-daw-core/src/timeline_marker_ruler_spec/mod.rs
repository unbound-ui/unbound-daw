use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter, Write as _};

#[cfg(test)]
mod tests;

pub const MARKER_RULER_SCHEMA_VERSION_V1: u32 = 1;
pub const MARKER_RULER_EXTENSION_KEY: &str = "timeline_marker_ruler_spec_v1";
pub const DEFAULT_PPQ: u32 = 960;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkerRulerError {
    InvalidPpq {
        ppq: u32,
    },
    EmptyIdentifier {
        entity: &'static str,
    },
    EmptyName {
        entity: &'static str,
        id: String,
    },
    DuplicateMarkerId {
        id: String,
    },
    DuplicateRegionId {
        id: String,
    },
    MarkerNotFound {
        id: String,
    },
    RegionNotFound {
        id: String,
    },
    InvalidRange {
        start_ticks: u64,
        end_ticks: u64,
    },
    InvalidColorHex {
        value: String,
    },
    UnknownMarkerKind {
        value: String,
    },
    UnknownMarkerCategory {
        value: String,
    },
    LoopRegionNotFound {
        id: String,
    },
    LoopRegionDisabled {
        id: String,
    },
    UnsupportedSchemaVersion {
        expected: u32,
        actual: u32,
    },
    InvalidJson {
        position: usize,
        reason: String,
    },
    MissingField {
        field: &'static str,
    },
    UnknownField {
        field: String,
    },
    DuplicateJsonKey {
        key: String,
    },
    InvalidFieldType {
        field: &'static str,
        expected: &'static str,
    },
    IntegerOutOfRange {
        field: &'static str,
        value: String,
    },
}

impl Display for MarkerRulerError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => write!(f, "每四分音符刻度数必须大于零，当前值为 {ppq}"),
            Self::EmptyIdentifier { entity } => write!(f, "{entity}标识不能为空"),
            Self::EmptyName { entity, id } => write!(f, "{entity}名称不能为空（标识：{id}）"),
            Self::DuplicateMarkerId { id } => write!(f, "存在重复的标记标识：{id}"),
            Self::DuplicateRegionId { id } => write!(f, "存在重复的区间区域标识：{id}"),
            Self::MarkerNotFound { id } => write!(f, "未找到指定标记：{id}"),
            Self::RegionNotFound { id } => write!(f, "未找到指定区间区域：{id}"),
            Self::InvalidRange {
                start_ticks,
                end_ticks,
            } => write!(
                f,
                "区间范围无效：结束刻度 {end_ticks} 必须大于起始刻度 {start_ticks}"
            ),
            Self::InvalidColorHex { value } => {
                write!(f, "颜色十六进制格式无效，应为 #RRGGBB：{value}")
            }
            Self::UnknownMarkerKind { value } => write!(f, "未知的曲式标记类型：{value}"),
            Self::UnknownMarkerCategory { value } => write!(f, "未知的标记分类标签：{value}"),
            Self::LoopRegionNotFound { id } => write!(f, "激活的循环区域不存在：{id}"),
            Self::LoopRegionDisabled { id } => write!(f, "目标区间区域未启用循环：{id}"),
            Self::UnsupportedSchemaVersion { expected, actual } => {
                write!(f, "不支持的数据契约版本：期望 {expected}，实际 {actual}")
            }
            Self::InvalidJson { position, reason } => {
                write!(f, "JSON 解析失败（字节偏移 {position}）：{reason}")
            }
            Self::MissingField { field } => write!(f, "缺少必填字段：{field}"),
            Self::UnknownField { field } => write!(f, "包含未识别字段：{field}"),
            Self::DuplicateJsonKey { key } => write!(f, "存在重复键名：{key}"),
            Self::InvalidFieldType { field, expected } => {
                write!(f, "字段“{field}”类型无效，期望为{expected}")
            }
            Self::IntegerOutOfRange { field, value } => {
                write!(f, "字段“{field}”整数超出有效范围：{value}")
            }
        }
    }
}

impl Error for MarkerRulerError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerKind {
    Intro,
    Verse,
    Chorus,
    Cue,
}

impl MarkerKind {
    pub const ALL: [Self; 4] = [Self::Intro, Self::Verse, Self::Chorus, Self::Cue];

    pub const fn as_wire(self) -> &'static str {
        match self {
            Self::Intro => "intro",
            Self::Verse => "verse",
            Self::Chorus => "chorus",
            Self::Cue => "cue",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Intro => "前奏",
            Self::Verse => "主歌",
            Self::Chorus => "副歌",
            Self::Cue => "提示点",
        }
    }

    pub const fn sort_rank(self) -> u8 {
        match self {
            Self::Intro => 0,
            Self::Verse => 1,
            Self::Chorus => 2,
            Self::Cue => 3,
        }
    }

    pub const fn default_color(self) -> MarkerColor {
        match self {
            Self::Intro => MarkerColor::INTRO_DEFAULT,
            Self::Verse => MarkerColor::VERSE_DEFAULT,
            Self::Chorus => MarkerColor::CHORUS_DEFAULT,
            Self::Cue => MarkerColor::CUE_DEFAULT,
        }
    }

    pub fn from_wire(raw: &str) -> Result<Self, MarkerRulerError> {
        match raw {
            "intro" => Ok(Self::Intro),
            "verse" => Ok(Self::Verse),
            "chorus" => Ok(Self::Chorus),
            "cue" => Ok(Self::Cue),
            other => Err(MarkerRulerError::UnknownMarkerKind {
                value: other.to_owned(),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerCategory {
    Structure,
    Arrangement,
    CuePoint,
    Lyric,
    Export,
}

impl MarkerCategory {
    pub const ALL: [Self; 5] = [
        Self::Structure,
        Self::Arrangement,
        Self::CuePoint,
        Self::Lyric,
        Self::Export,
    ];

    pub const fn as_wire(self) -> &'static str {
        match self {
            Self::Structure => "structure",
            Self::Arrangement => "arrangement",
            Self::CuePoint => "cue_point",
            Self::Lyric => "lyric",
            Self::Export => "export",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Structure => "曲式结构",
            Self::Arrangement => "编排分段",
            Self::CuePoint => "定位提示",
            Self::Lyric => "歌词锚点",
            Self::Export => "导出范围",
        }
    }

    pub fn from_wire(raw: &str) -> Result<Self, MarkerRulerError> {
        match raw {
            "structure" => Ok(Self::Structure),
            "arrangement" => Ok(Self::Arrangement),
            "cue_point" => Ok(Self::CuePoint),
            "lyric" => Ok(Self::Lyric),
            "export" => Ok(Self::Export),
            other => Err(MarkerRulerError::UnknownMarkerCategory {
                value: other.to_owned(),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MarkerColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl MarkerColor {
    pub const INTRO_DEFAULT: Self = Self::new(0x3B, 0x82, 0xF6);
    pub const VERSE_DEFAULT: Self = Self::new(0x10, 0xB9, 0x81);
    pub const CHORUS_DEFAULT: Self = Self::new(0xF5, 0x9E, 0x0B);
    pub const CUE_DEFAULT: Self = Self::new(0xEF, 0x44, 0x44);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(hex: &str) -> Result<Self, MarkerRulerError> {
        let trimmed = hex.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() != 7 || bytes[0] != b'#' {
            return Err(MarkerRulerError::InvalidColorHex {
                value: hex.to_owned(),
            });
        }
        let r = parse_hex_byte(bytes[1], bytes[2], hex)?;
        let g = parse_hex_byte(bytes[3], bytes[4], hex)?;
        let b = parse_hex_byte(bytes[5], bytes[6], hex)?;
        Ok(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

fn parse_hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn parse_hex_byte(high: u8, low: u8, raw: &str) -> Result<u8, MarkerRulerError> {
    match (parse_hex_nibble(high), parse_hex_nibble(low)) {
        (Some(hi), Some(lo)) => Ok((hi << 4) | lo),
        _ => Err(MarkerRulerError::InvalidColorHex {
            value: raw.to_owned(),
        }),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: String,
    pub name: String,
    pub position_ticks: u64,
    pub kind: MarkerKind,
    pub category: MarkerCategory,
    pub color: MarkerColor,
    pub notes: String,
}

impl TimelineMarker {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        position_ticks: u64,
        kind: MarkerKind,
        category: MarkerCategory,
        color: MarkerColor,
        notes: impl Into<String>,
    ) -> Result<Self, MarkerRulerError> {
        let marker = Self {
            id: id.into(),
            name: name.into(),
            position_ticks,
            kind,
            category,
            color,
            notes: notes.into(),
        };
        marker.validate()?;
        Ok(marker)
    }

    pub fn validate(&self) -> Result<(), MarkerRulerError> {
        if self.id.trim().is_empty() {
            return Err(MarkerRulerError::EmptyIdentifier { entity: "标记" });
        }
        if self.name.trim().is_empty() {
            return Err(MarkerRulerError::EmptyName {
                entity: "标记",
                id: self.id.clone(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeRegion {
    pub id: String,
    pub name: String,
    pub start_ticks: u64,
    pub end_ticks: u64,
    pub kind: MarkerKind,
    pub category: MarkerCategory,
    pub color: MarkerColor,
    pub loop_enabled: bool,
    pub notes: String,
}

impl RangeRegion {
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        start_ticks: u64,
        end_ticks: u64,
        kind: MarkerKind,
        category: MarkerCategory,
        color: MarkerColor,
        loop_enabled: bool,
        notes: impl Into<String>,
    ) -> Result<Self, MarkerRulerError> {
        let region = Self {
            id: id.into(),
            name: name.into(),
            start_ticks,
            end_ticks,
            kind,
            category,
            color,
            loop_enabled,
            notes: notes.into(),
        };
        region.validate()?;
        Ok(region)
    }

    pub fn validate(&self) -> Result<(), MarkerRulerError> {
        if self.id.trim().is_empty() {
            return Err(MarkerRulerError::EmptyIdentifier {
                entity: "区间区域"
            });
        }
        if self.name.trim().is_empty() {
            return Err(MarkerRulerError::EmptyName {
                entity: "区间区域",
                id: self.id.clone(),
            });
        }
        if self.end_ticks <= self.start_ticks {
            return Err(MarkerRulerError::InvalidRange {
                start_ticks: self.start_ticks,
                end_ticks: self.end_ticks,
            });
        }
        Ok(())
    }

    pub const fn duration_ticks(&self) -> u64 {
        self.end_ticks.saturating_sub(self.start_ticks)
    }

    pub const fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_ticks && tick < self.end_ticks
    }

    pub const fn overlaps(&self, other: &Self) -> bool {
        self.start_ticks < other.end_ticks && other.start_ticks < self.end_ticks
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationDirection {
    Next,
    Previous,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoopState {
    Disabled,
    Enabled {
        region_id: String,
        start_ticks: u64,
        end_ticks: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkerRuler {
    pub schema_version: u32,
    pub ppq: u32,
    markers: Vec<TimelineMarker>,
    regions: Vec<RangeRegion>,
    active_loop_region_id: Option<String>,
}

impl MarkerRuler {
    pub fn new(ppq: u32) -> Result<Self, MarkerRulerError> {
        if ppq == 0 {
            return Err(MarkerRulerError::InvalidPpq { ppq });
        }
        Ok(Self {
            schema_version: MARKER_RULER_SCHEMA_VERSION_V1,
            ppq,
            markers: Vec::new(),
            regions: Vec::new(),
            active_loop_region_id: None,
        })
    }

    pub fn markers(&self) -> &[TimelineMarker] {
        &self.markers
    }

    pub fn regions(&self) -> &[RangeRegion] {
        &self.regions
    }

    pub fn active_loop_region_id(&self) -> Option<&str> {
        self.active_loop_region_id.as_deref()
    }

    pub fn add_marker(&mut self, marker: TimelineMarker) -> Result<(), MarkerRulerError> {
        marker.validate()?;
        if self.markers.iter().any(|existing| existing.id == marker.id) {
            return Err(MarkerRulerError::DuplicateMarkerId { id: marker.id });
        }
        self.markers.push(marker);
        self.sort_markers();
        Ok(())
    }

    pub fn update_marker(&mut self, marker: TimelineMarker) -> Result<(), MarkerRulerError> {
        marker.validate()?;
        let Some(slot) = self
            .markers
            .iter_mut()
            .find(|existing| existing.id == marker.id)
        else {
            return Err(MarkerRulerError::MarkerNotFound { id: marker.id });
        };
        *slot = marker;
        self.sort_markers();
        Ok(())
    }

    pub fn remove_marker(&mut self, id: &str) -> Result<TimelineMarker, MarkerRulerError> {
        let Some(index) = self.markers.iter().position(|marker| marker.id == id) else {
            return Err(MarkerRulerError::MarkerNotFound { id: id.to_owned() });
        };
        Ok(self.markers.remove(index))
    }

    pub fn get_marker(&self, id: &str) -> Option<&TimelineMarker> {
        self.markers.iter().find(|marker| marker.id == id)
    }

    pub fn add_region(&mut self, region: RangeRegion) -> Result<(), MarkerRulerError> {
        region.validate()?;
        if self.regions.iter().any(|existing| existing.id == region.id) {
            return Err(MarkerRulerError::DuplicateRegionId { id: region.id });
        }
        self.regions.push(region);
        self.sort_regions();
        Ok(())
    }

    pub fn update_region(&mut self, region: RangeRegion) -> Result<(), MarkerRulerError> {
        region.validate()?;
        let Some(slot) = self
            .regions
            .iter_mut()
            .find(|existing| existing.id == region.id)
        else {
            return Err(MarkerRulerError::RegionNotFound { id: region.id });
        };
        let loop_disabled_now = !region.loop_enabled;
        let id = region.id.clone();
        *slot = region;
        if loop_disabled_now && self.active_loop_region_id.as_deref() == Some(id.as_str()) {
            self.active_loop_region_id = None;
        }
        self.sort_regions();
        Ok(())
    }

    pub fn remove_region(&mut self, id: &str) -> Result<RangeRegion, MarkerRulerError> {
        let Some(index) = self.regions.iter().position(|region| region.id == id) else {
            return Err(MarkerRulerError::RegionNotFound { id: id.to_owned() });
        };
        let removed = self.regions.remove(index);
        if self.active_loop_region_id.as_deref() == Some(id) {
            self.active_loop_region_id = None;
        }
        Ok(removed)
    }

    pub fn get_region(&self, id: &str) -> Option<&RangeRegion> {
        self.regions.iter().find(|region| region.id == id)
    }

    pub fn set_active_loop_region(
        &mut self,
        region_id: Option<&str>,
    ) -> Result<(), MarkerRulerError> {
        match region_id {
            None => {
                self.active_loop_region_id = None;
                Ok(())
            }
            Some(id) => {
                let Some(region) = self.get_region(id) else {
                    return Err(MarkerRulerError::LoopRegionNotFound { id: id.to_owned() });
                };
                if !region.loop_enabled {
                    return Err(MarkerRulerError::LoopRegionDisabled { id: id.to_owned() });
                }
                self.active_loop_region_id = Some(id.to_owned());
                Ok(())
            }
        }
    }

    pub fn resolve_loop_state(&self) -> LoopState {
        let Some(id) = self.active_loop_region_id.as_deref() else {
            return LoopState::Disabled;
        };
        match self.get_region(id) {
            Some(region) if region.loop_enabled => LoopState::Enabled {
                region_id: region.id.clone(),
                start_ticks: region.start_ticks,
                end_ticks: region.end_ticks,
            },
            _ => LoopState::Disabled,
        }
    }

    pub fn next_marker(&self, from_ticks: u64) -> Option<&TimelineMarker> {
        self.markers
            .iter()
            .find(|marker| marker.position_ticks > from_ticks)
    }

    pub fn previous_marker(&self, from_ticks: u64) -> Option<&TimelineMarker> {
        self.markers
            .iter()
            .rev()
            .find(|marker| marker.position_ticks < from_ticks)
    }

    pub fn jump_to_marker(&self, id: &str) -> Result<u64, MarkerRulerError> {
        self.get_marker(id)
            .map(|marker| marker.position_ticks)
            .ok_or_else(|| MarkerRulerError::MarkerNotFound { id: id.to_owned() })
    }

    pub fn jump_by_kind(
        &self,
        from_ticks: u64,
        kind: MarkerKind,
        direction: NavigationDirection,
        wrap: bool,
    ) -> Option<&TimelineMarker> {
        match direction {
            NavigationDirection::Next => self
                .markers
                .iter()
                .find(|marker| marker.kind == kind && marker.position_ticks > from_ticks)
                .or_else(|| {
                    if wrap {
                        self.markers.iter().find(|marker| marker.kind == kind)
                    } else {
                        None
                    }
                }),
            NavigationDirection::Previous => self
                .markers
                .iter()
                .rev()
                .find(|marker| marker.kind == kind && marker.position_ticks < from_ticks)
                .or_else(|| {
                    if wrap {
                        self.markers.iter().rev().find(|marker| marker.kind == kind)
                    } else {
                        None
                    }
                }),
        }
    }

    pub fn advance_playhead(&self, current_ticks: u64, delta_ticks: u64) -> u64 {
        let target = current_ticks.saturating_add(delta_ticks);
        let LoopState::Enabled {
            start_ticks,
            end_ticks,
            ..
        } = self.resolve_loop_state()
        else {
            return target;
        };
        let span = end_ticks.saturating_sub(start_ticks);
        if span == 0 || current_ticks < start_ticks || current_ticks >= end_ticks {
            return target;
        }
        let offset = current_ticks
            .saturating_sub(start_ticks)
            .saturating_add(delta_ticks);
        start_ticks.saturating_add(offset % span)
    }

    pub fn region_at_tick(&self, tick: u64) -> Option<&RangeRegion> {
        self.regions
            .iter()
            .find(|region| region.contains_tick(tick))
    }

    pub fn overlapping_regions(&self) -> Vec<(&RangeRegion, &RangeRegion)> {
        let mut pairs = Vec::new();
        for i in 0..self.regions.len() {
            for j in (i + 1)..self.regions.len() {
                let left = &self.regions[i];
                let right = &self.regions[j];
                if left.overlaps(right) {
                    pairs.push((left, right));
                }
            }
        }
        pairs
    }

    pub fn markers_in_range(
        &self,
        start_ticks: u64,
        end_ticks: u64,
    ) -> Result<Vec<&TimelineMarker>, MarkerRulerError> {
        if end_ticks <= start_ticks {
            return Err(MarkerRulerError::InvalidRange {
                start_ticks,
                end_ticks,
            });
        }
        Ok(self
            .markers
            .iter()
            .filter(|marker| {
                marker.position_ticks >= start_ticks && marker.position_ticks < end_ticks
            })
            .collect())
    }

    pub fn markers_by_category(&self, category: MarkerCategory) -> Vec<&TimelineMarker> {
        self.markers
            .iter()
            .filter(|marker| marker.category == category)
            .collect()
    }

    pub fn regions_by_category(&self, category: MarkerCategory) -> Vec<&RangeRegion> {
        self.regions
            .iter()
            .filter(|region| region.category == category)
            .collect()
    }

    pub fn validate(&self) -> Result<(), MarkerRulerError> {
        if self.schema_version != MARKER_RULER_SCHEMA_VERSION_V1 {
            return Err(MarkerRulerError::UnsupportedSchemaVersion {
                expected: MARKER_RULER_SCHEMA_VERSION_V1,
                actual: self.schema_version,
            });
        }
        if self.ppq == 0 {
            return Err(MarkerRulerError::InvalidPpq { ppq: self.ppq });
        }
        let mut marker_ids = BTreeSet::new();
        for marker in &self.markers {
            marker.validate()?;
            if !marker_ids.insert(marker.id.as_str()) {
                return Err(MarkerRulerError::DuplicateMarkerId {
                    id: marker.id.clone(),
                });
            }
        }
        let mut region_ids = BTreeSet::new();
        for region in &self.regions {
            region.validate()?;
            if !region_ids.insert(region.id.as_str()) {
                return Err(MarkerRulerError::DuplicateRegionId {
                    id: region.id.clone(),
                });
            }
        }
        if let Some(loop_id) = self.active_loop_region_id.as_deref() {
            let Some(region) = self.get_region(loop_id) else {
                return Err(MarkerRulerError::LoopRegionNotFound {
                    id: loop_id.to_owned(),
                });
            };
            if !region.loop_enabled {
                return Err(MarkerRulerError::LoopRegionDisabled {
                    id: loop_id.to_owned(),
                });
            }
        }
        Ok(())
    }

    pub fn to_canonical_json(&self) -> String {
        let mut out = String::new();
        out.push('{');
        push_kv_u64(
            &mut out,
            "schema_version",
            u64::from(self.schema_version),
            true,
        );
        push_kv_u64(&mut out, "ppq", u64::from(self.ppq), false);
        out.push_str(",\"active_loop_region_id\":");
        match &self.active_loop_region_id {
            Some(id) => push_json_string(&mut out, id),
            None => out.push_str("null"),
        }
        out.push_str(",\"markers\":[");
        for (idx, marker) in self.markers.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            push_kv_str(&mut out, "id", &marker.id, true);
            push_kv_str(&mut out, "name", &marker.name, false);
            push_kv_u64(&mut out, "position_ticks", marker.position_ticks, false);
            push_kv_str(&mut out, "kind", marker.kind.as_wire(), false);
            push_kv_str(&mut out, "category", marker.category.as_wire(), false);
            let hex = marker.color.to_hex();
            push_kv_str(&mut out, "color", &hex, false);
            push_kv_str(&mut out, "notes", &marker.notes, false);
            out.push('}');
        }
        out.push_str("],\"regions\":[");
        for (idx, region) in self.regions.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push('{');
            push_kv_str(&mut out, "id", &region.id, true);
            push_kv_str(&mut out, "name", &region.name, false);
            push_kv_u64(&mut out, "start_ticks", region.start_ticks, false);
            push_kv_u64(&mut out, "end_ticks", region.end_ticks, false);
            push_kv_str(&mut out, "kind", region.kind.as_wire(), false);
            push_kv_str(&mut out, "category", region.category.as_wire(), false);
            let hex = region.color.to_hex();
            push_kv_str(&mut out, "color", &hex, false);
            push_kv_bool(&mut out, "loop_enabled", region.loop_enabled, false);
            push_kv_str(&mut out, "notes", &region.notes, false);
            out.push('}');
        }
        out.push_str("]}");
        out
    }

    pub fn from_json(input: &str) -> Result<Self, MarkerRulerError> {
        let mut parser = JsonParser::new(input);
        let value = parser.parse_value()?;
        parser.skip_whitespace();
        if !parser.is_eof() {
            return Err(MarkerRulerError::InvalidJson {
                position: parser.pos,
                reason: "根节点后存在多余字符".to_owned(),
            });
        }
        let obj = expect_object(value, "root")?;
        ensure_allowed_keys(
            &obj,
            &[
                "schema_version",
                "ppq",
                "active_loop_region_id",
                "markers",
                "regions",
            ],
        )?;
        let schema_version = take_u32(&obj, "schema_version")?;
        let ppq = take_u32(&obj, "ppq")?;
        let active_loop_region_id = take_optional_string(&obj, "active_loop_region_id")?;
        let marker_values = take_array(&obj, "markers")?;
        let region_values = take_array(&obj, "regions")?;

        let mut markers = Vec::with_capacity(marker_values.len());
        for item in marker_values {
            markers.push(parse_marker_object(item)?);
        }
        let mut regions = Vec::with_capacity(region_values.len());
        for item in region_values {
            regions.push(parse_region_object(item)?);
        }

        let mut ruler = Self {
            schema_version,
            ppq,
            markers,
            regions,
            active_loop_region_id,
        };
        ruler.sort_markers();
        ruler.sort_regions();
        ruler.validate()?;
        Ok(ruler)
    }

    fn sort_markers(&mut self) {
        self.markers.sort_by(|left, right| {
            (left.position_ticks, left.kind.sort_rank(), left.id.as_str()).cmp(&(
                right.position_ticks,
                right.kind.sort_rank(),
                right.id.as_str(),
            ))
        });
    }

    fn sort_regions(&mut self) {
        self.regions.sort_by(|left, right| {
            (left.start_ticks, left.end_ticks, left.id.as_str()).cmp(&(
                right.start_ticks,
                right.end_ticks,
                right.id.as_str(),
            ))
        });
    }
}

fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_kv_prefix(out: &mut String, key: &str, first: bool) {
    if !first {
        out.push(',');
    }
    push_json_string(out, key);
    out.push(':');
}

fn push_kv_str(out: &mut String, key: &str, value: &str, first: bool) {
    push_kv_prefix(out, key, first);
    push_json_string(out, value);
}

fn push_kv_u64(out: &mut String, key: &str, value: u64, first: bool) {
    push_kv_prefix(out, key, first);
    let _ = write!(out, "{value}");
}

fn push_kv_bool(out: &mut String, key: &str, value: bool, first: bool) {
    push_kv_prefix(out, key, first);
    out.push_str(if value { "true" } else { "false" });
}

fn parse_marker_object(value: JsonValue) -> Result<TimelineMarker, MarkerRulerError> {
    let obj = expect_object(value, "markers[]")?;
    ensure_allowed_keys(
        &obj,
        &[
            "id",
            "name",
            "position_ticks",
            "kind",
            "category",
            "color",
            "notes",
        ],
    )?;
    let id = take_string(&obj, "id")?;
    let name = take_string(&obj, "name")?;
    let position_ticks = take_u64(&obj, "position_ticks")?;
    let kind_raw = take_string(&obj, "kind")?;
    let category_raw = take_string(&obj, "category")?;
    let color_raw = take_string(&obj, "color")?;
    let notes = take_string(&obj, "notes")?;

    TimelineMarker::new(
        id,
        name,
        position_ticks,
        MarkerKind::from_wire(&kind_raw)?,
        MarkerCategory::from_wire(&category_raw)?,
        MarkerColor::from_hex(&color_raw)?,
        notes,
    )
}

fn parse_region_object(value: JsonValue) -> Result<RangeRegion, MarkerRulerError> {
    let obj = expect_object(value, "regions[]")?;
    ensure_allowed_keys(
        &obj,
        &[
            "id",
            "name",
            "start_ticks",
            "end_ticks",
            "kind",
            "category",
            "color",
            "loop_enabled",
            "notes",
        ],
    )?;
    let id = take_string(&obj, "id")?;
    let name = take_string(&obj, "name")?;
    let start_ticks = take_u64(&obj, "start_ticks")?;
    let end_ticks = take_u64(&obj, "end_ticks")?;
    let kind_raw = take_string(&obj, "kind")?;
    let category_raw = take_string(&obj, "category")?;
    let color_raw = take_string(&obj, "color")?;
    let loop_enabled = take_bool(&obj, "loop_enabled")?;
    let notes = take_string(&obj, "notes")?;

    RangeRegion::new(
        id,
        name,
        start_ticks,
        end_ticks,
        MarkerKind::from_wire(&kind_raw)?,
        MarkerCategory::from_wire(&category_raw)?,
        MarkerColor::from_hex(&color_raw)?,
        loop_enabled,
        notes,
    )
}

enum JsonValue {
    Null,
    Bool(bool),
    Unsigned(u64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

fn expect_object(
    value: JsonValue,
    field: &'static str,
) -> Result<BTreeMap<String, JsonValue>, MarkerRulerError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(MarkerRulerError::InvalidFieldType {
            field,
            expected: "对象",
        }),
    }
}

fn ensure_allowed_keys(
    obj: &BTreeMap<String, JsonValue>,
    allowed: &[&'static str],
) -> Result<(), MarkerRulerError> {
    for key in obj.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(MarkerRulerError::UnknownField { field: key.clone() });
        }
    }
    Ok(())
}

fn take_string(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<String, MarkerRulerError> {
    match obj.get(field) {
        Some(JsonValue::Str(s)) => Ok(s.clone()),
        Some(_) => Err(MarkerRulerError::InvalidFieldType {
            field,
            expected: "字符串",
        }),
        None => Err(MarkerRulerError::MissingField { field }),
    }
}

fn take_optional_string(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<Option<String>, MarkerRulerError> {
    match obj.get(field) {
        Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Str(s)) => Ok(Some(s.clone())),
        Some(_) => Err(MarkerRulerError::InvalidFieldType {
            field,
            expected: "字符串或空值",
        }),
        None => Err(MarkerRulerError::MissingField { field }),
    }
}

fn take_bool(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<bool, MarkerRulerError> {
    match obj.get(field) {
        Some(JsonValue::Bool(b)) => Ok(*b),
        Some(_) => Err(MarkerRulerError::InvalidFieldType {
            field,
            expected: "布尔值",
        }),
        None => Err(MarkerRulerError::MissingField { field }),
    }
}

fn take_u64(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u64, MarkerRulerError> {
    match obj.get(field) {
        Some(JsonValue::Unsigned(v)) => Ok(*v),
        Some(_) => Err(MarkerRulerError::InvalidFieldType {
            field,
            expected: "非负整数",
        }),
        None => Err(MarkerRulerError::MissingField { field }),
    }
}

fn take_u32(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u32, MarkerRulerError> {
    let value = take_u64(obj, field)?;
    u32::try_from(value).map_err(|_| MarkerRulerError::IntegerOutOfRange {
        field,
        value: value.to_string(),
    })
}

fn take_array(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<Vec<JsonValue>, MarkerRulerError> {
    let Some(value) = obj.get(field) else {
        return Err(MarkerRulerError::MissingField { field });
    };
    match value {
        JsonValue::Array(items) => {
            let mut copied = Vec::with_capacity(items.len());
            for item in items {
                copied.push(clone_json_value(item));
            }
            Ok(copied)
        }
        _ => Err(MarkerRulerError::InvalidFieldType {
            field,
            expected: "数组",
        }),
    }
}

fn clone_json_value(value: &JsonValue) -> JsonValue {
    match value {
        JsonValue::Null => JsonValue::Null,
        JsonValue::Bool(b) => JsonValue::Bool(*b),
        JsonValue::Unsigned(u) => JsonValue::Unsigned(*u),
        JsonValue::Str(s) => JsonValue::Str(s.clone()),
        JsonValue::Array(items) => JsonValue::Array(items.iter().map(clone_json_value).collect()),
        JsonValue::Object(map) => {
            let mut cloned = BTreeMap::new();
            for (k, v) in map {
                cloned.insert(k.clone(), clone_json_value(v));
            }
            JsonValue::Object(cloned)
        }
    }
}

struct JsonParser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while let Some(byte) = self.peek() {
            if matches!(byte, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn err(&self, reason: impl Into<String>) -> MarkerRulerError {
        MarkerRulerError::InvalidJson {
            position: self.pos,
            reason: reason.into(),
        }
    }

    fn expect_byte(&mut self, expected: u8, desc: &str) -> Result<(), MarkerRulerError> {
        if self.peek() == Some(expected) {
            self.pos += 1;
            Ok(())
        } else {
            Err(self.err(format!("期望遇到{desc}")))
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, MarkerRulerError> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b't') => self.parse_keyword(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_keyword(b"false", JsonValue::Bool(false)),
            Some(b'n') => self.parse_keyword(b"null", JsonValue::Null),
            Some(b'0'..=b'9') => self.parse_unsigned().map(JsonValue::Unsigned),
            Some(b'-') => Err(self.err("不支持负数")),
            Some(_) => Err(self.err("非法值起始字符")),
            None => Err(self.err("意外到达文本末尾")),
        }
    }

    fn parse_keyword(
        &mut self,
        expected: &[u8],
        value: JsonValue,
    ) -> Result<JsonValue, MarkerRulerError> {
        let end = self.pos.saturating_add(expected.len());
        if self.bytes.get(self.pos..end) == Some(expected) {
            self.pos = end;
            Ok(value)
        } else {
            Err(self.err("字面量关键字无效"))
        }
    }

    fn parse_unsigned(&mut self) -> Result<u64, MarkerRulerError> {
        let start = self.pos;
        if self.peek() == Some(b'0') {
            self.pos += 1;
            if matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("整数不允许前导零"));
            }
        } else {
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'.' | b'e' | b'E')) {
            return Err(self.err("不支持浮点数或科学计数法"));
        }
        let slice = self
            .input
            .get(start..self.pos)
            .ok_or_else(|| self.err("整数切片越界"))?;
        slice
            .parse::<u64>()
            .map_err(|_| MarkerRulerError::IntegerOutOfRange {
                field: "number",
                value: slice.to_owned(),
            })
    }

    fn parse_string(&mut self) -> Result<String, MarkerRulerError> {
        self.expect_byte(b'"', "双引号")?;
        let mut out = String::new();
        while let Some(byte) = self.peek() {
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = self.peek().ok_or_else(|| self.err("转义序列未结束"))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let ch = self.parse_unicode_escape()?;
                            out.push(ch);
                        }
                        _ => return Err(self.err("未知转义字符")),
                    }
                }
                0x00..=0x1F => return Err(self.err("字符串包含未转义控制字符")),
                _ => {
                    let rest = self
                        .input
                        .get(self.pos..)
                        .ok_or_else(|| self.err("字符串 UTF-8 偏移无效"))?;
                    let ch = rest
                        .chars()
                        .next()
                        .ok_or_else(|| self.err("字符串意外结束"))?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        Err(self.err("字符串缺少闭合双引号"))
    }

    fn parse_unicode_escape(&mut self) -> Result<char, MarkerRulerError> {
        let first = self.parse_hex_u16()?;
        if (0xD800..=0xDBFF).contains(&first) {
            self.expect_byte(b'\\', "代理对低位转义符")?;
            self.expect_byte(b'u', "代理对低位标识")?;
            let second = self.parse_hex_u16()?;
            if !(0xDC00..=0xDFFF).contains(&second) {
                return Err(self.err("无效的低位代理码元"));
            }
            let code_point =
                0x10000 + (((u32::from(first) - 0xD800) << 10) | (u32::from(second) - 0xDC00));
            char::from_u32(code_point).ok_or_else(|| self.err("代理对解码失败"))
        } else if (0xDC00..=0xDFFF).contains(&first) {
            Err(self.err("出现孤立的低位代理码元"))
        } else {
            char::from_u32(u32::from(first)).ok_or_else(|| self.err("无效 Unicode 码点"))
        }
    }

    fn parse_hex_u16(&mut self) -> Result<u16, MarkerRulerError> {
        let end = self.pos.saturating_add(4);
        let slice = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| self.err("Unicode 转义长度不足四位"))?;
        let mut value: u16 = 0;
        for &b in slice {
            let nibble =
                parse_hex_nibble(b).ok_or_else(|| self.err("Unicode 转义含非十六进制字符"))?;
            value = (value << 4) | u16::from(nibble);
        }
        self.pos = end;
        Ok(value)
    }

    fn parse_array(&mut self) -> Result<JsonValue, MarkerRulerError> {
        self.expect_byte(b'[', "左方括号")?;
        self.skip_whitespace();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    self.skip_whitespace();
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(self.err("数组中期望逗号或右方括号")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, MarkerRulerError> {
        self.expect_byte(b'{', "左花括号")?;
        self.skip_whitespace();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(self.err("对象键名必须为字符串"));
            }
            let key = self.parse_string()?;
            self.skip_whitespace();
            self.expect_byte(b':', "冒号")?;
            let value = self.parse_value()?;
            if map.insert(key.clone(), value).is_some() {
                return Err(MarkerRulerError::DuplicateJsonKey { key });
            }
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => return Err(self.err("对象中期望逗号或右花括号")),
            }
        }
    }
}
