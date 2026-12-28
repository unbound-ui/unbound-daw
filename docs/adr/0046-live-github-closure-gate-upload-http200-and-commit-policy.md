# 0046：实态 GitHub API 闭环门禁、视觉附件上传 HTTP 200 抽检与零豁免提交策略

**Status**: accepted

我们决定在 Epoch 8 Track B（Milestone `#23`：`E8-track-b-mcp-stem-governance`，Spec Issue `#159`，基线 `main` @ `d57fdd8c`）中一次性清零 Epoch 7 遗留的三项工程治理建议（Advisories #4/#5/#6），构建端到端防绕过、防死链、防误关看板的自动化交付门禁体系。具体确立三项架构决策：

1. **Advisory #4（实态 GitHub API 闭环校验）**：将 `.github/visual-scenarios/check-visual-coverage.mjs` 中的 `verifyHubAndSpecClosure` 从仅支持静态 JSON 夹具升级为同时支持 `--live-github` 实态 GitHub REST API 拉取校验，在线核验 Goal Issue `#1`、常驻 Hub `#29`、全部历史与当前 `visual-board` 看板、Epoch Spec Issue 与 Milestone 的实时开闭状态，并接入 `.github/workflows/gate.yml`（PR 阶段 `advisory` 守卫）与 `.github/workflows/release.yml`（发版前 `enforce` 阻断守卫）。
2. **Advisory #5（视觉附件上传后 HTTP 200 抽检）**：新增零外部依赖脚本 `.github/visual-scenarios/verify-visual-upload.mjs`，对上传至 GitHub 视觉看板或 PR 的 `user-attachments` 媒体链接（WebP/PNG/MP4/WAV）执行上传后 HTTP 200（含 302 跟随与 405 Range 回退）、合法 `Content-Type` 白名单与非零 `Content-Length` 抽检，并与 `check-visual-coverage.mjs --live-github --verify-uploads` 串联，彻底阻断死链、登录重定向 HTML 页或空体积附件落盘。
3. **Advisory #6（全量提交与 PR 元数据零跳过视觉门禁标记）**：在 `.github/workflows/gate.yml` 新增无条件执行的硬性门禁步骤，扫描 PR 标题、PR 实时正文及本次变更范围内的全部 commit message，一律拦截任何字面包含跳过视觉门禁标记的提交或 PR；同步在 `CONTRIBUTING.md` 与 `AGENTS.md` 的项目专属区块（受管模板块之外）固化“零视觉豁免”与“严禁字面出现跳过视觉门禁标记”红线。

## Context

Epoch 7（`ADR-0042`）在 `check-visual-coverage.mjs` 中建立了 `verifyHubAndSpecClosure` 逻辑与 ISO BMFF MP4 容器结构校验，但在收口审计中仍遗留三项工程治理缺口（Advisories #4/#5/#6）：

1. **闭环校验停留在静态夹具（Advisory #4）**：当前 `check-visual-coverage.mjs` 仅通过 `--closure-fixture <path>` 读取本地 JSON 夹具文件，未直接调用 GitHub REST API 核验远端实态；同时 `.github/workflows/release.yml` 为纯薄壳直接委托上游发版工作流，发版前缺少对 Hub `#29`、常驻视觉看板（`#28`、`#60`、`#89`、`#119`、`#132`、`#144`、`#157` 及后续 Epoch 看板）、Spec Issue 与 Milestone 实态闭环的硬拦截。
2. **视觉附件上传后缺少远端可访问性抽检（Advisory #5）**：现有 `verifyArtifactBundle` 仅校验本地磁盘上的 WebP/MP4/WAV 文件完整性，但 `gh --attach` 上传或人工贴链至 GitHub 视觉看板后，若遭遇权限截断、CDN 上传半途失败、链接拼写错误或返回 `text/html` 登录页，本地校验无法发现，导致看板出现死链或 0 字节损坏附件。
3. **跳过视觉门禁标记仅在命中 `ui_paths` 时扫描 PR 正文与评论（Advisory #6）**：当前 `gate.yml` 的视觉交付校验仅在 `matched_files` 非空时运行，既不扫描 PR 标题，也不扫描 `git log` 中的 commit message，且对非 UI PR 完全跳过，导致提交历史或 PR 元数据仍可能字面残留跳过视觉门禁的豁免标记，削弱“全 PR 零豁免”的制度刚性。

