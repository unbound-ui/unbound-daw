use crate::snapshot_recovery::DeltaOp;

use super::{DEFAULT_MAX_DELTA_OPS, RecoveryGuardError};

pub fn check_json_bytes_depth(bytes: &[u8], max_depth: usize) -> Result<usize, RecoveryGuardError> {
    let mut in_string = false;
    let mut escaped = false;
    let mut depth = 0_usize;
    let mut max_seen = 0_usize;

    for &byte in bytes {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => {
                in_string = true;
            }
            b'{' | b'[' => {
                depth = depth.saturating_add(1);
                if depth > max_depth {
                    return Err(RecoveryGuardError::JsonDepthExceeded { depth, max_depth });
                }
                if depth > max_seen {
                    max_seen = depth;
                }
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
            }
            _ => {}
        }
    }

    Ok(max_seen)
}

pub fn check_json_value_depth(
    value: &serde_json::Value,
    max_depth: usize,
) -> Result<usize, RecoveryGuardError> {
    let mut stack: Vec<(&serde_json::Value, usize)> = vec![(value, 0)];
    let mut max_seen = 0_usize;

    while let Some((current, depth)) = stack.pop() {
        match current {
            serde_json::Value::Object(map) => {
                let next_depth = depth.saturating_add(1);
                if next_depth > max_depth {
                    return Err(RecoveryGuardError::JsonDepthExceeded {
                        depth: next_depth,
                        max_depth,
                    });
                }
                if next_depth > max_seen {
                    max_seen = next_depth;
                }
                for child in map.values() {
                    stack.push((child, next_depth));
                }
            }
            serde_json::Value::Array(items) => {
                let next_depth = depth.saturating_add(1);
                if next_depth > max_depth {
                    return Err(RecoveryGuardError::JsonDepthExceeded {
                        depth: next_depth,
                        max_depth,
                    });
                }
                if next_depth > max_seen {
                    max_seen = next_depth;
                }
                for child in items {
                    stack.push((child, next_depth));
                }
            }
            _ => {}
        }
    }

    Ok(max_seen)
}

pub fn check_delta_ops_depth(
    ops: &[DeltaOp],
    max_depth: usize,
) -> Result<usize, RecoveryGuardError> {
    if ops.len() > DEFAULT_MAX_DELTA_OPS {
        return Err(RecoveryGuardError::DeltaOpCountExceeded {
            count: ops.len(),
            max_ops: DEFAULT_MAX_DELTA_OPS,
        });
    }

    let mut max_seen = 0_usize;
    for op in ops {
        match op {
            DeltaOp::Set { path, value } => {
                if path.len() > max_depth {
                    return Err(RecoveryGuardError::DeltaDepthExceeded {
                        depth: path.len(),
                        max_depth,
                    });
                }
                let remaining = max_depth.saturating_sub(path.len());
                let value_depth = check_json_value_depth(value, remaining).map_err(|_| {
                    RecoveryGuardError::DeltaDepthExceeded {
                        depth: max_depth.saturating_add(1),
                        max_depth,
                    }
                })?;
                let total = path.len().saturating_add(value_depth);
                if total > max_seen {
                    max_seen = total;
                }
            }
            DeltaOp::Remove { path } => {
                if path.len() > max_depth {
                    return Err(RecoveryGuardError::DeltaDepthExceeded {
                        depth: path.len(),
                        max_depth,
                    });
                }
                if path.len() > max_seen {
                    max_seen = path.len();
                }
            }
        }
    }

    Ok(max_seen)
}
