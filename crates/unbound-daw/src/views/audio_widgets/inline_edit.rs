use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextInputDesc, TextStyle,
};
use unbound_ui::math::Rect;
use unbound_ui::widgets::text_input::ValidationState;

use crate::views::audio_widgets::AudioWidgetAction;
use crate::views::audio_widgets::copy::{
    COPY_ACC_INLINE_CANCEL, COPY_ACC_INLINE_COMMIT, COPY_ACC_INLINE_INPUT, COPY_INLINE_EDIT_CANCEL,
    COPY_INLINE_EDIT_COMMIT, COPY_INLINE_EDIT_EMPTY, COPY_INLINE_EDIT_INVALID,
    COPY_INLINE_EDIT_NON_FINITE, COPY_INLINE_EDIT_PLACEHOLDER, format_inline_out_of_range,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamUnit {
    Decibel,
    Hertz,
    Pan,
    Percent,
    Raw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineEditTarget {
    Knob,
    Fader,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InlineEditError {
    EmptyInput,
    InvalidFormat,
    NonFinite,
    OutOfRange {
        min: f64,
        max: f64,
        parsed: f64,
        unit: ParamUnit,
    },
}

impl InlineEditError {
    pub fn chinese_message(&self) -> String {
        match self {
            Self::EmptyInput => COPY_INLINE_EDIT_EMPTY.to_string(),
            Self::InvalidFormat => COPY_INLINE_EDIT_INVALID.to_string(),
            Self::NonFinite => COPY_INLINE_EDIT_NON_FINITE.to_string(),
            Self::OutOfRange { min, max, unit, .. } => {
                format_inline_out_of_range(*min, *max, *unit)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InlineNumericEditorState {
    pub active: bool,
    pub draft_text: String,
    pub last_error: Option<String>,
    pub last_committed_value: Option<f64>,
}

impl Default for InlineNumericEditorState {
    fn default() -> Self {
        Self::new()
    }
}

impl InlineNumericEditorState {
    pub fn new() -> Self {
        Self {
            active: false,
            draft_text: String::new(),
            last_error: None,
            last_committed_value: None,
        }
    }

    pub fn open(&mut self, initial_text: impl Into<String>) {
        self.active = true;
        self.draft_text = initial_text.into();
        self.last_error = None;
    }

    pub fn set_draft(&mut self, text: impl Into<String>) {
        self.draft_text = text.into();
    }

    pub fn cancel(&mut self) {
        self.active = false;
        self.draft_text.clear();
        self.last_error = None;
    }

    pub fn commit(
        &mut self,
        unit: ParamUnit,
        min_value: f64,
        max_value: f64,
    ) -> Result<f64, InlineEditError> {
        match parse_inline_param_value(&self.draft_text, unit, min_value, max_value) {
            Ok(parsed) => {
                self.active = false;
                self.draft_text.clear();
                self.last_error = None;
                self.last_committed_value = Some(parsed);
                Ok(parsed)
            }
            Err(err) => {
                self.active = false;
                self.draft_text.clear();
                self.last_error = Some(err.chinese_message());
                Err(err)
            }
        }
    }
}

pub fn parse_inline_param_value(
    raw: &str,
    unit: ParamUnit,
    min_value: f64,
    max_value: f64,
) -> Result<f64, InlineEditError> {
    if !min_value.is_finite() || !max_value.is_finite() || min_value > max_value {
        return Err(InlineEditError::NonFinite);
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(InlineEditError::EmptyInput);
    }

    let parsed = match unit {
        ParamUnit::Decibel => parse_decibel(trimmed, min_value)?,
        ParamUnit::Hertz => parse_hertz(trimmed)?,
        ParamUnit::Pan => parse_pan(trimmed)?,
        ParamUnit::Percent => parse_percent(trimmed, max_value)?,
        ParamUnit::Raw => parse_finite_number(trimmed)?,
    };

    if !parsed.is_finite() {
        return Err(InlineEditError::NonFinite);
    }
    if parsed < min_value - 1e-6 || parsed > max_value + 1e-6 {
        return Err(InlineEditError::OutOfRange {
            min: min_value,
            max: max_value,
            parsed,
            unit,
        });
    }

    Ok(parsed.clamp(min_value, max_value))
}

fn parse_finite_number(s: &str) -> Result<f64, InlineEditError> {
    let normalized = s.trim();
    let lower = normalized.to_ascii_lowercase();
    if lower == "nan" || lower == "inf" || lower == "+inf" || lower == "-inf" || lower == "infinity"
    {
        return Err(InlineEditError::NonFinite);
    }
    let val = normalized
        .parse::<f64>()
        .map_err(|_| InlineEditError::InvalidFormat)?;
    if !val.is_finite() {
        return Err(InlineEditError::NonFinite);
    }
    Ok(val)
}

fn parse_decibel(trimmed: &str, min_value: f64) -> Result<f64, InlineEditError> {
    let lower = trimmed.to_ascii_lowercase();
    let compact = lower.replace(' ', "");
    if compact == "-∞" || compact == "-∞db" || compact == "-inf" || compact == "-infdb" {
        return Ok(min_value);
    }
    let num_part = compact.strip_suffix("db").unwrap_or(&compact);
    parse_finite_number(num_part)
}

fn parse_hertz(trimmed: &str) -> Result<f64, InlineEditError> {
    let lower = trimmed.to_ascii_lowercase();
    let compact = lower.replace(' ', "");
    if let Some(khz_part) = compact.strip_suffix("khz") {
        let base = parse_finite_number(khz_part)?;
        return Ok(base * 1000.0);
    }
    if let Some(k_part) = compact.strip_suffix('k') {
        let base = parse_finite_number(k_part)?;
        return Ok(base * 1000.0);
    }
    let hz_part = compact.strip_suffix("hz").unwrap_or(&compact);
    parse_finite_number(hz_part)
}

fn parse_pan(trimmed: &str) -> Result<f64, InlineEditError> {
    let compact = trimmed.replace(' ', "");
    let upper = compact.to_ascii_uppercase();
    if upper == "C" || compact == "中" || compact == "中央" {
        return Ok(0.0);
    }
    if let Some(rest) = upper.strip_prefix('L') {
        let mag = parse_finite_number(rest)?;
        if !(0.0..=100.0).contains(&mag) {
            return Err(InlineEditError::OutOfRange {
                min: -1.0,
                max: 1.0,
                parsed: -(mag / 100.0),
                unit: ParamUnit::Pan,
            });
        }
        return Ok(-(mag / 100.0));
    }
    if let Some(rest) = compact.strip_prefix('左') {
        let mag = parse_finite_number(rest)?;
        if !(0.0..=100.0).contains(&mag) {
            return Err(InlineEditError::OutOfRange {
                min: -1.0,
                max: 1.0,
                parsed: -(mag / 100.0),
                unit: ParamUnit::Pan,
            });
        }
        return Ok(-(mag / 100.0));
    }
    if let Some(rest) = upper.strip_prefix('R') {
        let mag = parse_finite_number(rest)?;
        if !(0.0..=100.0).contains(&mag) {
            return Err(InlineEditError::OutOfRange {
                min: -1.0,
                max: 1.0,
                parsed: mag / 100.0,
                unit: ParamUnit::Pan,
            });
        }
        return Ok(mag / 100.0);
    }
    if let Some(rest) = compact.strip_prefix('右') {
        let mag = parse_finite_number(rest)?;
        if !(0.0..=100.0).contains(&mag) {
            return Err(InlineEditError::OutOfRange {
                min: -1.0,
                max: 1.0,
                parsed: mag / 100.0,
                unit: ParamUnit::Pan,
            });
        }
        return Ok(mag / 100.0);
    }
    let raw_num = parse_finite_number(&compact)?;
    if raw_num.abs() > 1.0 && raw_num.abs() <= 100.0 {
        Ok(raw_num / 100.0)
    } else {
        Ok(raw_num)
    }
}

fn parse_percent(trimmed: &str, max_value: f64) -> Result<f64, InlineEditError> {
    let compact = trimmed.replace(' ', "");
    if let Some(pct_part) = compact.strip_suffix('%') {
        let val = parse_finite_number(pct_part)?;
        if max_value <= 1.0 + 1e-6 {
            Ok(val / 100.0)
        } else {
            Ok(val)
        }
    } else {
        parse_finite_number(&compact)
    }
}

pub fn build_inline_numeric_editor(
    widget_id: u64,
    editor: &InlineNumericEditorState,
    width_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    build_inline_numeric_editor_for_target(
        widget_id,
        InlineEditTarget::Knob,
        editor,
        width_px,
        view,
    );
}

pub fn build_inline_numeric_editor_for_target(
    widget_id: u64,
    target: InlineEditTarget,
    editor: &InlineNumericEditorState,
    width_px: f32,
    view: &mut ViewBuilder<'_>,
) {
    let input_key = widget_id ^ 0x494E_4C49_4E45_0001;
    let commit_key = widget_id ^ 0x494E_4C49_4E45_0002;
    let cancel_key = widget_id ^ 0x494E_4C49_4E45_0003;
    let row_key = widget_id ^ 0x494E_4C49_4E45_0004;

    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::px(width_px.max(120.0)))
        .gap(4.0);
    view.container(row_key, row_desc, |row| {
        let validation = if editor.last_error.is_some() {
            ValidationState::Error
        } else {
            ValidationState::None
        };
        let input_desc = TextInputDesc::new(Rect::ZERO)
            .with_value(editor.draft_text.clone())
            .with_placeholder(COPY_INLINE_EDIT_PLACEHOLDER)
            .with_accessible_name(COPY_ACC_INLINE_INPUT)
            .with_validation(validation);
        row.text_input_sized(input_key, input_desc, (width_px - 76.0).max(56.0));
        row.declare_semantic(input_key, Role::TextInput, COPY_ACC_INLINE_INPUT);

        let commit_action = match target {
            InlineEditTarget::Knob => AudioWidgetAction::CommitKnobInlineEdit {
                widget_id,
                raw_text: editor.draft_text.clone(),
            },
            InlineEditTarget::Fader => AudioWidgetAction::CommitFaderInlineEdit {
                widget_id,
                raw_text: editor.draft_text.clone(),
            },
        };
        let commit_btn = ButtonDesc::new(Rect::ZERO, COPY_INLINE_EDIT_COMMIT)
            .with_variant(ButtonVariant::Primary)
            .compact()
            .with_accessible_name(COPY_ACC_INLINE_COMMIT);
        row.button_action(commit_key, commit_btn, commit_action);

        let cancel_action = match target {
            InlineEditTarget::Knob => AudioWidgetAction::CancelKnobInlineEdit { widget_id },
            InlineEditTarget::Fader => AudioWidgetAction::CancelFaderInlineEdit { widget_id },
        };
        let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_INLINE_EDIT_CANCEL)
            .with_variant(ButtonVariant::Subtle)
            .compact()
            .with_accessible_name(COPY_ACC_INLINE_CANCEL);
        row.button_action(cancel_key, cancel_btn, cancel_action);
    });

    if let Some(error_msg) = &editor.last_error {
        view.text(
            widget_id ^ 0x494E_4C49_4E45_0005,
            error_msg.clone(),
            TextStyle::sized(10.5),
        );
    }
}
