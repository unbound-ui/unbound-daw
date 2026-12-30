use crate::views::stage_mode::types::DestructiveStageCommand;

pub const UNLOCK_HOLD_DURATION_MS: u64 = 1_200;
pub const UNLOCK_HOLD_TOLERANCE_MS: u64 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageLockGuard {
    pub locked: bool,
    pub holding_unlock: bool,
    pub hold_elapsed_ms: u64,
    pub blocked_attempts: u32,
    pub last_blocked: Option<DestructiveStageCommand>,
}

impl Default for StageLockGuard {
    fn default() -> Self {
        Self {
            locked: true,
            holding_unlock: false,
            hold_elapsed_ms: 0,
            blocked_attempts: 0,
            last_blocked: None,
        }
    }
}

impl StageLockGuard {
    pub fn unlocked() -> Self {
        Self {
            locked: false,
            holding_unlock: false,
            hold_elapsed_ms: 0,
            blocked_attempts: 0,
            last_blocked: None,
        }
    }

    pub fn engage(&mut self) -> bool {
        if self.locked {
            return false;
        }
        self.locked = true;
        self.holding_unlock = false;
        self.hold_elapsed_ms = 0;
        true
    }

    pub fn begin_hold(&mut self) -> bool {
        if !self.locked {
            return false;
        }
        self.holding_unlock = true;
        self.hold_elapsed_ms = 0;
        true
    }

    pub fn tick_hold(&mut self, delta_ms: u64) -> bool {
        if !self.locked || !self.holding_unlock {
            return false;
        }
        self.hold_elapsed_ms = self.hold_elapsed_ms.saturating_add(delta_ms);
        if self.hold_elapsed_ms >= UNLOCK_HOLD_DURATION_MS {
            self.locked = false;
            self.holding_unlock = false;
            self.hold_elapsed_ms = 0;
            true
        } else {
            false
        }
    }

    pub fn cancel_hold(&mut self) -> bool {
        if !self.holding_unlock && self.hold_elapsed_ms == 0 {
            return false;
        }
        self.holding_unlock = false;
        self.hold_elapsed_ms = 0;
        true
    }

    pub fn force_unlock_shortcut(&mut self) -> bool {
        if !self.locked {
            return false;
        }
        self.locked = false;
        self.holding_unlock = false;
        self.hold_elapsed_ms = 0;
        true
    }

    pub fn hold_progress(&self) -> f32 {
        if !self.locked || !self.holding_unlock {
            return 0.0;
        }
        (self.hold_elapsed_ms as f32 / UNLOCK_HOLD_DURATION_MS as f32).clamp(0.0, 1.0)
    }

    pub fn guard_destructive(&mut self, cmd: DestructiveStageCommand) -> bool {
        if self.locked {
            self.blocked_attempts = self.blocked_attempts.saturating_add(1);
            self.last_blocked = Some(cmd);
            false
        } else {
            true
        }
    }
}
