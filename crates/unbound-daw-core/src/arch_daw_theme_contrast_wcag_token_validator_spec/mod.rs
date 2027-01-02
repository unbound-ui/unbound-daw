use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemePolarity {
    Dark,
    Light,
    HighContrast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WcagLevel {
    Fail,
    AaLarge,
    Aa,
    Aaa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WcagTargetLevel {
    Aa,
    Aaa,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenUsageKind {
    NormalText,
    LargeText,
    UiComponent,
    MeterCritical,
    FocusIndicator,
    Decorative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_hex(input: &str) -> Result<Self, ValidatorError> {
        let trimmed = input.trim();
        let hex = trimmed
            .strip_prefix('#')
            .ok_or_else(|| ValidatorError::InvalidHexColor(trimmed.to_string()))?;
        let bytes = hex.as_bytes();
        match bytes.len() {
            3 => {
                let r = parse_hex_nibble(bytes[0], trimmed)?;
                let g = parse_hex_nibble(bytes[1], trimmed)?;
                let b = parse_hex_nibble(bytes[2], trimmed)?;
                Ok(Self {
                    r: r * 17,
                    g: g * 17,
                    b: b * 17,
                    a: 255,
                })
            }
            6 => {
                let r = parse_hex_byte(bytes[0], bytes[1], trimmed)?;
                let g = parse_hex_byte(bytes[2], bytes[3], trimmed)?;
                let b = parse_hex_byte(bytes[4], bytes[5], trimmed)?;
                Ok(Self { r, g, b, a: 255 })
            }
            8 => {
                let r = parse_hex_byte(bytes[0], bytes[1], trimmed)?;
                let g = parse_hex_byte(bytes[2], bytes[3], trimmed)?;
                let b = parse_hex_byte(bytes[4], bytes[5], trimmed)?;
                let a = parse_hex_byte(bytes[6], bytes[7], trimmed)?;
                Ok(Self { r, g, b, a })
            }
            _ => Err(ValidatorError::InvalidHexColor(trimmed.to_string())),
        }
    }

    pub fn composite_over(self, backdrop: RgbaColor) -> RgbaColor {
        let fg_a = f64::from(self.a) / 255.0;
        let bg_a = f64::from(backdrop.a) / 255.0;
        let out_a = fg_a + bg_a * (1.0 - fg_a);
        if out_a <= f64::EPSILON {
            return RgbaColor {
                r: 0,
                g: 0,
                b: 0,
                a: 0,
            };
        }
        let blend = |fg: u8, bg: u8| -> u8 {
            let fg_c = f64::from(fg);
            let bg_c = f64::from(bg);
            let value = (fg_c * fg_a + bg_c * bg_a * (1.0 - fg_a)) / out_a;
            value.round().clamp(0.0, 255.0) as u8
        };
        RgbaColor {
            r: blend(self.r, backdrop.r),
            g: blend(self.g, backdrop.g),
            b: blend(self.b, backdrop.b),
            a: (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        }
    }

    pub fn relative_luminance(self) -> f64 {
        let r = srgb_channel_to_linear(self.r);
        let g = srgb_channel_to_linear(self.g);
        let b = srgb_channel_to_linear(self.b);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    pub fn contrast_ratio_against(self, background: RgbaColor) -> f64 {
        let effective_fg = self.composite_over(background);
        let l_fg = effective_fg.relative_luminance();
        let l_bg = background.relative_luminance();
        let (lighter, darker) = if l_fg >= l_bg {
            (l_fg, l_bg)
        } else {
            (l_bg, l_fg)
        };
        (lighter + 0.05) / (darker + 0.05)
    }

    pub fn to_hex_rgb(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn to_hex_rgba(self) -> String {
        format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
    }
}

fn parse_hex_nibble(byte: u8, origin: &str) -> Result<u8, ValidatorError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(ValidatorError::InvalidHexColor(origin.to_string())),
    }
}

fn parse_hex_byte(high: u8, low: u8, origin: &str) -> Result<u8, ValidatorError> {
    let hi = parse_hex_nibble(high, origin)?;
    let lo = parse_hex_nibble(low, origin)?;
    Ok((hi << 4) | lo)
}

fn srgb_channel_to_linear(channel: u8) -> f64 {
    let normalized = f64::from(channel) / 255.0;
    if normalized <= 0.04045 {
        normalized / 12.92
    } else {
        ((normalized + 0.055) / 1.055).powf(2.4)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorToken {
    pub token_id: String,
    pub role: String,
    pub color: RgbaColor,
    pub allow_alpha: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContrastPairRule {
    pub rule_id: String,
    pub foreground_token: String,
    pub background_token: String,
    pub usage: TokenUsageKind,
    pub target_level: WcagTargetLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemePaletteSpec {
    pub theme_id: String,
    pub display_name: String,
    pub polarity: ThemePolarity,
    pub default_backdrop: RgbaColor,
    pub tokens: BTreeMap<String, ColorToken>,
    pub pair_rules: BTreeMap<String, ContrastPairRule>,
}

impl ThemePaletteSpec {
    pub fn new(
        theme_id: impl Into<String>,
        display_name: impl Into<String>,
        polarity: ThemePolarity,
        default_backdrop: RgbaColor,
    ) -> Self {
        Self {
            theme_id: theme_id.into(),
            display_name: display_name.into(),
            polarity,
            default_backdrop,
            tokens: BTreeMap::new(),
            pair_rules: BTreeMap::new(),
        }
    }

    pub fn insert_token(&mut self, token: ColorToken) -> Result<(), ValidatorError> {
        let id = token.token_id.trim();
        if id.is_empty() {
            return Err(ValidatorError::EmptyTokenId);
        }
        if self.tokens.contains_key(id) {
            return Err(ValidatorError::DuplicateTokenId(id.to_string()));
        }
        self.tokens.insert(id.to_string(), token);
        Ok(())
    }

    pub fn insert_rule(&mut self, rule: ContrastPairRule) -> Result<(), ValidatorError> {
        let id = rule.rule_id.trim();
        if id.is_empty() {
            return Err(ValidatorError::EmptyRuleId);
        }
        if self.pair_rules.contains_key(id) {
            return Err(ValidatorError::DuplicateRuleId(id.to_string()));
        }
        self.pair_rules.insert(id.to_string(), rule);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PairValidationOutcome {
    pub rule_id: String,
    pub foreground_token: String,
    pub background_token: String,
    pub usage: TokenUsageKind,
    pub target_level: WcagTargetLevel,
    pub achieved_ratio: f64,
    pub required_ratio: f64,
    pub achieved_level: WcagLevel,
    pub passed: bool,
    pub effective_foreground: RgbaColor,
    pub effective_background: RgbaColor,
    pub suggested_foreground: Option<RgbaColor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationReport {
    pub theme_id: String,
    pub polarity: ThemePolarity,
    pub total_rules: usize,
    pub passed_rules: usize,
    pub failed_rules: usize,
    pub decorative_rules: usize,
    pub minimum_ratio: f64,
    pub outcomes: BTreeMap<String, PairValidationOutcome>,
    pub failures: Vec<String>,
}

impl ValidationReport {
    pub fn is_compliant(&self) -> bool {
        self.failed_rules == 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatorError {
    EmptyThemeId,
    EmptyDisplayName,
    InvalidHexColor(String),
    EmptyTokenId,
    DuplicateTokenId(String),
    EmptyRuleId,
    DuplicateRuleId(String),
    MissingForegroundToken { rule_id: String, token_id: String },
    MissingBackgroundToken { rule_id: String, token_id: String },
    TransparentBackdropNotAllowed,
    InsufficientRuleCount { actual: usize, minimum: usize },
    DisallowedAlphaToken { token_id: String },
}

impl fmt::Display for ValidatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyThemeId => write!(f, "主题标识符不能为空"),
            Self::EmptyDisplayName => write!(f, "主题显示名称不能为空"),
            Self::InvalidHexColor(raw) => write!(f, "无效的十六进制颜色值：{raw}"),
            Self::EmptyTokenId => write!(f, "配色令牌标识符不能为空"),
            Self::DuplicateTokenId(id) => write!(f, "存在重复的配色令牌标识符：{id}"),
            Self::EmptyRuleId => write!(f, "对比度规则标识符不能为空"),
            Self::DuplicateRuleId(id) => write!(f, "存在重复的对比度规则标识符：{id}"),
            Self::MissingForegroundToken { rule_id, token_id } => {
                write!(f, "规则 {rule_id} 引用的前景令牌不存在：{token_id}")
            }
            Self::MissingBackgroundToken { rule_id, token_id } => {
                write!(f, "规则 {rule_id} 引用的背景令牌不存在：{token_id}")
            }
            Self::TransparentBackdropNotAllowed => write!(f, "主题默认底色必须为完全不透明颜色"),
            Self::InsufficientRuleCount { actual, minimum } => {
                write!(
                    f,
                    "对比度校验规则数量不足：当前 {actual} 条，至少需要 {minimum} 条"
                )
            }
            Self::DisallowedAlphaToken { token_id } => {
                write!(f, "严格模式下令牌 {token_id} 不允许使用半透明通道")
            }
        }
    }
}

impl std::error::Error for ValidatorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeContrastValidator {
    strict_alpha: bool,
    minimum_rules: usize,
}

impl Default for ThemeContrastValidator {
    fn default() -> Self {
        Self::new()
    }
}

impl ThemeContrastValidator {
    pub fn new() -> Self {
        Self {
            strict_alpha: false,
            minimum_rules: 1,
        }
    }

    pub fn with_strict_alpha(mut self, strict: bool) -> Self {
        self.strict_alpha = strict;
        self
    }

    pub fn with_minimum_rules(mut self, minimum: usize) -> Self {
        self.minimum_rules = minimum;
        self
    }

    pub fn required_ratio(usage: TokenUsageKind, target: WcagTargetLevel) -> f64 {
        match (usage, target) {
            (TokenUsageKind::Decorative, _) => 1.0,
            (TokenUsageKind::NormalText, WcagTargetLevel::Aa) => 4.5,
            (TokenUsageKind::NormalText, WcagTargetLevel::Aaa) => 7.0,
            (TokenUsageKind::LargeText, WcagTargetLevel::Aa) => 3.0,
            (TokenUsageKind::LargeText, WcagTargetLevel::Aaa) => 4.5,
            (TokenUsageKind::UiComponent, WcagTargetLevel::Aa) => 3.0,
            (TokenUsageKind::UiComponent, WcagTargetLevel::Aaa) => 3.0,
            (TokenUsageKind::MeterCritical, WcagTargetLevel::Aa) => 3.0,
            (TokenUsageKind::MeterCritical, WcagTargetLevel::Aaa) => 4.5,
            (TokenUsageKind::FocusIndicator, WcagTargetLevel::Aa) => 3.0,
            (TokenUsageKind::FocusIndicator, WcagTargetLevel::Aaa) => 4.5,
        }
    }

    pub fn classify_level(ratio: f64, usage: TokenUsageKind) -> WcagLevel {
        match usage {
            TokenUsageKind::Decorative => WcagLevel::Aaa,
            TokenUsageKind::NormalText => {
                if ratio >= 7.0 {
                    WcagLevel::Aaa
                } else if ratio >= 4.5 {
                    WcagLevel::Aa
                } else if ratio >= 3.0 {
                    WcagLevel::AaLarge
                } else {
                    WcagLevel::Fail
                }
            }
            TokenUsageKind::LargeText
            | TokenUsageKind::MeterCritical
            | TokenUsageKind::FocusIndicator => {
                if ratio >= 4.5 {
                    WcagLevel::Aaa
                } else if ratio >= 3.0 {
                    WcagLevel::Aa
                } else {
                    WcagLevel::Fail
                }
            }
            TokenUsageKind::UiComponent => {
                if ratio >= 3.0 {
                    WcagLevel::Aa
                } else {
                    WcagLevel::Fail
                }
            }
        }
    }

    pub fn suggest_accessible_foreground(
        foreground: RgbaColor,
        background: RgbaColor,
        min_ratio: f64,
    ) -> Option<RgbaColor> {
        if foreground.contrast_ratio_against(background) >= min_ratio {
            return Some(foreground);
        }
        let white = RgbaColor::from_rgb(255, 255, 255);
        let black = RgbaColor::from_rgb(0, 0, 0);
        let white_ratio = white.contrast_ratio_against(background);
        let black_ratio = black.contrast_ratio_against(background);
        let target = if white_ratio >= black_ratio {
            white
        } else {
            black
        };
        if target.contrast_ratio_against(background) < min_ratio {
            return None;
        }
        let base = RgbaColor::from_rgb(foreground.r, foreground.g, foreground.b);
        let mut low = 0.0_f64;
        let mut high = 1.0_f64;
        let mut best = target;
        for _ in 0..16 {
            let mid = (low + high) * 0.5;
            let candidate = lerp_rgb(base, target, mid);
            if candidate.contrast_ratio_against(background) >= min_ratio {
                best = candidate;
                high = mid;
            } else {
                low = mid;
            }
        }
        Some(best)
    }

    pub fn compute_polarity_consistency(
        spec: &ThemePaletteSpec,
        background_token_id: &str,
    ) -> Result<bool, ValidatorError> {
        let token = spec.tokens.get(background_token_id).ok_or_else(|| {
            ValidatorError::MissingBackgroundToken {
                rule_id: "polarity-check".to_string(),
                token_id: background_token_id.to_string(),
            }
        })?;
        let effective = token.color.composite_over(spec.default_backdrop);
        let lum = effective.relative_luminance();
        let consistent = match spec.polarity {
            ThemePolarity::Dark => lum <= 0.25,
            ThemePolarity::Light => lum >= 0.55,
            ThemePolarity::HighContrast => lum <= 0.12 || lum >= 0.85,
        };
        Ok(consistent)
    }

    pub fn collect_unused_tokens(spec: &ThemePaletteSpec) -> BTreeSet<String> {
        let mut used = BTreeSet::new();
        for rule in spec.pair_rules.values() {
            used.insert(rule.foreground_token.clone());
            used.insert(rule.background_token.clone());
        }
        spec.tokens
            .keys()
            .filter(|id| !used.contains(*id))
            .cloned()
            .collect()
    }

    pub fn validate(&self, spec: &ThemePaletteSpec) -> Result<ValidationReport, ValidatorError> {
        if spec.theme_id.trim().is_empty() {
            return Err(ValidatorError::EmptyThemeId);
        }
        if spec.display_name.trim().is_empty() {
            return Err(ValidatorError::EmptyDisplayName);
        }
        if spec.default_backdrop.a != 255 {
            return Err(ValidatorError::TransparentBackdropNotAllowed);
        }
        if spec.pair_rules.len() < self.minimum_rules {
            return Err(ValidatorError::InsufficientRuleCount {
                actual: spec.pair_rules.len(),
                minimum: self.minimum_rules,
            });
        }
        for token in spec.tokens.values() {
            if token.token_id.trim().is_empty() {
                return Err(ValidatorError::EmptyTokenId);
            }
            if (self.strict_alpha && token.color.a != 255)
                || (!token.allow_alpha && token.color.a != 255)
            {
                return Err(ValidatorError::DisallowedAlphaToken {
                    token_id: token.token_id.clone(),
                });
            }
        }

        let mut outcomes = BTreeMap::new();
        let mut failures = Vec::new();
        let mut passed_rules = 0usize;
        let mut failed_rules = 0usize;
        let mut decorative_rules = 0usize;
        let mut minimum_ratio = 21.0_f64;

        for (rule_key, rule) in &spec.pair_rules {
            let fg_token = spec.tokens.get(&rule.foreground_token).ok_or_else(|| {
                ValidatorError::MissingForegroundToken {
                    rule_id: rule.rule_id.clone(),
                    token_id: rule.foreground_token.clone(),
                }
            })?;
            let bg_token = spec.tokens.get(&rule.background_token).ok_or_else(|| {
                ValidatorError::MissingBackgroundToken {
                    rule_id: rule.rule_id.clone(),
                    token_id: rule.background_token.clone(),
                }
            })?;

            let effective_bg = bg_token.color.composite_over(spec.default_backdrop);
            let effective_fg = fg_token.color.composite_over(effective_bg);
            let achieved_ratio = effective_fg.contrast_ratio_against(effective_bg);
            let required_ratio = Self::required_ratio(rule.usage, rule.target_level);
            let achieved_level = Self::classify_level(achieved_ratio, rule.usage);

            let passed = if rule.usage == TokenUsageKind::Decorative {
                decorative_rules += 1;
                true
            } else {
                if achieved_ratio < minimum_ratio {
                    minimum_ratio = achieved_ratio;
                }
                achieved_ratio >= required_ratio
            };

            let suggested_foreground = if passed {
                None
            } else {
                Self::suggest_accessible_foreground(effective_fg, effective_bg, required_ratio)
            };

            if passed {
                passed_rules += 1;
            } else {
                failed_rules += 1;
                failures.push(format!(
                    "规则 {} 未通过对比度校验：前景 {} 与背景 {} 实测 {:.2}:1，低于要求的 {:.2}:1",
                    rule.rule_id,
                    rule.foreground_token,
                    rule.background_token,
                    achieved_ratio,
                    required_ratio
                ));
            }

            outcomes.insert(
                rule_key.clone(),
                PairValidationOutcome {
                    rule_id: rule.rule_id.clone(),
                    foreground_token: rule.foreground_token.clone(),
                    background_token: rule.background_token.clone(),
                    usage: rule.usage,
                    target_level: rule.target_level,
                    achieved_ratio,
                    required_ratio,
                    achieved_level,
                    passed,
                    effective_foreground: effective_fg,
                    effective_background: effective_bg,
                    suggested_foreground,
                },
            );
        }

        if passed_rules == decorative_rules {
            minimum_ratio = 21.0;
        }

        Ok(ValidationReport {
            theme_id: spec.theme_id.clone(),
            polarity: spec.polarity,
            total_rules: spec.pair_rules.len(),
            passed_rules,
            failed_rules,
            decorative_rules,
            minimum_ratio,
            outcomes,
            failures,
        })
    }
}

fn lerp_rgb(start: RgbaColor, end: RgbaColor, factor: f64) -> RgbaColor {
    let interpolate = |a: u8, b: u8| -> u8 {
        let a_f = f64::from(a);
        let b_f = f64::from(b);
        (a_f + (b_f - a_f) * factor).round().clamp(0.0, 255.0) as u8
    };
    RgbaColor {
        r: interpolate(start.r, end.r),
        g: interpolate(start.g, end.g),
        b: interpolate(start.b, end.b),
        a: 255,
    }
}

#[cfg(test)]
mod tests;
