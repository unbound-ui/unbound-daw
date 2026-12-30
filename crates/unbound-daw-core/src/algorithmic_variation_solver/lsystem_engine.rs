const MAX_TURTLE_STACK_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LSystemTurtleEvent {
    pub step_offset_ticks: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub accented: bool,
}

#[derive(Debug, Clone, Copy)]
struct TurtleState {
    cursor_ticks: u64,
    pitch: i32,
    duration_ticks: u64,
    velocity: u8,
}

pub fn expand_lsystem(
    axiom: &str,
    rules: &[super::LSystemRuleInput],
    depth: usize,
) -> Result<String, super::SolverError> {
    if rules.len() > super::MAX_LSYSTEM_RULES {
        return Err(super::SolverError::InvalidRuleCount {
            count: rules.len(),
            max: super::MAX_LSYSTEM_RULES,
        });
    }

    let clamped_depth = depth.clamp(1, super::MAX_LSYSTEM_DEPTH);
    let mut rule_map = std::collections::BTreeMap::new();
    for rule in rules {
        if rule.enabled {
            rule_map.insert(rule.predecessor, rule.successor.as_str());
        }
    }

    let mut current: String = axiom
        .chars()
        .take(super::MAX_LSYSTEM_EXPANDED_SYMBOLS)
        .collect();

    for _ in 0..clamped_depth {
        let mut next =
            String::with_capacity(current.len().min(super::MAX_LSYSTEM_EXPANDED_SYMBOLS));
        let mut emitted = 0usize;
        for ch in current.chars() {
            if emitted >= super::MAX_LSYSTEM_EXPANDED_SYMBOLS {
                break;
            }
            if let Some(replacement) = rule_map.get(&ch) {
                for rch in replacement.chars() {
                    if emitted >= super::MAX_LSYSTEM_EXPANDED_SYMBOLS {
                        break;
                    }
                    next.push(rch);
                    emitted += 1;
                }
            } else {
                next.push(ch);
                emitted += 1;
            }
        }
        current = next;
    }

    Ok(current)
}

pub fn interpret_lsystem(
    expanded: &str,
    config: &super::LSystemInput,
    min_pitch: u8,
    max_pitch: u8,
) -> Vec<LSystemTurtleEvent> {
    let low = min_pitch.min(max_pitch).min(127);
    let high = min_pitch.max(max_pitch).min(127);
    let max_duration = crate::timebase::PPQ.saturating_mul(16);
    let initial_duration = config.base_duration_ticks.clamp(15, max_duration);
    let mut state = TurtleState {
        cursor_ticks: 0,
        pitch: i32::from(config.base_pitch.clamp(low, high)),
        duration_ticks: initial_duration,
        velocity: config.base_velocity.clamp(1, 127),
    };
    let mut stack: Vec<TurtleState> = Vec::new();
    let mut events: Vec<LSystemTurtleEvent> = Vec::new();
    let mut accent_next = false;

    for ch in expanded.chars() {
        match ch {
            'F' => {
                let vel = if accent_next {
                    state.velocity.saturating_add(config.accent_boost).min(127)
                } else {
                    state.velocity
                };
                let pitch = super::harmony_humanizer::fold_pitch_into_range(state.pitch, low, high);
                events.push(LSystemTurtleEvent {
                    step_offset_ticks: state.cursor_ticks,
                    duration_ticks: state.duration_ticks.clamp(15, max_duration),
                    pitch,
                    velocity: vel.clamp(1, 127),
                    accented: accent_next,
                });
                state.cursor_ticks = state.cursor_ticks.saturating_add(state.duration_ticks);
                accent_next = false;
            }
            '.' => {
                state.cursor_ticks = state.cursor_ticks.saturating_add(state.duration_ticks);
                accent_next = false;
            }
            '+' => {
                state.pitch = state.pitch.saturating_add(i32::from(config.step_semitones));
            }
            '-' => {
                state.pitch = state.pitch.saturating_sub(i32::from(config.step_semitones));
            }
            '>' => {
                state.duration_ticks = state.duration_ticks.saturating_mul(2).min(max_duration);
            }
            '<' => {
                state.duration_ticks = (state.duration_ticks / 2).max(15);
            }
            '!' => {
                accent_next = true;
            }
            '[' => {
                if stack.len() < MAX_TURTLE_STACK_DEPTH {
                    stack.push(state);
                }
            }
            ']' => {
                if let Some(restored) = stack.pop() {
                    state = restored;
                }
            }
            _ => {}
        }
    }

    events
}
