# 0020：工程自动保存、跨平台原子落盘与崩溃恢复机制

**Status**: accepted

我们决定在 `unbound-daw-core` 既有 Schema v1 持久化与原子写入基础（ADR-0002 / `crates/unbound-daw-core/src/persistence.rs`）之上，建立独立槽位目录隔离、Manifest 完整性校验、轮转保留上限、严格遵循 Windows `FlushFileBuffers` 写句柄规范的工程自动保存与启动崩溃恢复机制（`crates/unbound-daw-core/src/autosave.rs`）：

1. **独立自动保存槽位目录与命名规范（绝不覆写用户主工程文件）**：
   - 自动保存快照严格存放在与主工程文件分离的独立目录 `<slot_dir>`（例如 `<autosave_root>/<project_key>/`），确保任何自动保存或崩溃中断都不会污染、截断或覆盖用户手工保存的主工程文件。
   - 目录内固定文件布局：
     - 自动保存槽位文件：`slot-<sequence:06>-rev<revision>.udaw.autosave.json`（格式与 `ProjectEnvelope` / `SCHEMA_VERSION_V1` 100% 兼容，直接复用 `encode_envelope_json` / `decode_json`）；
     - 元数据索引清单：`manifest.json`（`AutosaveManifest`，`manifest_version = AUTOSAVE_MANIFEST_VERSION_V1 = 1`）；
     - 保留备份归档目录：`backups/backup-<sequence:06>-rev<revision>.udaw.json`（当用户选择 `RecoveryAction::KeepBackup` 时落盘）。

2. **Manifest 完整性校验、纯 Rust FNV-1a 校验和与先写后删轮转策略**：
   - `AutosaveSlotEntry` 记录每份槽位的权威元数据：`slot_id: u64`、`sequence: u64`（单调递增）、`project_revision: ProjectRevision`、`saved_at_unix_ms: u64`、`byte_len: u64`、`fnv1a_64_checksum: u64`（零第三方依赖纯 Rust 64-bit FNV-1a 哈希）、`relative_file_name: String`。
   - `AutosavePolicy` 控制自动保存策略：`max_slots: usize`（默认 `DEFAULT_AUTOSAVE_MAX_SLOTS = 8`，合法范围 `1..=MAX_AUTOSAVE_SLOTS(64)`）、`min_interval_secs: u64`、`min_revisions_delta: u64`、`enabled: bool`。
   - **崩溃安全写入顺序（Write-Ahead Slot Rotation）**：
     1. 将新快照按 `save_envelope_atomic` 写入新槽位文件并完成落盘；
     2. 计算新槽位字节长度与 `fnv1a_64` 校验和，追加至 `AutosaveManifest::slots`，置 `clean_shutdown = false`，递增 `next_sequence`，通过原子临时文件写入并替换 `manifest.json`；
     3. 仅在 `manifest.json` 原子更新成功后，删除超出 `policy.max_slots` 的最旧冗余槽位文件（删除旧文件失败不影响已提交的新槽位）。
     该顺序保证在任意一步突然断电或进程被杀时，磁盘上始终存在至少一份完整、可校验的最新健康快照。

3. **跨平台原子落盘与 Windows `FlushFileBuffers` 规范**：
   - 在 `persistence.rs` 与 `autosave.rs` 共用的原子写入路径中，临时文件 `.{file_name}.tmp.{pid}.{seq}` 必须以 `OpenOptions::new().write(true).create_new(true)` 创建写入，依次执行 `file.write_all(...)`、`file.flush()`、`file.sync_all()` 后关闭句柄，再执行原子替换。
   - **Windows `FlushFileBuffers` 硬约束**：在 Windows 上对只读句柄（`File::open`）调用 `sync_all()` 会触发 `ERROR_ACCESS_DENIED`。因此：
     - 任何需要对已有文件显式刷盘的路径，必须先以 `OpenOptions::new().write(true).open(&path)` 打开写句柄后再调用 `sync_all()`；
     - `sync_parent_dir` 仅在 `#[cfg(unix)]` 下对父目录调用 `File::open(parent)?.sync_all()`，在 `#[cfg(windows)]` 下不做目录只读句柄 `sync_all()`，并确保目标文件本身已完成 `FlushFileBuffers`；
     - 针对 Windows 上 `fs::rename` 覆盖已存在目标文件的平台差异，在 `persistence.rs` 中补齐跨平台安全原子替换封装（先尝试直接 `fs::rename`，若在 `#[cfg(windows)]` 下遇到已存在目标冲突则通过同目录安全替换策略保证原子切换且不遗留孤儿临时文件）。

