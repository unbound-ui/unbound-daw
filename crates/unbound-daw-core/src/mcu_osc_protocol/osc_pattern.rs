use super::error::OscPatternError;

pub const MAX_OSC_PATTERN_LEN: usize = 512;
pub const MAX_OSC_BRACE_NESTING: usize = 16;
pub const MAX_OSC_NFA_STATES: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Eq)]
enum NfaState {
    Literal {
        ch: char,
        next: usize,
    },
    AnyNonSlash {
        next: usize,
    },
    CharClass {
        negated: bool,
        ranges: Vec<(char, char)>,
        next: usize,
    },
    Epsilon {
        next: usize,
    },
    Split {
        out1: usize,
        out2: usize,
    },
    Match,
}

#[derive(Debug, Clone)]
struct Fragment {
    start: usize,
    end: usize,
}

#[derive(Debug, Clone)]
struct BraceFrame {
    open_byte_idx: usize,
    outer_seq: Option<Fragment>,
    alternatives: Vec<Option<Fragment>>,
}

#[derive(Debug, Clone)]
pub struct OscAddressMatcher {
    states: Vec<NfaState>,
    start: usize,
}

impl OscAddressMatcher {
    pub fn compile(pattern: &str) -> Result<Self, OscPatternError> {
        if pattern.is_empty() {
            return Err(OscPatternError::EmptyPattern);
        }
        if pattern.len() > MAX_OSC_PATTERN_LEN {
            return Err(OscPatternError::PatternTooLong {
                max: MAX_OSC_PATTERN_LEN,
                actual: pattern.len(),
            });
        }
        if !pattern.starts_with('/') {
            return Err(OscPatternError::MissingLeadingSlash);
        }
        if pattern.as_bytes().contains(&0) {
            return Err(OscPatternError::InteriorNulByte);
        }

        let chars: Vec<(usize, char)> = pattern.char_indices().collect();
        let mut states: Vec<NfaState> = Vec::with_capacity(chars.len() * 2 + 4);
        let mut current_seq: Option<Fragment> = None;
        let mut brace_stack: Vec<BraceFrame> = Vec::new();
        let mut idx = 0usize;

        while idx < chars.len() {
            let (byte_pos, ch) = chars[idx];
            match ch {
                '*' => {
                    let any_state = push_state(&mut states, NfaState::AnyNonSlash { next: 0 })?;
                    let split_state = push_state(
                        &mut states,
                        NfaState::Split {
                            out1: any_state,
                            out2: 0,
                        },
                    )?;
                    let end_state = push_state(&mut states, NfaState::Epsilon { next: 0 })?;
                    if let Some(NfaState::AnyNonSlash { next }) = states.get_mut(any_state) {
                        *next = split_state;
                    }
                    if let Some(NfaState::Split { out2, .. }) = states.get_mut(split_state) {
                        *out2 = end_state;
                    }
                    let frag = Fragment {
                        start: split_state,
                        end: end_state,
                    };
                    current_seq = Some(concat_fragment(&mut states, current_seq, frag));
                    idx += 1;
                }
                '?' => {
                    let end_state = push_state(&mut states, NfaState::Epsilon { next: 0 })?;
                    let any_state =
                        push_state(&mut states, NfaState::AnyNonSlash { next: end_state })?;
                    let frag = Fragment {
                        start: any_state,
                        end: end_state,
                    };
                    current_seq = Some(concat_fragment(&mut states, current_seq, frag));
                    idx += 1;
                }
                '[' => {
                    let parsed = parse_char_class(&chars, idx, byte_pos)?;
                    let end_state = push_state(&mut states, NfaState::Epsilon { next: 0 })?;
                    let class_state = push_state(
                        &mut states,
                        NfaState::CharClass {
                            negated: parsed.negated,
                            ranges: parsed.ranges,
                            next: end_state,
                        },
                    )?;
                    let frag = Fragment {
                        start: class_state,
                        end: end_state,
                    };
                    current_seq = Some(concat_fragment(&mut states, current_seq, frag));
                    idx = parsed.next_idx;
                }
                '{' => {
                    if brace_stack.len() >= MAX_OSC_BRACE_NESTING {
                        return Err(OscPatternError::BraceNestingExceeded(MAX_OSC_BRACE_NESTING));
                    }
                    brace_stack.push(BraceFrame {
                        open_byte_idx: byte_pos,
                        outer_seq: current_seq.take(),
                        alternatives: Vec::new(),
                    });
                    idx += 1;
                }
                ',' if !brace_stack.is_empty() => {
                    if let Some(frame) = brace_stack.last_mut() {
                        frame.alternatives.push(current_seq.take());
                    }
                    idx += 1;
                }
                '}' => {
                    let Some(mut frame) = brace_stack.pop() else {
                        return Err(OscPatternError::UnmatchedClosingBrace(byte_pos));
                    };
                    frame.alternatives.push(current_seq.take());
                    let group_frag = build_alternation(&mut states, frame.alternatives)?;
                    current_seq = Some(concat_fragment(&mut states, frame.outer_seq, group_frag));
                    idx += 1;
                }
                lit => {
                    let end_state = push_state(&mut states, NfaState::Epsilon { next: 0 })?;
                    let lit_state = push_state(
                        &mut states,
                        NfaState::Literal {
                            ch: lit,
                            next: end_state,
                        },
                    )?;
                    let frag = Fragment {
                        start: lit_state,
                        end: end_state,
                    };
                    current_seq = Some(concat_fragment(&mut states, current_seq, frag));
                    idx += 1;
                }
            }
        }

        if let Some(unclosed) = brace_stack.last() {
            return Err(OscPatternError::UnclosedBraceGroup(unclosed.open_byte_idx));
        }

        let match_state = push_state(&mut states, NfaState::Match)?;
        let start = if let Some(seq) = current_seq {
            patch_epsilon(&mut states, seq.end, match_state);
            seq.start
        } else {
            match_state
        };

        Ok(Self { states, start })
    }

