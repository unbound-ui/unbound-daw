use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::{
    COALSEAM_LEDGER_EXTRA_KEY, COALSEAM_LEDGER_SCHEMA_VERSION, CoalseamLedgerError,
    CoalseamStrataMitigationLedgerModel, FNV1A_64_OFFSET_BASIS, MAX_MITIGATION_LEDGER_ENTRIES,
    MitigationDispatchStatus, MitigationLedgerEntry, MitigationMeasureKind,
    append_mitigation_entry, export_mitigation_csv, fnv1a_64, load_from_extra_fields,
    recommend_mitigation_measure, save_to_extra_fields, verify_mitigation_chain,
};

struct EntrySpec<'a> {
    entry_id: u64,
    timestamp_ms: u64,
    sector_label_zh: &'a str,
    trigger_energy_joules: f64,
    pre_measure_b_value: f64,
    post_measure_b_value: f64,
    measure_kind: MitigationMeasureKind,
    status: MitigationDispatchStatus,
    note_zh: &'a str,
}

fn build_entry(spec: EntrySpec<'_>) -> MitigationLedgerEntry {
    MitigationLedgerEntry {
        entry_id: spec.entry_id,
        timestamp_ms: spec.timestamp_ms,
        sector_label_zh: spec.sector_label_zh.to_owned(),
        trigger_energy_joules: spec.trigger_energy_joules,
        pre_measure_b_value: spec.pre_measure_b_value,
        post_measure_b_value: spec.post_measure_b_value,
        measure_kind: spec.measure_kind,
        status: spec.status,
        note_zh: spec.note_zh.to_owned(),
        prev_chain_hash: 0,
        entry_hash: 0,
    }
}

fn parse_csv_row_fields(line: &str) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    let _ = chars.next();
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == ',' {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }

    if in_quotes {
        return Err("未闭合的引号字段".to_owned());
    }
    fields.push(current);
    Ok(fields)
}

fn has_standalone_identifier(source: &str, target: &str) -> bool {
    let bytes = source.as_bytes();
    let target_bytes = target.as_bytes();
    if target_bytes.is_empty() || bytes.len() < target_bytes.len() {
        return false;
    }
    let is_ident_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut idx = 0;
    while idx + target_bytes.len() <= bytes.len() {
        if &bytes[idx..idx + target_bytes.len()] == target_bytes {
            let left_ok = idx == 0 || !is_ident_byte(bytes[idx - 1]);
            let right_ok = idx + target_bytes.len() == bytes.len()
                || !is_ident_byte(bytes[idx + target_bytes.len()]);
            if left_ok && right_ok {
                return true;
            }
        }
        idx += 1;
    }
    false
}

#[test]
fn mitigation_measure_escalation() -> Result<(), String> {
    let evacuation = recommend_mitigation_measure(2.5e6, 0.55)
        .map_err(|err| format!("极高能量评估失败: {err}"))?;
    assert_eq!(evacuation, MitigationMeasureKind::TemporaryEvacuation);

    let extreme_energy = recommend_mitigation_measure(1.5e7, 0.90)
        .map_err(|err| format!("特大能量评估失败: {err}"))?;
    assert_eq!(extreme_energy, MitigationMeasureKind::TemporaryEvacuation);

    let blasting = recommend_mitigation_measure(2.0e5, 0.72)
        .map_err(|err| format!("高能量低斜率评估失败: {err}"))?;
    assert_eq!(blasting, MitigationMeasureKind::DeepHoleRoofBlasting);

    let borehole = recommend_mitigation_measure(5.0e4, 0.95)
        .map_err(|err| format!("中高能量评估失败: {err}"))?;
    assert_eq!(borehole, MitigationMeasureKind::LargeDiameterBoreholeRelief);

    let water = recommend_mitigation_measure(2.0e3, 1.20)
        .map_err(|err| format!("中低能量评估失败: {err}"))?;
    assert_eq!(water, MitigationMeasureKind::HighPressureWaterInfusion);

    let speed = recommend_mitigation_measure(4.0e2, 1.45)
        .map_err(|err| format!("低风险评估失败: {err}"))?;
    assert_eq!(speed, MitigationMeasureKind::AdvanceSpeedReduction);

    for (energy, b_val) in [
        (0.0, 0.8),
        (-100.0, 0.8),
        (f64::NAN, 0.8),
        (f64::INFINITY, 0.8),
        (1.0e5, 0.0),
        (1.0e5, -0.5),
        (1.0e5, f64::NAN),
        (1.0e5, f64::NEG_INFINITY),
    ] {
        assert_eq!(
            recommend_mitigation_measure(energy, b_val),
            Err(CoalseamLedgerError::InvalidMetricValue)
        );
    }

    assert_eq!(fnv1a_64(b""), FNV1A_64_OFFSET_BASIS);
    assert_eq!(fnv1a_64(b"foobar"), 0x8594_4171_f739_67e8);
    Ok(())
}

