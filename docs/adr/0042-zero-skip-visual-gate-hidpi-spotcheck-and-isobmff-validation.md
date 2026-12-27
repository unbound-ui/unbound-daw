# 0042：全 PR 零豁免视觉门禁、1280×800 1.5× HiDPI 高密度抽检、ISO BMFF 盒结构硬校验与收口 Enforce 化

**Status**: accepted

我们决定在 Epoch 7 Track C（Milestone `#21`：`E7-desktop-focus-tempo-ui-gates`，关联 Spec `#148`，规划基线 `#1#issuecomment-8128931867`，承接 `ADR-0036`）对双平台视觉门禁与自动化收口流水线进行三项结构性升级，全面闭环 `A7-5`、`J7-2` 与 `J7-3`（所有 `.github/**` 变更统一归属 **Wave 2 总装**）：
1. **`A7-5` 消除 Wave 1C 视觉门禁豁免摩擦并启用 `verifyHubAndSpecClosure` `enforce` 模式**：升级 `.github/workflows/gate.yml` 与 `.github/visual-manifest.toml` 的视觉证据校验策略，将纯视图层（Wave 1C）离屏渲染视觉预览与桌面总装（Wave 2）双平台真机实拍纳入统一原生 `user-attachments` 证据链，彻底消除任何 PR 对文本跳过标记的需求；同时将 `check-visual-coverage.mjs` 中 `REQUIRED_SPEC_NUMBERS` 参数化为当前 Epoch 7 规格书列表（`#146`、`#147`、`#148`），在发布与收口流水线强制启用 `--closure-mode enforce`，并内置常驻视觉看板 Hub `#29`（含历史看板 `#132`/`#144`/`#145` 及新建 Epoch 7 看板）永不关闭的硬断言。
2. **`J7-2` 高密度 `1280×800 @ 1.5×` HiDPI 钢琴卷帘与混音台双平台实拍抽检**：在 Epoch 7 视觉场景（`.github/visual-scenarios/epoch7-workspace.json`）与 `.github/visual-manifest.toml` 新增高密度钢琴卷帘与多轨混音台两组 `1280×800 @ 1.5×` HiDPI 独立实例实拍（全量 `dark` + `light` 双主题、Linux Lavapipe + Windows 2025 VDD 双平台），补齐高密度交互界面在 150% 缩放下的实拍盲区。
3. **`J7-3` `check-visual-coverage.mjs` 轻量纯 JS ISO BMFF 盒结构硬校验**：在 `.github/visual-scenarios/check-visual-coverage.mjs` 内置零外部依赖的 ISO/IEC 14496-12 盒解析器，对所有 `.mp4` 实拍录像硬校验首盒为合法 `ftyp`、顶层 `moov` 盒偏移严格小于 `mdat`（验证 `-movflags +faststart` 流式前置）以及 `moov/mvhd` 解析出的实际播放时长满足最小下限（`>= 2.0s`）与上限（`<= 20.0s`），彻底杜绝伪造/截断/未优化 MP4 绕过门禁。

## Context

Epoch 6（`ADR-0036`）成功建立了双平台 `1280×800` 客户区归一化裁剪、分层驻留 MP4 录屏、开场双帧 SHA-256 稳定收敛以及 `verifyHubAndSpecClosure` 校验框架，但在进入 Epoch 7 规模化三路并行时仍暴露三类明确短板：