## Decision

### 1. Advisory #4：`verifyHubAndSpecClosure` 升级 `--live-github` 实态 API 校验

#### A. CLI 协议与默认参数（`.github/visual-scenarios/check-visual-coverage.mjs`）

在保留既有 `--self-test`、`--artifacts-dir` 与 `--closure-fixture` 100% 向后兼容的前提下，新增 `--live-github` 模式与以下参数：

| CLI 参数 | 默认值 | 说明 |
| :--- | :--- | :--- |
| `--live-github` | `false` | 启用实时 GitHub REST API 拉取并组装 `closureData` |
| `--repo <owner/repo>` | `process.env.GITHUB_REPOSITORY` 或 `unbound-ui/unbound-daw` | 目标仓库标识 |
| `--hub-issue <num>` | `29` | 常驻视觉总览 Hub Issue 编号 |
| `--board-id <id>` | `epoch8-workspace` | 当前验收周期视觉看板锚点 ID（兼容任意 Epoch 覆盖） |
| `--board-issue <num>` | 自动发现 | 显式指定当前看板 Issue 编号；省略时从 Hub `#29` 正文或 `visual-board` 标签开单列表按 `<!-- visual-board-id: <boardId> -->` 自动解析 |
| `--preserved-boards <csv>` | `28,60,89,119,132,144,157` | 必须永久保持 `open` 的历史常驻视觉看板编号列表 |
| `--required-specs <csv>` | `158,159,160` | 当前 Epoch 必选 Spec Issue 编号列表（可参数化覆盖） |
| `--required-milestones <csv>` | 空（发版门禁传入如 `22,23,24`） | 需校验闭环状态的 Milestone 编号列表 |
| `--goal-issue <num>` | `1` | 总目标 Goal Issue 编号，必须永久保持 `open` |
| `--closure-mode <mode>` | `enforce` | `advisory`（仅强制校验 Hub/Goal/常驻看板不误关）或 `enforce`（额外强制全部 Spec 与 Milestone 已 `closed`） |
| `--verify-uploads` | `false` | 联动 Advisory #5：提取目标视觉看板正文与评论中的 `user-attachments` 链接并执行 HTTP 200 抽检 |

#### B. 远端实态拉取与不变量校验规则

1. **零外部依赖网络客户端**：复用 Node.js 24 原生 `fetch`（支持依赖注入 `fetchImpl` 以供 `--self-test` 离线单测），请求头固定 `Accept: application/vnd.github+json`、`User-Agent: unbound-daw-closure-gate`；鉴权令牌依次读取 `process.env.GITHUB_TOKEN || process.env.GH_TOKEN`（公开仓读公开 Issue 允许匿名回退，私有仓或遇 401/403 立即显式报错）。
2. **重试与超时策略**：单次请求超时 `15000ms`；仅对网络抖动、`429`、`502`、`503`、`504` 执行最多 2 次指数退避重试（`500ms`、`1500ms`），对 `401`、`403`、`404` 立即 Fail-Fast。
3. **强制闭环不变量（`verifyHubAndSpecClosure` 扩展）**：
   - **Goal Issue 永不关闭**：若配置 `goalIssue`（默认 `#1`），要求 `goal.state === "open"`（`advisory` 与 `enforce` 双模式硬失败）；
   - **Hub `#29` 完整登记**：`hub.number === 29`、`hub.state === "open"`、正文含 `<!-- visual-hub -->` 且登记当前 `boardId` 或 `#<boardNum>`；
   - **历史与当前视觉看板永不关闭**：`board` 与全部 `preservedBoards`（`#28`、`#60`、`#89`、`#119`、`#132`、`#144`、`#157`）必须全部满足 `state === "open"`，且当前 `board` 带有 `visual-board` 标签与 `<!-- visual-board-id: <boardId> -->` 锚点（`advisory` 与 `enforce` 双模式硬失败）；
   - **Spec Issue 与 Milestone 实态收口**：在 `enforce` 模式下，全部 `requiredSpecs` 必须为 `state === "closed"`；若指定 `requiredMilestones`，则每个 Milestone 必须满足 `state === "closed"` 且 `open_issues === 0`。