#[test]
fn duplicate_entry_id_rejection() -> Result<(), String> {
    let mut model = CoalseamStrataMitigationLedgerModel::new("WF-3102");
    assert_eq!(
        verify_mitigation_chain(&model),
        Err(CoalseamLedgerError::EmptyLedger)
    );

    let first = build_entry(EntrySpec {
        entry_id: 1001,
        timestamp_ms: 1_735_689_600_000,
        sector_label_zh: "三采区回风顺槽",
        trigger_energy_joules: 1.8e5,
        pre_measure_b_value: 0.74,
        post_measure_b_value: 1.12,
        measure_kind: MitigationMeasureKind::DeepHoleRoofBlasting,
        status: MitigationDispatchStatus::ExecutingUnderground,
        note_zh: "完成顶板深孔爆破装药",
    });
    let _ = append_mitigation_entry(&mut model, first)
        .map_err(|err| format!("首次追加失败: {err}"))?;

    let duplicate = build_entry(EntrySpec {
        entry_id: 1001,
        timestamp_ms: 1_735_689_660_000,
        sector_label_zh: "三采区运输顺槽",
        trigger_energy_joules: 2.1e5,
        pre_measure_b_value: 0.71,
        post_measure_b_value: 1.09,
        measure_kind: MitigationMeasureKind::DeepHoleRoofBlasting,
        status: MitigationDispatchStatus::PendingDispatch,
        note_zh: "重复编号测试",
    });
    assert_eq!(
        append_mitigation_entry(&mut model, duplicate),
        Err(CoalseamLedgerError::DuplicateEntryId)
    );

    let invalid = build_entry(EntrySpec {
        entry_id: 1002,
        timestamp_ms: 1_735_689_720_000,
        sector_label_zh: "三采区切眼",
        trigger_energy_joules: -50.0,
        pre_measure_b_value: 0.80,
        post_measure_b_value: 1.05,
        measure_kind: MitigationMeasureKind::LargeDiameterBoreholeRelief,
        status: MitigationDispatchStatus::DeferredWatch,
        note_zh: "非法负能量",
    });
    assert_eq!(
        append_mitigation_entry(&mut model, invalid),
        Err(CoalseamLedgerError::InvalidMetricValue)
    );

    let mut capped = CoalseamStrataMitigationLedgerModel::new("WF-CAP");
    for idx in 1..=(MAX_MITIGATION_LEDGER_ENTRIES as u64) {
        let item = build_entry(EntrySpec {
            entry_id: idx,
            timestamp_ms: 1_735_689_600_000 + idx * 1000,
            sector_label_zh: "回采面中部",
            trigger_energy_joules: 1.5e4,
            pre_measure_b_value: 0.96,
            post_measure_b_value: 1.18,
            measure_kind: MitigationMeasureKind::LargeDiameterBoreholeRelief,
            status: MitigationDispatchStatus::EffectVerifiedClosed,
            note_zh: "批量容量校验",
        });
        let _ = append_mitigation_entry(&mut capped, item)
            .map_err(|err| format!("容量填充失败 idx={idx}: {err}"))?;
    }

    let overflow = build_entry(EntrySpec {
        entry_id: (MAX_MITIGATION_LEDGER_ENTRIES as u64) + 1,
        timestamp_ms: 1_735_699_999_000,
        sector_label_zh: "回采面尾部",
        trigger_energy_joules: 1.6e4,
        pre_measure_b_value: 0.92,
        post_measure_b_value: 1.15,
        measure_kind: MitigationMeasureKind::LargeDiameterBoreholeRelief,
        status: MitigationDispatchStatus::PendingDispatch,
        note_zh: "超限记录",
    });
    assert_eq!(
        append_mitigation_entry(&mut capped, overflow),
        Err(CoalseamLedgerError::LedgerCapacityExceeded)
    );
    Ok(())
}

