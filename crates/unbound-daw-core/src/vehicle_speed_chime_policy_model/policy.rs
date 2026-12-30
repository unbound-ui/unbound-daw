use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use super::types::{
    ActiveChimeArbitrationDecision, AdasAlertPriority, AdasChimeRoutingRule, ChimeDirectionSector,
    EvaluatedSdvcGains, MAX_ADAS_CHIME_RULES, MAX_SPEED_CURVE_POINTS, RoadSurfaceProfile,
    SpeedCompensationNode, VEHICLE_POLICY_SCHEMA_VERSION, VehiclePolicyError,
    VehicleSpeedChimePolicyModel,
};

const MIN_SPEED_KMH: f64 = 0.0;
const MAX_SPEED_KMH: f64 = 260.0;
const MIN_BOOST_DB: f64 = -12.0;
const MAX_BOOST_DB: f64 = 24.0;
const MIN_SURFACE_OFFSET_DB: f64 = -6.0;
const MAX_SURFACE_OFFSET_DB: f64 = 12.0;
const MIN_DUCK_DB: f64 = -60.0;
const MAX_DUCK_DB: f64 = 0.0;
const MIN_CHIME_LEVEL_DB_FS: f64 = -60.0;
const MAX_CHIME_LEVEL_DB_FS: f64 = 0.0;
const MAX_ATTACK_MS: f64 = 5000.0;
const MAX_HOLD_OR_RELEASE_MS: f64 = 30000.0;
const SILENCE_DB_FS: f64 = -96.0;
const BASE_NOISE_DBA: f64 = 44.0;
const NOISE_SLOPE_DBA_PER_KMH: f64 = 0.22;
const MID_SURFACE_WEIGHT: f64 = 0.7;
const HIGH_SURFACE_WEIGHT: f64 = 0.45;
const MASTER_SURFACE_WEIGHT: f64 = 0.25;

fn surface_label(surface: RoadSurfaceProfile) -> &'static str {
    match surface {
        RoadSurfaceProfile::SmoothAsphalt => "平整沥青路面",
        RoadSurfaceProfile::CoarseChipSeal => "粗糙碎石路面",
        RoadSurfaceProfile::WetHighway => "湿滑高速路面",
        RoadSurfaceProfile::Cobblestone => "颠簸石板路面",
    }
}

fn priority_label(priority: AdasAlertPriority) -> &'static str {
    match priority {
        AdasAlertPriority::CriticalCollision => "紧急碰撞",
        AdasAlertPriority::LaneDeparture => "车道偏离",
        AdasAlertPriority::BlindSpotWarning => "盲区监测",
        AdasAlertPriority::NavigationPrompt => "导航提示",
        AdasAlertPriority::CabinInfoChime => "座舱信息",
    }
}

fn direction_label(direction: ChimeDirectionSector) -> &'static str {
    match direction {
        ChimeDirectionSector::FrontCenter => "正前方",
        ChimeDirectionSector::FrontLeft => "左前方",
        ChimeDirectionSector::FrontRight => "右前方",
        ChimeDirectionSector::SideLeft => "左侧方",
        ChimeDirectionSector::SideRight => "右侧方",
        ChimeDirectionSector::RearLeft => "左后方",
        ChimeDirectionSector::RearRight => "右后方",
        ChimeDirectionSector::AllAround => "全向环绕",
    }
}

fn make_rule(
    rule_id: &str,
    display_name: &str,
    priority: AdasAlertPriority,
    direction: ChimeDirectionSector,
    music_duck_db: f64,
    attack_ms: f64,
    hold_ms: f64,
    release_ms: f64,
    chime_level_db_fs: f64,
    route_to_driver_headrest_only: bool,
) -> (String, AdasChimeRoutingRule) {
    (
        rule_id.to_string(),
        AdasChimeRoutingRule {
            rule_id: rule_id.to_string(),
            display_name: display_name.to_string(),
            priority,
            direction,
            music_duck_db,
            attack_ms,
            hold_ms,
            release_ms,
            chime_level_db_fs,
            route_to_driver_headrest_only,
            enabled: true,
        },
    )
}

