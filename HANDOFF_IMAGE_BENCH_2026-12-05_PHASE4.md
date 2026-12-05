# 会话交接 — Image Bench（Phase 4 完成）

> 本文件已被 `HANDOFF_IMAGE_BENCH_2026-12-05_PHASE4_ACCEPTED.md` 取代（后者含宿主机与真实语料验收，供新会话使用）。

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r2，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`
**状态：** Phase 0–4 完成；Phase 5（QA）与 Phase 6（发布）未开始；仓库仍未 git init、未建 GitHub、CI 未运行、未打 release。

> 这是会话交接，不是仓库长期文档。新会话先读仓库里的 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md`，再读本文件。

---

## 0. 30 秒状态

- `skills/image-bench/` 已按 SPEC §12 落盘：`SKILL.md`、`references/{cli,json-schema,security}.md`、五个 `examples/`。
- Skill 是薄封装：只调用 CLI、解析 JSON，不含第二套解析逻辑；第一步 `image-bench --version`，失败只报「未安装」，不猜路径、不下载。
- 文档按 **实现** 写，未按 SPEC 的旧措辞照抄；有一处差异见 §5。
- **未在宿主机上按真实 CLI 输出执行示例**；`scripts/verify-skill.ps1` 未写，Skill ZIP 未打。
- 宿主机验收已跑：Windows x64 / Rust 1.100.1，**105 passed**（Linux 沙箱 106，差 1 个 `#[cfg(unix)]` 用例）；`--version` 正常；`serde_json 1.0.154`。真实语料 356 张 JPEG 已跑：`identify` 1 个 OneDrive 瞬时错误（`partial` exit 3），`meta` 356/356 成功。MSRV 1.80 与 fuzz 仍未验证。

## 1. 本次会话做了什么

