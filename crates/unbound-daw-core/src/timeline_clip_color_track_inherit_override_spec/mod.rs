use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_TAG_CHARS: usize = 32;
const MAX_LABEL_CHARS: usize = 64;
const MIN_CONTRAST_FLOOR: f64 = 1.0;
const MAX_CONTRAST_CEIL: f64 = 21.0;
const DEFAULT_WHITE_LUMINANCE: f64 = 1.0;
const DEFAULT_BLACK_LUMINANCE: f64 = 0.0;
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ColorTokenId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThemeVariant {
    Dark,
    Light,
    WarmAnalog,
    HighContrast,
}

impl ThemeVariant {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
            Self::WarmAnalog => "warm_analog",
            Self::HighContrast => "high_contrast",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Dark => "深色主题",
            Self::Light => "浅色主题",
            Self::WarmAnalog => "暖调模拟",
            Self::HighContrast => "高对比度",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PaletteExportFormat {
    Json,
    Csv,
    CssVariables,
    DawSwatchBin,
}

impl PaletteExportFormat {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
            Self::CssVariables => "css_variables",
            Self::DawSwatchBin => "daw_swatch_bin",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Json => "JSON 色板映射",
            Self::Csv => "CSV 表格清单",
            Self::CssVariables => "CSS 变量表",
            Self::DawSwatchBin => "DAW 二进制色板",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex(input: &str) -> Result<Self, ClipColorSpecError> {
        let trimmed = input.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() != 6 {
            return Err(ClipColorSpecError::InvalidHexColor(trimmed.to_string()));
        }
        let r = u8::from_str_radix(&hex[0..2], 16)
            .map_err(|_| ClipColorSpecError::InvalidHexColor(trimmed.to_string()))?;
        let g = u8::from_str_radix(&hex[2..4], 16)
            .map_err(|_| ClipColorSpecError::InvalidHexColor(trimmed.to_string()))?;
        let b = u8::from_str_radix(&hex[4..6], 16)
            .map_err(|_| ClipColorSpecError::InvalidHexColor(trimmed.to_string()))?;
        Ok(Self { r, g, b })
    }

