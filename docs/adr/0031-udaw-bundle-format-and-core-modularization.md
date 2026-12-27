# 0031：`.udaw` 自包含工程资产打包格式、跨平台原子落盘与 `unbound-daw-core` 核心模块拆解

**Status**: accepted

我们决定在 100% 兼容既有 Schema v1（`SCHEMA_VERSION_V1 = 1`）单文件 `.udaw` JSON 工程、且零新增第三方密码学或归档依赖的前提下，在 `crates/unbound-daw-core/src/bundle.rs` 建立支持音频资产内容去重与 SHA-256 完整性校验的自包含 `.udaw` 工程包格式与跨平台原子落盘协议；同时将 `crates/unbound-daw-core/src/{bus.rs, diff.rs, model.rs}` 三个超千行核心文件按职责无损目录化拆解至单文件严格 `< 600` LOC，保持 `unbound_daw_core::*` 全部公开 API、序列化格式与错误变体零破坏兼容。具体确立四项架构决策：

1. **双形态兼容的 `.udaw` 工程包格式与内容去重（`crates/unbound-daw-core/src/bundle.rs`）**：
   - **向后兼容双形态识别**：
     - **遗留单文件形态（Legacy Single-File JSON）**：当 `load_project_bundle(path, registry)` 检测到 `path` 为常规文件时，直接委托 `persistence::load_file` 读取标准 Schema v1 `ProjectEnvelope`，返回 `LoadedProjectBundle { outcome, manifest: None, assets: BTreeMap::new(), missing_assets: Vec::new() }`，确保 Epoch 1–5 所有历史 `.udaw` 文件零迁移无损打开。
     - **自包含工程包目录形态（Directory Bundle，`.udaw`）**：当 `save_project_bundle(path, project, assets)` 写出自包含工程包或加载器检测到 `path` 为目录时，采用固定白盒目录布局：
       - `<name>.udaw/project.json`：标准 Schema v1 `ProjectEnvelope`（与 `persistence::encode_envelope_json` 完全一致，保持人类与 Agent 白盒可读与 Git 友好）；
       - `<name>.udaw/manifest.json`：`ProjectBundleManifest`（`bundle_version = BUNDLE_FORMAT_VERSION_V1 = 1`，`project_file = "project.json"`，`assets: BTreeMap<AudioAssetId, BundledAssetEntry>`）；
       - `<name>.udaw/assets/<sha256_hex>.wav`：按内容 SHA-256 去重落盘的音频资产二进制文件。
   - **零新增外部依赖的纯 Rust SHA-256 与去重规则**：
     - 为维持 `unbound-daw-core` 极简依赖树（仅保留 `serde`、`serde_json`、`thiserror`）且避免触动 `.config/hakari.toml`，在 `bundle.rs` 内提供零 `unsafe`、确定性纯 Rust FIPS 180-4 实现 `pub fn sha256_hex(bytes: &[u8]) -> String`（输出 64 位小写十六进制字符串）。
     - 打包保存时：遍历 `project.audio_assets`，校验传入 `assets: &BTreeMap<AudioAssetId, Vec<u8>>` 覆盖工程中每个已注册音频资产（缺失则拒绝保存并返回 `BundleError::MissingInputAsset(AudioAssetId)`）；按 `sha256_hex(&bytes)` 生成规范相对路径 `assets/<sha256_hex>.wav`，同步计算 `content_fnv1a_64 = autosave::fnv1a_64(&bytes)`；若多个 `AudioAssetId` 对应相同字节内容，物理上仅落盘一份 `assets/<sha256_hex>.wav`，清单中各自记录独立的 `BundledAssetEntry`。
     - 写入 `project.json` 前，将克隆后的 `Project` 中每个 `AudioAssetRef::relative_path` 规范化为对应的 `assets/<sha256_hex>.wav`，彻底杜绝宿主机绝对路径泄漏到工程文件与 UI 文案。
   - **路径安全守卫与结构化完整性诊断**：
     - 加载清单时强制校验：`bundle_version == BUNDLE_FORMAT_VERSION_V1`、`project_file == "project.json"`，以及每条 `BundledAssetEntry::bundle_rel_path` 必须满足纯相对 POSIX 路径前缀 `assets/`、严禁 `..` / 前导 `/` / `\` / 盘符（违者返回 `BundleError::InvalidRelativePath`），防止路径穿越。
     - 对每个清单条目读取物理资产文件并核对 `byte_len` 与 `sha256_hex`：
       - 严格模式 `load_project_bundle(path, registry)`：发现缺失文件返回 `BundleError::MissingAsset { asset_id, bundle_rel_path }`，发现长度或哈希失配返回 `BundleError::AssetChecksumMismatch { asset_id, bundle_rel_path, expected_sha256, actual_sha256 }`，绝不静默丢轨；
       - 诊断/宽松模式 `load_project_bundle_lenient(path, registry)`：文件缺失时收集结构化 `MissingBundledAsset { asset_id, bundle_rel_path, expected_sha256 }` 并返回 `LoadedProjectBundle`，供桌面端弹出缺失资产重新定位提示；但对存在文件的内容哈希损坏依然硬拦截返回 `BundleError::AssetChecksumMismatch`。

2. **跨平台原子落盘顺序与 Windows `FlushFileBuffers` 铁律（`persistence.rs` + `bundle.rs`）**：
   - **提交点顺序（Commit-Point Ordering）**：`save_project_bundle` 严格按三阶段顺序执行：
     1. 确保 `<bundle>/` 与 `<bundle>/assets/` 目录存在，对每个去重后的 `assets/<sha256_hex>.wav` 若目标尚未存在或字节长度不匹配，调用 `persistence::write_bytes_atomic` 落盘；
     2. 通过 `persistence::save_envelope_atomic` 原子写入 `<bundle>/project.json`；
     3. 最后通过 `persistence::write_bytes_atomic` 原子写入 `<bundle>/manifest.json` 作为唯一提交点。任意阶段异常中断均不会留下指向未落盘资产的半成品清单。
   - **Windows `FlushFileBuffers` 铁律**：包内所有临时文件替换与落盘均复用 `persistence::write_bytes_atomic` 与 `persistence::sync_file_write_handle`：
     - 调用 `sync_all()` 前必须使用 `OpenOptions::new().write(true).open(path)` 获取可写句柄（禁止以只读 `File::open` 调用 `sync_all()`，彻底避免 Windows `FlushFileBuffers` 抛出 `os error 5 Access Denied`）；
     - 父目录 `File::open(parent)?.sync_all()` 严格限定在 `#[cfg(unix)]` 下编译，`#[cfg(not(unix))]` 为安全空操作。