#### C. CI / 发版工作流接入设计

- **`.github/workflows/gate.yml`**：
  - 当变更涉及 `.github/visual-scenarios/**` 时，自动执行 `node .github/visual-scenarios/check-visual-coverage.mjs --self-test` 与 `node .github/visual-scenarios/verify-visual-upload.mjs --self-test`；
  - 在 `pull_request`（非 draft）上运行轻量实态守卫 `node .github/visual-scenarios/check-visual-coverage.mjs --live-github --closure-mode advisory`（确保任何 PR 合并前常驻 Hub `#29` 与历史视觉看板未被误关，且不阻塞开发期尚未关闭的 Spec）。
- **`.github/workflows/release.yml`**：
  - 保留现有薄壳委托上游 `release-manual-reusable.yml@main` 的架构，在 `permissions` 补充 `issues: read`，新增前置作业 `closure-guard`（`runs-on: ubuntu-latest`、`timeout-minutes: 5`），并通过 `release.needs: [closure-guard]` 串行守卫；
  - 新增可选工作流输入 `closure_specs`（默认 `"158,159,160"`）、`closure_milestones`（默认 `"22,23,24"`）、`closure_board_id`（默认 `"epoch8-workspace"`）；
  - 当 `inputs.dry_run != true` 时，`closure-guard` 以 `--live-github --closure-mode enforce --verify-uploads` 执行硬校验；当 `inputs.dry_run == true` 时以 `--live-github --closure-mode advisory --verify-uploads` 执行试运行核验，避免阻塞日常试跑同时仍校验看板结构与附件可访问性。

### 2. Advisory #5：新增 `.github/visual-scenarios/verify-visual-upload.mjs` 上传后 HTTP 200 抽检

#### A. 脚本接口与零依赖架构

新增独立可执行 ES Module `.github/visual-scenarios/verify-visual-upload.mjs`（同样零外部 npm 依赖，纯 Node.js 24 原生 `fetch` + `node:http` 自测），导出核心函数供 `check-visual-coverage.mjs` 直接复用：

- `extractAttachmentUrls(markdownText) -> string[]`：提取全部去重后的 `https://github.com/user-attachments/(assets/[A-Za-z0-9-]+|files/[0-9]+/[^\s)"'>]+)` 链接；
- `probeAttachmentUrl(url, options) -> Promise<ProbeResult>`：对单个链接执行 HTTP 实态探活；
- `verifyUploadedUrls(urls, options) -> Promise<{ ok: boolean, results: ProbeResult[], errors: string[] }>`：并发度受控（默认 `concurrency = 4`）批量抽检。
- **CLI 用法**：
  - `node .github/visual-scenarios/verify-visual-upload.mjs --url <u1> [--url <u2> ...]`
  - `node .github/visual-scenarios/verify-visual-upload.mjs --markdown-file <path>`
  - `node .github/visual-scenarios/verify-visual-upload.mjs --repo <owner/repo> --issue <num>`（拉取 Issue 正文与全部评论提取附件链接）
  - `node .github/visual-scenarios/verify-visual-upload.mjs --self-test`（离线本地 `127.0.0.1:0` 临时 HTTP 服务全场景单测）

#### B. HTTP 200 / `Content-Type` / 非零 `Content-Length` 抽检协议

1. **重定向与探测策略**：
   - 使用 `redirect: "follow"` 自动跟随 GitHub `user-attachments` 到 CDN（如 `objects.githubusercontent.com`）的 `302` 重定向（最多 5 跳），鉴权头仅在目标主机为 `github.com` / `api.github.com` 时发送，重定向至第三方预签名 CDN URL 时不透传 `Authorization` 头；
   - 首选 `HEAD` 请求降低带宽消耗；若远端返回 `405 Method Not Allowed`、`501 Not Implemented` 或响应头缺少 `Content-Length`，自动回退为 `GET` 请求并携带 `Range: bytes=0-0`（接受 `200` 或 `206 Partial Content`，从 `Content-Range: bytes 0-0/<total>` 解析总字节数，或读取实际响应体字节数校验 `> 0`）。