1. **Wave 1C 纯视图 PR 与视觉门禁存在结构性摩擦（`A7-5`）**：当前 `.github/visual-manifest.toml` 配置 `ui_paths = ["crates/unbound-daw/src/**", ".github/visual-scenarios/**"]`，`.github/workflows/gate.yml` 对所有命中 `ui_paths` 的 Ready PR 一律要求附挂 `user-attachments` 视觉截图或声明跳过豁免。然而 Wave 1C 严格受限于文件围栏，仅开发尚未接入 `app/`/`main.rs` 的纯视图模块（如 `views/tempo_track.rs`、`views/meters.rs`、`views/shortcuts.rs`），缺乏轻量化的离屏渲染视觉取证闭环，容易诱发豁免口子；此外，`check-visual-coverage.mjs` 当前将 `REQUIRED_SPEC_NUMBERS = [134, 135, 136]` 硬编码为 Epoch 6 规格书，且默认仅运行 `advisory` 模式，未在收口流水线强制拦截未闭合 Spec 或误关视觉看板。
2. **HiDPI `1.5×` 实拍仅覆盖窄视口，高密度钢琴卷帘与混音台存在抽检盲区（`J7-2`）**：Epoch 6 的 `epoch6-workspace.json` 仅在 `narrow_hidpi_chrome_polish`（`1024×720`、`scaleFactor: 1.5`）上验证了 150% HiDPI，而工作流中最密集的 `1280×800` 钢琴卷帘（多八度琴键标尺、密集音符网格与力度条）与混音台多轨推子区尚未在 `1.5×` HiDPI 下进行双平台实拍抽检，存在高 DPI 下推子标签裁切、琴键文字重叠或标尺错位的潜在回归风险。
3. **MP4 实拍录像校验停留在文件大小层面，缺少容器结构硬断言（`J7-3`）**：当前 `check-visual-coverage.mjs` 的 `verifyArtifactBundle` 对 `.mp4` 仅检查文件存在、`size > 0` 与 `size <= 4 MiB`，其 `--self-test` 甚至使用 `Buffer.alloc(4096, 0x4d)` 作为合法夹具，无法检测 `ffmpeg` 漏传 `-movflags +faststart`（导致 `moov` 落在文件尾部、GitHub 网页端播放器加载卡顿）、异常截断导致 0 秒黑屏录像或非 ISO BMFF 损坏文件。

## Decision

### 1. `A7-5`：全 PR 零豁免视觉门禁与 `verifyHubAndSpecClosure` `enforce` 化

#### A. 分层视觉取证策略（彻底消除文本跳过豁免）
- **Wave 1C（纯视图/状态层 PR）**：
  - 保留 `crates/unbound-daw/src/**` 受视觉门禁覆盖的原则，不放宽代码路径防护；
  - 在 Wave 2 配套提供可复用的轻量无头离屏预览取证脚本（消费 `OffscreenTestHarness` 输出的视图渲染 PNG 并转为合规 WebP，单张 `< 300 KB`），使 Wave 1C 纯视图 PR 在无需拉起完整双平台桌面的前提下，也能直接通过 `gh --attach` 上传真实离屏渲染 WebP 证据至 PR 正文/评论，天然通过 `gate.yml` 的 `user-attachments` 校验，实现**全 PR 零跳过豁免**；
  - 对纯文档 PR（如仅修改 `docs/adr/**`），因不命中 `ui_paths`，由 `gate.yml` 自动放行且不触发视觉证据门禁。
- **Wave 2（总装接线 PR）**：
  - 凡触碰 `crates/unbound-daw/src/{app,bridge,control,main.rs}` 或 `.github/visual-scenarios/**` 的 PR，必须提供 Linux Lavapipe + Windows 2025 VDD 双平台全量实拍 WebP + MP4 证据（直传原生 `user-attachments`），并归档至新建的 Epoch 7 视觉看板且挂接至常驻 Hub `#29`。
- **`gate.yml` 收紧策略（Wave 2 执行）**：
  - 在 `.github/workflows/gate.yml` 的视觉交付证据校验步骤中，移除对常规功能/视图 PR 的宽泛文本豁免提示，明确所有触碰 `ui_paths` 的 Ready PR 均需提供原生 `user-attachments` 视觉证据（Wave 1C 提供无头离屏 WebP，Wave 2 提供双平台真机 WebP + MP4）。