#[test]
fn chain_hash_tamper_detection() -> Result<(), String> {
    let mut model = CoalseamStrataMitigationLedgerModel::new("WF-5208");
    let e1 = build_entry(EntrySpec {
        entry_id: 1,
        timestamp_ms: 1_735_689_600_000,
        sector_label_zh: "东翼主运巷",
        trigger_energy_joules: 2.4e5,
        pre_measure_b_value: 0.78,
        post_measure_b_value: 1.16,
        measure_kind: MitigationMeasureKind::DeepHoleRoofBlasting,
        status: MitigationDispatchStatus::EffectVerifiedClosed,
        note_zh: "首轮卸压验收通过",
    });
    let e2 = build_entry(EntrySpec {
        entry_id: 2,
        timestamp_ms: 1_735_689_900_000,
        sector_label_zh: "东翼回风巷",
        trigger_energy_joules: 1.4e6,
        pre_measure_b_value: 0.61,
        post_measure_b_value: 1.08,
        measure_kind: MitigationMeasureKind::TemporaryEvacuation,
        status: MitigationDispatchStatus::ExecutingUnderground,
        note_zh: "高能事件触发紧急撤人",
    });
    let _ = append_mitigation_entry(&mut model, e1).map_err(|err| format!("追加1失败: {err}"))?;
    let _ = append_mitigation_entry(&mut model, e2).map_err(|err| format!("追加2失败: {err}"))?;
    verify_mitigation_chain(&model).map_err(|err| format!("正常链校验失败: {err}"))?;

    let mut tamper_energy = model.clone();
    tamper_energy.entries[0].trigger_energy_joules = 9.9e5;
    assert_eq!(
        verify_mitigation_chain(&tamper_energy),
        Err(CoalseamLedgerError::ChainChecksumMismatch)
    );

    let mut tamper_link = model.clone();
    tamper_link.entries[1].prev_chain_hash ^= 0x1;
    assert_eq!(
        verify_mitigation_chain(&tamper_link),
        Err(CoalseamLedgerError::ChainChecksumMismatch)
    );

    let mut tamper_counts = model.clone();
    let _ = tamper_counts
        .status_counts
        .insert(MitigationDispatchStatus::DeferredWatch, 9);
    assert_eq!(
        verify_mitigation_chain(&tamper_counts),
        Err(CoalseamLedgerError::ChainChecksumMismatch)
    );

    let mut tamper_checksum = model.clone();
    tamper_checksum.checksum_fnv1a64 ^= 0xff;
    assert_eq!(
        verify_mitigation_chain(&tamper_checksum),
        Err(CoalseamLedgerError::ChainChecksumMismatch)
    );

    let mut tamper_version = model;
    tamper_version.schema_version = COALSEAM_LEDGER_SCHEMA_VERSION + 1;
    assert_eq!(
        verify_mitigation_chain(&tamper_version),
        Err(CoalseamLedgerError::ChainChecksumMismatch)
    );

    Ok(())
}

#[test]
fn csv_export_utf8_alignment() -> Result<(), String> {
    let mut model = CoalseamStrataMitigationLedgerModel::new("WF-8103");
    let e1 = build_entry(EntrySpec {
        entry_id: 11,
        timestamp_ms: 1_735_689_600_123,
        sector_label_zh: "北翼回风顺槽,二段",
        trigger_energy_joules: 3.2e5,
        pre_measure_b_value: 0.79,
        post_measure_b_value: 1.21,
        measure_kind: MitigationMeasureKind::DeepHoleRoofBlasting,
        status: MitigationDispatchStatus::EffectVerifiedClosed,
        note_zh: "已完成\"深孔\"卸压,监测恢复平稳",
    });
    let e2 = build_entry(EntrySpec {
        entry_id: 12,
        timestamp_ms: 1_735_689_700_456,
        sector_label_zh: "北翼运输顺槽",
        trigger_energy_joules: 8.5e4,
        pre_measure_b_value: 0.92,
        post_measure_b_value: 1.14,
        measure_kind: MitigationMeasureKind::LargeDiameterBoreholeRelief,
        status: MitigationDispatchStatus::PendingDispatch,
        note_zh: "补充大直径钻孔施工",
    });
    let _ = append_mitigation_entry(&mut model, e1).map_err(|err| format!("追加1失败: {err}"))?;
    let _ = append_mitigation_entry(&mut model, e2).map_err(|err| format!("追加2失败: {err}"))?;

    let csv_first = export_mitigation_csv(&model).map_err(|err| format!("导出失败: {err}"))?;
    let csv_second = export_mitigation_csv(&model).map_err(|err| format!("二次导出失败: {err}"))?;
    assert_eq!(csv_first, csv_second);

    let lines: Vec<&str> = csv_first.lines().collect();
    assert_eq!(lines.len(), 3);

    let header = lines[0];
    assert!(
        !header.chars().any(|ch| ch.is_ascii_alphabetic()),
        "表头不得包含任何英文字母: {header}"
    );
    let header_cols = parse_csv_row_fields(header)?;
    assert_eq!(header_cols.len(), 11);

    for (row_idx, row_line) in lines.iter().enumerate().skip(1) {
        let cols = parse_csv_row_fields(row_line)?;
        assert_eq!(
            cols.len(),
            header_cols.len(),
            "第 {row_idx} 行列数与表头不一致"
        );
    }

    let first_row_cols = parse_csv_row_fields(lines[1])?;
    assert_eq!(first_row_cols[2], "北翼回风顺槽,二段");
    assert_eq!(first_row_cols[6], "深孔顶板预裂爆破");
    assert_eq!(first_row_cols[7], "效果检验闭环");
    assert_eq!(first_row_cols[8], "已完成\"深孔\"卸压,监测恢复平稳");
    Ok(())
}