4. **脏状态检测与启动恢复决策（`Recover` / `Discard` / `KeepBackup`）**：
   - **干净关闭与脏状态判定**：
     - 用户显式保存主工程或应用正常退出时调用 `mark_clean_shutdown(slot_dir, clean_revision)`，原子更新 `manifest.clean_shutdown = true` 与 `manifest.last_clean_revision = Some(clean_revision)`；
     - 启动时调用 `detect_recovery_candidate(slot_dir, registry)`：若 `manifest.json` 不存在则返回 `Ok(None)`；若 `manifest.clean_shutdown == false` 或存在 `slot.project_revision > manifest.last_clean_revision` 的槽位，则判定存在未恢复脏会话。
   - **坏槽位自动降级校验**：
     - 按 `sequence` 降序遍历 `manifest.slots`，对每个槽位依次校验：① 文件存在且字节数等于 `byte_len`；② 读取全文计算 `fnv1a_64` 与 `fnv1a_64_checksum` 精确一致；③ `decode_json(&content, registry)` 通过 Schema v1 与全部 `Project::validate` 领域不变量校验。
     - 若最新槽位因磁盘截断或外部篡改校验失败，自动跳过该槽位并递增 `RecoveryCandidate::skipped_corrupt_slots`，降级尝试次新槽位，直至找到首个健康候选；若全部槽位均损坏则返回 `Ok(None)`（不阻塞应用启动）。
   - **三类启动恢复决策（`apply_recovery_action`）**：
     - `RecoveryAction::Recover`：加载首个健康槽位返回 `RecoveryOutcome::Recovered { outcome, slot }`，保留自动保存槽位直至用户完成下次显式保存；
     - `RecoveryAction::Discard`：删除全部活跃槽位文件并原子重写干净 `manifest.json`（`clean_shutdown = true`, `slots = []`），返回 `RecoveryOutcome::Discarded { removed_slots }`；
     - `RecoveryAction::KeepBackup`：将首个健康槽位原子写入 `<slot_dir>/backups/backup-<sequence:06>-rev<revision>.udaw.json`，随后清理全部活跃自动保存槽位并重置干净 `manifest.json`，返回 `RecoveryOutcome::BackedUp { backup_path, removed_slots }`。

5. **Wave 0 冻结的 `unbound-daw-core::autosave` 共享契约清单**：
   - 常量：`AUTOSAVE_MANIFEST_VERSION_V1`、`DEFAULT_AUTOSAVE_MAX_SLOTS`、`MAX_AUTOSAVE_SLOTS`；
   - 类型：`AutosavePolicy`、`AutosaveSlotEntry`、`AutosaveManifest`、`RecoveryCandidate`、`RecoveryAction`、`RecoveryOutcome`、`AutosaveError`；
   - 顶层 API：
     - `pub fn fnv1a_64(bytes: &[u8]) -> u64`
     - `pub fn write_autosave_slot(slot_dir: &Path, project_key: &str, source_project_path: Option<&Path>, project: &Project, policy: &AutosavePolicy, now_unix_ms: u64) -> Result<AutosaveSlotEntry, AutosaveError>`
     - `pub fn mark_clean_shutdown(slot_dir: &Path, clean_revision: ProjectRevision) -> Result<(), AutosaveError>`
     - `pub fn detect_recovery_candidate(slot_dir: &Path, registry: &dyn NodeRegistry) -> Result<Option<RecoveryCandidate>, AutosaveError>`
     - `pub fn apply_recovery_action(slot_dir: &Path, action: RecoveryAction, registry: &dyn NodeRegistry) -> Result<RecoveryOutcome, AutosaveError>`

## Considered Options

- **定时直接覆写用户主工程文件**：一旦崩溃发生在半写状态或用户误操作后希望放弃更改，会直接损毁或污染用户原始工程；独立槽位目录 + 启动恢复三选一彻底隔离主工程安全边界。
- **使用 SQLite / WAL 或引入第三方哈希 crate（如 `sha2` / `crc32fast`）**：违背 Epoch 4 零新增外部依赖纪律且对 JSON 工程快照过度设计；纯 Rust 64-bit FNV-1a 校验和结合 JSON 解析与 `Project::validate` 领域校验即可实现零依赖的完整性防篡改与断电截断识别。
- **在 Windows 上对父目录调用 `File::open(parent)?.sync_all()` 或引入 `windows-sys` `ReplaceFileW` FFI**：前者在 Windows 必定返回 `ERROR_ACCESS_DENIED`，后者违反全仓零 `unsafe` / 零新增依赖红线；遵循 `OpenOptions::new().write(true)` 刷盘规范与纯 Rust 标准库安全替换封装可同时在 Linux 与 Windows 稳定通过 CI 与真机验证。

## Consequences

- Wave 0 在 `crates/unbound-daw-core/src/{lib.rs, autosave.rs}` 冻结契约后，Wave 1A 在 `autosave.rs` 与 `persistence.rs` 完成跨平台实现与集成测试，与 Wave 1B / Wave 1C 零冲突。
- Wave 2 桌面壳层只需对接 `write_autosave_slot`、`mark_clean_shutdown`、`detect_recovery_candidate` 与 `apply_recovery_action` 即可提供零内部术语的启动恢复横幅/弹窗，并在双平台真机视觉实拍中验证恢复流程。
- 全仓维持零新增外部依赖、零 `unsafe`、零 `.rs` 解释性注释，单一集成测试入口完整覆盖轮转上限、坏槽位降级与恢复三动作。