#### B. `verifyHubAndSpecClosure` 参数化与 `enforce` 收口门禁
- 在 `.github/visual-scenarios/check-visual-coverage.mjs` 中升级 `verifyHubAndSpecClosure(closureData, options)`：
  1. **参数化 Spec 列表与看板 ID**：
     - 将默认常量更新为 `DEFAULT_REQUIRED_SPEC_NUMBERS = [146, 147, 148]` 与 `DEFAULT_BOARD_ID = "epoch7-workspace"`；
     - 支持通过 `options.requiredSpecs` / CLI 参数 `--required-specs 146,147,148` 与 `--board-id epoch7-workspace` 动态指定，消除跨 Epoch 硬编码漂移。
  2. **常驻视觉看板永不关闭硬断言**：
     - 校验 `hub.number === 29`、`hub.state === "open"` 且正文含 `<!-- visual-hub -->` 及当前 `boardId` 登记；
     - 校验历史常驻视觉看板（`#132`、`#144`、`#145` 等在 `closureData.preservedBoards` 中声明的看板）以及当前 Epoch 7 看板均满足 `state === "open"` 且保留 `visual-board` 标签；任一常驻视觉看板被误关立即在 `advisory` 与 `enforce` 两种模式下**双双硬失败**。
  3. **收口流水线 `enforce` 强制执行**：
     - 开发期 PR 校验运行 `--closure-mode advisory`（检查 Hub `#29` 结构与看板不误关，不要求未合龙的 Spec 提前关闭）；
     - Epoch 收口与发布前校验工作流强制以 `--closure-mode enforce --required-specs 146,147,148 --board-id epoch7-workspace` 执行，要求 `#146`、`#147`、`#148` 全部处于 `closed` 状态且 Hub `#29` 已完成 Epoch 7 看板登记。

### 2. `J7-2`：高密度 `1280×800 @ 1.5×` HiDPI 钢琴卷帘/混音台双平台实拍矩阵

Wave 2 新增 `.github/visual-scenarios/epoch7-workspace.json` 与采集驱动 `.github/visual-scenarios/run-e7-visual-capture.mjs`，并更新 `.github/visual-manifest.toml`（`[[visual_boards]] id = "epoch7-workspace"`，`[[surfaces]] id = "daw-e7-workspace"`），强制双平台（Linux Lavapipe + Windows 2025 VDD）与双主题（`dark` + `light`）覆盖以下验收矩阵：

| 场景 ID | 媒体 | 主题 | 目标客户区尺寸 / 缩放 | 核心验收覆盖点 |
| :--- | :---: | :---: | :---: | :--- |
| `native_focus_and_tempo_curve` | WebP | `dark`, `light` | `1280×800` · `1.0×` | `A7-2` + `A7-3` UI：轨名/工程标题/参数直输原生焦点高亮与快捷键隔离、速度轨 `Step`/`Linear` 曲线节点、多拍号标尺标记与片段瞬态保护伸缩选择器 |
| `piano_roll_dense_hidpi_150` | WebP | `dark`, `light` | `1280×800` · `1.5×` (`isolatedInstance`) | `J7-2`：高密度多八度 MIDI 音符网格、琴键标尺、底部力度条在 `1.5×` HiDPI 下的清晰度与零文字重叠/裁切 |
| `mixer_multitrack_hidpi_150` | WebP | `dark`, `light` | `1280×800` · `1.5×` (`isolatedInstance`) | `J7-2` + `J7-1`：多轨推子、声像、静音/独奏、立体声电平条与次级底部状态栏 `ExportAcousticSummary::format_compact_loudness()` 紧凑响度在 `1.5×` HiDPI 下的防挤压排版 |
| `narrow_hidpi_status_loudness` | WebP | `dark`, `light` | `1024×720` · `1.5×` (`isolatedInstance`) | `J7-1` + 既有窄视口防回归：窄视口下速度轨折叠态、顶栏分组省略、协同条/Toast 独立预算与底部状态栏紧凑响度展示 |
| `daw_e7_full_workflow` | MP4 | `dark`（开场双帧稳定） | `1280×800` · `15fps` | `A7-2` + `A7-3` + `J7-1` + `J7-3`：开场双帧 SHA-256 稳定 → 原生文本聚焦与快捷键隔离 → 速度轨阶跃/斜坡节点与多拍号编辑 → 瞬态保护伸缩切换 → 钢琴卷帘/混音台切换 → WAV 导出并在次级状态栏复核 `LUFS`/`dBTP`（分层驻留 `250ms`/`700ms`，满足 ISO BMFF `+faststart` 与时长下限） |

