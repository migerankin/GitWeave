# GitWeave 架构与交互语义

## 1. 分层

```
用户图形操作
   │
   ├─ 前端 Operation Interpreter（src/logic/interpreter.ts）
   │     把拖拽/连线解释为 OperationRequest（意图 + 粗粒度合法性提示）
   │
   ├─ Rust operations.rs（后端唯一权威）
   │     ├─ validator.rs   采集事实：当前分支、HEAD、是否干净、进行中操作、分支集合
   │     ├─ branch/tag/merge/rebase/cherry_pick/reset/revert.rs  构造命令 + 风险等级
   │     ├─ preview.rs     临时克隆中真实执行命令 → 冲突状态 + 操作后真实 DAG
   │     └─ 输出 OperationPlan（校验消息、影响范围、命令、旧→新映射、预览 DAG）
   │
   ├─ 前端预览弹窗：展示计划 + 前后 DAG 对比 + 命令清单 + 风险确认
   │
   └─ Rust executor.rs：重新校验 → 重新预演 → 保存引用快照 → 逐条执行 →
         重新读取仓库状态 → 写操作记录（用于撤销）
```

前端从不修改图形数据来"假装"操作成功：执行完成后画布数据全部来自后端重新读取的真实仓库状态。

## 2. 数据模型

见 `src/types/git.ts` 与 `src-tauri/src/model.rs`（字段一一对应，serde camelCase）：

- `Commit`：hash、shortHash、message、author、authorEmail、timestamp、parentHashes、childHashes、isMerge、isHead、branches、tags
- `Branch`：name、commitHash、isCurrent、isRemote、upstream、isProtected、ahead、behind
- `Graph`：commits、branches、tags、head、currentBranch、repositoryStatus、loadedAt、truncated
- `OperationPlan`：id、type、title、source、target、affectedCommits、affectedBranches、commands、previewGraph、riskLevel、conflictStatus、isValid、validationMessages、rewrittenCommits、snapshotRefs、undoable、involvesRemote、requiresCleanWorktree、previewDurationMs

`git log --graph` 的字符图从不进入数据层；所有数据来自 `git log --pretty=format:`、`git show-ref`、`git rev-parse`、`git status --porcelain` 等结构化输出。

## 3. 图形操作 → Git 操作映射

| 图形操作 | 解释 | Git 实现 | 校验要点 |
| --- | --- | --- | --- |
| 双击提交 | 查看详情 | 读取 `git show -s` | 只读 |
| 拖动提交 → 分支标签（`data-drop=branch`） | Cherry-pick | `checkout 目标` → 逐个 `cherry-pick` → 恢复原分支 | 提交须同分支连续且从旧到新；已在目标中的跳过；Merge 提交拒绝 |
| 拖动分支标签 → 提交 | 移动分支指针 | 快进：`merge --ff-only`；回退：`branch -f` 或 `reset --soft/--mixed` | 当前分支不可直接回退（需 Reset）；分叉拒绝 |
| 拖动分支标签 → 分支标签 | Merge | `checkout 目标` → `merge [--ff-only / --no-ff / --no-edit]` | 源已被包含则拒绝；远程分支拒绝 |
| 拖动分支标签 → 删除区 | 删除分支 | `branch -d` / `branch -D` | 当前分支禁止；未合并需显式高风险确认 |
| 拖动提交 → 提交 | Reorder / Rebase | 尖端连续区间：`checkout --detach base` → 顺序 `cherry-pick` → `branch -f`；跨分支：`rebase --onto` | 仅线性区间可重排；Merge 提交拒绝；环禁止 |
| 拖动连线端点（父端/子端） | Rebase | `rebase --onto 新父 旧父 分支` | 新父不能是子提交后代；边界必须是分支祖先 |
| 提交间拖出连线 | Merge | 自动识别源/目标分支后执行 Merge | 必须能解析出两个不同本地分支 |
| 多选提交 + Squash | Squash | `checkout 分支` → `reset --soft 区间父` → `commit -m` | 区间必须连续且末端为分支尖端 |
| 右侧面板 Reset | Reset | 当前分支 `reset --soft/--mixed/--hard`；非当前分支 `branch -f` | Hard 默认阻断 |
| 右侧面板 Revert | Revert | `revert --no-edit` | Merge 提交拒绝（缺 mainline） |
| 右侧面板 Amend | Amend | `commit --amend [-m]` | 仅当前分支尖端且工作区干净 |
| 右侧面板创建分支/标签 | Create | `branch <name> <commit>` / `tag [-a -m] <name> <commit>` | 名称合法性、重名 |
| 双击/按钮切换分支 | Checkout | `checkout <branch>`；提交则 `checkout --detach` | 进行中操作禁止 |

前端负责"意图识别 + 提示"，任何一项最终语义都由后端按参数重新推导，前端无法直接注入命令。

## 4. 操作预览与冲突预演

