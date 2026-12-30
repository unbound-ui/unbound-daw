use unbound_app::prelude::TextStyle;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TypographyRole {
    DisplayStage,
    PanelTitle,
    SectionTitle,
    Body,
    CaptionLabel,
    MicroReadout,
}

impl TypographyRole {
    pub const ALL: [Self; 6] = [
        Self::DisplayStage,
        Self::PanelTitle,
        Self::SectionTitle,
        Self::Body,
        Self::CaptionLabel,
        Self::MicroReadout,
    ];

    pub const fn font_size_px(self) -> f32 {
        match self {
            Self::DisplayStage => 18.0,
            Self::PanelTitle => 14.0,
            Self::SectionTitle => 13.0,
            Self::Body => 12.0,
            Self::CaptionLabel => 11.0,
            Self::MicroReadout => 10.5,
        }
    }

    pub const fn line_height_px(self) -> f32 {
        match self {
            Self::DisplayStage => 24.0,
            Self::PanelTitle => 20.0,
            Self::SectionTitle => 18.0,
            Self::Body => 17.0,
            Self::CaptionLabel => 15.0,
            Self::MicroReadout => 14.0,
        }
    }

    pub const fn font_weight(self) -> u16 {
        match self {
            Self::DisplayStage => 700,
            Self::PanelTitle | Self::SectionTitle => 600,
            Self::Body => 400,
            Self::CaptionLabel | Self::MicroReadout => 500,
        }
    }

    pub const fn requires_tabular_nums(self) -> bool {
        matches!(self, Self::MicroReadout)
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::DisplayStage => "主舞台标题",
            Self::PanelTitle => "面板主标题",
            Self::SectionTitle => "分区小标题",
            Self::Body => "正文内容",
            Self::CaptionLabel => "辅助标签",
            Self::MicroReadout => "微标数值",
        }
    }

    pub fn text_style(self) -> TextStyle {
        if self.requires_tabular_nums() {
            tabular_text_style(self)
        } else {
            let mut style = TextStyle::sized(self.font_size_px());
            style.line_height = self.line_height_px();
            style.weight = self.font_weight();
            style
        }
    }
}

pub fn text_style(role: TypographyRole) -> TextStyle {
    role.text_style()
}

pub fn tabular_text_style(role: TypographyRole) -> TextStyle {
    let mut style = TextStyle::monospace(role.font_size_px());
    style.line_height = role.line_height_px();
    style.weight = role.font_weight();
    style.letter_spacing = 0.0;
    style
}

pub fn format_db_tabular(value_db: f32) -> String {
    if !value_db.is_finite() || value_db <= -96.0 {
        return "-∞ dB".to_string();
    }
    if value_db.abs() < 0.05 {
        return "0.0 dB".to_string();
    }
    format!("{value_db:+.1} dB")
}

pub fn format_hz_tabular(freq_hz: f32) -> String {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return "0.0 Hz".to_string();
    }
    if freq_hz >= 1000.0 {
        format!("{:.2} kHz", freq_hz / 1000.0)
    } else {
        format!("{freq_hz:.1} Hz")
    }
}

pub fn format_lufs_tabular(lufs: f32) -> String {
    if !lufs.is_finite() || lufs <= -70.0 {
        return "-∞ LUFS".to_string();
    }
    format!("{lufs:.1} LUFS")
}

pub fn truncate_with_ellipsis(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let char_count = text.chars().count();
    if char_count <= max_chars {
        return text.to_string();
    }
    if max_chars == 1 {
        return "…".to_string();
    }
    let mut out = String::with_capacity(text.len());
    for ch in text.chars().take(max_chars - 1) {
        out.push(ch);
    }
    out.push('…');
    out
}