3. **Wave 0 冻结的 `unbound_daw_core::bundle` 共享契约（`crates/unbound-daw-core/src/bundle.rs` + `lib.rs`）**：
   - 为保证 Wave 1A（核心存储实现）与 Wave 1C / Wave 2（桌面打开/保存对话框与 UX 接线）零冲突并行，Wave 0 在 `crates/unbound-daw-core/src/bundle.rs` 先行冻结公开常量、结构体、错误枚举与顶层函数签名（桩实现，逻辑由 Wave 1A 完整落地）：
     - 常量：`BUNDLE_FORMAT_VERSION_V1 = 1`、`BUNDLE_MANIFEST_FILE = "manifest.json"`、`BUNDLE_PROJECT_FILE = "project.json"`、`BUNDLE_ASSETS_DIR = "assets"`；
     - 核心类型：`BundledAssetEntry`、`ProjectBundleManifest`、`MissingBundledAsset`、`LoadedProjectBundle`、`BundleError`；
     - 核心函数：`sha256_hex`、`save_project_bundle`、`load_project_bundle`、`load_project_bundle_lenient`；
     - 在 `crates/unbound-daw-core/src/lib.rs` 统一注册 `pub mod bundle;` 与全量 `pub use bundle::{...};`。

4. **`unbound-daw-core` 三大千行核心文件模块化拆分蓝图（A6-2 core，全员 `< 600` LOC）**：
   - 现状（基线 `1507ab08`）：`crates/unbound-daw-core/src/bus.rs`（`62.5 KB`）、`diff.rs`（`61.4 KB`）、`model.rs`（`37.8 KB`）均已超过 1,000 LOC 警戒线，混合了类型定义、错误枚举、核心校验、状态机执行与视图投影逻辑。
   - 拆分铁律：分别替换为目录模块 `src/model/`、`src/bus/`、`src/diff/`，**每个 `.rs` 文件严格 `< 600` LOC**（目标 `< 480` LOC），全仓 `.rs` 严格零注释、0 `unsafe` / 0 `extern`，并保持 `unbound_daw_core::{model, bus, diff}::*`、`unbound_daw_core::*` 及 `pub(crate) use apply::apply_transaction_to_snapshot`（供 `preview.rs` 消费）100% 零破坏兼容。

   - **`crates/unbound-daw-core/src/model/` 拆分映射**：