fn in_range(value: f64, min: f64, max: f64) -> bool {
    value.is_finite() && (min..=max).contains(&value)
}

fn clamp_band_with_master(band_db: f64, master_db: f64, cap_db: f64) -> f64 {
    let bounded = band_db.clamp(MIN_BOOST_DB, cap_db);
    if bounded + master_db > cap_db {
        (cap_db - master_db).clamp(MIN_BOOST_DB, cap_db)
    } else {
        bounded
    }
}

impl VehicleSpeedChimePolicyModel {
    pub fn default_highway_safety_policy() -> Self {
        let mut surface_offset_db = BTreeMap::new();
        surface_offset_db.insert(RoadSurfaceProfile::SmoothAsphalt, 0.0);
        surface_offset_db.insert(RoadSurfaceProfile::CoarseChipSeal, 2.0);
        surface_offset_db.insert(RoadSurfaceProfile::WetHighway, 3.5);
        surface_offset_db.insert(RoadSurfaceProfile::Cobblestone, 5.0);

        let speed_nodes = vec![
            SpeedCompensationNode {
                speed_kmh: 0.0,
                low_band_boost_db: 0.0,
                mid_band_boost_db: 0.0,
                high_band_boost_db: 0.0,
                master_trim_db: 0.0,
            },
            SpeedCompensationNode {
                speed_kmh: 30.0,
                low_band_boost_db: 1.2,
                mid_band_boost_db: 0.6,
                high_band_boost_db: 0.3,
                master_trim_db: 0.2,
            },
            SpeedCompensationNode {
                speed_kmh: 60.0,
                low_band_boost_db: 2.8,
                mid_band_boost_db: 1.6,
                high_band_boost_db: 0.9,
                master_trim_db: 0.6,
            },
            SpeedCompensationNode {
                speed_kmh: 120.0,
                low_band_boost_db: 6.0,
                mid_band_boost_db: 3.8,
                high_band_boost_db: 2.4,
                master_trim_db: 1.4,
            },
            SpeedCompensationNode {
                speed_kmh: 180.0,
                low_band_boost_db: 7.5,
                mid_band_boost_db: 4.8,
                high_band_boost_db: 3.2,
                master_trim_db: 1.8,
            },
        ];

        let mut chime_rules = BTreeMap::new();
        for (id, rule) in [
            make_rule(
                "fcw_critical",
                "前向碰撞紧急预警",
                AdasAlertPriority::CriticalCollision,
                ChimeDirectionSector::FrontCenter,
                -24.0,
                5.0,
                450.0,
                300.0,
                -3.0,
                false,
            ),
            make_rule(
                "ldw_left",
                "左侧车道偏离预警",
                AdasAlertPriority::LaneDeparture,
                ChimeDirectionSector::FrontLeft,
                -18.0,
                10.0,
                300.0,
                250.0,
                -6.0,
                true,
            ),
            make_rule(
                "ldw_right",
                "右侧车道偏离预警",
                AdasAlertPriority::LaneDeparture,
                ChimeDirectionSector::FrontRight,
                -18.0,
                10.0,
                300.0,
                250.0,
                -6.0,
                true,
            ),
            make_rule(
                "bsw_left",
                "左侧盲区监测警示",
                AdasAlertPriority::BlindSpotWarning,
                ChimeDirectionSector::SideLeft,
                -14.0,
                15.0,
                280.0,
                240.0,
                -9.0,
                true,
            ),
            make_rule(
                "bsw_right",
                "右侧盲区监测警示",
                AdasAlertPriority::BlindSpotWarning,
                ChimeDirectionSector::SideRight,
                -14.0,
                15.0,
                280.0,
                240.0,
                -9.0,
                true,
            ),
            make_rule(
                "nav_turn",
                "导航转向私密播报",
                AdasAlertPriority::NavigationPrompt,
                ChimeDirectionSector::FrontCenter,
                -10.0,
                25.0,
                200.0,
                350.0,
                -12.0,
                true,
            ),
            make_rule(
                "cabin_info",
                "座舱常规状态提示",
                AdasAlertPriority::CabinInfoChime,
                ChimeDirectionSector::AllAround,
                -4.0,
                40.0,
                150.0,
                300.0,
                -18.0,
                false,
            ),
        ] {
            chime_rules.insert(id, rule);
        }

        Self {
            schema_version: VEHICLE_POLICY_SCHEMA_VERSION,
            policy_name: "高速安全默认策略".to_string(),
            sdvc_enabled: true,
            max_total_boost_db: 12.0,
            active_surface: RoadSurfaceProfile::SmoothAsphalt,
            surface_offset_db,
            speed_nodes,
            chime_rules,
        }
    }

