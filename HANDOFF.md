# Image Bench — 会话交接

**日期：** 2026-12-06
**状态：** 0.1.0 已定版；Phase 0–5 完成；Phase 6（发布）物料与干净环境冒烟完成，tag / GitHub Release 见仓库 Releases。仍待补：文件符号链接与 UNC 的权限环境复测、>260 不承诺、真实非 JPEG / RAW 语料、性能实测
**规格：** `docs/SPEC_V0.1.md`（r3，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`

---

## 0. 30 秒状态

- `identify` 与 `meta` 已完整接线：JSON 信封、退出码、遍历 / 排序 / 截断、`consistent`、table、`--redact gps`。
- `skills/image-bench/` 已写好：`SKILL.md`、三份 references、五个示例工作流；按 SPEC §12 逐条核对。
- **测试：Windows stable 123 passed，Linux MSRV 124 passed**（core 单元 73 + 属性测试 6、CLI 单元 18、黑盒 Windows 26 / Linux 27）。Windows `RUSTFLAGS="-D warnings"` 无 rustc warning；并发与无权限用例均已通过。记录见 `TESTING.md`。
- **Phase 5 已关闭的 QA 子项：** PA-11（TIFF 条目超限不再从 `cap*12` 读 `next`，新增回归用例）、PA-3（删除未使用的 `max_bmff_depth`，注释说明固定三层）、PA-12（ORF/RW2 magic 不是 42 导致一律 damaged；两处解析器与 2 个单测已修）、item schema（`schema/identify-v1.json`、`schema/meta-v1.json`，已用 355 / 356 项真实输出校验）、一致性判定与元数据兜底单测（各 4 / 3 个）、cargo audit（0.23.0，32 依赖，0 vulnerabilities / 0 warnings）。
- **夹具脚本已在宿主机与 CI 执行：** `scripts/make-fixtures.ps1` 生成 52 个最小样本 + manifest；`scripts/verify-fixtures.ps1` 在 Windows PowerShell 5.1 下完成 **210 项检查、0 failure、0 skip**，含 CLI 行为、schema 校验与只读证明。该检查已并入 CI 的 `rust` job，并在 [run #21](https://github.com/firehuzi/image-bench/actions/runs/47500570629) 中再次通过，见 TESTING §2.10。
- 输出结构在 `bench-core::models`：`Envelope`、`IdentifyData/Item`、`MetaData/Item`、`MetadataOutput` 及分段输出。
- Windows x64 与 stable 1.100.1 已验收；真实语料已跑 356 张 JPEG（`identify` 因 OneDrive 瞬时物化错误 1 项、`partial` exit 3；`meta` 356/356 成功）。**MSRV 1.85 已在 CI 实测通过**（由 1.80 上调：`clap 4.6.10` / `windows-sys 0.101.0` 要求 1.85 与 edition 2024）。属性测试加入后的 run #16 为 Windows 121 / Linux 122；加入并发用例后的当前 run #21 为 Windows 122 / Linux 123。两个 fuzz target 已在 Linux 沙箱各跑 20 万次无 crash，并接入每周限时 CI job（`fuzz.yml`，不阻塞 push/PR）；默认 300 秒 dispatch 已由 Fuzz run #3 实际跑通。其它格式仍无真实样本。
- `Cargo.lock` 已刷新（`serde_json 1.0.154`）；两条 manifest 警告已通过成员继承 `authors` / `rust-version` 修复，复跑确认警告消失、105 passed。
- **Skill 已在宿主机上按真实 CLI 输出逐工作流跑过：** `scripts/verify-skill.ps1` 完成 **174 项检查、0 失败、0 跳过**；Skill 包已打包为 `image-bench-skills-0.1.0.zip`。
- Git 仓库已初始化为 `main`，首次提交 `949977a` 已推送到私有 GitHub 仓库；[CI run #21](https://github.com/firehuzi/image-bench/actions/runs/47500570629) 三个 job 全绿，Dependency audit run #1 与 Fuzz run #2 / [#3](https://github.com/firehuzi/image-bench/actions/runs/47501701428) 也成功。0.1.0 静态 CRT 候选已打包并通过独立 Windows VM 冒烟；发布物见 Releases。
- 最新会话交接：`HANDOFF_IMAGE_BENCH_2026-12-06_PHASE6_RELEASE.md`。
- Image Viewer 停在 v1.1.0，本工具不改它。

## 1. 本次会话（Phase 4）做了什么

1. 新增 `skills/image-bench/`，与 SPEC §12 的目录一致：
   - `SKILL.md`：`--version` 先决检查、两个命令速查、工作流索引、硬性安全规则、能力边界。
   - `references/cli.md`：参数、遍历与排序、输出流、退出码、错误码、警告码、资源上限、确定性。
   - `references/json-schema.md`：信封、identify item、meta item、逐段状态、null 与省略规则、解析步骤。
   - `references/security.md`：只读口径、GPS 默认策略、提示注入、残余风险。
   - `examples/`：`identify-batch`、`inspect-metadata`、`detect-mislabelled`、`audit-formats`、`audit-privacy`。
2. Skill 只指导调用 CLI 与解析 JSON，不含第二套解析逻辑；未写死安装路径，未包含下载指令。
3. 用脚本核对：9 个文件齐全、无损坏字符、无 `rm` / `curl` / 下载类指令、文档内部引用路径全部存在、文档中的 JSON 字段名在 `bench-core::models` 中均有对应。
4. 与实现逐项核对时发现一处 SPEC 与代码的措辞差异：`confidence` 实际只对 SVG 是 `heuristic`，CR2 / ORF / RW2 有独立签名、报 `certain`；SPEC §6.2 写的是「SVG 与 TIFF-based RAW 的分流」。文档当时按实现写、未改 SPEC；2026-12-05 后续已把 SPEC 升 r3 修正 §6.2（决策 22）。
5. 更新本文件；新增 `HANDOFF_IMAGE_BENCH_2026-12-05_PHASE4.md`。

## 2. 已定决策（不要重开）

**前几轮已定，继续有效：**

1. 独立仓库、独立版本，不并入 `image-viewer`；不共享 crate，只对齐契约。
2. V0.1 只做 `identify` + `meta`，形态只做 CLI + Agent Skill。
3. V0.2 再加 `strip` + `favicon`。
4. 不引入 `image` crate，不解码像素，不写任何文件；EXIF / TIFF IFD 自研。
5. SPEC §20 六条：SVG 只识别；NEF/ARW/DNG 报 `tiff`；元数据只出常用字段；自研解析器；`schema_version = 1`；重复输入保留。
6. ISO BMFF 只认已知图片品牌，取第一个 `ispe`。
7. EXIF 只走三层，不读 `next` 指针。
8. 压缩 `iTXt` 不 inflate；`zTXt` 不碰。
9. GPS 缺半球参考判 `corrupt`，不猜正负。
10. IPTC 通过 8BIM `0x0404` 定位；ICC / XMP / IPTC 只报存在性与字节数。
11. `redacted` 只能由 CLI 产生；`bench-core` 永远返回原始坐标。

**本次新增，不要重开：**

12. **状态判定**：没有错误 → `success`（即使 0 项）；有错误且有成功项 → `partial` / exit 3；有错误且无成功项 → `error`、`data = null` / exit 2。
13. **文本条目输出为 JSON 对象**（按 SPEC §9.2 示例），键顺序确定；重复键保留最后一个值。不改成数组。
14. **参数错误一律信封**（默认 JSON）；`--format table` 时错误写 stderr、stdout 为空。`--help` / `--version` 永为文本。
15. **重解析点**：除 `FileType::is_symlink` 外，Windows 上检查 `FILE_ATTRIBUTE_REPARSE_POINT`（`0x400`），junction 也跳过并记 `LINK_SKIPPED`。
16. **`--max-depth` 截断** 同样置 `truncated = true` 并记 `SCAN_TRUNCATED`（SPEC §7.10）。
17. **元数据预算耗尽的兜底**：`metadata::scan` 返回 `Err(METADATA_LIMIT_REACHED)` 时，CLI 保留基础字段，输出 `exif.state = limit`、其余段 `absent` 并记警告；真实 I/O 错误仍算文件级错误。该兜底有单测；当前 `bench-core` 把限流转成段状态后返回 `Ok`，所以分支从 core 不可达，按决策 21 保留为防御。
18. **table 列不稳定**，只用于人读；GPS 坐标默认出现在 table / JSON，`--redact gps` 两处同时隐藏；stderr 永不输出坐标。
19. **fuzz 常态运行 = 每周限时 CI job**（`.github/workflows/fuzz.yml`）：周一 `03:37 UTC` + `workflow_dispatch`，`ubuntu-latest` + nightly + `cargo-fuzz 0.12.0`，每 target 默认 300 秒（dispatch 输入 `max_total_time` 可调）；失败上传 `fuzz/artifacts` 并让 job 失败。不阻塞 push/PR，不做持续 fuzz，不做每次 PR 闸门，不在 Windows 上跑（MSVC 无 ASan）。
20. **夹具 / Skill 验证并入 CI 的 `rust` job**（不另开 job）：`windows-latest` 上 `actions/setup-python` 装 `jsonschema>=4`，`cargo build` 后跑 `make-fixtures` / `verify-fixtures` / `verify-skill`；脚本退出码非 0 或日志缺 `Skips: 0` 均判失败。push / PR 阻塞；schema 校验仍内嵌在 PowerShell 脚本里。
21. **CLI 的 limit 兜底保留为防御**：`bench-core` 目前把限流转成段状态或 `limit_hit` 后返回 `Ok`，`Err(METADATA_LIMIT_REACHED)` 分支从 core 不可达；保留并在代码注明，是为了将来解析器若直接传播该错误时仍输出 `limit` 而不是 `corrupt`。对应单测继续保留。
22. **SPEC 升 r3 修正 §6.2**：`heuristic` 仅 SVG；CR2 / ORF / RW2 由独立签名或 TIFF 头偏移 8 的 `CR` 确定为 `certain`；NEF / ARW / DNG 一律报 `tiff`。只改措辞、写 r2→r3 修订记录，不改实现与输出契约。

## 3. 目录与关键文件

```text
image-bench/
├── Cargo.toml                     # workspace 0.1.0，rust-version 1.85
├── crates/
│   ├── bench-core/
│   │   ├── src/reader/            # bounded.rs, limits.rs
│   │   ├── src/detection/         # format.rs, magic.rs
│   │   ├── src/headers/           # 10 个格式解析器
│   │   ├── src/metadata/          # exif/gps/png_text/container_metadata/mod
│   │   ├── src/models/            # envelope / identify / meta
│   │   ├── src/errors.rs
│   │   └── tests/properties.rs    # ★ Phase 5：6 个属性测试，各 2048 例
│   └── cli/
│       ├── src/main.rs            # 参数、分发、信封、退出码
│       ├── src/args.rs            # clap 表面、失败时的 format/command 推断
│       ├── src/paths.rs           # 绝对路径、正斜杠、排序、重解析点判定
│       ├── src/walk.rs            # 遍历、深度、max-files、截断
│       ├── src/commands.rs        # 打开 → 检测 → 头部 → 元数据 → 一致性
│       ├── src/timefmt.rs         # ISO 8601 UTC（无 chrono）
│       ├── src/table.rs           # table 输出
│       └── tests/cli.rs           # 黑盒测试（含并发 / 无权限半自动用例）
├── skills/image-bench/            # ★ Phase 4
│   ├── SKILL.md
│   ├── references/{cli,json-schema,security}.md
│   └── examples/{identify-batch,inspect-metadata,detect-mislabelled,audit-formats,audit-privacy}.md
├── fuzz/                          # ★ Phase 5：独立 crate（workspace 排除）
│   ├── Cargo.toml / Cargo.lock
│   └── fuzz_targets/{detect_header,metadata}.rs
├── docs/SPEC_V0.1.md              # 唯一实现依据
├── docs/PARSER_AUDIT.md           # 审计 + Phase 2 核对
├── docs/WINDOWS_CHECKS.md         # ★ Phase 5：Windows 路径 / 权限实测清单（已部分执行）
├── schema/envelope-v1.json        # 信封 schema
├── schema/identify-v1.json        # identify 的 data schema（Phase 5）
├── schema/meta-v1.json            # meta 的 data schema（Phase 5）
├── scripts/check-versions.mjs
├── scripts/make-fixtures.ps1      # ★ Phase 5：52 个夹具 + manifest
├── scripts/run-windows-checks.ps1 # ★ Phase 5：Windows 路径 / ACL 自动检查
├── scripts/verify-fixtures.ps1    # ★ Phase 5：CLI 断言 + schema + 只读证明
├── scripts/verify-skill.ps1       # ★ Phase 5：五个 Skill 工作流 + schema + 只读证明
├── .github/workflows/{ci,audit,fuzz}.yml  # ci 含夹具 / Skill 验证
├── TESTING.md                     # ★ 测试记录（含属性测试与 fuzz；Windows 123，Linux 124）
├── HANDOFF.md                     # 本文件
└── README.md
```

### 输出入口

```rust
use image_bench_core::models::{Envelope, Status, Issue, IdentifyData, MetaData};

