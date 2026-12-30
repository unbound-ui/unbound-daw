use std::collections::BTreeSet;

use super::error::ExtensionSdkError;

pub const MAX_EXTENSION_PARAMS: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParamCurve {
    Linear,
    Logarithmic,
    Stepped,
    Toggle,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExtensionParamSpec {
    pub id: u32,
    pub slug: String,
    pub label_zh_cn: String,
    pub unit: String,
    pub min_value: f32,
    pub max_value: f32,
    pub default_value: f32,
    pub curve: ParamCurve,
    pub automatable: bool,
}

pub fn validate_param_specs(specs: &[ExtensionParamSpec]) -> Result<(), ExtensionSdkError> {
    if specs.len() > MAX_EXTENSION_PARAMS {
        return Err(ExtensionSdkError::TooManyParams {
            count: specs.len(),
            max: MAX_EXTENSION_PARAMS,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut seen_slugs = BTreeSet::new();

    for spec in specs {
        if !seen_ids.insert(spec.id) {
            return Err(ExtensionSdkError::DuplicateParamId(spec.id));
        }

        let trimmed_slug = spec.slug.trim();
        if trimmed_slug.is_empty() {
            return Err(ExtensionSdkError::EmptyParamSlug(spec.id));
        }
        if !seen_slugs.insert(trimmed_slug) {
            return Err(ExtensionSdkError::DuplicateParamSlug(
                trimmed_slug.to_string(),
            ));
        }

        if spec.label_zh_cn.trim().is_empty() {
            return Err(ExtensionSdkError::EmptyParamLabel(spec.id));
        }

        if !spec.min_value.is_finite()
            || !spec.max_value.is_finite()
            || !spec.default_value.is_finite()
        {
            return Err(ExtensionSdkError::NonFiniteParamBound { param_id: spec.id });
        }

        if spec.min_value >= spec.max_value {
            return Err(ExtensionSdkError::InvalidParamRange { param_id: spec.id });
        }

        if matches!(spec.curve, ParamCurve::Logarithmic) && spec.min_value <= 0.0 {
            return Err(ExtensionSdkError::InvalidLogRange { param_id: spec.id });
        }

        if spec.default_value < spec.min_value || spec.default_value > spec.max_value {
            return Err(ExtensionSdkError::DefaultOutOfRange { param_id: spec.id });
        }
    }

    Ok(())
}

pub fn normalize_param_value(spec: &ExtensionParamSpec, value: f32) -> f32 {
    if !value.is_finite() || !spec.min_value.is_finite() || !spec.max_value.is_finite() {
        return 0.0;
    }
    if spec.max_value <= spec.min_value {
        return 0.0;
    }
    let clamped = value.clamp(spec.min_value, spec.max_value);
    match spec.curve {
        ParamCurve::Linear | ParamCurve::Stepped => {
            ((clamped - spec.min_value) / (spec.max_value - spec.min_value)).clamp(0.0, 1.0)
        }
        ParamCurve::Logarithmic => {
            if spec.min_value <= 0.0 {
                return 0.0;
            }
            let ratio = spec.max_value / spec.min_value;
            let ln_ratio = ratio.ln();
            if ln_ratio <= 0.0 || !ln_ratio.is_finite() {
                return 0.0;
            }
            ((clamped / spec.min_value).ln() / ln_ratio).clamp(0.0, 1.0)
        }
        ParamCurve::Toggle => {
            let midpoint = spec.min_value + (spec.max_value - spec.min_value) * 0.5;
            if clamped >= midpoint { 1.0 } else { 0.0 }
        }
    }
}

pub fn denormalize_param_value(spec: &ExtensionParamSpec, normalized: f32) -> f32 {
    if !spec.min_value.is_finite() || !spec.max_value.is_finite() {
        return 0.0;
    }
    if spec.max_value <= spec.min_value {
        return spec.min_value;
    }
    let t = if normalized.is_finite() {
        normalized.clamp(0.0, 1.0)
    } else {
        0.0
    };
    match spec.curve {
        ParamCurve::Linear => spec.min_value + t * (spec.max_value - spec.min_value),
        ParamCurve::Logarithmic => {
            if spec.min_value <= 0.0 {
                return spec.min_value;
            }
            let value = spec.min_value * (spec.max_value / spec.min_value).powf(t);
            value.clamp(spec.min_value, spec.max_value)
        }
        ParamCurve::Stepped => {
            let raw = spec.min_value + t * (spec.max_value - spec.min_value);
            raw.round().clamp(spec.min_value, spec.max_value)
        }
        ParamCurve::Toggle => {
            if t >= 0.5 {
                spec.max_value
            } else {
                spec.min_value
            }
        }
    }
}