2. **三项硬断言**：
   - **状态码断言**：最终状态码必须为 `200`（或 Range 回退场景下的 `206`）；任何 `4xx`/`5xx`/网络超时一律判失败；
   - **`Content-Type` 白名单断言**（取分号前主类型并转小写）：
     - 允许视觉/声学证据类型：`image/webp`、`image/png`、`video/mp4`、`audio/wav`、`audio/x-wav`、`audio/wave`；
     - 对 `application/octet-stream` 仅在 URL 路径或 `Content-Disposition` 文件名明确以 `.webp`/`.png`/`.mp4`/`.wav` 结尾时放行；
     - 硬性拦截 `text/html`（典型私有仓未鉴权重定向登录页或 404 错误页）、`application/json`、`text/plain` 或缺失 `Content-Type`；
   - **非零体积断言**：解析出的 `Content-Length`（或 `Content-Range` 总长度）必须为有限正整数且 `> 0`（对 `0` 字节空附件或无法确定体积的响应直接失败并输出 URL 与原因）。
3. **离线 `--self-test` 覆盖矩阵**：
   - 临时启动本地 `node:http` 环回服务器，确定性覆盖 6 组用例：
     1. 合法 `200` + `image/webp` / `video/mp4` / `audio/wav` + 非零 `Content-Length` → 通过；
     2. `302` 重定向至合法 `200` 媒体资源 → 通过；
     3. `HEAD` 返回 `405` 时自动回退 `GET Range: bytes=0-0` 返回 `206` + `Content-Range: bytes 0-0/1024` → 通过；
     4. `404` / `500` 状态码 → 失败；
     5. `200` 但 `Content-Type: text/html; charset=utf-8` → 失败；
     6. `200` 但 `Content-Length: 0` → 失败。

### 3. Advisory #6：禁止 commit message 与 PR 元数据字面出现跳过视觉门禁标记

#### A. `.github/workflows/gate.yml` 新增无条件硬门禁

在 `gate.yml` 的 `gate` 作业中新增无条件步骤 `校验禁止跳过视觉门禁标记`（位于 `校验提交标题` 之后，**不依赖** `steps.changes.outputs.code_changed` 或 `ui_paths`，对全部 `pull_request`、`merge_group` 与 `push` 均强制运行）：

1. **全量扫描范围**：
   - **PR 标题**：`github.event.pull_request.title`（`pull_request` 事件下）；
   - **PR 实时正文**：优先经 GitHub REST API 拉取最新 `body`，失败时回退事件载荷 `github.event.pull_request.body`；
   - **全部提交说明**：对 `base..HEAD`（或单提交 `HEAD`）执行 `git log --format=%H%x1f%B%x1e`，逐条扫描每个提交的标题行与完整正文。
2. **匹配规则与拦截动作**：
   - 使用不区分大小写的正则表达式检测方括号包裹的跳过视觉门禁字面标记（模式等价于拼接 `r"\[" + r"skip-" + r"visual(?::\s*[^\]]*)?\]"`，在实现脚本中可按字符类或分段字面量构造，避免误报常规中文描述）；
   - 一旦任一 PR 标题、PR 正文或提交说明命中，立即以非零状态码退出，并在 `$GITHUB_STEP_SUMMARY` 写入中文失败摘要（指明违规位置为 PR 标题、PR 正文或具体短 SHA 提交），提示修改 PR 信息或重写提交历史后重新推送。
   - **边界澄清**：该门禁仅扫描 PR 元数据与 Git 提交说明，不扫描仓库源码或测试夹具（如 `check-visual-coverage.mjs` 内部的离线负向单测代码）。

#### B. `CONTRIBUTING.md` 与 `AGENTS.md` 规范固化

严守模板托管区块规则，**绝不修改** `<!-- PENGJ_TEMPLATE_START --> ... <!-- PENGJ_TEMPLATE_END -->` 内部内容，仅在两份文档块外的项目专属区块新增“零视觉豁免与提交信息红线”章节：

- **`CONTRIBUTING.md`（块外追加）**：
  - 明确所有涉及界面或视觉场景的 PR 必须附带原生 `user-attachments` 视觉交付证据（离屏预览或双平台实拍），实行零视觉门禁豁免；
  - 明确禁止在任何 PR 标题、PR 正文或 Git commit message 中字面书写跳过视觉门禁的方括号标记，违者将被服务端 `gate` 工作流无条件拦截。
