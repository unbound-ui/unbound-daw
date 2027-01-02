use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaneColorBindError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidAlpha {
        value: u8,
    },
    InvalidHexFormat {
        raw: String,
    },
    InvalidThreshold {
        field: &'static str,
        value: u32,
    },
    InsufficientContrast {
        lane_id: String,
        ratio_milli: u32,
        required_milli: u32,
    },
    DuplicateRuleId {
        rule_id: String,
    },
    RuleNotFound {
        rule_id: String,
    },
    BindingNotFound {
        key: String,
    },
    LockedBindingOverwrite {
        key: String,
    },
    PaletteExhausted {
        track_id: String,
    },
    TooManyRules {
        count: usize,
        limit: usize,
    },
    InvalidPalette {
        reason: &'static str,
    },
}

impl fmt::Display for LaneColorBindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "标识字段不能为空：{field}"),
            Self::InvalidAlpha { value } => write!(f, "透明度取值超出允许范围：{value}"),
            Self::InvalidHexFormat { raw } => write!(f, "十六进制色彩格式无效：{raw}"),
            Self::InvalidThreshold { field, value } => {
                write!(f, "阈值字段配置无效：{field}={value}")
            }
            Self::InsufficientContrast {
                lane_id,
                ratio_milli,
                required_milli,
            } => {
                write!(
                    f,
                    "泳道对比度不足：{lane_id} 当前千分比 {ratio_milli}，要求至少 {required_milli}"
                )
            }
            Self::DuplicateRuleId { rule_id } => write!(f, "色彩绑定规则编号重复：{rule_id}"),
            Self::RuleNotFound { rule_id } => write!(f, "未找到色彩绑定规则：{rule_id}"),
            Self::BindingNotFound { key } => write!(f, "未找到泳道色彩绑定记录：{key}"),
            Self::LockedBindingOverwrite { key } => write!(f, "绑定已锁定，禁止覆盖：{key}"),
            Self::PaletteExhausted { track_id } => {
                write!(f, "轨道调色板已耗尽，无法分配新色彩：{track_id}")
            }
            Self::TooManyRules { count, limit } => {
                write!(f, "绑定规则数量超出上限：{count} > {limit}")
            }
            Self::InvalidPalette { reason } => write!(f, "调色板配置无效：{reason}"),
        }
    }
}

impl std::error::Error for LaneColorBindError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl RgbColor {
    pub fn from_rgb(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    pub fn parse_hex(raw: &str) -> Result<Self, LaneColorBindError> {
        let trimmed = raw.trim();
        let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(LaneColorBindError::InvalidHexFormat {
                raw: trimmed.to_string(),
            });
        }
        let red = u8::from_str_radix(&digits[0..2], 16).map_err(|_| {
            LaneColorBindError::InvalidHexFormat {
                raw: trimmed.to_string(),
            }
        })?;
        let green = u8::from_str_radix(&digits[2..4], 16).map_err(|_| {
            LaneColorBindError::InvalidHexFormat {
                raw: trimmed.to_string(),
            }
        })?;
        let blue = u8::from_str_radix(&digits[4..6], 16).map_err(|_| {
            LaneColorBindError::InvalidHexFormat {
                raw: trimmed.to_string(),
            }
        })?;
        Ok(Self { red, green, blue })
    }