    pub fn is_match(&self, address: &str) -> bool {
        if address.is_empty() || !address.starts_with('/') {
            return false;
        }
        let state_count = self.states.len();
        let mut current = Vec::with_capacity(state_count);
        let mut next = Vec::with_capacity(state_count);
        let mut visited = vec![false; state_count];
        let mut work_stack = Vec::with_capacity(state_count);

        add_epsilon_closure(
            &self.states,
            self.start,
            &mut current,
            &mut visited,
            &mut work_stack,
        );

        for ch in address.chars() {
            next.clear();
            visited.fill(false);
            for &state_id in &current {
                let Some(state) = self.states.get(state_id) else {
                    continue;
                };
                match state {
                    NfaState::Literal {
                        ch: expected,
                        next: target,
                    } if *expected == ch => {
                        add_epsilon_closure(
                            &self.states,
                            *target,
                            &mut next,
                            &mut visited,
                            &mut work_stack,
                        );
                    }
                    NfaState::AnyNonSlash { next: target } if ch != '/' => {
                        add_epsilon_closure(
                            &self.states,
                            *target,
                            &mut next,
                            &mut visited,
                            &mut work_stack,
                        );
                    }
                    NfaState::CharClass {
                        negated,
                        ranges,
                        next: target,
                    } if ch != '/' => {
                        let matched_range = ranges.iter().any(|&(lo, hi)| ch >= lo && ch <= hi);
                        let ok = if *negated {
                            !matched_range
                        } else {
                            matched_range
                        };
                        if ok {
                            add_epsilon_closure(
                                &self.states,
                                *target,
                                &mut next,
                                &mut visited,
                                &mut work_stack,
                            );
                        }
                    }
                    _ => {}
                }
            }
            std::mem::swap(&mut current, &mut next);
            if current.is_empty() {
                return false;
            }
        }

        current
            .iter()
            .any(|&id| matches!(self.states.get(id), Some(NfaState::Match)))
    }
}

pub fn osc_address_matches(pattern: &str, address: &str) -> Result<bool, OscPatternError> {
    let matcher = OscAddressMatcher::compile(pattern)?;
    Ok(matcher.is_match(address))
}