// CLI 侧：数据装进 models，再用 serde_json 序列化到 stdout。
let envelope = Envelope::new(Some("identify"), Some(data), status, errors, warnings);
```

`bench-core` 不依赖 `serde_json`（仅 dev-dependency），不读环境变量、不读命令行。

## 4. 验证记录

- **Linux 沙箱（属性测试后、并发用例前，Rust 1.75 临时副本）：** `cargo test --workspace` **122 passed / 0 failed**（core 73 + 属性 6、CLI 单元 18、CLI 黑盒 25）；并发用例加入后，Linux MSRV 在 CI run #21 为 **123 passed / 0 failed**（CLI 黑盒 26）。
- **Windows x64 宿主机（cargo / rustc 1.100.1，无权限用例后）：** `cargo test --workspace` **123 passed / 0 failed**（core 73 + 属性 6、CLI 单元 18、CLI 黑盒 26）；`RUSTFLAGS="-D warnings"` 同样通过。并发用例的 `--nocapture` 实际观察到 `consistent=false` 与 `FILE_CHANGED_DURING_READ`；无权限用例的 `--nocapture` 没有跳过提示，说明 ACL 拒绝分支实际命中。
- **夹具脚本（Windows PowerShell 5.1）：** `make-fixtures.ps1` 生成 52 个文件、3,911 B 与 manifest；`verify-fixtures.ps1` 完成 210 项检查、0 failure、0 skip，包含 envelope + item schema 校验和只读哈希/mtime 证明。日志为 `target/make-fixtures.log`、`target/verify-fixtures.log`（gitignored）。
- **第二批单测：** `commands.rs` 的 `finish_consistency`（未变 / 大小变 / mtime 变 / 文件消失）与 `metadata_failure`（limit / corrupt / IO）共 7 个，沙箱全过。发现 `bench-core` 目前不会把 limit 作为 `Err` 返回，CLI 的 limit 兜底是防御性分支。
- **item schema：** `schema/identify-v1.json`、`schema/meta-v1.json` 用 jsonschema 4.26（Draft 2020-12）校验 `target/identify.json`（355 项）与 `target/meta.json`（356 项）通过；另做了两条反例（多字段、`supported=false` 缺 reason 仍带段）确认 schema 会拒绝。这些真实输出不提交、不进 CI；2026-12-05 起 CI 在合成夹具上跑同一套 schema。
- 宿主机 `--version` → `image-bench 0.1.0`，exit 0；`Cargo.lock` 已刷新，`serde_json 1.0.154`。原始日志 `target/host-acceptance.txt`（gitignored）。
- 宿主机 cargo 第一次打印 2 条 manifest 警告（`authors` / `rust-version` 未继承）；给两个成员补 `*.workspace = true` 后复跑，警告消失（`target/host-acceptance-rerun.txt`）。
- **真实语料（Windows）：** `OneDrive/Pictures/已保存的图片` 356 张 JPEG。`identify` 355 项 + 1 个 OneDrive 瞬时 `IO_ERROR`（`partial`，exit 3）；`meta` 356/356 成功（exit 0）。EXIF parsed 169 / absent 187 / corrupt 0；GPS redacted 31 / absent 325，无坐标残留；ICC 16、XMP 49、IPTC 31；`damaged` 0、`consistent=false` 0、扩展名不符 0。产物哈希见 `TESTING.md` §2.2。
- 信封用 `python3 jsonschema` 按 `schema/envelope-v1.json` 校验通过（手工一次；2026-12-05 起 CI 在合成夹具上跑 schema，真实输出不在 CI）。
- 手工冒烟：损坏头部、quiet table、max-depth、300 MiB 稀疏文件、混合 partial 均符合预期；详见 `TESTING.md` §4。

**未验证：** 文件符号链接与 UNC（当前会话权限不足，脚本记为 `SKIP`）；>260 路径仅有 `RECORD`，不是契约承诺；GitHub Release 上传与发布后下载。Windows junction / 重解析点、长路径 ≤260 与 ACL 已实际通过，`FILE_CHANGED_DURING_READ` 的半自动真实并发黑盒用例也已在 Windows 宿主实际命中。属性测试已由 Windows 与 Linux MSRV CI 复核；fuzz 已由 10 秒 run #2 和默认 300 秒 run #3 验证 dispatch 路径，定时事件无 `inputs` 时的兜底仍未实际发生。

## 5. 环境与坑（沙箱）

- 沙箱通常没有 cargo / rustc。本次复用 `/tmp/rustroot` 的 Rust 1.75.0；没有时按下面配方安装：

```bash
mkdir -p /tmp/rustpkg /tmp/rustroot
cd /tmp/rustpkg
apt-get download rustc cargo libstd-rust-dev libstd-rust-1.75 libssh2-1
for f in *.deb; do dpkg-deb -x "$f" /tmp/rustroot; done
export PATH=/tmp/rustroot/usr/bin:$PATH
export LD_LIBRARY_PATH=/tmp/rustroot/usr/lib/x86_64-linux-gnu:/tmp/rustroot/usr/lib/rustlib/x86_64-unknown-linux-gnu/lib
```

- 解包 warning（`tar: File exists / Cannot utime`）可忽略。
- 独立 `CARGO_HOME`（例如 `/tmp/cargo-home3`），不要写 FUSE 上的 home。
- 临时副本配方（1.75 不认新版依赖）：

```bash
cp -a /sessions/<session>/mnt/image-bench /tmp/bench-p3
cd /tmp/bench-p3 && rm -f Cargo.lock
sed -i 's|serde = { version = "1"|serde = { version = "=1.0.197"|' Cargo.toml
sed -i 's|serde_json = "1"|serde_json = "=1.0.114"|' Cargo.toml
sed -i 's|thiserror = "2"|thiserror = "=2.0.0"|' Cargo.toml
sed -i 's|clap = { version = "4"|clap = { version = "=4.4.18"|' Cargo.toml
RUSTFLAGS="-D warnings" cargo test --workspace
```

- 只改副本的 `Cargo.toml`；仓库声明保持 `2` / `4` / `1` / `1`。
- 仓库已在宿主机完成 `git init` 与首次推送；后续 git 操作仍交给宿主机，避免 FUSE 挂载留下 `.git/index.lock`。
- PowerShell 5.1：`$ErrorActionPreference="Stop"` 下原生命令 stderr 会抛 `NativeCommandError`；`Join-Path` 不认绝对子路径。
- 记录路径用 `%USERPROFILE%` / `%LOCALAPPDATA%` / `%TEMP%`，不写死用户名。

## 6. 下一步

**宿主机验收（部分已完成，2026-12-05）：**

1. 已完成：`cargo test --workspace`（无权限用例后 Windows 123、Linux MSRV 124，run #25）、`RUSTFLAGS="-D warnings"`、`--version`、锁文件刷新。
2. 已完成：成员继承 `authors` / `rust-version` 后复跑，警告消失；当前 Windows 123 passed、exit 0。
3. 已完成：356 张真实 JPEG 跑通；`identify` 1 项 OneDrive 瞬时错误、`meta` 全成。其它格式与损坏样本仍缺。
4. 已完成：cargo-audit 0.23.0 扫描 32 个依赖，加载 1,617 条公告，0 vulnerabilities / 0 warnings；`-D warnings` 同样通过。每周定时 workflow 已加入。
5. 已完成：MSRV 定案为 1.85；CI `msrv` job 使用 Rust 1.85.0 与 `--locked`，run #21 中 Linux 123 passed。
6. 已完成：`git init -b main`、首次提交 `949977a`、私有 GitHub 仓库与 CI run #1（`rust` / `versions` 全绿）。

**Phase 4 — Agent Skill（已完成并宿主机复核）：**

- 文件已落盘，结构与 SPEC §12 一致；见 `skills/image-bench/`。
- `scripts/verify-skill.ps1` 已按五个示例工作流在真实 CLI 输出上验证：174 项检查、0 失败、0 跳过；Skill ZIP 留到 Phase 6。

**Phase 5 — QA：**

- 已完成：item JSON Schema（`schema/identify-v1.json`、`schema/meta-v1.json`，用真实输出手工校验一次）。
- 已完成：修 PA-11（headers 原 14 个测试仍过，另加 1 个回归用例）；删除 PA-3 的 `max_bmff_depth`。
- 已完成：`FILE_CHANGED_DURING_READ` 判定与元数据兜底的 7 个 CLI 单测（§4）。
- 已完成：修 PA-12（ORF/RW2 magic），新增 2 个 core 单测；`scripts/make-fixtures.ps1` 与 `scripts/verify-fixtures.ps1` 已落盘，覆盖只读哈希、确定性（两次运行逐字节相等）、schema 校验。
- **已完成（宿主机 / CI）：** 两份 PowerShell 脚本运行通过；并发用例加入后 run #21 为 Windows 122、Linux MSRV 123（§TESTING 2.9）。
- 已完成：属性测试（`crates/bench-core/tests/properties.rs`）与两个 fuzz target（`fuzz/`），沙箱两目标各 20 万次无 crash。
- 已完成（2026-12-05）：fuzz 常态运行定为每周限时 CI job，新增 `.github/workflows/fuzz.yml`（周一 `03:37 UTC` + `workflow_dispatch`，每 target 默认 300 秒，失败上传 `fuzz/artifacts`）；10 秒 run #2 与默认 300 秒 run #3 均已通过，run #3 两个 target 各运行 301 秒且无 artifacts。
- 已完成（2026-12-05）：`make-fixtures` / `verify-fixtures` / `verify-skill` 并入 CI 的 `rust` job；run #21 中夹具 210/210、Skill 174/174，均 `Skips: 0`。
- 已完成（2026-12-05）：新增半自动真实并发黑盒用例 `concurrent_modification_reports_inconsistent_with_warning`；Windows 已实际命中并观察到 `consistent=false` 与 `FILE_CHANGED_DURING_READ`。
- 已完成（2026-12-05）：CLI 的 limit 防御分支定案保留并注明（决策 21）；SPEC §6.2 措辞升 r3 修正（决策 22）。
- 已完成（2026-12-05）：新增半自动无权限黑盒用例 `unreadable_input_reports_permission_denied_or_skips` 与 Windows 路径脚本；Windows 宿主已实际命中 ACL 拒绝分支并达到 123 passed，Linux CI run #25 达到 124 passed。Windows 路径脚本为 4 PASS / 2 SKIP / 2 RECORD / 0 FAIL，结果见 TESTING §5.1。
- 待做：性能实测；在具备符号链接与 SMB 权限的环境补测两个 `SKIP`；补真实非 JPEG / RAW 语料。

**Phase 6 — 发布：** 清单见 `docs/RELEASE_CHECKLIST.md`；静态 CRT 候选、ZIP、Skill ZIP、SHA256SUMS 和独立 Windows VM 冒烟已完成，详见 TESTING §5.2。发布候选已通过原定 pre-release 门槛；若没有新阻塞，正式 Release 不勾 pre-release。`tool.json` 发布态在发布提交改为既有值 `released`；tag、Release 与上传仍未执行。

## 7. 已知问题 / 明确缺口

- 加入属性测试后，run #16 当时为 Windows stable 121、Linux MSRV 122；加入并发用例后 run #21 为 Windows 122、Linux MSRV 123；无权限用例后 run #25 为 Windows 123、Linux MSRV 124。**MSRV 1.85 已在 CI 验证**（`Cargo.lock` v4 需要 Cargo 1.83+，`clap` / `clap_builder` / `clap_derive` 4.6.x 与 `windows-sys 0.101.0` 声明 `rust-version = "1.85"`、edition 2024，所以 1.80 / 1.83 都不成立）。PA-12 已修但只有合成 ORF/RW2 样本，真实 RAW 未测。`is_reparse_point` 的 Windows 分支与 junction 已由脚本实际命中；长路径 ≤260 通过，>260 仅记录，文件符号链接与 UNC 因权限不足跳过。
- 属性测试与两个 fuzz target 已加入（TESTING §2.9），沙箱各 20 万次无 crash；fuzz 已接入每周限时 CI job（`fuzz.yml`），但仍不是持续 fuzz，且 CI 从空语料开始、每周只跑固定时长——「每周跑过」不等于「已证明」。真实语料仅 356 张 JPEG，其它格式、损坏样本、扩展名造假、并发修改均无真实覆盖；52 个合成夹具只覆盖最小结构。
- `scripts/make-fixtures.ps1` / `verify-fixtures.ps1` / `verify-skill.ps1` 已在 Windows PowerShell 5.1 和 CI run #21 中执行通过（装 `jsonschema>=4`，要求 `Skips: 0`）；schema 校验仍内嵌在脚本里，不是独立步骤。
- `FILE_CHANGED_DURING_READ` 判定已有单测，并新增半自动真实并发黑盒用例；Windows 已实际命中，Linux CI 计数通过。未命中时允许跳过；同秒内同大小改写检测不到（设计接受）。
- 无权限输入已有半自动用例（`unreadable_input_reports_permission_denied_or_skips`）；Windows 已实际命中 ACL 拒绝分支，Linux CI run #25 也通过。
- CLI 的 limit 兜底已有单测；`bench-core` 不会把 limit 作为 `Err` 返回，该分支从 core 不可达，按决策 21 保留为防御（代码已注明）。
- item schema 已补，且 `verify-fixtures.ps1` / `verify-skill.ps1` 会校验；校验随 `rust` job 在 CI 执行，但仍内嵌在脚本里，不是独立步骤。
- 文本条目重复键折叠、`--max-files` 警告无 path、table 列不稳定。
- Skill 文档已在宿主机按真实 CLI 输出逐工作流执行，`verify-skill.ps1` 174/174 通过；Skill 包已打包。
- ~~SPEC §6.2 说 TIFF-based RAW 分流是 `heuristic`，实现只对 SVG 给 `heuristic`，RAW 签名报 `certain`~~：2026-12-05 已按决策 22 升 r3 修正 SPEC §6.2，实现不动。
- `cargo-audit` 宿主机已跑通，并配置为每周独立 workflow；0.1.0 发布见 Releases。CI 的 `rust` job 只跑 Windows stable 且未加 `--locked`；Linux 的 `#[cfg(unix)]` 用例只由 `msrv` job 覆盖。

**任何未测试能力不得写成通过。**

## 8. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不与 Image Viewer 共享代码，只共享契约。
- 不改已确认的 SPEC 语义；要改先改 SPEC 并写修订记录。
- 不把「有代码 / 有骨架」写成「已验证」。
