use std::collections::BTreeSet;

use crate::edl_aaf_interchange_model::edl_codec::validate_document_integrity;
use crate::edl_aaf_interchange_model::error::InterchangeError;
use crate::edl_aaf_interchange_model::types::{
    ConformChangeKind, ConformDiffItem, ConformDiffReport, EditEventNumber, InterchangeDocument,
};

fn saturating_delta_i64(new_val: u64, old_val: u64) -> i64 {
    let diff = i128::from(new_val) - i128::from(old_val);
    if diff > i128::from(i64::MAX) {
        i64::MAX
    } else if diff < i128::from(i64::MIN) {
        i64::MIN
    } else {
        diff as i64
    }
}

pub fn compute_conform_diff(
    baseline: &InterchangeDocument,
    updated: &InterchangeDocument,
) -> Result<ConformDiffReport, InterchangeError> {
    validate_document_integrity(baseline)?;
    validate_document_integrity(updated)?;

    let mut all_ids: BTreeSet<EditEventNumber> = BTreeSet::new();
    for id in baseline.events.keys() {
        all_ids.insert(*id);
    }
    for id in updated.events.keys() {
        all_ids.insert(*id);
    }

    let mut added_count: usize = 0;
    let mut removed_count: usize = 0;
    let mut slipped_count: usize = 0;
    let mut shifted_count: usize = 0;
    let mut retimed_count: usize = 0;
    let mut items: Vec<ConformDiffItem> = Vec::new();

    for event_no in all_ids {
        match (baseline.events.get(&event_no), updated.events.get(&event_no)) {
            (None, Some(new_ev)) => {
                added_count += 1;
                items.push(ConformDiffItem {
                    event_no,
                    clip_name: new_ev.clip_name.clone(),
                    kind: ConformChangeKind::Added,
                });
            }
            (Some(old_ev), None) => {
                removed_count += 1;
                items.push(ConformDiffItem {
                    event_no,
                    clip_name: old_ev.clip_name.clone(),
                    kind: ConformChangeKind::Removed,
                });
            }
            (Some(old_ev), Some(new_ev)) => {
                let clip_name = if new_ev.clip_name.is_empty() {
                    old_ev.clip_name.clone()
                } else {
                    new_ev.clip_name.clone()
                };
                let old_len = old_ev.rec_out_frames.saturating_sub(old_ev.rec_in_frames);
                let new_len = new_ev.rec_out_frames.saturating_sub(new_ev.rec_in_frames);
                if old_len != new_len {
                    retimed_count += 1;
                    items.push(ConformDiffItem {
                        event_no,
                        clip_name: clip_name.clone(),
                        kind: ConformChangeKind::Retimed {
                            old_len_frames: old_len,
                            new_len_frames: new_len,
                        },
                    });
                }
                let delta_rec = saturating_delta_i64(new_ev.rec_in_frames, old_ev.rec_in_frames);
                if delta_rec != 0 {
                    shifted_count += 1;
                    items.push(ConformDiffItem {
                        event_no,
                        clip_name: clip_name.clone(),
                        kind: ConformChangeKind::Shifted {
                            delta_rec_frames: delta_rec,
                        },
                    });
                }
                let delta_src = saturating_delta_i64(new_ev.src_in_frames, old_ev.src_in_frames);
                if delta_src != 0 {
                    slipped_count += 1;
                    items.push(ConformDiffItem {
                        event_no,
                        clip_name,
                        kind: ConformChangeKind::Slipped {
                            delta_src_frames: delta_src,
                        },
                    });
                }
            }
            (None, None) => {}
        }
    }

    Ok(ConformDiffReport {
        added_count,
        removed_count,
        slipped_count,
        shifted_count,
        retimed_count,
        items,
    })
}