1. 通读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md` 及 Phase 3 会话交接。
2. 核对 CLI 实际行为：`crates/cli/src/{args,main,commands,walk,table}.rs`、`crates/bench-core/src/{models/*,detection/format.rs,reader/limits.rs}`。
3. 写 `skills/image-bench/SKILL.md`：
   - 先决检查、信封检查顺序、两个命令速查、五个工作流索引、硬性安全规则、能力边界。
4. 写三份 references：
   - `cli.md`：参数、遍历排序、输出流、退出码、错误 / 警告码、单文件上限、确定性。
   - `json-schema.md`：信封、identify / meta item、metadata 六段、状态与警告对应、null 与省略规则、解析步骤。
   - `security.md`：只读、路径、GPS 默认策略、提示注入、残余风险。
5. 写五个示例工作流：批量识别、单张元数据、「打不开」与格式审计、扩展名造假、隐私审计。
6. 脚本核对：9 个文件齐全；无损坏字符；无 `rm` / `curl` / 下载类指令；文档内部引用路径全部存在；文档中的 JSON 字段名均在 `bench-core::models` 中有对应。
7. 更新 `HANDOFF.md`；新增本文件。

## 2. 已定决策（不要重开）

前几轮决策继续有效（独立仓库、只做 `identify` + `meta`、自研 EXIF、只读、`redacted` 只在 CLI 层、重复输入保留等，详见 `HANDOFF.md` §2）。

本次新增：

1. **Skill 的字段说明以实现为准**，SPEC 只作语义依据；实现与 SPEC 措辞冲突时，文档写实现并在交接中记录，不静默改 SPEC。
2. **GPS 默认只报存在性**：Skill 默认命令带 `--redact gps`；只有用户明确要坐标时才对单文件去掉脱敏。
3. **不写安装路径探测**：`--version` 失败即结束，不搜索磁盘、不下载。
4. **不把 table 当契约**：示例一律解析 JSON；table 只在用户明确要人读时提及。

## 3. 目录

```text
skills/image-bench/
├── SKILL.md
├── references/
│   ├── cli.md
│   ├── json-schema.md
│   └── security.md
└── examples/
    ├── identify-batch.md
    ├── inspect-metadata.md
    ├── detect-mislabelled.md
    ├── audit-formats.md
    └── audit-privacy.md
```

## 4. 验证记录

**已做（静态 / 脚本）：**

- 目录与文件名逐项对照 SPEC §12：一致。
- `grep` 检查无替换字符（U+FFFD）。
- `grep` 检查无删除 / 移动 / 下载 / 网络请求类指令。
- 文档内 `references/...`、`examples/...` 引用全部存在。
- 抽取文档中所有反引号标识符，与 `models/*.rs`、`format.rs`、`limits.rs` 的字段名对照：无拼写错误；剩余未匹配项全部是错误 / 警告码。
- 与实现逐项对照的关键点：`confidence` 仅 SVG 为 `heuristic`；`--max-files` 的 `SCAN_TRUNCATED` 无 `path`、`--max-depth` 的有 `path`；`supported = true` 时六段都出现；EXIF 可选字段省略而非 null；`--redact gps` 对原本 `absent` 的段仍为 `absent`；`PATH_NOT_DIRECTORY` / `INTERNAL_ERROR` 当前不会产生。

**宿主机验收（Windows 11 x64，cargo / rustc 1.100.1）：**

- `cargo test --workspace`：exit 0，105 passed（core 70、CLI 单元 11、CLI 黑盒 24）；比 Linux 少 1 个 `#[cfg(unix)]` 符号链接用例。
- `RUSTFLAGS="-D warnings"`：exit 0。第一次有 2 条 manifest 警告（`authors` / `rust-version` 未继承）；补成员继承后复跑，警告消失、仍 105 passed。
- `--version`：`image-bench 0.1.0`，exit 0。`Cargo.lock` 已刷新，`serde_json 1.0.154`。
- `cargo-audit` 未安装，跳过。
- 真实语料（`C:/Users/xheih/OneDrive/Pictures/已保存的图片`，356 张 JPEG）：`identify` 355 项 + 1 个 OneDrive 瞬时 `IO_ERROR`（os 389，`partial` exit 3）；随后 `meta` 356/356 成功（exit 0）。EXIF parsed 169 / absent 187；GPS redacted 31 / absent 325；ICC 16、XMP 49、IPTC 31；`damaged` 0、`consistent=false` 0、扩展名不符 0。产物哈希见 `TESTING.md` §2.2。

**未做：**

- Skill 示例未按真实 CLI 输出逐条实测（CLI 本身已在宿主机跑通）。
- 未写 `scripts/verify-skill.ps1`，未打 Skill ZIP。
- 未做 Skill 的自动化契约测试。

## 5. 发现的 SPEC / 实现差异

`docs/SPEC_V0.1.md` §6.2 写：「`heuristic`：文本或结构推断，目前只有 SVG 与 TIFF-based RAW 的分流。」

实现（`detection/magic.rs`）：CR2 靠 TIFF 头 + offset 8 的 `CR`，ORF 靠 `IIRO` / `MMOR`，RW2 靠 `IIU\0`，都是固定签名，返回 `Confidence::Certain`；普通 TIFF 也返回 `certain`。**只有 SVG 返回 `heuristic`。**

处置：Skill 文档按实现写（并注明「当前只可能是 SVG」）。留给后续决定：改 SPEC 措辞，或把 RAW 分流改成 `heuristic`（会改变 `identify` 输出，需先改 SPEC 并写修订记录）。

## 6. 下一步（按顺序）

1. **宿主机先做 Phase 3 验收**（仍未做）：`cargo test --workspace`、`RUSTFLAGS="-D warnings"`、`--version`、真实照片、`cargo audit`、git init / GitHub / CI。
2. **Phase 4 复核**：在宿主机用真实输出抽验五个示例；写 `scripts/verify-skill.ps1`；决定 §5 的差异怎么处理。
3. **Phase 5 — QA**：夹具脚本、只读证明、确定性、并发、属性测试、两个 fuzz target、item schema、PA-11 / PA-3、`FILE_CHANGED_DURING_READ` 与元数据预算兜底路径。
4. **Phase 6 — 发布**：0.1.0 构建、静态 CRT、SHA256SUMS、Skill ZIP、Release、干净环境冒烟。

## 7. 已知问题 / 明确缺口

- Skill 未在宿主机按真实 CLI 输出执行；`verify-skill.ps1`、Skill ZIP 未做。
- Windows x64 与 stable 1.100.1 已验收；真实语料仅 JPEG 356 张；MSRV 1.80、其它格式真实样本、junction / 长路径未验证；`cargo-audit` 未安装。
- `FILE_CHANGED_DURING_READ`、`metadata::scan` 预算兜底路径无自动测试。
- PA-11（TIFF 头部超限读 `next` 偏移）未修；PA-3（`max_bmff_depth` 死配置）未清。
- `schema/` 只有信封 schema，item schema 缺。
- SPEC §6.2 与实现的 `confidence` 差异未决。
- 未 git init / 未建 GitHub / CI 未运行 / 未打 release。

**任何未测试能力不得写成通过。**