    pub fn to_hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn relative_luminance(self) -> f64 {
        let r = linearize_srgb_channel(self.r);
        let g = linearize_srgb_channel(self.g);
        let b = linearize_srgb_channel(self.b);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (bright, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (bright + 0.05) / (dark + 0.05)
    }

    pub fn preferred_text_color(self) -> Self {
        let lum = self.relative_luminance();
        let white_ratio = (DEFAULT_WHITE_LUMINANCE + 0.05) / (lum + 0.05);
        let black_ratio = (lum + 0.05) / (DEFAULT_BLACK_LUMINANCE + 0.05);
        if white_ratio >= black_ratio {
            Self::new(255, 255, 255)
        } else {
            Self::new(16, 16, 16)
        }
    }

    pub fn lift_for_contrast(self, background: Self, min_ratio: f64) -> (Self, bool) {
        if self.contrast_ratio(background) >= min_ratio {
            return (self, false);
        }
        let target = if background.relative_luminance() < 0.5 {
            Self::new(255, 255, 255)
        } else {
            Self::new(0, 0, 0)
        };
        let mut step = 1u8;
        while step <= 20 {
            let t = f64::from(step) / 20.0;
            let blended = blend_rgb(self, target, t);
            if blended.contrast_ratio(background) >= min_ratio {
                return (blended, true);
            }
            step += 1;
        }
        (target, true)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipColorSource {
    InheritTrack,
    InheritGroup(u32),
    ManualOverride {
        token_id: ColorTokenId,
        tag_zh: String,
    },
    CustomRgb {
        rgb: RgbColor,
        tag_zh: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ColorResolutionOrigin {
    TrackInherited,
    GroupInherited,
    ManualTokenOverride,
    ManualCustomRgb,
    FallbackDefault,
}

impl ColorResolutionOrigin {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TrackInherited => "继承音轨",
            Self::GroupInherited => "继承编组",
            Self::ManualTokenOverride => "手动色板覆写",
            Self::ManualCustomRgb => "手动自定义色",
            Self::FallbackDefault => "默认回退色",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorSwatchSpec {
    pub token_id: ColorTokenId,
    pub key: String,
    pub label_zh: String,
    pub variants: BTreeMap<ThemeVariant, RgbColor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackColorAssignment {
    pub track_id: TrackId,
    pub group_id: Option<u32>,
    pub token_id: ColorTokenId,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipColorEntry {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub source: ClipColorSource,
    pub override_tag: Option<String>,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedClipColor {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub origin: ColorResolutionOrigin,
    pub resolved_token: Option<ColorTokenId>,
    pub rgb: RgbColor,
    pub hex: String,
    pub label_zh: String,
    pub contrast_ratio: f64,
    pub contrast_adjusted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackColorPropagationReport {
    pub track_id: TrackId,
    pub track_token: ColorTokenId,
    pub theme: ThemeVariant,
    pub total_clips: usize,
    pub inherited_clips: usize,
    pub overridden_clips: usize,
    pub affected_clip_ids: Vec<ClipId>,
    pub preserved_override_ids: Vec<ClipId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportColorMapping {
    pub source_token: ColorTokenId,
    pub source_key: String,
    pub target_key: String,
    pub export_rgb: RgbColor,
    pub export_hex: String,
    pub alpha_u8: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteExportBundle {
    pub format: PaletteExportFormat,
    pub theme: ThemeVariant,
    pub mappings: Vec<ExportColorMapping>,
    pub clip_target_keys: BTreeMap<ClipId, String>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipColorAuditReport {
    pub theme: ThemeVariant,
    pub swatch_count: usize,
    pub track_count: usize,
    pub clip_count: usize,
    pub origin_counts: BTreeMap<ColorResolutionOrigin, usize>,
    pub contrast_adjusted_count: usize,
    pub override_tags: BTreeSet<String>,
    pub min_observed_contrast: f64,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipColorSpecError {
    InvalidHexColor(String),
    InvalidContrastThreshold,
    EmptyField(&'static str),
    FieldTooLong(&'static str, usize),
    DuplicateSwatchToken(ColorTokenId),
    DuplicateSwatchKey(String),
    MissingSwatchToken(ColorTokenId),
    MissingThemeVariant(ColorTokenId, ThemeVariant),
    TrackNotFound(TrackId),
    ClipNotFound(ClipId),
    TrackLocked(TrackId),
    ClipLocked(ClipId),
    DuplicateExportTargetKey(String),
    UnknownExportMappingToken(ColorTokenId),
}

impl fmt::Display for ClipColorSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHexColor(raw) => write!(f, "无效的十六进制颜色值：{raw}"),
            Self::InvalidContrastThreshold => {
                write!(f, "对比度阈值必须为 1.0 至 21.0 之间的有限数值")
            }
            Self::EmptyField(field) => write!(f, "字段不能为空：{field}"),
            Self::FieldTooLong(field, max_len) => {
                write!(f, "字段长度超出上限：{field}（最多 {max_len} 个字符）")
            }
            Self::DuplicateSwatchToken(id) => write!(f, "色板令牌编号重复：{}", id.0),
            Self::DuplicateSwatchKey(key) => write!(f, "色板键值重复：{key}"),
            Self::MissingSwatchToken(id) => write!(f, "找不到指定的色板令牌编号：{}", id.0),
            Self::MissingThemeVariant(id, theme) => {
                write!(f, "色板令牌 {} 缺少主题变体：{}", id.0, theme.label_zh())
            }
            Self::TrackNotFound(id) => write!(f, "找不到指定的音轨编号：{}", id.0),
            Self::ClipNotFound(id) => write!(f, "找不到指定的时间轴片段编号：{}", id.0),
            Self::TrackLocked(id) => write!(f, "音轨 {} 已锁定，无法修改配色", id.0),
            Self::ClipLocked(id) => write!(f, "时间轴片段 {} 已锁定，无法修改配色", id.0),
            Self::DuplicateExportTargetKey(key) => write!(f, "导出色板目标键名重复：{key}"),
            Self::UnknownExportMappingToken(id) => {
                write!(f, "导出映射引用了未知的色板令牌编号：{}", id.0)
            }
        }
    }
}

impl Error for ClipColorSpecError {}

#[derive(Debug, Clone)]
pub struct ClipColorRegistry {
    fallback_token: ColorTokenId,
    min_contrast_ratio: f64,
    swatches: BTreeMap<ColorTokenId, ColorSwatchSpec>,
    swatch_keys: BTreeSet<String>,
    group_colors: BTreeMap<u32, ColorTokenId>,
    tracks: BTreeMap<TrackId, TrackColorAssignment>,
    clips: BTreeMap<ClipId, ClipColorEntry>,
}

impl ClipColorRegistry {
    pub fn new(
        fallback_token: ColorTokenId,
        min_contrast_ratio: f64,
    ) -> Result<Self, ClipColorSpecError> {
        if !min_contrast_ratio.is_finite()
            || !(MIN_CONTRAST_FLOOR..=MAX_CONTRAST_CEIL).contains(&min_contrast_ratio)
        {
            return Err(ClipColorSpecError::InvalidContrastThreshold);
        }
        Ok(Self {
            fallback_token,
            min_contrast_ratio,
            swatches: BTreeMap::new(),
            swatch_keys: BTreeSet::new(),
            group_colors: BTreeMap::new(),
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
        })
    }

    pub fn register_swatch(&mut self, spec: ColorSwatchSpec) -> Result<(), ClipColorSpecError> {
        validate_text_field(&spec.key, "色板键名", MAX_LABEL_CHARS)?;
        validate_text_field(&spec.label_zh, "色板中文标签", MAX_LABEL_CHARS)?;
        if self.swatches.contains_key(&spec.token_id) {
            return Err(ClipColorSpecError::DuplicateSwatchToken(spec.token_id));
        }
        if self.swatch_keys.contains(&spec.key) {
            return Err(ClipColorSpecError::DuplicateSwatchKey(spec.key));
        }
        self.swatch_keys.insert(spec.key.clone());
        self.swatches.insert(spec.token_id, spec);
        Ok(())
    }

    pub fn set_group_color(
        &mut self,
        group_id: u32,
        token_id: ColorTokenId,
    ) -> Result<(), ClipColorSpecError> {
        self.ensure_token_exists(token_id)?;
        self.group_colors.insert(group_id, token_id);
        Ok(())
    }

    pub fn set_track_color(
        &mut self,
        track_id: TrackId,
        group_id: Option<u32>,
        token_id: ColorTokenId,
        locked: bool,
    ) -> Result<(), ClipColorSpecError> {
        if let Some(existing) = self.tracks.get(&track_id)
            && existing.locked
        {
            return Err(ClipColorSpecError::TrackLocked(track_id));
        }
        self.ensure_token_exists(token_id)?;
        self.tracks.insert(
            track_id,
            TrackColorAssignment {
                track_id,
                group_id,
                token_id,
                locked,
            },
        );
        Ok(())
    }

    pub fn register_clip(
        &mut self,
        clip_id: ClipId,
        track_id: TrackId,
        locked: bool,
    ) -> Result<(), ClipColorSpecError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(ClipColorSpecError::TrackNotFound(track_id));
        }
        self.clips.insert(
            clip_id,
            ClipColorEntry {
                clip_id,
                track_id,
                source: ClipColorSource::InheritTrack,
                override_tag: None,
                locked,
            },
        );
        Ok(())
    }

    pub fn set_clip_group_inherit(
        &mut self,
        clip_id: ClipId,
        group_id: u32,
    ) -> Result<(), ClipColorSpecError> {
        let entry = self
            .clips
            .get_mut(&clip_id)
            .ok_or(ClipColorSpecError::ClipNotFound(clip_id))?;
        if entry.locked {
            return Err(ClipColorSpecError::ClipLocked(clip_id));
        }
        entry.source = ClipColorSource::InheritGroup(group_id);
        entry.override_tag = None;
        Ok(())
    }

    pub fn set_clip_manual_override(
        &mut self,
        clip_id: ClipId,
        token_id: ColorTokenId,
        tag_zh: String,
    ) -> Result<(), ClipColorSpecError> {
        validate_text_field(&tag_zh, "手动覆写标签", MAX_TAG_CHARS)?;
        self.ensure_token_exists(token_id)?;
        let entry = self
            .clips
            .get_mut(&clip_id)
            .ok_or(ClipColorSpecError::ClipNotFound(clip_id))?;
        if entry.locked {
            return Err(ClipColorSpecError::ClipLocked(clip_id));
        }
        entry.source = ClipColorSource::ManualOverride {
            token_id,
            tag_zh: tag_zh.clone(),
        };
        entry.override_tag = Some(tag_zh);
        Ok(())
    }

    pub fn set_clip_custom_rgb(
        &mut self,
        clip_id: ClipId,
        rgb: RgbColor,
        tag_zh: String,
    ) -> Result<(), ClipColorSpecError> {
        validate_text_field(&tag_zh, "自定义颜色标签", MAX_TAG_CHARS)?;
        let entry = self
            .clips
            .get_mut(&clip_id)
            .ok_or(ClipColorSpecError::ClipNotFound(clip_id))?;
        if entry.locked {
            return Err(ClipColorSpecError::ClipLocked(clip_id));
        }
        entry.source = ClipColorSource::CustomRgb {
            rgb,
            tag_zh: tag_zh.clone(),
        };
        entry.override_tag = Some(tag_zh);
        Ok(())
    }

    pub fn reset_clip_to_inherit(&mut self, clip_id: ClipId) -> Result<(), ClipColorSpecError> {
        let entry = self
            .clips
            .get_mut(&clip_id)
            .ok_or(ClipColorSpecError::ClipNotFound(clip_id))?;
        if entry.locked {
            return Err(ClipColorSpecError::ClipLocked(clip_id));
        }
        entry.source = ClipColorSource::InheritTrack;
        entry.override_tag = None;
        Ok(())
    }

    pub fn resolve_clip_color(
        &self,
        clip_id: ClipId,
        theme: ThemeVariant,
    ) -> Result<ResolvedClipColor, ClipColorSpecError> {
        let entry = self
            .clips
            .get(&clip_id)
            .ok_or(ClipColorSpecError::ClipNotFound(clip_id))?;
        let track = self
            .tracks
            .get(&entry.track_id)
            .ok_or(ClipColorSpecError::TrackNotFound(entry.track_id))?;
        let bg = theme_canvas_background(theme);

        let (origin, resolved_token, raw_rgb, label_zh) = match &entry.source {
            ClipColorSource::InheritTrack => {
                let (rgb, label) = self.lookup_token_color(track.token_id, theme)?;
                (
                    ColorResolutionOrigin::TrackInherited,
                    Some(track.token_id),
                    rgb,
                    label,
                )
            }
            ClipColorSource::InheritGroup(group_id) => {
                if let Some(group_token) = self.group_colors.get(group_id) {
                    let (rgb, label) = self.lookup_token_color(*group_token, theme)?;
                    (
                        ColorResolutionOrigin::GroupInherited,
                        Some(*group_token),
                        rgb,
                        label,
                    )
                } else {
                    let (rgb, label) = self.lookup_token_color(self.fallback_token, theme)?;
                    (
                        ColorResolutionOrigin::FallbackDefault,
                        Some(self.fallback_token),
                        rgb,
                        label,
                    )
                }
            }
            ClipColorSource::ManualOverride { token_id, tag_zh } => {
                let (rgb, _) = self.lookup_token_color(*token_id, theme)?;
                (
                    ColorResolutionOrigin::ManualTokenOverride,
                    Some(*token_id),
                    rgb,
                    tag_zh.clone(),
                )
            }
            ClipColorSource::CustomRgb { rgb, tag_zh } => (
                ColorResolutionOrigin::ManualCustomRgb,
                None,
                *rgb,
                tag_zh.clone(),
            ),
        };

        let (final_rgb, adjusted) = raw_rgb.lift_for_contrast(bg, self.min_contrast_ratio);
        let contrast_ratio = final_rgb.contrast_ratio(bg);

        Ok(ResolvedClipColor {
            clip_id: entry.clip_id,
            track_id: entry.track_id,
            origin,
            resolved_token,
            rgb: final_rgb,
            hex: final_rgb.to_hex_string(),
            label_zh,
            contrast_ratio,
            contrast_adjusted: adjusted,
        })
    }

    pub fn resolve_all(
        &self,
        theme: ThemeVariant,
    ) -> Result<BTreeMap<ClipId, ResolvedClipColor>, ClipColorSpecError> {
        let mut out = BTreeMap::new();
        for clip_id in self.clips.keys() {
            let resolved = self.resolve_clip_color(*clip_id, theme)?;
            out.insert(*clip_id, resolved);
        }
        Ok(out)
    }

    pub fn track_propagation_report(
        &self,
        track_id: TrackId,
        theme: ThemeVariant,
    ) -> Result<TrackColorPropagationReport, ClipColorSpecError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(ClipColorSpecError::TrackNotFound(track_id))?;
        let mut total_clips = 0usize;
        let mut inherited_clips = 0usize;
        let mut overridden_clips = 0usize;
        let mut affected_clip_ids = Vec::new();
        let mut preserved_override_ids = Vec::new();
        for entry in self.clips.values() {
            if entry.track_id != track_id {
                continue;
            }
            total_clips += 1;
            match entry.source {
                ClipColorSource::InheritTrack => {
                    inherited_clips += 1;
                    affected_clip_ids.push(entry.clip_id);
                }
                ClipColorSource::InheritGroup(_)
                | ClipColorSource::ManualOverride { .. }
                | ClipColorSource::CustomRgb { .. } => {
                    overridden_clips += 1;
                    preserved_override_ids.push(entry.clip_id);
                }
            }
        }
        Ok(TrackColorPropagationReport {
            track_id,
            track_token: track.token_id,
            theme,
            total_clips,
            inherited_clips,
            overridden_clips,
            affected_clip_ids,
            preserved_override_ids,
        })
    }

    pub fn build_export_bundle(
        &self,
        theme: ThemeVariant,
        format: PaletteExportFormat,
        custom_target_keys: &BTreeMap<ColorTokenId, String>,
    ) -> Result<PaletteExportBundle, ClipColorSpecError> {
        for token_id in custom_target_keys.keys() {
            if !self.swatches.contains_key(token_id) {
                return Err(ClipColorSpecError::UnknownExportMappingToken(*token_id));
            }
        }

        let mut seen_targets = BTreeSet::new();
        let mut mappings = Vec::with_capacity(self.swatches.len());
        let mut token_to_target = BTreeMap::new();

        for (token_id, swatch) in &self.swatches {
            let rgb = swatch
                .variants
                .get(&theme)
                .copied()
                .ok_or(ClipColorSpecError::MissingThemeVariant(*token_id, theme))?;
            let target_key = custom_target_keys
                .get(token_id)
                .cloned()
                .unwrap_or_else(|| swatch.key.clone());
            validate_text_field(&target_key, "导出目标键名", MAX_LABEL_CHARS)?;
            if !seen_targets.insert(target_key.clone()) {
                return Err(ClipColorSpecError::DuplicateExportTargetKey(target_key));
            }
            let export_hex = rgb.to_hex_string();
            mappings.push(ExportColorMapping {
                source_token: *token_id,
                source_key: swatch.key.clone(),
                target_key: target_key.clone(),
                export_rgb: rgb,
                export_hex,
                alpha_u8: 255,
            });
            token_to_target.insert(*token_id, target_key);
        }

        let mut clip_target_keys = BTreeMap::new();
        for clip_id in self.clips.keys() {
            let resolved = self.resolve_clip_color(*clip_id, theme)?;
            let mapped = match resolved.resolved_token {
                Some(tok) => token_to_target
                    .get(&tok)
                    .cloned()
                    .unwrap_or_else(|| resolved.hex.clone()),
                None => resolved.hex.clone(),
            };
            clip_target_keys.insert(*clip_id, mapped);
        }

        let fingerprint = hash_export_bundle(format, theme, &mappings, &clip_target_keys);
        Ok(PaletteExportBundle {
            format,
            theme,
            mappings,
            clip_target_keys,
            fingerprint,
        })
    }

    pub fn audit_report(
        &self,
        theme: ThemeVariant,
    ) -> Result<ClipColorAuditReport, ClipColorSpecError> {
        let resolved_all = self.resolve_all(theme)?;
        let mut origin_counts = BTreeMap::new();
        let mut contrast_adjusted_count = 0usize;
        let mut override_tags = BTreeSet::new();
        let mut min_observed_contrast = MAX_CONTRAST_CEIL;

        for (clip_id, resolved) in &resolved_all {
            let count = origin_counts.entry(resolved.origin).or_insert(0usize);
            *count += 1;
            if resolved.contrast_adjusted {
                contrast_adjusted_count += 1;
            }
            if resolved.contrast_ratio < min_observed_contrast {
                min_observed_contrast = resolved.contrast_ratio;
            }
            if let Some(entry) = self.clips.get(clip_id)
                && let Some(tag) = &entry.override_tag
            {
                override_tags.insert(tag.clone());
            }
        }

        if resolved_all.is_empty() {
            min_observed_contrast = 0.0;
        }

        let fingerprint = hash_resolved_map(theme, &resolved_all);
        Ok(ClipColorAuditReport {
            theme,
            swatch_count: self.swatches.len(),
            track_count: self.tracks.len(),
            clip_count: self.clips.len(),
            origin_counts,
            contrast_adjusted_count,
            override_tags,
            min_observed_contrast,
            fingerprint,
        })
    }

    fn ensure_token_exists(&self, token_id: ColorTokenId) -> Result<(), ClipColorSpecError> {
        if self.swatches.contains_key(&token_id) {
            Ok(())
        } else {
            Err(ClipColorSpecError::MissingSwatchToken(token_id))
        }
    }

    fn lookup_token_color(
        &self,
        token_id: ColorTokenId,
        theme: ThemeVariant,
    ) -> Result<(RgbColor, String), ClipColorSpecError> {
        let swatch = self
            .swatches
            .get(&token_id)
            .ok_or(ClipColorSpecError::MissingSwatchToken(token_id))?;
        let rgb = swatch
            .variants
            .get(&theme)
            .copied()
            .ok_or(ClipColorSpecError::MissingThemeVariant(token_id, theme))?;
        Ok((rgb, swatch.label_zh.clone()))
    }
}

fn validate_text_field(
    value: &str,
    field: &'static str,
    max_chars: usize,
) -> Result<(), ClipColorSpecError> {
    if value.trim().is_empty() {
        return Err(ClipColorSpecError::EmptyField(field));
    }
    if value.chars().count() > max_chars {
        return Err(ClipColorSpecError::FieldTooLong(field, max_chars));
    }
    Ok(())
}

fn linearize_srgb_channel(channel: u8) -> f64 {
    let v = f64::from(channel) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn blend_rgb(a: RgbColor, b: RgbColor, t: f64) -> RgbColor {
    let mix = |x: u8, y: u8| -> u8 {
        let fx = f64::from(x);
        let fy = f64::from(y);
        let value = fx + (fy - fx) * t;
        value.round().clamp(0.0, 255.0) as u8
    };
    RgbColor::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b))
}

fn theme_canvas_background(theme: ThemeVariant) -> RgbColor {
    match theme {
        ThemeVariant::Dark => RgbColor::new(24, 26, 32),
        ThemeVariant::Light => RgbColor::new(244, 245, 247),
        ThemeVariant::WarmAnalog => RgbColor::new(38, 32, 28),
        ThemeVariant::HighContrast => RgbColor::new(0, 0, 0),
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn hash_export_bundle(
    format: PaletteExportFormat,
    theme: ThemeVariant,
    mappings: &[ExportColorMapping],
    clip_target_keys: &BTreeMap<ClipId, String>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, format.as_key().as_bytes());
    hash = fnv1a_update(hash, theme.as_key().as_bytes());
    for item in mappings {
        hash = fnv1a_update(hash, &item.source_token.0.to_le_bytes());
        hash = fnv1a_update(hash, item.target_key.as_bytes());
        hash = fnv1a_update(hash, item.export_hex.as_bytes());
        hash = fnv1a_update(hash, &[item.alpha_u8]);
    }
    for (clip_id, key) in clip_target_keys {
        hash = fnv1a_update(hash, &clip_id.0.to_le_bytes());
        hash = fnv1a_update(hash, key.as_bytes());
    }
    hash
}

fn hash_resolved_map(theme: ThemeVariant, resolved: &BTreeMap<ClipId, ResolvedClipColor>) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, theme.as_key().as_bytes());
    for (clip_id, item) in resolved {
        hash = fnv1a_update(hash, &clip_id.0.to_le_bytes());
        hash = fnv1a_update(hash, &item.track_id.0.to_le_bytes());
        hash = fnv1a_update(hash, item.hex.as_bytes());
        hash = fnv1a_update(hash, item.label_zh.as_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