#[test]
fn extra_fields_roundtrip() -> Result<(), String> {
    let mut extra_fields: BTreeMap<String, String> = BTreeMap::new();
    let empty_loaded =
        load_from_extra_fields(&extra_fields).map_err(|err| format!("空键加载失败: {err}"))?;
    assert!(empty_loaded.is_none());

    let mut model = CoalseamStrataMitigationLedgerModel::new("WF-9001");
    let e1 = build_entry(EntrySpec {
        entry_id: 501,
        timestamp_ms: 1_735_689_800_000,
        sector_label_zh: "西翼轨道顺槽",
        trigger_energy_joules: 1.2e6,
        pre_measure_b_value: 0.62,
        post_measure_b_value: 1.19,
        measure_kind: MitigationMeasureKind::TemporaryEvacuation,
        status: MitigationDispatchStatus::EffectVerifiedClosed,
        note_zh: "微震预警闭环处置",
    });
    let saved_checksum = append_mitigation_entry(&mut model, e1)
        .map_err(|err| format!("写入记录失败: {err}"))?;

    let persisted_checksum = save_to_extra_fields(&mut extra_fields, &model)
        .map_err(|err| format!("持久化失败: {err}"))?;
    assert_eq!(persisted_checksum, saved_checksum);
    assert!(extra_fields.contains_key(COALSEAM_LEDGER_EXTRA_KEY));

    let loaded = load_from_extra_fields(&extra_fields)
        .map_err(|err| format!("反序列化加载失败: {err}"))?;
    assert_eq!(loaded, Some(model));

    if let Some(raw) = extra_fields.get_mut(COALSEAM_LEDGER_EXTRA_KEY) {
        *raw = raw.replace("微震预警闭环处置", "篡改后的备注内容");
    }
    assert_eq!(
        load_from_extra_fields(&extra_fields),
        Err(CoalseamLedgerError::ChainChecksumMismatch)
    );

    let error_samples = [
        CoalseamLedgerError::EmptyLedger,
        CoalseamLedgerError::LedgerCapacityExceeded,
        CoalseamLedgerError::DuplicateEntryId,
        CoalseamLedgerError::ChainChecksumMismatch,
        CoalseamLedgerError::InvalidMetricValue,
    ];
    for err in error_samples {
        let message = err.to_string();
        assert!(!message.is_empty());
        assert!(
            !message.chars().any(|ch| ch.is_ascii_alphabetic()),
            "错误文案不得包含英文字母: {message}"
        );
    }

    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("coalseam_strata_mitigation_ledger_model");

    let forbidden_tokens = [
        ["/", "/"].concat(),
        ["/", "*"].concat(),
        ["*", "/"].concat(),
        ["un", "safe"].concat(),
        ["ex", "tern"].concat(),
        ["trans", "mute"].concat(),
        ["Hash", "Map"].concat(),
        ["Hash", "Set"].concat(),
        [".un", "wrap("].concat(),
        [".ex", "pect("].concat(),
        ["pan", "ic!"].concat(),
        ["to", "do!"].concat(),
        ["unimple", "mented!"].concat(),
        ["Draw2d", "Color::Rgba"].concat(),
    ];
    let gen_ident = ["g", "en"].concat();

    let entries = fs::read_dir(&dir).map_err(|err| format!("读取目录失败: {err}"))?;
    let mut checked_files = 0usize;

    for entry_res in entries {
        let entry = entry_res.map_err(|err| format!("读取目录项失败: {err}"))?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("rs") {
            continue;
        }
        let content = fs::read_to_string(&path)
            .map_err(|err| format!("读取源码失败 {}: {err}", path.display()))?;
        for token in &forbidden_tokens {
            if content.contains(token.as_str()) {
                return Err(format!("文件 {} 包含禁用片段: {}", path.display(), token));
            }
        }
        if has_standalone_identifier(&content, &gen_ident) {
            return Err(format!("文件 {} 包含禁用标识符", path.display()));
        }
        checked_files += 1;
    }

    assert!(checked_files >= 5, "检查的源文件数量不足: {checked_files}");
    Ok(())
}
