use super::types::{QuickSwipeRegion, VocalAlignCompGroup, VocalGroupId, VocalWorkbenchError};

pub fn apply_quick_swipe_select(
    group: &mut VocalAlignCompGroup,
    take_lane_index: usize,
    start_frame: u64,
    end_frame: u64,
    linked_all_tracks: bool,
) -> Result<(), VocalWorkbenchError> {
    if start_frame >= end_frame {
        return Err(VocalWorkbenchError::InvalidFrameRange {
            start_frame,
            end_frame,
        });
    }
    if take_lane_index >= group.take_lanes.len() {
        return Err(VocalWorkbenchError::TakeLaneOutOfRange {
            group_id: group.group_id,
            take_lane_index,
            take_lane_count: group.take_lanes.len(),
        });
    }

    let default_fade = group.default_crossfade_frames;
    apply_swipe_to_region_list(
        &mut group.swipe_regions,
        &mut group.next_region_id,
        take_lane_index,
        start_frame,
        end_frame,
        default_fade,
    )?;

    group.active_selected_take_lane = Some(take_lane_index);
    if linked_all_tracks {
        group.linked_comping = true;
        group.track_swipe_overrides.clear();
        let synced = group.swipe_regions.clone();
        for track_id in group.align_tracks.keys().copied() {
            group.track_swipe_overrides.insert(track_id, synced.clone());
        }
    } else {
        group.linked_comping = false;
        let guide_id = group.guide_track_id;
        group
            .track_swipe_overrides
            .insert(guide_id, group.swipe_regions.clone());
    }
    Ok(())
}

pub fn apply_move_swipe_boundary(
    group: &mut VocalAlignCompGroup,
    region_id: u64,
    new_boundary_frame: u64,
    is_right_edge: bool,
) -> Result<(), VocalWorkbenchError> {
    let default_fade = group.default_crossfade_frames;
    move_boundary_in_region_list(
        group.group_id,
        &mut group.swipe_regions,
        region_id,
        new_boundary_frame,
        is_right_edge,
        default_fade,
    )?;

    if group.linked_comping {
        let synced = group.swipe_regions.clone();
        for regions in group.track_swipe_overrides.values_mut() {
            *regions = synced.clone();
        }
    } else {
        let guide_id = group.guide_track_id;
        group
            .track_swipe_overrides
            .insert(guide_id, group.swipe_regions.clone());
    }
    Ok(())
}

pub fn apply_swipe_to_region_list(
    regions: &mut Vec<QuickSwipeRegion>,
    next_region_id: &mut u64,
    take_lane_index: usize,
    start_frame: u64,
    end_frame: u64,
    default_fade_frames: u32,
) -> Result<(), VocalWorkbenchError> {
    if start_frame >= end_frame {
        return Err(VocalWorkbenchError::InvalidFrameRange {
            start_frame,
            end_frame,
        });
    }

    let mut updated = Vec::with_capacity(regions.len().saturating_add(2));
    for existing in regions.drain(..) {
        if existing.end_frame <= start_frame || existing.start_frame >= end_frame {
            updated.push(existing);
            continue;
        }
        if existing.start_frame < start_frame {
            updated.push(QuickSwipeRegion {
                region_id: existing.region_id,
                take_lane_index: existing.take_lane_index,
                start_frame: existing.start_frame,
                end_frame: start_frame,
                left_fade_frames: 0,
                right_fade_frames: 0,
            });
        }
        if existing.end_frame > end_frame {
            let split_id = allocate_region_id(next_region_id)?;
            updated.push(QuickSwipeRegion {
                region_id: split_id,
                take_lane_index: existing.take_lane_index,
                start_frame: end_frame,
                end_frame: existing.end_frame,
                left_fade_frames: 0,
                right_fade_frames: 0,
            });
        }
    }

    let new_id = allocate_region_id(next_region_id)?;
    updated.push(QuickSwipeRegion {
        region_id: new_id,
        take_lane_index,
        start_frame,
        end_frame,
        left_fade_frames: 0,
        right_fade_frames: 0,
    });

    updated.sort_by_key(|r| (r.start_frame, r.end_frame, r.region_id));
    close_gaps_and_coalesce(&mut updated);
    recompute_clamped_crossfades(&mut updated, default_fade_frames);
    *regions = updated;
    Ok(())
}