- **静态清单硬校验扩展（`verifyManifestAndScenario`）**：
  - 保留原有 `1024×720` 窄视口必选校验；
  - 新增高密度 `1280×800 @ 1.5×` HiDPI 必选抽检断言：场景 JSON 中至少存在 `>= 2` 个声明 `viewport = 1280×800` 且 `scaleFactor >= 1.5`（含 `isolatedInstance: true`）的静态场景（覆盖钢琴卷帘与混音台）。

### 3. `J7-3`：`check-visual-coverage.mjs` 轻量纯 JS ISO BMFF 盒结构硬校验

在 `.github/visual-scenarios/check-visual-coverage.mjs` 新增零外部依赖纯函数 `inspectIsoBmffMp4(buf)`，由 `verifyArtifactBundle` 对每个 `flows[].id + ".mp4"` 强制执行：

1. **顶层盒遍历协议（ISO/IEC 14496-12）**：
   - 从偏移 `0` 开始按大端序读取 8 字节盒头：`size32 = buf.readUInt32BE(offset)`，`type = buf.subarray(offset + 4, offset + 8).toString("ascii")`；
   - 处理三种合法盒长编码：
     - `size32 >= 8`：`boxSize = size32`，`headerSize = 8`；
     - `size32 === 1`：读取紧随其后的 64 位无符号整数 `largesize = Number(buf.readBigUInt64BE(offset + 8))`，要求 `largesize >= 16`，`headerSize = 16`；
     - `size32 === 0`：表示该盒延伸至文件末尾（`boxSize = buf.length - offset`）；
     - 其余情况（`size32 < 8` 或 `offset + boxSize > buf.length`）立即判定为容器结构损坏并报错。
2. **四项硬校验不变量**：
   - **合法签名**：首个顶层盒必须为 `ftyp`（`topBoxes[0]?.type === "ftyp"`），且至少包含 4 字节 `major_brand`；
   - **`+faststart` 前置断言**：顶层盒中必须同时存在 `moov` 与 `mdat`，且 `moovOffset < mdatOffset`（拦截未启用 `-movflags +faststart` 的慢加载录像）；
   - **`moov/mvhd` 时长解析**：在 `moov` 载荷区内按相同盒遍历规则定位子盒 `mvhd`（FullBox：4 字节 `version + flags`）：
     - `version === 0`（载荷长度 `>= 24`）：`timescale = readUInt32BE(payload + 12)`，`duration = readUInt32BE(payload + 16)`；
     - `version === 1`（载荷长度 `>= 36`）：`timescale = readUInt32BE(payload + 20)`，`duration = Number(readBigUInt64BE(payload + 24))`；
     - 要求 `timescale > 0` 且计算时长 `durationSec = duration / timescale` 为有限正数；
   - **时长下限与上限断言**：`durationSec >= minDurationSec`（默认 `MIN_MP4_DURATION_SECS = 2.0`，支持在场景 `flow.minDurationSec` 覆盖）且 `durationSec <= maxDurationSec`（默认 `20.0s`）。