fn push_state(states: &mut Vec<NfaState>, state: NfaState) -> Result<usize, OscPatternError> {
    if states.len() >= MAX_OSC_NFA_STATES {
        return Err(OscPatternError::PatternTooComplex(MAX_OSC_NFA_STATES));
    }
    let id = states.len();
    states.push(state);
    Ok(id)
}

fn patch_epsilon(states: &mut [NfaState], state_id: usize, target: usize) {
    if let Some(NfaState::Epsilon { next }) = states.get_mut(state_id) {
        *next = target;
    }
}

fn concat_fragment(states: &mut [NfaState], left: Option<Fragment>, right: Fragment) -> Fragment {
    match left {
        Some(l) => {
            patch_epsilon(states, l.end, right.start);
            Fragment {
                start: l.start,
                end: right.end,
            }
        }
        None => right,
    }
}

fn build_alternation(
    states: &mut Vec<NfaState>,
    alternatives: Vec<Option<Fragment>>,
) -> Result<Fragment, OscPatternError> {
    let join_end = push_state(states, NfaState::Epsilon { next: 0 })?;
    let mut entry_points = Vec::with_capacity(alternatives.len());
    for alt in alternatives {
        match alt {
            Some(frag) => {
                patch_epsilon(states, frag.end, join_end);
                entry_points.push(frag.start);
            }
            None => {
                let empty = push_state(states, NfaState::Epsilon { next: join_end })?;
                entry_points.push(empty);
            }
        }
    }

    let mut iter = entry_points.into_iter();
    let Some(mut acc) = iter.next() else {
        return Ok(Fragment {
            start: join_end,
            end: join_end,
        });
    };
    for next_entry in iter {
        let split = push_state(
            states,
            NfaState::Split {
                out1: acc,
                out2: next_entry,
            },
        )?;
        acc = split;
    }
    Ok(Fragment {
        start: acc,
        end: join_end,
    })
}

struct ParsedCharClass {
    negated: bool,
    ranges: Vec<(char, char)>,
    next_idx: usize,
}

fn parse_char_class(
    chars: &[(usize, char)],
    open_idx: usize,
    open_byte_pos: usize,
) -> Result<ParsedCharClass, OscPatternError> {
    let mut idx = open_idx + 1;
    if idx >= chars.len() {
        return Err(OscPatternError::UnclosedCharClass(open_byte_pos));
    }
    let negated = if chars[idx].1 == '!' {
        idx += 1;
        true
    } else {
        false
    };
    let mut ranges = Vec::new();
    while idx < chars.len() {
        let c = chars[idx].1;
        if c == ']' {
            if ranges.is_empty() {
                return Err(OscPatternError::EmptyCharClass(open_byte_pos));
            }
            return Ok(ParsedCharClass {
                negated,
                ranges,
                next_idx: idx + 1,
            });
        }
        if idx + 2 < chars.len() && chars[idx + 1].1 == '-' && chars[idx + 2].1 != ']' {
            let end_c = chars[idx + 2].1;
            if c > end_c {
                return Err(OscPatternError::InvalidCharRange {
                    start: c,
                    end: end_c,
                });
            }
            ranges.push((c, end_c));
            idx += 3;
        } else {
            ranges.push((c, c));
            idx += 1;
        }
    }
    Err(OscPatternError::UnclosedCharClass(open_byte_pos))
}

fn add_epsilon_closure(
    states: &[NfaState],
    start: usize,
    out: &mut Vec<usize>,
    visited: &mut [bool],
    work_stack: &mut Vec<usize>,
) {
    work_stack.clear();
    work_stack.push(start);
    while let Some(id) = work_stack.pop() {
        let Some(flag) = visited.get_mut(id) else {
            continue;
        };
        if *flag {
            continue;
        }
        *flag = true;
        match states.get(id) {
            Some(NfaState::Epsilon { next }) => {
                work_stack.push(*next);
            }
            Some(NfaState::Split { out1, out2 }) => {
                work_stack.push(*out2);
                work_stack.push(*out1);
            }
            Some(_) => {
                out.push(id);
            }
            None => {}
        }
    }
}