    pub fn validate(&self) -> Result<(), VehiclePolicyError> {
        if !in_range(self.max_total_boost_db, 0.0, MAX_BOOST_DB) {
            return Err(VehiclePolicyError::GainOutOfBounds);
        }

        let node_count = self.speed_nodes.len();
        if !(2..=MAX_SPEED_CURVE_POINTS).contains(&node_count) {
            return Err(VehiclePolicyError::InvalidSpeedNodeCount);
        }

        let mut prev_speed: Option<f64> = None;
        for node in &self.speed_nodes {
            if !in_range(node.speed_kmh, MIN_SPEED_KMH, MAX_SPEED_KMH) {
                return Err(VehiclePolicyError::NonMonotonicSpeedNodes);
            }
            if let Some(prev) = prev_speed
                && node.speed_kmh <= prev
            {
                return Err(VehiclePolicyError::NonMonotonicSpeedNodes);
            }
            prev_speed = Some(node.speed_kmh);

            let gains_ok = in_range(node.low_band_boost_db, MIN_BOOST_DB, MAX_BOOST_DB)
                && in_range(node.mid_band_boost_db, MIN_BOOST_DB, MAX_BOOST_DB)
                && in_range(node.high_band_boost_db, MIN_BOOST_DB, MAX_BOOST_DB)
                && in_range(node.master_trim_db, MIN_BOOST_DB, MAX_BOOST_DB);
            if !gains_ok {
                return Err(VehiclePolicyError::GainOutOfBounds);
            }
        }

        for offset in self.surface_offset_db.values() {
            if !in_range(*offset, MIN_SURFACE_OFFSET_DB, MAX_SURFACE_OFFSET_DB) {
                return Err(VehiclePolicyError::GainOutOfBounds);
            }
        }

        if self.chime_rules.len() > MAX_ADAS_CHIME_RULES {
            return Err(VehiclePolicyError::ChimeRuleCapacityExceeded);
        }

        for (key, rule) in &self.chime_rules {
            if key.trim().is_empty() || rule.rule_id.trim().is_empty() || rule.rule_id != *key {
                return Err(VehiclePolicyError::InvalidChimeRule {
                    rule_id: key.clone(),
                    reason: "规则标识为空或与索引键不一致".to_string(),
                });
            }
            if rule.display_name.trim().is_empty() {
                return Err(VehiclePolicyError::InvalidChimeRule {
                    rule_id: key.clone(),
                    reason: "规则显示名称不能为空".to_string(),
                });
            }
            if !in_range(rule.music_duck_db, MIN_DUCK_DB, MAX_DUCK_DB) {
                return Err(VehiclePolicyError::InvalidChimeRule {
                    rule_id: key.clone(),
                    reason: "媒体闪避衰减量必须处于 -60.0 至 0.0 dB 之间".to_string(),
                });
            }
            if !in_range(rule.attack_ms, 0.0, MAX_ATTACK_MS)
                || !in_range(rule.hold_ms, 0.0, MAX_HOLD_OR_RELEASE_MS)
                || !in_range(rule.release_ms, 0.0, MAX_HOLD_OR_RELEASE_MS)
            {
                return Err(VehiclePolicyError::InvalidChimeRule {
                    rule_id: key.clone(),
                    reason: "包络时间参数（起音、保持、释放）必须为有限非负值且在安全上限内"
                        .to_string(),
                });
            }
            if !in_range(
                rule.chime_level_db_fs,
                MIN_CHIME_LEVEL_DB_FS,
                MAX_CHIME_LEVEL_DB_FS,
            ) {
                return Err(VehiclePolicyError::InvalidChimeRule {
                    rule_id: key.clone(),
                    reason: "警示音目标电平必须处于 -60.0 至 0.0 dBFS 之间".to_string(),
                });
            }
        }

        Ok(())
    }