- **`AGENTS.md`（块外追加）**：
  - 向所有自动化 Agent（Wayfinder / Wave / 收口代理）明确零豁免硬红线：描述该政策时一律使用中文术语（如“跳过视觉门禁标记”），严禁在 commit message、PR 标题或 PR 正文中字面拼出该方括号标记；
  - 明确视觉附件上传至看板后必须经过 `verify-visual-upload.mjs` HTTP 200 抽检，发版前必须通过 `check-visual-coverage.mjs --live-github --closure-mode enforce`。

### 4. Wave 1B 文件围栏与验证要求

- **Wave 1B 允许修改/新增的工程治理文件（与 Track A / C 零交集）**：
  - `.github/visual-scenarios/check-visual-coverage.mjs`（升级 `--live-github`、`--verify-uploads` 与离线单测）
  - `.github/visual-scenarios/verify-visual-upload.mjs`（新增 HTTP 200 / `Content-Type` / 非零 `Content-Length` 抽检脚本与 `--self-test`）
  - `.github/workflows/gate.yml`（新增无条件禁含跳过视觉门禁标记扫描、视觉脚本 `--self-test` 与 PR 实态 `advisory` 闭环守卫）
  - `.github/workflows/release.yml`（新增 `closure-guard` 实态 `enforce` + `--verify-uploads` 发版守卫）
  - `CONTRIBUTING.md`、`AGENTS.md`（块外项目专属规范补充）
- **不可妥协红线**：
  - 所有 GitHub Actions 工作流步骤名称与面向人的摘要保持中文（通过 `gate check-ci-lang` 与 `check-lang`）；
  - 不关闭或修改任何常驻 `visual-board` 看板（`#29`、`#28`、`#60`、`#89`、`#119`、`#132`、`#144`、`#157`）与 Goal Issue `#1`；
  - 零新增第三方 npm 包或外部 CLI 依赖，全部脚本仅依赖 Node.js 24 原生标准库。

## Considered Options

- **调用外部 `gh api` / `curl` 子进程实现 `--live-github` 与 HTTP 200 抽检**：在 CI 与本地 Windows/Linux 环境需要额外处理 CLI 登录态、参数转义与跨平台差异，且难以在 `--self-test` 中做毫秒级确定性离线单测；采用 Node.js 24 原生 `fetch` + `node:http` 环回自测，零外部依赖且跨平台行为 100% 一致。
- **仅在发版工作流 `release.yml` 中运行 `verifyHubAndSpecClosure --live-github` 而不在 `gate.yml` 运行**：如果开发期有人意外关闭 Hub `#29` 或历史常驻看板，直到发版时才会暴露；在 `gate.yml` 增加轻量的 `--live-github --closure-mode advisory` 可在 PR 阶段即时拦下误关看板，而 `release.yml` 的 `enforce` 模式守住发版前 Spec 与 Milestone 100% 收口。
- **仅通过 `CONTRIBUTING.md` 软约定禁止跳过视觉门禁标记，不在 `gate.yml` 强制拦截**：文档约定容易被并行 Agent 在撰写 PR 正文或提交摘要时无意触发；在 `gate.yml` 部署无条件提交与 PR 元数据扫描，将软约束升级为不可绕过的服务端硬门禁。

## Consequences

- Epoch 收口与发版流水线不再依赖人工组装本地 JSON 夹具，直接以远端 GitHub API 实态为准守卫 Goal `#1`、Hub `#29`、全部历史/当期视觉看板、Spec 与 Milestone 闭环。
- 视觉看板与 PR 挂载的所有 `user-attachments` 链接均具备自动化 HTTP 200、`Content-Type` 与非零 `Content-Length` 抽检，彻底杜绝死链与 0 字节损坏附件。
- `gate.yml` 无条件拦截 commit message 与 PR 元数据中的跳过视觉门禁字面标记，配合 `CONTRIBUTING.md` 与 `AGENTS.md` 规范固化，形成“代码 + 流程 + 文档”三位一体的零豁免防线。
