#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarScopeMode {
    Off,
    SingleTrack,
    LockedGroup,
    AllUnlockedTracks,
}

impl ToolbarScopeMode {
    pub const ALL: [Self; 4] = [
        Self::Off,
        Self::SingleTrack,
        Self::LockedGroup,
        Self::AllUnlockedTracks,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarFadeShape {
    Linear,
    EqualPower,
    Logarithmic,
    Exponential,
    SCurve,
}

impl ToolbarFadeShape {
    pub const ALL: [Self; 5] = [
        Self::Linear,
        Self::EqualPower,
        Self::Logarithmic,
        Self::Exponential,
        Self::SCurve,
    ];
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleToolbarViewState {
    pub scope_mode: ToolbarScopeMode,
    pub fade_shape: ToolbarFadeShape,
    pub tension_normalized: f32,
    pub ripple_protected: bool,
    pub locked_clip_warning: bool,
    pub pending_undo_count: usize,
    pub active_theme_index: usize,
}

impl Default for RippleToolbarViewState {
    fn default() -> Self {
        Self {
            scope_mode: ToolbarScopeMode::SingleTrack,
            fade_shape: ToolbarFadeShape::EqualPower,
            tension_normalized: 0.5,
            ripple_protected: false,
            locked_clip_warning: false,
            pending_undo_count: 0,
            active_theme_index: 0,
        }
    }
}

impl RippleToolbarViewState {
    #[must_use]
    pub fn clamped_tension(&self) -> f32 {
        if self.tension_normalized.is_finite() {
            self.tension_normalized.clamp(0.0, 1.0)
        } else {
            0.5
        }
    }

    pub fn apply_action(&mut self, action: RippleToolbarAction) {
        match action {
            RippleToolbarAction::SelectScope(scope) => {
                self.scope_mode = scope;
            }
            RippleToolbarAction::SelectFadeShape(shape) => {
                self.fade_shape = shape;
            }
            RippleToolbarAction::AdjustTensionMillis(millis) => {
                let normalized = (millis as f32) / 1000.0;
                self.tension_normalized = if normalized.is_finite() {
                    normalized.clamp(0.0, 1.0)
                } else {
                    0.5
                };
            }
            RippleToolbarAction::ToggleProtection => {
                self.ripple_protected = !self.ripple_protected;
            }
            RippleToolbarAction::RequestUndo => {
                self.pending_undo_count = self.pending_undo_count.saturating_sub(1);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RippleToolbarAction {
    SelectScope(ToolbarScopeMode),
    SelectFadeShape(ToolbarFadeShape),
    AdjustTensionMillis(i32),
    ToggleProtection,
    RequestUndo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleToolbarRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl RippleToolbarRect {
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    #[must_use]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        if !px.is_finite()
            || !py.is_finite()
            || !self.x.is_finite()
            || !self.y.is_finite()
            || !self.width.is_finite()
            || !self.height.is_finite()
        {
            return false;
        }
        px >= self.x && px <= self.x + self.width && py >= self.y && py <= self.y + self.height
    }

    #[must_use]
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RippleToolbarRenderStats {
    pub primitive_count: usize,
    pub text_count: usize,
    pub button_count: usize,
    pub curve_sample_count: usize,
}
