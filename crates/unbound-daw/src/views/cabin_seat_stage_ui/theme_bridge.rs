use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

#[derive(Debug, Clone, Copy)]
pub struct CabinSeatStageThemeBridge {
    pub theme_id: DawThemeId,
    pub tokens: &'static StudioThemeTokens,
}

impl CabinSeatStageThemeBridge {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self { theme_id, tokens }
    }

    #[must_use]
    pub const fn transparent(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::NONE)
    }

    #[must_use]
    pub const fn canvas_bg(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    }

    #[must_use]
    pub const fn panel_bg(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::SURFACE)
    }

    #[must_use]
    pub const fn card_bg(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::SURFACE_RAISED)
    }

    #[must_use]
    pub const fn header_bg(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::HEADER_BG)
    }

    #[must_use]
    pub const fn border_subtle(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::OUTLINE)
    }

    #[must_use]
    pub const fn border_strong(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    }

    #[must_use]
    pub const fn card_border(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::CARD_BORDER)
    }

    #[must_use]
    pub const fn divider(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::DIVIDER)
    }

    #[must_use]
    pub const fn grid(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::GRID)
    }

    #[must_use]
    pub const fn text_primary(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::TEXT_PRIMARY)
    }

    #[must_use]
    pub const fn text_secondary(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::TEXT_SECONDARY)
    }

    #[must_use]
    pub const fn text_disabled(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::DISABLED)
    }

    #[must_use]
    pub const fn text_on_primary(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::ON_PRIMARY)
    }

    #[must_use]
    pub const fn accent(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::ACCENT)
    }

    #[must_use]
    pub const fn accent_soft(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::ACCENT_SOFT)
    }

    #[must_use]
    pub const fn primary(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::PRIMARY)
    }

    #[must_use]
    pub const fn selection(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::SELECTION)
    }

    #[must_use]
    pub const fn success(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::SUCCESS)
    }

    #[must_use]
    pub const fn success_soft(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::SUCCESS_SOFT)
    }

    #[must_use]
    pub const fn warning(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::WARNING)
    }

    #[must_use]
    pub const fn warning_soft(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::WARNING_SOFT)
    }

    #[must_use]
    pub const fn error(&self) -> Draw2dColor {
        Draw2dColor::Token(Token::ERROR)
    }

    #[must_use]
    pub fn isolation_color(&self, isolation_db: f32) -> Draw2dColor {
        if isolation_db >= 16.0 {
            self.success()
        } else if isolation_db >= 12.0 {
            self.warning()
        } else {
            self.error()
        }
    }

    #[must_use]
    pub fn token_accent_luminance_hint(&self) -> u32 {
        let p = self.tokens.accent.primary;
        u32::from(p.r) + u32::from(p.g) + u32::from(p.b)
    }
}