    pub fn evaluate_sdvc_at_speed(
        &self,
        speed_kmh: f64,
        surface: RoadSurfaceProfile,
    ) -> EvaluatedSdvcGains {
        let clamped_speed = if speed_kmh.is_finite() {
            speed_kmh.clamp(MIN_SPEED_KMH, MAX_SPEED_KMH)
        } else {
            MIN_SPEED_KMH
        };

        let surface_offset = self
            .surface_offset_db
            .get(&surface)
            .copied()
            .filter(|v| v.is_finite())
            .unwrap_or(0.0);

        let estimated_cabin_noise_dba =
            (BASE_NOISE_DBA + clamped_speed * NOISE_SLOPE_DBA_PER_KMH + surface_offset)
                .clamp(30.0, 105.0);

        if !self.sdvc_enabled || self.speed_nodes.is_empty() {
            return EvaluatedSdvcGains {
                speed_kmh: clamped_speed,
                road_surface: surface,
                low_band_boost_db: 0.0,
                mid_band_boost_db: 0.0,
                high_band_boost_db: 0.0,
                master_trim_db: 0.0,
                estimated_cabin_noise_dba,
            };
        }

        let interpolated = self.interpolate_nodes(clamped_speed);
        let cap_db = if self.max_total_boost_db.is_finite() {
            self.max_total_boost_db.clamp(0.0, MAX_BOOST_DB)
        } else {
            0.0
        };

        let master_trim_db = (interpolated.master_trim_db + surface_offset * MASTER_SURFACE_WEIGHT)
            .clamp(MIN_BOOST_DB, cap_db);
        let low_band_boost_db = clamp_band_with_master(
            interpolated.low_band_boost_db + surface_offset,
            master_trim_db,
            cap_db,
        );
        let mid_band_boost_db = clamp_band_with_master(
            interpolated.mid_band_boost_db + surface_offset * MID_SURFACE_WEIGHT,
            master_trim_db,
            cap_db,
        );
        let high_band_boost_db = clamp_band_with_master(
            interpolated.high_band_boost_db + surface_offset * HIGH_SURFACE_WEIGHT,
            master_trim_db,
            cap_db,
        );

        EvaluatedSdvcGains {
            speed_kmh: clamped_speed,
            road_surface: surface,
            low_band_boost_db,
            mid_band_boost_db,
            high_band_boost_db,
            master_trim_db,
            estimated_cabin_noise_dba,
        }
    }

    fn interpolate_nodes(&self, speed_kmh: f64) -> SpeedCompensationNode {
        let Some(first) = self.speed_nodes.first().copied() else {
            return SpeedCompensationNode {
                speed_kmh,
                low_band_boost_db: 0.0,
                mid_band_boost_db: 0.0,
                high_band_boost_db: 0.0,
                master_trim_db: 0.0,
            };
        };
        if speed_kmh <= first.speed_kmh {
            return first;
        }
        let Some(last) = self.speed_nodes.last().copied() else {
            return first;
        };
        if speed_kmh >= last.speed_kmh {
            return last;
        }

        for pair in self.speed_nodes.windows(2) {
            let lo = pair[0];
            let hi = pair[1];
            if speed_kmh >= lo.speed_kmh && speed_kmh <= hi.speed_kmh {
                let span = hi.speed_kmh - lo.speed_kmh;
                let ratio = if span > 0.0 {
                    (speed_kmh - lo.speed_kmh) / span
                } else {
                    0.0
                };
                return SpeedCompensationNode {
                    speed_kmh,
                    low_band_boost_db: lo.low_band_boost_db
                        + (hi.low_band_boost_db - lo.low_band_boost_db) * ratio,
                    mid_band_boost_db: lo.mid_band_boost_db
                        + (hi.mid_band_boost_db - lo.mid_band_boost_db) * ratio,
                    high_band_boost_db: lo.high_band_boost_db
                        + (hi.high_band_boost_db - lo.high_band_boost_db) * ratio,
                    master_trim_db: lo.master_trim_db
                        + (hi.master_trim_db - lo.master_trim_db) * ratio,
                };
            }
        }

        last
    }