    pub fn to_hex_string(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.red, self.green, self.blue)
    }

    pub fn relative_luminance(self) -> f64 {
        let r = srgb_channel_to_linear(self.red);
        let g = srgb_channel_to_linear(self.green);
        let b = srgb_channel_to_linear(self.blue);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio_milli(self, other: Self) -> u32 {
        let l1 = self.relative_luminance();
        let l2 = other.relative_luminance();
        let (bright, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        let ratio = (bright + 0.05) / (dark + 0.05);
        (ratio * 1000.0).round() as u32
    }

    pub fn perceptual_distance(self, other: Self) -> u32 {
        let dr = i32::from(self.red) - i32::from(other.red);
        let dg = i32::from(self.green) - i32::from(other.green);
        let db = i32::from(self.blue) - i32::from(other.blue);
        let r_mean = (i32::from(self.red) + i32::from(other.red)) / 2;
        let wr = 2.0 + (r_mean as f64) / 256.0;
        let wg = 4.0;
        let wb = 2.0 + ((255 - r_mean) as f64) / 256.0;
        let sq = wr * ((dr * dr) as f64) + wg * ((dg * dg) as f64) + wb * ((db * db) as f64);
        sq.sqrt().round() as u32
    }

    pub fn blend_toward(self, target: Self, step_num: u16, step_den: u16) -> Self {
        let den = u32::from(step_den.max(1));
        let num = u32::from(step_num.min(step_den.max(1)));
        let inv = den - num;
        let red = ((u32::from(self.red) * inv + u32::from(target.red) * num + den / 2) / den)
            .min(255) as u8;
        let green = ((u32::from(self.green) * inv + u32::from(target.green) * num + den / 2) / den)
            .min(255) as u8;
        let blue = ((u32::from(self.blue) * inv + u32::from(target.blue) * num + den / 2) / den)
            .min(255) as u8;
        Self { red, green, blue }
    }

    pub fn adjust_for_contrast(self, background: Self, min_contrast_milli: u32) -> (Self, bool) {
        if self.contrast_ratio_milli(background) >= min_contrast_milli {
            return (self, false);
        }
        let target = if background.relative_luminance() < 0.5 {
            Self::from_rgb(245, 248, 252)
        } else {
            Self::from_rgb(16, 20, 26)
        };
        let mut best = self;
        let mut step = 1u16;
        while step <= 20 {
            let candidate = self.blend_toward(target, step, 20);
            best = candidate;
            if candidate.contrast_ratio_milli(background) >= min_contrast_milli {
                return (candidate, true);
            }
            step += 1;
        }
        (best, best != self)
    }

    pub fn simulate_accessibility(self, profile: ColorAccessibilityProfile) -> Self {
        let r = f64::from(self.red);
        let g = f64::from(self.green);
        let b = f64::from(self.blue);
        let (nr, ng, nb) = match profile {
            ColorAccessibilityProfile::Normal => (r, g, b),
            ColorAccessibilityProfile::Protanopia => (
                0.567 * r + 0.433 * g,
                0.558 * r + 0.442 * g,
                0.242 * g + 0.758 * b,
            ),
            ColorAccessibilityProfile::Deuteranopia => (
                0.625 * r + 0.375 * g,
                0.700 * r + 0.300 * g,
                0.300 * g + 0.700 * b,
            ),
            ColorAccessibilityProfile::Tritanopia => (
                0.950 * r + 0.050 * g,
                0.433 * g + 0.567 * b,
                0.475 * g + 0.525 * b,
            ),
            ColorAccessibilityProfile::Monochrome => {
                let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                (lum, lum, lum)
            }
        };
        Self {
            red: clamp_channel(nr),
            green: clamp_channel(ng),
            blue: clamp_channel(nb),
        }
    }
}

fn srgb_channel_to_linear(value: u8) -> f64 {
    let norm = f64::from(value) / 255.0;
    if norm <= 0.04045 {
        norm / 12.92
    } else {
        ((norm + 0.055) / 1.055).powf(2.4)
    }
}

fn clamp_channel(value: f64) -> u8 {
    if value <= 0.0 {
        0
    } else if value >= 255.0 {
        255
    } else {
        value.round() as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemePolarity {
    Dark,
    Light,
    HighContrastDark,
    HighContrastLight,
}

impl ThemePolarity {
    pub fn default_background(self) -> RgbColor {
        match self {
            Self::Dark => RgbColor::from_rgb(24, 26, 32),
            Self::Light => RgbColor::from_rgb(244, 246, 249),
            Self::HighContrastDark => RgbColor::from_rgb(8, 10, 12),
            Self::HighContrastLight => RgbColor::from_rgb(255, 255, 255),
        }
    }

    pub fn highlight_target(self) -> RgbColor {
        match self {
            Self::Dark | Self::HighContrastDark => RgbColor::from_rgb(255, 255, 255),
            Self::Light | Self::HighContrastLight => RgbColor::from_rgb(12, 16, 22),
        }
    }

    pub fn default_curve_alpha(self) -> u8 {
        match self {
            Self::Dark => 235,
            Self::Light => 240,
            Self::HighContrastDark | Self::HighContrastLight => 255,
        }
    }

    pub fn default_fill_alpha(self) -> u8 {
        match self {
            Self::Dark => 56,
            Self::Light => 48,
            Self::HighContrastDark => 84,
            Self::HighContrastLight => 72,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParameterCategory {
    Gain,
    Pan,
    FilterFrequency,
    FilterResonance,
    Dynamics,
    TimeAndDelay,
    ReverbSend,
    Modulation,
    Pitch,
    BypassOrSwitch,
    Custom,
}

impl ParameterCategory {
    pub fn code(self) -> &'static str {
        match self {
            Self::Gain => "gain",
            Self::Pan => "pan",
            Self::FilterFrequency => "filter_freq",
            Self::FilterResonance => "filter_res",
            Self::Dynamics => "dynamics",
            Self::TimeAndDelay => "time_delay",
            Self::ReverbSend => "reverb_send",
            Self::Modulation => "modulation",
            Self::Pitch => "pitch",
            Self::BypassOrSwitch => "bypass_switch",
            Self::Custom => "custom",
        }
    }

    pub fn default_color(self) -> RgbColor {
        match self {
            Self::Gain => RgbColor::from_rgb(76, 175, 240),
            Self::Pan => RgbColor::from_rgb(245, 176, 65),
            Self::FilterFrequency => RgbColor::from_rgb(92, 214, 152),
            Self::FilterResonance => RgbColor::from_rgb(235, 112, 148),
            Self::Dynamics => RgbColor::from_rgb(242, 128, 74),
            Self::TimeAndDelay => RgbColor::from_rgb(138, 134, 248),
            Self::ReverbSend => RgbColor::from_rgb(72, 209, 204),
            Self::Modulation => RgbColor::from_rgb(206, 124, 242),
            Self::Pitch => RgbColor::from_rgb(238, 92, 92),
            Self::BypassOrSwitch => RgbColor::from_rgb(176, 186, 198),
            Self::Custom => RgbColor::from_rgb(144, 196, 224),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BindingSource {
    UserExplicit,
    PluginPreset,
    CategoryDefault,
    TrackInherited,
    DeterministicHash,
}

impl BindingSource {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::UserExplicit => 5,
            Self::PluginPreset => 4,
            Self::CategoryDefault => 3,
            Self::TrackInherited => 2,
            Self::DeterministicHash => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ColorAccessibilityProfile {
    Normal,
    Protanopia,
    Deuteranopia,
    Tritanopia,
    Monochrome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColorBindScope {
    GlobalDefault,
    TrackScoped { track_id: String },
    PluginScoped { plugin_id: String },
    ParameterScoped { plugin_id: String, param_id: String },
}

impl ColorBindScope {
    pub fn specificity_rank(&self) -> u8 {
        match self {
            Self::GlobalDefault => 1,
            Self::TrackScoped { .. } => 2,
            Self::PluginScoped { .. } => 3,
            Self::ParameterScoped { .. } => 4,
        }
    }

    pub fn matches(&self, request: &LaneBindRequest) -> bool {
        match self {
            Self::GlobalDefault => true,
            Self::TrackScoped { track_id } => track_id == &request.track_id,
            Self::PluginScoped { plugin_id } => plugin_id == &request.plugin_id,
            Self::ParameterScoped {
                plugin_id,
                param_id,
            } => plugin_id == &request.plugin_id && param_id == &request.param_id,
        }
    }

    pub fn validate(&self) -> Result<(), LaneColorBindError> {
        match self {
            Self::GlobalDefault => Ok(()),
            Self::TrackScoped { track_id } => ensure_non_empty("track_id", track_id),
            Self::PluginScoped { plugin_id } => ensure_non_empty("plugin_id", plugin_id),
            Self::ParameterScoped {
                plugin_id,
                param_id,
            } => {
                ensure_non_empty("plugin_id", plugin_id)?;
                ensure_non_empty("param_id", param_id)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneColorSpec {
    pub base_color: RgbColor,
    pub curve_alpha: u8,
    pub fill_alpha: u8,
    pub point_highlight: RgbColor,
    pub selected_border: RgbColor,
}

impl LaneColorSpec {
    pub fn derive(base_color: RgbColor, polarity: ThemePolarity) -> Self {
        let target = polarity.highlight_target();
        let point_highlight = base_color.blend_toward(target, 3, 10);
        let selected_border = base_color.blend_toward(target, 5, 10);
        Self {
            base_color,
            curve_alpha: polarity.default_curve_alpha(),
            fill_alpha: polarity.default_fill_alpha(),
            point_highlight,
            selected_border,
        }
    }

    pub fn validate(&self) -> Result<(), LaneColorBindError> {
        if self.curve_alpha == 0 {
            return Err(LaneColorBindError::InvalidAlpha {
                value: self.curve_alpha,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneColorBindRule {
    pub rule_id: String,
    pub scope: ColorBindScope,
    pub category: Option<ParameterCategory>,
    pub preferred_color: RgbColor,
    pub source: BindingSource,
    pub locked: bool,
    pub allow_contrast_auto_shift: bool,
}

impl LaneColorBindRule {
    pub fn validate(&self) -> Result<(), LaneColorBindError> {
        ensure_non_empty("rule_id", &self.rule_id)?;
        self.scope.validate()
    }

    pub fn matches(&self, request: &LaneBindRequest) -> bool {
        if !self.scope.matches(request) {
            return false;
        }
        match self.category {
            Some(expected) => expected == request.category,
            None => true,
        }
    }

    pub fn match_score(&self) -> u16 {
        let scope_score = u16::from(self.scope.specificity_rank()) * 100;
        let category_score = if self.category.is_some() { 20 } else { 0 };
        let source_score = u16::from(self.source.priority_rank());
        scope_score + category_score + source_score
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneBindRequest {
    pub lane_id: String,
    pub track_id: String,
    pub plugin_id: String,
    pub param_id: String,
    pub category: ParameterCategory,
    pub track_color: Option<RgbColor>,
    pub plugin_suggested_color: Option<RgbColor>,
}

impl LaneBindRequest {
    pub fn validate(&self) -> Result<(), LaneColorBindError> {
        ensure_non_empty("lane_id", &self.lane_id)?;
        ensure_non_empty("track_id", &self.track_id)?;
        ensure_non_empty("plugin_id", &self.plugin_id)?;
        ensure_non_empty("param_id", &self.param_id)
    }

    pub fn canonical_key(&self) -> String {
        canonical_binding_key(&self.track_id, &self.plugin_id, &self.param_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneBindResolution {
    pub lane_id: String,
    pub track_id: String,
    pub key: String,
    pub resolved_spec: LaneColorSpec,
    pub source: BindingSource,
    pub matched_rule_id: Option<String>,
    pub contrast_ratio_milli: u32,
    pub adjusted_for_contrast: bool,
    pub collision_resolved: bool,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibilityIssue {
    pub first_lane_id: String,
    pub second_lane_id: String,
    pub simulated_distance: u32,
    pub required_distance: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchBindReport {
    pub resolutions: Vec<LaneBindResolution>,
    pub adjusted_count: usize,
    pub collision_resolved_count: usize,
    pub accessibility_issues: Vec<AccessibilityIssue>,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorBindPolicy {
    pub polarity: ThemePolarity,
    pub background_color: RgbColor,
    pub min_contrast_milli: u32,
    pub min_sibling_distance: u32,
    pub max_rules: usize,
    pub accessibility: ColorAccessibilityProfile,
    pub category_defaults: BTreeMap<ParameterCategory, RgbColor>,
    pub fallback_palette: Vec<RgbColor>,
}

impl ColorBindPolicy {
    pub fn default_for_polarity(polarity: ThemePolarity) -> Self {
        let mut category_defaults = BTreeMap::new();
        let categories = [
            ParameterCategory::Gain,
            ParameterCategory::Pan,
            ParameterCategory::FilterFrequency,
            ParameterCategory::FilterResonance,
            ParameterCategory::Dynamics,
            ParameterCategory::TimeAndDelay,
            ParameterCategory::ReverbSend,
            ParameterCategory::Modulation,
            ParameterCategory::Pitch,
            ParameterCategory::BypassOrSwitch,
            ParameterCategory::Custom,
        ];
        for category in categories {
            category_defaults.insert(category, category.default_color());
        }
        let fallback_palette = vec![
            RgbColor::from_rgb(76, 175, 240),
            RgbColor::from_rgb(242, 128, 74),
            RgbColor::from_rgb(92, 214, 152),
            RgbColor::from_rgb(206, 124, 242),
            RgbColor::from_rgb(245, 176, 65),
            RgbColor::from_rgb(235, 112, 148),
            RgbColor::from_rgb(72, 209, 204),
            RgbColor::from_rgb(138, 134, 248),
            RgbColor::from_rgb(238, 92, 92),
            RgbColor::from_rgb(152, 216, 88),
            RgbColor::from_rgb(92, 146, 248),
            RgbColor::from_rgb(228, 198, 86),
        ];
        Self {
            polarity,
            background_color: polarity.default_background(),
            min_contrast_milli: 3000,
            min_sibling_distance: 80,
            max_rules: 1024,
            accessibility: ColorAccessibilityProfile::Normal,
            category_defaults,
            fallback_palette,
        }
    }

    pub fn validate(&self) -> Result<(), LaneColorBindError> {
        if self.min_contrast_milli < 1000 || self.min_contrast_milli > 21000 {
            return Err(LaneColorBindError::InvalidThreshold {
                field: "min_contrast_milli",
                value: self.min_contrast_milli,
            });
        }
        if self.max_rules == 0 {
            return Err(LaneColorBindError::InvalidThreshold {
                field: "max_rules",
                value: 0,
            });
        }
        if self.fallback_palette.is_empty() {
            return Err(LaneColorBindError::InvalidPalette {
                reason: "回退调色板不能为空",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ColorBindRegistry {
    policy: ColorBindPolicy,
    rules: BTreeMap<String, LaneColorBindRule>,
    active_bindings: BTreeMap<String, LaneBindResolution>,
    track_lane_colors: BTreeMap<String, BTreeMap<String, RgbColor>>,
}

impl ColorBindRegistry {
    pub fn new(policy: ColorBindPolicy) -> Result<Self, LaneColorBindError> {
        policy.validate()?;
        Ok(Self {
            policy,
            rules: BTreeMap::new(),
            active_bindings: BTreeMap::new(),
            track_lane_colors: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &ColorBindPolicy {
        &self.policy
    }

    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    pub fn binding_count(&self) -> usize {
        self.active_bindings.len()
    }

    pub fn register_rule(&mut self, rule: LaneColorBindRule) -> Result<(), LaneColorBindError> {
        rule.validate()?;
        if self.rules.contains_key(&rule.rule_id) {
            return Err(LaneColorBindError::DuplicateRuleId {
                rule_id: rule.rule_id,
            });
        }
        if self.rules.len() >= self.policy.max_rules {
            return Err(LaneColorBindError::TooManyRules {
                count: self.rules.len() + 1,
                limit: self.policy.max_rules,
            });
        }
        self.rules.insert(rule.rule_id.clone(), rule);
        Ok(())
    }

    pub fn remove_rule(&mut self, rule_id: &str) -> Result<LaneColorBindRule, LaneColorBindError> {
        self.rules
            .remove(rule_id)
            .ok_or_else(|| LaneColorBindError::RuleNotFound {
                rule_id: rule_id.to_string(),
            })
    }

    pub fn get_binding(&self, key: &str) -> Option<&LaneBindResolution> {
        self.active_bindings.get(key)
    }

    pub fn unbind_lane(&mut self, key: &str) -> Result<LaneBindResolution, LaneColorBindError> {
        let removed = self.active_bindings.remove(key).ok_or_else(|| {
            LaneColorBindError::BindingNotFound {
                key: key.to_string(),
            }
        })?;
        if let Some(track_map) = self.track_lane_colors.get_mut(&removed.track_id) {
            track_map.remove(&removed.lane_id);
            if track_map.is_empty() {
                self.track_lane_colors.remove(&removed.track_id);
            }
        }
        Ok(removed)
    }

    pub fn resolve_lane(
        &mut self,
        request: &LaneBindRequest,
    ) -> Result<LaneBindResolution, LaneColorBindError> {
        request.validate()?;
        let key = request.canonical_key();
        if let Some(existing) = self.active_bindings.get(&key) {
            if existing.locked {
                return Err(LaneColorBindError::LockedBindingOverwrite { key });
            }
        }

        let matched = self.find_best_rule(request);
        let (raw_color, source, matched_rule_id, locked, allow_shift) = if let Some(rule) = matched
        {
            (
                rule.preferred_color,
                rule.source,
                Some(rule.rule_id.clone()),
                rule.locked,
                rule.allow_contrast_auto_shift,
            )
        } else if let Some(suggested) = request.plugin_suggested_color {
            (suggested, BindingSource::PluginPreset, None, false, true)
        } else if let Some(cat_color) = self.policy.category_defaults.get(&request.category) {
            (
                *cat_color,
                BindingSource::CategoryDefault,
                None,
                false,
                true,
            )
        } else if let Some(track_color) = request.track_color {
            (
                track_color,
                BindingSource::TrackInherited,
                None,
                false,
                true,
            )
        } else {
            let hashed = deterministic_color_from_key(&key, &self.policy.fallback_palette)?;
            (hashed, BindingSource::DeterministicHash, None, false, true)
        };

        let (collision_color, collision_resolved) =
            self.resolve_track_collision(request, raw_color, locked)?;

        let (final_color, adjusted_for_contrast) = if allow_shift {
            collision_color
                .adjust_for_contrast(self.policy.background_color, self.policy.min_contrast_milli)
        } else {
            let ratio = collision_color.contrast_ratio_milli(self.policy.background_color);
            if ratio < self.policy.min_contrast_milli {
                return Err(LaneColorBindError::InsufficientContrast {
                    lane_id: request.lane_id.clone(),
                    ratio_milli: ratio,
                    required_milli: self.policy.min_contrast_milli,
                });
            }
            (collision_color, false)
        };

        let contrast_ratio_milli = final_color.contrast_ratio_milli(self.policy.background_color);
        let resolved_spec = LaneColorSpec::derive(final_color, self.policy.polarity);
        resolved_spec.validate()?;

        let resolution = LaneBindResolution {
            lane_id: request.lane_id.clone(),
            track_id: request.track_id.clone(),
            key: key.clone(),
            resolved_spec,
            source,
            matched_rule_id,
            contrast_ratio_milli,
            adjusted_for_contrast,
            collision_resolved,
            locked,
        };

        self.track_lane_colors
            .entry(request.track_id.clone())
            .or_default()
            .insert(request.lane_id.clone(), final_color);
        self.active_bindings.insert(key, resolution.clone());
        Ok(resolution)
    }

    pub fn resolve_batch(
        &mut self,
        requests: &[LaneBindRequest],
    ) -> Result<BatchBindReport, LaneColorBindError> {
        let mut resolutions = Vec::with_capacity(requests.len());
        let mut adjusted_count = 0usize;
        let mut collision_resolved_count = 0usize;
        let mut touched_tracks = BTreeSet::new();

        for request in requests {
            let resolved = self.resolve_lane(request)?;
            if resolved.adjusted_for_contrast {
                adjusted_count += 1;
            }
            if resolved.collision_resolved {
                collision_resolved_count += 1;
            }
            touched_tracks.insert(resolved.track_id.clone());
            resolutions.push(resolved);
        }

        let mut accessibility_issues = Vec::new();
        for track_id in touched_tracks {
            accessibility_issues.extend(self.audit_accessibility(&track_id));
        }

        Ok(BatchBindReport {
            resolutions,
            adjusted_count,
            collision_resolved_count,
            accessibility_issues,
            digest: self.snapshot_digest(),
        })
    }

    pub fn rebind_all_for_policy(
        &mut self,
        new_policy: ColorBindPolicy,
        requests: &[LaneBindRequest],
    ) -> Result<BatchBindReport, LaneColorBindError> {
        new_policy.validate()?;
        self.policy = new_policy;
        self.active_bindings.clear();
        self.track_lane_colors.clear();
        self.resolve_batch(requests)
    }

    pub fn audit_accessibility(&self, track_id: &str) -> Vec<AccessibilityIssue> {
        let mut issues = Vec::new();
        let Some(track_map) = self.track_lane_colors.get(track_id) else {
            return issues;
        };
        let entries: Vec<(&String, &RgbColor)> = track_map.iter().collect();
        let mut i = 0usize;
        while i < entries.len() {
            let mut j = i + 1;
            while j < entries.len() {
                let c1 = entries[i]
                    .1
                    .simulate_accessibility(self.policy.accessibility);
                let c2 = entries[j]
                    .1
                    .simulate_accessibility(self.policy.accessibility);
                let dist = c1.perceptual_distance(c2);
                if dist < self.policy.min_sibling_distance {
                    issues.push(AccessibilityIssue {
                        first_lane_id: entries[i].0.clone(),
                        second_lane_id: entries[j].0.clone(),
                        simulated_distance: dist,
                        required_distance: self.policy.min_sibling_distance,
                    });
                }
                j += 1;
            }
            i += 1;
        }
        issues
    }

    pub fn snapshot_digest(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        for (key, res) in &self.active_bindings {
            hash = fnv1a_update(hash, key.as_bytes());
            hash = fnv1a_update(hash, &[res.resolved_spec.base_color.red]);
            hash = fnv1a_update(hash, &[res.resolved_spec.base_color.green]);
            hash = fnv1a_update(hash, &[res.resolved_spec.base_color.blue]);
            hash = fnv1a_update(hash, &[res.source.priority_rank()]);
        }
        hash
    }

    fn find_best_rule(&self, request: &LaneBindRequest) -> Option<&LaneColorBindRule> {
        let mut best: Option<(&LaneColorBindRule, u16)> = None;
        for rule in self.rules.values() {
            if !rule.matches(request) {
                continue;
            }
            let score = rule.match_score();
            match best {
                None => best = Some((rule, score)),
                Some((_, best_score)) if score > best_score => best = Some((rule, score)),
                Some((best_rule, best_score))
                    if score == best_score && rule.rule_id < best_rule.rule_id =>
                {
                    best = Some((rule, score));
                }
                _ => {}
            }
        }
        best.map(|(rule, _)| rule)
    }

    fn resolve_track_collision(
        &self,
        request: &LaneBindRequest,
        candidate: RgbColor,
        locked: bool,
    ) -> Result<(RgbColor, bool), LaneColorBindError> {
        let Some(existing_map) = self.track_lane_colors.get(&request.track_id) else {
            return Ok((candidate, false));
        };
        let collides = |color: RgbColor| -> bool {
            let sim = color.simulate_accessibility(self.policy.accessibility);
            existing_map.iter().any(|(lane_id, existing_color)| {
                if lane_id == &request.lane_id {
                    return false;
                }
                let existing_sim = existing_color.simulate_accessibility(self.policy.accessibility);
                sim.perceptual_distance(existing_sim) < self.policy.min_sibling_distance
            })
        };

        if locked || !collides(candidate) {
            return Ok((candidate, false));
        }

        for palette_color in &self.policy.fallback_palette {
            let (adjusted, _) = palette_color
                .adjust_for_contrast(self.policy.background_color, self.policy.min_contrast_milli);
            if !collides(adjusted) {
                return Ok((adjusted, true));
            }
        }

        Err(LaneColorBindError::PaletteExhausted {
            track_id: request.track_id.clone(),
        })
    }
}

pub fn canonical_binding_key(track_id: &str, plugin_id: &str, param_id: &str) -> String {
    format!("{track_id}::{plugin_id}::{param_id}")
}

pub fn deterministic_color_from_key(
    key: &str,
    palette: &[RgbColor],
) -> Result<RgbColor, LaneColorBindError> {
    if palette.is_empty() {
        return Err(LaneColorBindError::InvalidPalette {
            reason: "回退调色板不能为空",
        });
    }
    let hash = fnv1a_update(0xcbf29ce484222325, key.as_bytes());
    let idx = (hash as usize) % palette.len();
    Ok(palette[idx])
}

fn ensure_non_empty(field: &'static str, value: &str) -> Result<(), LaneColorBindError> {
    if value.trim().is_empty() {
        return Err(LaneColorBindError::EmptyIdentifier { field });
    }
    Ok(())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[cfg(test)]
mod tests;