| 目标文件 | 预估行数 | 职责边界与归属符号 |
| :--- | ---: | :--- |
| `model/mod.rs` | ~50 | 子模块声明与全量 `pub use` 重导出（对外零路径变化） |
| `model/error.rs` | ~165 | `ModelError` 全部变体与 `thiserror` 诊断消息 |
| `model/types.rs` | ~240 | 范围常量（`MIN_TRACK_GAIN_DB` 等）、强类型值对象（`MidiPitch`、`MidiVelocity`、`GainDb`、`Pan`）、混音路由枚举（`BusKind`、`BusTarget`、`SendTap`）及实体定义（`BusSend`、`MixerBus`、`MidiNote`、`MidiClip`、`Track`、`Project` 与 `Project::new`） |
| `model/validate.rs` | ~360 | `MixerBus::validate`、`MidiClip::validate`、`Track::validate`、`Project::validate`、自动化目标边界解析（`resolve_automation_target_bounds`、`resolve_patch_float_param_bounds`）、调制源校验（`validate_modulator_source`）与 Kahn 拓扑排序（`validate_bus_routing_acyclic`） |

   - **`crates/unbound-daw-core/src/bus/` 拆分映射**：

| 目标文件 | 预估行数 | 职责边界与归属符号 |
| :--- | ---: | :--- |
| `bus/mod.rs` | ~55 | 子模块声明、全量 `pub use` 重导出及 `pub(crate) use apply::apply_transaction_to_snapshot` |
| `bus/command.rs` | ~300 | `Actor`、`HistoryConfig`、`HistoryEntrySummary`、`Command` 全部变体、`ConflictEntityRef`、`RevisionConflict`、`Transaction`、`CommitOutcome` |
| `bus/error.rs` | ~135 | `BusError` 全部变体及 `From<IdError>` / `From<ModelError>` |
| `bus/engine.rs` | ~225 | `HistoryEntry`、`TransactionBus` 结构与公开事务/历史/预览方法（`new`、`dispatch`、`dispatch_checked`、`undo`、`redo`、`rollback_to_revision`、`begin_preview`、`commit_preview`、`discard_preview`） |
| `bus/apply.rs` | ~445 | `pub(crate) fn apply_transaction_to_snapshot`、`ensure_patch_ids`、`apply_command` 命令分发 |
| `bus/clip_ops.rs` | ~175 | 复杂 MIDI Clip 变换逻辑（`apply_split_midi_clip`、`apply_duplicate_midi_clip`） |
| `bus/conflict.rs` | ~235 | 冲突检测实体集合提取（`collect_affected_entities`） |

   - **`crates/unbound-daw-core/src/diff/` 拆分映射**：