    pub fn arbitrate_active_chimes(
        &self,
        triggered_rule_ids: &[String],
    ) -> ActiveChimeArbitrationDecision {
        let mut unique_ids = BTreeSet::new();
        for rule_id in triggered_rule_ids {
            if let Some(rule) = self.chime_rules.get(rule_id)
                && rule.enabled
            {
                unique_ids.insert(rule.rule_id.as_str());
            }
        }

        let mut winner: Option<&AdasChimeRoutingRule> = None;
        for id in &unique_ids {
            let Some(candidate) = self.chime_rules.get(*id) else {
                continue;
            };
            let should_replace = match winner {
                None => true,
                Some(current) => {
                    candidate.priority > current.priority
                        || (candidate.priority == current.priority
                            && candidate.rule_id < current.rule_id)
                }
            };
            if should_replace {
                winner = Some(candidate);
            }
        }

        let Some(selected) = winner else {
            return ActiveChimeArbitrationDecision {
                winning_rule_id: None,
                effective_priority: None,
                direction: None,
                target_music_duck_db: 0.0,
                chime_level_db_fs: SILENCE_DB_FS,
                preempted_rule_ids: Vec::new(),
            };
        };

        let preempted_rule_ids = unique_ids
            .into_iter()
            .filter(|id| *id != selected.rule_id.as_str())
            .map(ToOwned::to_owned)
            .collect();

        ActiveChimeArbitrationDecision {
            winning_rule_id: Some(selected.rule_id.clone()),
            effective_priority: Some(selected.priority),
            direction: Some(selected.direction),
            target_music_duck_db: selected.music_duck_db,
            chime_level_db_fs: selected.chime_level_db_fs,
            preempted_rule_ids,
        }
    }

    pub fn format_calibration_report(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "策略名称：{}", self.policy_name);
        let _ = writeln!(
            out,
            "当前路面：{} | 总增益上限：{:.2} dB",
            surface_label(self.active_surface),
            self.max_total_boost_db
        );
        let _ = writeln!(
            out,
            "车速(km/h) | 低频补偿(dB) | 中频补偿(dB) | 高频补偿(dB) | 主增益(dB) | 预估座舱噪声(dBA)"
        );
        for speed in [0.0, 30.0, 60.0, 90.0, 120.0, 160.0] {
            let evaluated = self.evaluate_sdvc_at_speed(speed, self.active_surface);
            let _ = writeln!(
                out,
                "{:>10.1} | {:>12.2} | {:>12.2} | {:>12.2} | {:>10.2} | {:>17.2}",
                evaluated.speed_kmh,
                evaluated.low_band_boost_db,
                evaluated.mid_band_boost_db,
                evaluated.high_band_boost_db,
                evaluated.master_trim_db,
                evaluated.estimated_cabin_noise_dba
            );
        }
        let _ = writeln!(
            out,
            "规则标识 | 警示名称 | 优先级 | 方位扇区 | 闪避衰减(dB) | 警示电平(dBFS) | 仅主驾头枕 | 启用状态"
        );
        for rule in self.chime_rules.values() {
            let _ = writeln!(
                out,
                "{} | {} | {} | {} | {:.1} | {:.1} | {} | {}",
                rule.rule_id,
                rule.display_name,
                priority_label(rule.priority),
                direction_label(rule.direction),
                rule.music_duck_db,
                rule.chime_level_db_fs,
                if rule.route_to_driver_headrest_only {
                    "是"
                } else {
                    "否"
                },
                if rule.enabled { "启用" } else { "停用" }
            );
        }
        out
    }
}
