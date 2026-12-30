pub const ELLIPSIS_STR: &str = "…";

#[derive(Debug, Clone, PartialEq)]
pub struct TruncatedLabel {
    pub display_text: String,
    pub full_tooltip: String,
    pub was_truncated: bool,
    pub estimated_width_px: f32,
}

#[must_use]
pub fn is_east_asian_wide(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x1100..=0x115F
            | 0x2E80..=0x303E
            | 0x3041..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA960..=0xA97C
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE10..=0xFE19
            | 0xFE30..=0xFE6F
            | 0xFF01..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x20000..=0x2FFFD
    )
}

#[must_use]
pub fn char_visual_width_units(ch: char) -> f32 {
    if is_east_asian_wide(ch) {
        1.0
    } else if ch == '…' {
        0.72
    } else if ch.is_whitespace() {
        0.30
    } else if matches!(
        ch,
        'i' | 'l' | 'I' | '1' | '.' | ',' | ':' | ';' | '|' | '!'
    ) {
        0.36
    } else if matches!(ch, 'W' | 'M' | 'w' | 'm' | '%' | '@' | '×') {
        0.72
    } else if ch.is_ascii() {
        0.56
    } else {
        0.85
    }
}

#[must_use]
pub fn estimate_text_width_px(text: &str, font_size_px: f32) -> f32 {
    let font = if font_size_px.is_finite() && font_size_px > 0.0 {
        font_size_px
    } else {
        12.0
    };
    let units: f32 = text.chars().map(char_visual_width_units).sum();
    units * font
}

#[must_use]
pub fn truncate_cjk_safe(text: &str, max_width_px: f32, font_size_px: f32) -> TruncatedLabel {
    let font = if font_size_px.is_finite() && font_size_px > 0.0 {
        font_size_px
    } else {
        12.0
    };
    let budget = if max_width_px.is_finite() && max_width_px > 0.0 {
        max_width_px
    } else {
        0.0
    };
    let full_width = estimate_text_width_px(text, font);
    if full_width <= budget + 0.01 {
        return TruncatedLabel {
            display_text: text.to_string(),
            full_tooltip: text.to_string(),
            was_truncated: false,
            estimated_width_px: full_width,
        };
    }

    let ellipsis_width = estimate_text_width_px(ELLIPSIS_STR, font);
    if budget < ellipsis_width {
        return TruncatedLabel {
            display_text: String::new(),
            full_tooltip: text.to_string(),
            was_truncated: !text.is_empty(),
            estimated_width_px: 0.0,
        };
    }

    let content_budget = (budget - ellipsis_width).max(0.0);
    let mut kept = String::new();
    let mut acc_width = 0.0_f32;
    for ch in text.chars() {
        let ch_w = char_visual_width_units(ch) * font;
        if acc_width + ch_w > content_budget + 0.01 {
            break;
        }
        kept.push(ch);
        acc_width += ch_w;
    }
    kept.push_str(ELLIPSIS_STR);
    let final_width = acc_width + ellipsis_width;
    TruncatedLabel {
        display_text: kept,
        full_tooltip: text.to_string(),
        was_truncated: true,
        estimated_width_px: final_width,
    }
}