pub fn move_boundary_in_region_list(
    group_id: VocalGroupId,
    regions: &mut [QuickSwipeRegion],
    region_id: u64,
    new_boundary_frame: u64,
    is_right_edge: bool,
    default_fade_frames: u32,
) -> Result<(), VocalWorkbenchError> {
    let Some(idx) = regions.iter().position(|r| r.region_id == region_id) else {
        return Err(VocalWorkbenchError::RegionNotFound {
            group_id,
            region_id,
        });
    };

    if is_right_edge {
        let current_start = regions.get(idx).map_or(0, |r| r.start_frame);
        if new_boundary_frame <= current_start {
            return Err(VocalWorkbenchError::BoundaryOutOfBounds {
                region_id,
                new_boundary_frame,
            });
        }
        if let Some(next_end) = regions.get(idx + 1).map(|r| r.end_frame) {
            if new_boundary_frame >= next_end {
                return Err(VocalWorkbenchError::BoundaryOutOfBounds {
                    region_id,
                    new_boundary_frame,
                });
            }
            if let Some(curr) = regions.get_mut(idx) {
                curr.end_frame = new_boundary_frame;
            }
            if let Some(next) = regions.get_mut(idx + 1) {
                next.start_frame = new_boundary_frame;
            }
        } else if let Some(curr) = regions.get_mut(idx) {
            curr.end_frame = new_boundary_frame;
        }
    } else {
        let current_end = regions.get(idx).map_or(0, |r| r.end_frame);
        if new_boundary_frame >= current_end {
            return Err(VocalWorkbenchError::BoundaryOutOfBounds {
                region_id,
                new_boundary_frame,
            });
        }
        if let Some(prev_idx) = idx.checked_sub(1) {
            let prev_start = regions.get(prev_idx).map_or(0, |r| r.start_frame);
            if new_boundary_frame <= prev_start {
                return Err(VocalWorkbenchError::BoundaryOutOfBounds {
                    region_id,
                    new_boundary_frame,
                });
            }
            if let Some(prev) = regions.get_mut(prev_idx) {
                prev.end_frame = new_boundary_frame;
            }
            if let Some(curr) = regions.get_mut(idx) {
                curr.start_frame = new_boundary_frame;
            }
        } else if let Some(curr) = regions.get_mut(idx) {
            curr.start_frame = new_boundary_frame;
        }
    }

    recompute_clamped_crossfades(regions, default_fade_frames);
    Ok(())
}

pub fn recompute_clamped_crossfades(regions: &mut [QuickSwipeRegion], default_fade_frames: u32) {
    for region in regions.iter_mut() {
        region.left_fade_frames = 0;
        region.right_fade_frames = 0;
    }

    for idx in 0..regions.len().saturating_sub(1) {
        let left_max = regions.get(idx).map_or(0, max_half_fade_frames);
        let right_max = regions.get(idx + 1).map_or(0, max_half_fade_frames);
        let seam_fade = default_fade_frames.min(left_max).min(right_max);
        if let Some(left) = regions.get_mut(idx) {
            left.right_fade_frames = seam_fade;
        }
        if let Some(right) = regions.get_mut(idx + 1) {
            right.left_fade_frames = seam_fade;
        }
    }
}

pub fn validate_swipe_regions(
    group_id: VocalGroupId,
    regions: &[QuickSwipeRegion],
    take_lane_count: usize,
) -> Result<(), VocalWorkbenchError> {
    for (idx, region) in regions.iter().enumerate() {
        if region.start_frame >= region.end_frame {
            return Err(VocalWorkbenchError::InvalidFrameRange {
                start_frame: region.start_frame,
                end_frame: region.end_frame,
            });
        }
        if region.take_lane_index >= take_lane_count {
            return Err(VocalWorkbenchError::TakeLaneOutOfRange {
                group_id,
                take_lane_index: region.take_lane_index,
                take_lane_count,
            });
        }
        let region_len = region.frame_len();
        let half_len = region_len / 2;
        if u64::from(region.left_fade_frames) > half_len {
            return Err(VocalWorkbenchError::CrossfadeExceedsHalfRegion {
                region_id: region.region_id,
                fade_frames: region.left_fade_frames,
                region_len,
            });
        }
        if u64::from(region.right_fade_frames) > half_len {
            return Err(VocalWorkbenchError::CrossfadeExceedsHalfRegion {
                region_id: region.region_id,
                fade_frames: region.right_fade_frames,
                region_len,
            });
        }
        if idx > 0 {
            let Some(prev) = regions.get(idx - 1) else {
                continue;
            };
            if prev.end_frame != region.start_frame {
                return Err(VocalWorkbenchError::InvalidSwipeSequence { index: idx });
            }
        }
    }
    Ok(())
}

fn max_half_fade_frames(region: &QuickSwipeRegion) -> u32 {
    let half = region.frame_len() / 2;
    u32::try_from(half).unwrap_or(u32::MAX)
}

fn close_gaps_and_coalesce(regions: &mut Vec<QuickSwipeRegion>) {
    if regions.len() <= 1 {
        return;
    }

    for idx in 0..regions.len().saturating_sub(1) {
        let next_start = regions.get(idx + 1).map_or(0, |r| r.start_frame);
        if let Some(curr) = regions.get_mut(idx)
            && curr.end_frame < next_start
        {
            curr.end_frame = next_start;
        }
    }

    let mut merged: Vec<QuickSwipeRegion> = Vec::with_capacity(regions.len());
    for region in regions.drain(..) {
        if let Some(last) = merged.last_mut()
            && last.take_lane_index == region.take_lane_index
            && last.end_frame == region.start_frame
        {
            last.end_frame = region.end_frame;
            continue;
        }
        merged.push(region);
    }
    *regions = merged;
}

fn allocate_region_id(next_region_id: &mut u64) -> Result<u64, VocalWorkbenchError> {
    let current = *next_region_id;
    let next = current
        .checked_add(1)
        .ok_or(VocalWorkbenchError::RevisionOverflow)?;
    *next_region_id = next;
    Ok(current)
}