3. **`--self-test` 升级清单**：
   - 新增纯 JS 最小合法 ISO BMFF MP4 合成器 `createSyntheticMp4({ durationSec, timescale, moovBeforeMdat, includeFtyp, includeMvhd, mvhdVersion })`，替换原有 `Buffer.alloc(4096, 0x4d)` 占位；
   - 必须覆盖以下新增正/负向离线自测用例：
     - 正向：`version=0` 与 `version=1` 的 `mvhd` 合法 `+faststart` MP4 通过校验；
     - 负向 1：缺失 `ftyp`（原始垃圾字节）被拦截；
     - 负向 2：`mdat` 位于 `moov` 之前（未开启 `+faststart`）被拦截；
     - 负向 3：`moov` 内缺失 `mvhd` 或 `timescale == 0` 被拦截；
     - 负向 4：`durationSec < minDurationSec`（如 `0.5s` 截断录像）被拦截；
     - 负向 5：常驻视觉看板（Hub `#29` 或历史看板 `#132`/`#144`/`#145`）状态变为 `closed` 被 `verifyHubAndSpecClosure` 拦截。

### 4. 双平台实拍红线与不可妥协底线（Wave 2 延续强校验）

1. `crates/unbound-daw/src/main.rs` 永久保留 `.with_desktop_startup_warmup(false)`；
2. `with_control_extension` 所有非只读 `app.daw.*` 控制指令执行后必须显式调用 `runtime.invalidate()`；
3. 控制面启动参数固定 `--ctl --ctl-http --ctl-no-auth`，Windows 端本地 HTTP 严格串行排队（`enqueueHttp` + `Connection: close`）；
4. Linux Lavapipe 无头实拍环境必须安装 `fonts-noto-cjk`，确保全中文 UI 文案无方块乱码；
5. 双平台 WebP 严格归一化至场景声明客户区像素尺寸（`1280×800` 或 `1024×720`），保留两两 SHA-256 去重与 `exports/acoustic-report.json` 零削波/零 NaN 校验；
6. 常驻视觉看板 Hub `#29`（含 `#132`/`#144`/`#145` 及新建 Epoch 7 看板）永不关闭。

## Considered Options

- **调用外部 `ffprobe` / `mediainfo` 子进程校验 MP4 的 `+faststart` 与时长**：会引入 CI Runner 外部二进制版本差异与离线自测环境依赖，且 `ffprobe` 默认不直接暴露顶层 `moov`/`mdat` 字节偏移序。纯 Node.js `Buffer` ISO BMFF 盒解析仅需约 90 行无依赖代码，毫秒级执行且 `--self-test` 100% 确定性。
- **直接将 `crates/unbound-daw/src/views/**` 从 `.github/visual-manifest.toml` 的 `ui_paths` 中剔除来避免 Wave 1C 视觉门禁**：会制造严重回归漏洞，导致后续直接修改视图排版的单 PR 绕过视觉审查。保留 `ui_paths` 防护并通过 Wave 1C 无头离屏 WebP 取证闭环，既守住视觉防线又彻底实现零跳过豁免。
- **仅在 `1024×720` 窄视口下保留 `1.5×` HiDPI 实拍而不增加 `1280×800` 高密度抽检**：无法暴露 1280×800 主工作区在 150% 缩放下钢琴卷帘密集音符与混音台多轨推子的布局溢出问题。新增两张独立实例 `1280×800 @ 1.5×` 抽检（双平台双主题）成本可控且收益最高。

## Consequences

- Wave 1C 与 Wave 2 全链路告别文本跳过豁免，形成“无头离屏 WebP（Wave 1C）+ 双平台真机 WebP/MP4（Wave 2）”的完整视觉防线；
- 高密度钢琴卷帘与多轨混音台在 `1280×800 @ 1.5×` HiDPI 下的双平台双主题表现纳入硬性实拍抽检矩阵；
- `check-visual-coverage.mjs` 具备纯 JS ISO BMFF 容器结构与时长硬校验能力，杜绝非 `+faststart` 与截断 MP4 流入视觉看板；
- `verifyHubAndSpecClosure --closure-mode enforce` 在收口阶段自动守卫 Epoch 7 Spec（`#146`/`#147`/`#148`）完整闭环与 Hub `#29`（含历史视觉看板）永不误关。
