use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::disk_stream_cache::cache::{BoundedBlockCache, StreamBlockKey};
use crate::disk_stream_cache::watermark::DiskStreamCacheError;
use crate::disk_stream_cache::{
    DEFAULT_LOOKAHEAD_BLOCKS, DEFAULT_PREROLL_BLOCKS, MAX_CONCURRENT_TRACK_STREAMS,
    STREAM_BLOCK_FRAMES,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PrefetchPriority {
    PrerollSeek = 0,
    ImminentPlayhead = 1,
    LoopWrap = 2,
    Lookahead = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrefetchWindowPolicy {
    pub block_frames: u64,
    pub lookahead_blocks: u64,
    pub preroll_blocks: u64,
    pub max_requests_per_tick: usize,
}

impl Default for PrefetchWindowPolicy {
    fn default() -> Self {
        Self {
            block_frames: STREAM_BLOCK_FRAMES as u64,
            lookahead_blocks: DEFAULT_LOOKAHEAD_BLOCKS,
            preroll_blocks: DEFAULT_PREROLL_BLOCKS,
            max_requests_per_tick: MAX_CONCURRENT_TRACK_STREAMS * 2,
        }
    }
}

impl PrefetchWindowPolicy {
    pub fn validate(&self) -> Result<(), DiskStreamCacheError> {
        if self.block_frames == 0 || self.lookahead_blocks == 0 || self.max_requests_per_tick == 0 {
            return Err(DiskStreamCacheError::InvalidPrefetchPolicy);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackStreamCursor {
    pub track_id: u32,
    pub asset_id: u64,
    pub playhead_frame: u64,
    pub total_frames: u64,
    pub loop_range: Option<(u64, u64)>,
    pub marker_frames: Vec<u64>,
    pub active: bool,
}

impl TrackStreamCursor {
    pub fn new(track_id: u32, asset_id: u64, playhead_frame: u64, total_frames: u64) -> Self {
        Self {
            track_id,
            asset_id,
            playhead_frame: playhead_frame.min(total_frames),
            total_frames,
            loop_range: None,
            marker_frames: Vec::new(),
            active: true,
        }
    }

    pub fn set_loop_range(
        &mut self,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<(), DiskStreamCacheError> {
        if start_frame >= end_frame {
            return Err(DiskStreamCacheError::InvalidLoopRange {
                start_frame,
                end_frame,
            });
        }
        self.loop_range = Some((
            start_frame.min(self.total_frames),
            end_frame.min(self.total_frames),
        ));
        Ok(())
    }

    #[must_use]
    pub const fn total_blocks(&self, block_frames: u64) -> u64 {
        if self.total_frames == 0 || block_frames == 0 {
            return 0;
        }
        self.total_frames.div_ceil(block_frames)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrefetchRequest {
    pub key: StreamBlockKey,
    pub track_id: u32,
    pub priority: PrefetchPriority,
    pub pin_hot_block: bool,
}

#[derive(Debug, Clone)]
pub struct PrefetchWindowScheduler {
    policy: PrefetchWindowPolicy,
    cursors: BTreeMap<u32, TrackStreamCursor>,
}

impl PrefetchWindowScheduler {
    pub fn new(policy: PrefetchWindowPolicy) -> Result<Self, DiskStreamCacheError> {
        policy.validate()?;
        Ok(Self {
            policy,
            cursors: BTreeMap::new(),
        })
    }

    #[must_use]
    pub const fn policy(&self) -> PrefetchWindowPolicy {
        self.policy
    }

    #[must_use]
    pub fn track_count(&self) -> usize {
        self.cursors.len()
    }

    pub fn upsert_track(&mut self, cursor: TrackStreamCursor) -> Result<(), DiskStreamCacheError> {
        if !self.cursors.contains_key(&cursor.track_id)
            && self.cursors.len() >= MAX_CONCURRENT_TRACK_STREAMS
        {
            return Err(DiskStreamCacheError::TrackCapacityExceeded {
                max_tracks: MAX_CONCURRENT_TRACK_STREAMS,
            });
        }
        self.cursors.insert(cursor.track_id, cursor);
        Ok(())
    }

    pub fn remove_track(&mut self, track_id: u32) -> Option<TrackStreamCursor> {
        self.cursors.remove(&track_id)
    }

    pub fn advance_all(&mut self, delta_frames: u64) {
        for cursor in self.cursors.values_mut() {
            if !cursor.active || cursor.total_frames == 0 {
                continue;
            }
            let next = cursor.playhead_frame.saturating_add(delta_frames);
            if let Some((loop_start, loop_end)) = cursor.loop_range
                && loop_end > loop_start
                && next >= loop_end
            {
                let span = loop_end.saturating_sub(loop_start);
                let offset = next.saturating_sub(loop_start) % span;
                cursor.playhead_frame = loop_start.saturating_add(offset);
                continue;
            }
            cursor.playhead_frame = next.min(cursor.total_frames);
        }
    }

    #[must_use]
    pub fn plan_prefetch(&self, cache: &BoundedBlockCache) -> Vec<PrefetchRequest> {
        let block_frames = self.policy.block_frames;
        let mut candidates: Vec<PrefetchRequest> = Vec::new();
        let mut seen: BTreeSet<StreamBlockKey> = BTreeSet::new();

        for cursor in self.cursors.values() {
            if !cursor.active {
                continue;
            }
            let total_blocks = cursor.total_blocks(block_frames);
            if total_blocks == 0 {
                continue;
            }

            let head_block = (cursor.playhead_frame / block_frames).min(total_blocks - 1);
            for offset in 0..self.policy.lookahead_blocks {
                let block_idx = head_block.saturating_add(offset);
                if block_idx >= total_blocks {
                    break;
                }
                let key = StreamBlockKey::new(cursor.asset_id, block_idx);
                if !cache.contains(key) && seen.insert(key) {
                    let priority = if offset <= 1 {
                        PrefetchPriority::ImminentPlayhead
                    } else {
                        PrefetchPriority::Lookahead
                    };
                    candidates.push(PrefetchRequest {
                        key,
                        track_id: cursor.track_id,
                        priority,
                        pin_hot_block: false,
                    });
                }
            }

            if let Some((loop_start, loop_end)) = cursor.loop_range
                && loop_end > loop_start
            {
                let loop_block = (loop_start / block_frames).min(total_blocks - 1);
                for offset in 0..self.policy.preroll_blocks {
                    let block_idx = loop_block.saturating_add(offset);
                    if block_idx >= total_blocks {
                        break;
                    }
                    let key = StreamBlockKey::new(cursor.asset_id, block_idx);
                    if !cache.contains(key) && seen.insert(key) {
                        candidates.push(PrefetchRequest {
                            key,
                            track_id: cursor.track_id,
                            priority: PrefetchPriority::LoopWrap,
                            pin_hot_block: offset == 0,
                        });
                    }
                }
            }

            for &marker_frame in &cursor.marker_frames {
                if marker_frame >= cursor.total_frames {
                    continue;
                }
                let marker_block = (marker_frame / block_frames).min(total_blocks - 1);
                let key = StreamBlockKey::new(cursor.asset_id, marker_block);
                if !cache.contains(key) && seen.insert(key) {
                    candidates.push(PrefetchRequest {
                        key,
                        track_id: cursor.track_id,
                        priority: PrefetchPriority::PrerollSeek,
                        pin_hot_block: true,
                    });
                }
            }
        }

        candidates.sort_by_key(|req| (req.priority, req.track_id, req.key));
        candidates.truncate(self.policy.max_requests_per_tick);
        candidates
    }
}