| 目标文件 | 预估行数 | 职责边界与归属符号 |
| :--- | ---: | :--- |
| `diff/mod.rs` | ~45 | 子模块声明与全量 `pub use` 重导出 |
| `diff/types.rs` | ~185 | `EntityChange`、`ProjectDiff`、`FieldChange`、`DiffSummary`、`DetailedProjectDiff`、`GhostChangeKind`、`GhostClipOverlay`、`GhostNoteOverlay`、`GhostParamOverlay`、`DiffOverlaySnapshot` |
| `diff/entity.rs` | ~235 | `compute_project_diff`、`summarize_changes`、`diff_track`、`diff_bus`、`diff_clip` |
| `diff/fields.rs` | ~340 | `compute_detailed_project_diff`、`diff_track_fields`、`diff_send_fields`、`diff_bus_fields`、`diff_clip_fields`、`diff_note_fields`、`diff_extra_fields`、`push_field_if_changed`、`to_json_opt` |
| `diff/fields_graph.rs` | ~220 | `diff_patch_fields`、`diff_automation_lane_fields`、`diff_modulator_fields`、`diff_modulation_route_fields` |
| `diff/overlay.rs` | ~320 | `build_diff_overlay_snapshot`、`collect_track_overlay_changes`、`collect_bus_overlay_changes`、`collect_patch_param_overlays`、`push_param_overlay_if_changed` |

## Considered Options

- **采用 ZIP 单文件压缩归档（引入 `zip` / `flate2` crate）作为 `.udaw` 工程包格式**：虽然外观为单文件，但会为 `unbound-daw-core` 引入重型压缩/归档依赖链、增加每次增量保存的整包重写 I/O 放大，且破坏白盒 JSON 的直接可检视性与内容级去重增量更新能力；采用目录包（`project.json` + `manifest.json` + `assets/<sha256>.wav`）并原生兼容旧版单文件 JSON，在增量保存、白盒可读性、零新增依赖与跨平台原子落盘之间达到最优平衡。
- **在 `unbound-daw-core` 引入外部 `sha2` crate 计算资产哈希**：会扩张核心 crate 依赖树并要求同步刷新 `cargo-hakari`；在 `bundle.rs` 中内建 ~85 行纯 Rust 零 `unsafe` FIPS 180-4 `sha256_hex`（并通过 NIST 标准测试向量单测验收）即可零成本保持核心依赖洁净。
- **按字段数平均切分 `bus.rs` / `diff.rs` / `model.rs` 或更改公开模块路径**：随意切分会导致循环引用或破坏外部调用路径；按“类型/错误/校验/执行/投影”高内聚职责拆分为目录模块并在 `mod.rs` 全量重导出，可实现 100% 零破坏且每个子文件稳定落在 `< 480` LOC。

## Consequences

- Wave 0 冻结 `crates/unbound-daw-core/src/bundle.rs` 与 `lib.rs` 导出后，Wave 1A 可在独占围栏内完成 `.udaw` 资产打包逻辑、`persistence.rs` 协作复用、`e6_bundle_and_split.rs` 原子读写与损坏校验集成测试，以及 `model/`、`bus/`、`diff/` 三个目录模块的无损拆解，与 Track B / Track C 零冲突。
- 桌面端（Wave 2）打开/保存 `.udaw` 时可直接调用统一入口 `save_project_bundle` / `load_project_bundle` / `load_project_bundle_lenient`，自动兼容既有单文件工程与新一代自包含工程包，且双平台彻底免疫 Windows `FlushFileBuffers` 权限错误。
- `crates/unbound-daw-core/src/**` 全部 `.rs` 文件严格满足 `< 600` LOC、零注释、零 `unsafe` / 零 `extern` 与单集成测试入口 `tests/integration/main.rs` 门禁。