1. `plan_operation` 采集事实并构造命令列表（参数数组）。
2. 需要预演的操作（Cherry-pick、Merge 且会产生合并提交、Rebase、Squash、Reorder、Revert、Amend）：
   - `git clone --shared --quiet -c ... <repo> <temp>`：对象库共享，速度快；**不使用 worktree**，因为 worktree 与原仓库共享 refs，预演中的 `branch -f` / `reset` 会污染真实仓库。
   - clone 不会继承源仓库的 local config，而预演里的 `cherry-pick` / `rebase` / `commit` 都要写提交对象，因此用 `git clone -c user.name=… -c user.email=… -c commit.gpgsign=false -c core.autocrlf=<源仓库值>` 把身份与换行符配置写进预演仓库（`-c` 放在 `clone` 之后才是 clone 自己的 `--config` 选项，会持久化到新仓库）。
   - **镜像引用**：clone 会为源仓库每个本地分支自动创建 `refs/remotes/origin/*`，这些引用不属于真实仓库状态——重写历史后它们仍指向旧提交，会让旧提交保持可达，既污染预览 DAG，也会让"旧 Hash → 新 Hash"映射失效。因此预演前先 `remote remove origin`、清空 `refs/remotes/*`，再按真实仓库的 `refs/remotes/*` 逐一 `update-ref` 复制回来。
   - 在临时仓库内为所有本地分支补齐 `refs/heads/*`（clone 只检出默认分支）。
   - 按顺序执行计划命令；任一步失败：
     - 索引出现未合并条目（`git ls-files -u`）或输出含 `CONFLICT` → `conflictStatus = detected`，**阻断执行**；
     - 其它失败 → `conflictStatus = unknown`，同样阻断（宁可阻断也不冒险）。
   - 全部成功则读取临时仓库的真实 DAG 作为"操作后预览"，并通过（提交信息 + 作者时间）把旧提交映射到新 Hash。
   - 无论结果如何都删除临时目录。
3. 只移动引用的操作（Checkout、创建/删除/重命名分支、创建/删除标签、Reset、Move Branch）标记 `conflict_status = not-needed`，预览弹窗只展示引用变化。
4. 预览结果全部落在 `OperationPlan` 中，前端仅做展示。

## 5. 安全规则（后端强制）

1. 存在进行中的 Merge / Rebase / Cherry-pick / Revert / Bisect → 一律阻断。
2. 历史重写类操作要求工作区与暂存区干净（未跟踪文件除外），未提交修改不会被静默覆盖。
3. 禁止删除当前检出分支。
4. 远程跟踪分支不可直接移动/删除；已推送分支被重写时给出明确警告（本应用不执行 Force Push）。
5. Hard Reset、强制删除未合并分支必须 `allowDangerous`（预览弹窗中的显式风险确认）。
6. Rebase 目标不能是分支自身的后代（防环）；重放边界必须是分支祖先，否则判定语义不明并阻断。
7. 批量 Cherry-pick 必须同分支连续且按从旧到新排列。
8. 执行前保存 `refs/heads` 与 `refs/tags` 快照（`RefSnapshot`）。
9. 任何命令失败后立即尝试 `--abort` 清理，并重新读取真实仓库状态返回给前端，不假设仓库仍处于原状态。
10. 撤销时要求：工作区干净、所有相关引用仍等于记录中的"操作后"值；否则拒绝撤销。

## 6. 撤销机制

- 每次成功执行写入 `OperationRecord`（操作前快照 + 操作后快照）到应用配置目录 `<appConfig>/operation-log/<repoHash>.json`。
- 撤销步骤：校验引用未变 → 删除本次新建的引用 → `update-ref` 恢复旧值 → `reset --hard` 让工作区匹配。
- 仅"最近一次未恢复"的记录可撤销；已恢复记录会标记 `restored`。

## 7. 前端渲染要点

- ELK layered 布局方向 RIGHT：旧提交在左、新提交在右。
- 节点尺寸固定 268×76，ELK 使用固定尺寸参与布局，避免重叠。
- 连线为三次贝塞尔曲线（`getBezierPath`），箭头标记表示父→子方向；非第一父边（Merge 的第二父）使用虚线。
- 分支配色：从每个分支尖端沿第一父链回溯，先到先得，保证同一分支的链路颜色一致。
- 拖拽：提交节点用 Vue Flow 原生拖动（连线实时更新），松手时用 `elementsFromPoint` 命中 `data-drop` 目标解析意图；分支标签使用 pointer 事件自绘拖拽 + 落点提示。
- 非法目标在拖拽过程中即红色反馈并显示原因，无法进行"模糊拖拽"。

## 8. Windows 路径注意事项（真实踩过的问题）

Rust 的 `std::fs::canonicalize` 在 Windows 上返回 verbatim 路径 `\\?\C:\...`。如果把这种字符串作为参数交给 `git clone`，git 会按 scp 风格 URL（`host:path`）解析，报错：

```
ssh: Could not resolve hostname \\?\e: Name or service not known
fatal: Could not read from remote repository.
```

处理方式：

- `git::normalize_path` 统一剥离 `\\?\` 与 `\\?\UNC\` 前缀，所有仓库路径先规范化再使用；
- 预演克隆的源路径统一转成 `file:///C:/...` 形式的 URL；
- 克隆按 `--shared` + file URL → 普通 file URL → `--shared` + 本地路径 三级回退，全部失败才判定为"无法预演"并阻断执行。

## 9. 未实现的部分（明确不以可用状态呈现）

- 冲突解决界面（检测到冲突即阻断）
- Merge 提交的 Cherry-pick / Revert（需 mainline）
- Force Push 与任何远程写操作
- Restore 指定文件历史版本
