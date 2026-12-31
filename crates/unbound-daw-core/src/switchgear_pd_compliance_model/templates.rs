use std::sync::OnceLock;

use super::{COMPLIANCE_TEMPLATE_COUNT, PdComplianceTemplate};

static BUILT_IN_TEMPLATES: OnceLock<[PdComplianceTemplate; COMPLIANCE_TEMPLATE_COUNT]> =
    OnceLock::new();

pub fn built_in_compliance_templates() -> &'static [PdComplianceTemplate; COMPLIANCE_TEMPLATE_COUNT]
{
    BUILT_IN_TEMPLATES.get_or_init(|| {
        [
            PdComplianceTemplate {
                template_id: 101,
                name_zh: String::from("110千伏油浸式主变压器例行监测模板"),
                standard_ref_zh: String::from("国际电工标准60270局部放电测量规范"),
                attention_pc: 100.0,
                abnormal_pc: 300.0,
                critical_pc: 600.0,
                attention_pps: 60.0,
                critical_pps: 220.0,
            },
            PdComplianceTemplate {
                template_id: 102,
                name_zh: String::from("220千伏油浸式主变压器高敏监测模板"),
                standard_ref_zh: String::from("国际电工标准60270局部放电测量规范"),
                attention_pc: 80.0,
                abnormal_pc: 250.0,
                critical_pc: 500.0,
                attention_pps: 50.0,
                critical_pps: 180.0,
            },
            PdComplianceTemplate {
                template_id: 103,
                name_zh: String::from("500千伏特高压主变压器严控监测模板"),
                standard_ref_zh: String::from("国际电工标准60270局部放电测量规范"),
                attention_pc: 50.0,
                abnormal_pc: 150.0,
                critical_pc: 300.0,
                attention_pps: 40.0,
                critical_pps: 150.0,
            },
            PdComplianceTemplate {
                template_id: 104,
                name_zh: String::from("35千伏干式环氧浇注变压器监测模板"),
                standard_ref_zh: String::from("国际电工标准60270干式变压器局放规范"),
                attention_pc: 20.0,
                abnormal_pc: 60.0,
                critical_pc: 150.0,
                attention_pps: 45.0,
                critical_pps: 160.0,
            },
            PdComplianceTemplate {
                template_id: 105,
                name_zh: String::from("10千伏高压中置式开关柜带电检测模板"),
                standard_ref_zh: String::from("电力行业标准1630开关柜局放带电检测规范"),
                attention_pc: 120.0,
                abnormal_pc: 350.0,
                critical_pc: 800.0,
                attention_pps: 80.0,
                critical_pps: 260.0,
            },
            PdComplianceTemplate {
                template_id: 106,
                name_zh: String::from("35千伏高压铠装移开式开关柜监测模板"),
                standard_ref_zh: String::from("电力行业标准1630开关柜局放带电检测规范"),
                attention_pc: 100.0,
                abnormal_pc: 280.0,
                critical_pc: 650.0,
                attention_pps: 70.0,
                critical_pps: 240.0,
            },
            PdComplianceTemplate {
                template_id: 107,
                name_zh: String::from("110千伏气体绝缘全封闭组合电器监测模板"),
                standard_ref_zh: String::from("国际电工标准62478声电非常规局放检测规范"),
                attention_pc: 30.0,
                abnormal_pc: 80.0,
                critical_pc: 200.0,
                attention_pps: 35.0,
                critical_pps: 140.0,
            },
            PdComplianceTemplate {
                template_id: 108,
                name_zh: String::from("220千伏气体绝缘全封闭组合电器监测模板"),
                standard_ref_zh: String::from("国际电工标准62478声电非常规局放检测规范"),
                attention_pc: 20.0,
                abnormal_pc: 60.0,
                critical_pc: 150.0,
                attention_pps: 30.0,
                critical_pps: 120.0,
            },
            PdComplianceTemplate {
                template_id: 109,
                name_zh: String::from("110千伏高压电缆终端头带电监测模板"),
                standard_ref_zh: String::from("国际电工标准60270高压电缆局放评估规范"),
                attention_pc: 40.0,
                abnormal_pc: 120.0,
                critical_pc: 280.0,
                attention_pps: 50.0,
                critical_pps: 180.0,
            },
            PdComplianceTemplate {
                template_id: 110,
                name_zh: String::from("220千伏高压电缆中间接头监测模板"),
                standard_ref_zh: String::from("国际电工标准60270高压电缆局放评估规范"),
                attention_pc: 25.0,
                abnormal_pc: 75.0,
                critical_pc: 180.0,
                attention_pps: 40.0,
                critical_pps: 150.0,
            },
            PdComplianceTemplate {
                template_id: 111,
                name_zh: String::from("新能源升压站箱式变电站局放监测模板"),
                standard_ref_zh: String::from("电力行业标准1630开关柜与箱变带电检测规范"),
                attention_pc: 90.0,
                abnormal_pc: 260.0,
                critical_pc: 550.0,
                attention_pps: 65.0,
                critical_pps: 210.0,
            },
            PdComplianceTemplate {
                template_id: 112,
                name_zh: String::from("轨道交通牵引整流变压器局放监测模板"),
                standard_ref_zh: String::from("国际电工标准62478声电非常规局放检测规范"),
                attention_pc: 70.0,
                abnormal_pc: 200.0,
                critical_pc: 450.0,
                attention_pps: 55.0,
                critical_pps: 190.0,
            },
        ]
    })
}
