# Image Bench — Testing

## 1. 环境

- Phase 1 / 2（2026-12-05）：Linux 沙箱，Rust 1.75.0（Ubuntu jammy 包解包到 `/tmp`），cargo 1.75。副本把 `thiserror` 钉 `2.0.0`（2.0.21 的 `thiserror-impl` 需要 1.77 才稳定的 API）。
- Phase 3（2026-12-05）：同一沙箱与工具链，副本 `/tmp/bench-p3` 另把 `clap` 钉 `4.4.18`、`serde` 钉 `1.0.197`、`serde_json` 钉 `1.0.114`，仅为 1.75 可编译。**仓库声明不变**：`thiserror = "2"`、`clap = "4"`、`serde = "1"`、`serde_json = "1"`。
- **宿主机验收（2026-12-05）：** Windows 11 x64，cargo 1.100.1、rustc 1.100.1。`Cargo.lock` 已刷新，`serde_json = 1.0.154`（同时加入 itoa 1.0.19、memchr 2.8.3、zmij 1.0.23）。原始日志 `target/host-acceptance.txt`（gitignored）。
- 沙箱三轮与宿主机两轮均在 `RUSTFLAGS="-D warnings"` 下跑过，**无 rustc warning**。宿主第一次运行有 2 条 manifest 警告（`workspace.package.authors` / `rust-version` 未被成员继承）；给两个成员补继承后复跑，警告消失（`target/host-acceptance-rerun.txt`）。
- MSRV 见 §2.3：声明已由 1.80 改为 1.85，并已在 CI 的 Rust 1.85.0 Linux job 通过；真实图片语料已跑（§2.2）。

## 2. 结果

```text
Linux 沙箱（Rust 1.75 临时副本，属性测试后、并发用例前）: 122 passed; 0 failed
Linux MSRV（Rust 1.85，无权限用例后）: 124 passed; 0 failed
Windows x64（Rust stable，无权限用例后）: 123 passed; 0 failed
```

加入真实并发黑盒用例后，Windows 122 / Linux 123。该用例在 Windows `--nocapture` 复跑中实际观察到 `consistent=false` 与 `FILE_CHANGED_DURING_READ`；Linux CI 已复核相同计数。再加入无权限用例后，Windows 宿主全量测试为 123 passed；定向 `--nocapture unreadable` 没有打印跳过提示，说明 Windows ACL 实际生效并走到了 `PERMISSION_DENIED` 断言。CI run #25 中 `rust` 为 123、`msrv` 为 124，Linux 无权限用例显示 `ok`；普通 CI 输出经过捕获，不能单独展示测试内跳过提示，但 hosted Linux runner 以非 root 运行。

分布：

| 层 / 模块 | 数量 | 覆盖 |
| --- | ---: | --- |
| core `reader::bounded` | 8 | 精确读取、越界、总预算、单次上限、硬上限钳制、前缀跨块 |
| core `detection::magic` | 9 | 固定签名、CR2 优先于 TIFF、WebP RIFF、ISO BMFF 品牌、SVG 启发式、空 / 随机 / 前缀不完整 |
| core `headers` | 16 | PNG IHDR/tRNS/acTL/上限、JPEG SOF、GIF 帧与透明、WebP VP8L、TIFF IFD、TIFF 条目超限（PA-11 回归）、ORF/RW2 自有 magic、BMP、ICO、AVIF ispe、PSD、SVG 空头 |
| core `errors` | 1 | 错误码与显示 |
| core `metadata::exif` | 14 | 常用字段与 GPS、大小端、缺失字段省略、坏头 / 截断 IFD、自指 Exif 指针、条目上限、类型错误、分母为零、日期归一化、GPS 指针越界、ORF/RW2 magic |
| core `metadata::gps` | 6 | 北纬东经为正、南纬西经为负、海拔负值、缺半球参考不猜、分秒越界、空段 absent |
| core `metadata::png_text` | 6 | tEXt / iTXt、XMP 关键字视为存在性、压缩 iTXt 跳过并 partial、条目上限、chunk 长度越界、畸形文本 |
| core `metadata::container_metadata` | 4 | JPEG APP1 / APP2 / APP13 定位、截断段、GIF 注释、WebP EXIF / ICCP / XMP |
| core `metadata::mod` | 3 | 无元数据格式的 reason 与无警告、警告码去重、JPEG 容器与 EXIF 组合 |
| core `models` | 6 | 信封字段形状、usage error、未知项 null 字段、EXIF 省略语义、metadata.supported=false、text 对象 |
| CLI 单元 | 18 | 扩展名、Unicode 小写排序、遍历（缺失输入、重复输入、max-files、深度）、ISO 时间（epoch / 闰日 / 早于 epoch）、table 转义；`commands` 的 7 个：一致性判定（未变 / 大小变 / mtime 变 / 消失）与元数据失败兜底（limit / corrupt / IO） |
| CLI 黑盒（`crates/cli/tests/cli.rs`） | 27（Linux）/ 26（Windows） | 见 §3 |

core 合计 73；CLI 合计 45（Linux，含 1 个 `#[cfg(unix)]` 黑盒）/ 44（Windows）；加 6 个属性测试后总计 **Linux 124、Windows 123**。Windows 少的那一个是 `symlinks_are_skipped_with_a_warning`，编译期排除，不是失败。

PA-11 已修：TIFF 条目数超过上限时不再从 `cap*12` 读 `next`，链就地停止并记 limit，新增 1 个回归用例。PA-3 已关闭：删除未使用的 `max_bmff_depth`，在 `limits.rs` 与 `iso_bmff.rs` 注明嵌套是固定三层、无递归。

### 2.1 宿主机验收（Windows 11 x64，cargo / rustc 1.100.1，2026-12-05）

- `cargo test --workspace`：exit 0，**123 passed / 0 failed**（core 单元 73 + 属性 6、CLI 单元 18、CLI 黑盒 26）。新增的无权限用例未走跳过分支。
- `RUSTFLAGS="-D warnings" cargo test --workspace`：exit 0，无 rustc warning。第一次运行有 2 条 manifest 警告：
  - `workspace.package.authors` 未被任何成员继承；
  - `workspace.package.rust-version` 未被任何成员继承（意味着 MSRV 1.80 之前并未被 cargo 执行）。
  - 处置：两个成员 crate 的 `[package]` 已补 `authors.workspace = true` 与 `rust-version.workspace = true`。并发用例批次复跑为 **122 passed / exit 0**，无警告。
- `cargo run -p image-bench-cli -- --version` → `image-bench 0.1.0`，exit 0；复跑同样为 exit 0。
- `cargo audit`：当时未安装；2026-12-05 已补跑，见 §2.8（32 个依赖，0 vulnerabilities / 0 warnings）。
- MSRV：原声明 1.80 不成立 —— `Cargo.lock` 为 v4（Cargo 1.83+ 才稳定读取），且 `clap` / `clap_builder` 4.6.10、`clap_derive` 4.6.9、`windows-sys` 0.101.0 的 `rust-version = "1.85"`（edition 2024）。`Cargo.toml` 已改为 1.85；CI run #3 的 `msrv` job 使用 Rust 1.85.0 与 `--locked`，Linux 106 passed。
- 真实照片的 `identify` / `meta` 已跑，见 §2.2。

### 2.2 真实语料验收（2026-12-05）

**语料：** `%USERPROFILE%\OneDrive\Pictures\已保存的图片`，递归，356 个 JPEG，大小 5,184–707,476 B。

- `identify`：`status = partial`，exit 3；355 个成功项，1 个 `IO_ERROR`。
  - 失败文件 `WeChatImage635789455347106095.jpg`，错误 `云操作不成功。 (os error 389)`，发生在 OneDrive 按需物化期间，是瞬时读取失败。
  - 同一文件在随后的 `meta` 运行中成功读取（JPEG、92,565 B、`damaged = false`、`consistent = true`、EXIF `parsed`、GPS `absent`），说明文件级错误与 `partial` 语义在真实数据上成立。
- `meta`：`status = success`，exit 0，356/356 成功，`errors = []`、`warnings = []`。
- 格式：356 全部 `jpeg`、`confidence = certain`；`extension_matches = false` 0 个；`damaged = true` 0 个；`consistent = false` 0 个；`truncated = false`；`width/height` 均非 null。
- 基础字段：`bit_depth = 8`、`bit_depth_basis = per_channel`、`has_alpha = false`、`animated = false`、`frame_count = 1`，356 个全部一致。
- EXIF：`parsed = 169`、`absent = 187`、`corrupt = 0`。
- GPS（`--redact gps`）：`redacted = 31`、`absent = 325`；输出中 `latitude` / `longitude` 键 0 个。
- 存在性：`icc present = 16`、`xmp present = 49`、`iptc present = 31`；`text state = absent` 356 个；`metadata.supported = false` 0 个。
- 产物与哈希：
  - `target/identify.json`（110,349 B）`f1a89205ad910ac024d7760eb1e258d6cb78026b83e24b4df43dece19fc63edd`
  - `target/meta.json`（205,279 B）`26dbfb7ad023c1298f7502a25b8d606044ef0578067d3185a6ad01f3b1ff5f52`
- **局限：** 语料只有 JPEG，未覆盖 PNG / GIF / WebP / TIFF / BMP / ICO / AVIF / HEIC / PSD / SVG / RAW；没有损坏或头部截断的真实样本；没有扩展名造假；没有无元数据格式；`LINK_SKIPPED = 0`，Windows 重解析点 / junction 分支仍未被真实触发；真实语料上未做并发修改与 `FILE_CHANGED_DURING_READ` 实测（合成并发用例见 §3）。

### 2.3 GitHub Actions（2026-12-05）

- 私有仓库：`https://github.com/firehuzi/image-bench`
- 首次提交：`949977a`（`Phase 0-4: core, CLI, skill, host acceptance`）
- [CI run #1](https://github.com/firehuzi/image-bench/actions/runs/47470155037)：成功
  - `rust`（`windows-latest`）：11 + 24 + 70 = **105 passed**；`RUSTFLAGS=-D warnings` 通过；两个 `cargo tree` 检查实际执行并通过
  - `versions`（`ubuntu-latest`）：`OK: 2 declarations agree on 0.1.0.`
- [CI run #3](https://github.com/firehuzi/image-bench/actions/runs/47474323568)：`rust`、`msrv`、`versions` 三个 job 全绿
- `msrv`（`ubuntu-latest`，Rust 1.85.0）：`cargo test --workspace --locked`，11 + 25 + 70 = **106 passed**；`#[cfg(unix)]` 用例已进入 CI。
- [CI run #5](https://github.com/firehuzi/image-bench/actions/runs/47475738215)：Phase 5 改动后 `rust`、`msrv`、`versions` 三个 job 全绿
  - `rust`（`windows-latest`）：11 + 24 + 71 = **106 passed**
  - `msrv`（`ubuntu-latest`，Rust 1.85.0）：11 + 25 + 71 = **107 passed**
- [CI run #7](https://github.com/firehuzi/image-bench/actions/runs/47479305466)：第二批 `rust`、`msrv`、`versions` 三个 job 全绿
  - `rust`（`windows-latest`）：18 + 24 + 71 = **113 passed**
  - `msrv`（`ubuntu-latest`，Rust 1.85.0）：18 + 25 + 71 = **114 passed**
- [CI run #9](https://github.com/firehuzi/image-bench/actions/runs/47483922886)：ORF/RW2 修复后 `rust`、`msrv`、`versions` 三个 job 全绿
  - `rust`（`windows-latest`）：18 + 24 + 73 = **115 passed**
  - `msrv`（`ubuntu-latest`，Rust 1.85.0）：18 + 25 + 73 = **116 passed**
- [CI run #11](https://github.com/firehuzi/image-bench/actions/runs/47484940790)：加入 Skill 验证脚本后 `rust`、`msrv`、`versions` 三个 job 全绿；PowerShell 的 174 项 Skill 检查当时仍为宿主运行（2026-12-05 起已并入 `rust` job，见 §2.10）。
- [CI run #13](https://github.com/firehuzi/image-bench/actions/runs/47486743346)：加入每周审计 workflow 后，常规 `rust`、`msrv`、`versions` 全绿。
- [CI run #16](https://github.com/firehuzi/image-bench/actions/runs/47489575237)：属性测试 + fuzz target 提交后，`rust`、`msrv`、`versions` 全绿
  - `rust`（`windows-latest`）：18 + 24 + 73 + 6 = **121 passed**
  - `msrv`（`ubuntu-latest`，Rust 1.85.0）：18 + 25 + 73 + 6 = **122 passed**
- [CI run #19](https://github.com/firehuzi/image-bench/actions/runs/47494549081)：加入 fuzz workflow 修复后，常规 `rust`、`msrv`、`versions` 全绿。
- [CI run #21](https://github.com/firehuzi/image-bench/actions/runs/47500570629)：CI 接入夹具 / Skill 验证并加入并发用例后，`rust`、`msrv`、`versions` 全绿
  - `rust`（`windows-latest`）：18 + 25 + 73 + 6 = **122 passed**
  - `msrv`（`ubuntu-latest`，Rust 1.85.0）：18 + 26 + 73 + 6 = **123 passed**
  - `rust` job 内 `verify-fixtures.ps1`：**Checks 210 / Failures 0 / Skips 0**
  - `rust` job 内 `verify-skill.ps1`：**Checks 174 / Failures 0 / Skips 0**
- [CI run #25](https://github.com/firehuzi/image-bench/actions/runs/47506791866)：加入无权限半自动用例后，`rust`、`msrv`、`versions` 全绿
  - `rust`（`windows-latest`）：18 + 26 + 73 + 6 = **123 passed**
  - `msrv`（`ubuntu-latest`，Rust 1.85.0）：18 + 27 + 73 + 6 = **124 passed**
  - 两端均显示 `unreadable_input_reports_permission_denied_or_skips ... ok`；普通日志不展开测试内 `note`。
- Windows 的 `rust` job 仍只跑 stable，且 `cargo test` 未加 `--locked`。

### 2.4 item schema 校验（2026-12-05，本地手工）

- `schema/identify-v1.json`、`schema/meta-v1.json`（Draft 2020-12）用 `jsonschema` 4.26 校验通过。
- 输入是 `target/identify.json`（`data.count = 355`，含 1 个 `IO_ERROR` 的 partial 信封）与 `target/meta.json`（`data.count = 356`）；信封按 `schema/envelope-v1.json`、`data` 按对应 item schema 分别校验。
- 反例：给 identify item 加未知字段、把 meta item 的 `supported` 改成 `false` 同时保留段对象，两者都被拒绝，说明 schema 不是空壳。
- **CI（2026-12-05 起）：** `rust` job 在 Windows 上构建 CLI、生成夹具后运行 `verify-fixtures.ps1` / `verify-skill.ps1`，schema 校验实际执行并要求 `Skips: 0`（§2.10）。仓库仍不提交样例输出。

### 2.5 一致性与元数据兜底（Phase 5 第二批，CLI 单元测试）

`crates/cli/src/commands.rs` 新增 7 个单测，不依赖并发竞态或真实 CLI 进程：

- `finish_consistency`（`FILE_CHANGED_DURING_READ` 判定）：文件未变 → `consistent = true` 且无警告；大小变化 → `false` + `FILE_CHANGED_DURING_READ`；用 `File::set_modified` 把 mtime 调早 60 秒 → `false` + 警告；读取前文件被删除 → `false` + 警告。
- `metadata_failure`（原 `metadata_output` 的 Err 分支，已抽成函数以便直接测）：`METADATA_LIMIT_REACHED` → 保留基础字段、`exif.state = "limit"`、其余段 `absent`、记 `METADATA_LIMIT_REACHED`；其它非 IO 错误 → `exif.state = "corrupt"`、记 `METADATA_PARSE_FAILED`；`IO_ERROR` → 进 `errors[]`、不产生 item、无警告。

**重要发现：** 当前 `bench-core` 的 `metadata::scan` 不会把 limit 作为 `Err` 返回——`exif`、`container_metadata`、`png_text` 都把 `METADATA_LIMIT_REACHED` 转成 `Ok` + 段状态 `limit`/`partial`。所以 CLI 的 `limit` 兜底分支目前从 core 实际不可达，属于防御性代码；本测试固定了它一旦被触发时的行为。2026-12-05 决定保留为防御并在代码注明（HANDOFF 决策 21），本测试继续固定其行为。

### 2.6 ORF / RW2 头部修复与夹具脚本（2026-12-05）

**发现：** 用真实签名生成最小样本（ORF `IIRO`、RW2 `IIU\0`）后，`identify` 报格式正确但 `damaged = true`，`meta` 报 `header_damaged`。原因是 `headers/tiff.rs` 与 `metadata/exif.rs` 都要求 TIFF magic 等于 42，而 ORF/RW2 的这两个字节按设计不是 42（SPEC §6.1 要求它们走 TIFF IFD）。

**修复：** 两处解析器在 TIFF magic 42 之外接受 `0x4F52`（ORF 的 `RO` / `OR`）与 `0x0055`（RW2 的 `U\0`）；格式已由签名检测确定，不影响普通 TIFF。新增 2 个单测：`headers::orf_and_rw2_accept_their_own_magic_word`、`metadata::exif::orf_and_rw2_magic_words_are_accepted`。修复后 ORF/RW2 的最小样本 `damaged = false`、`exif.state = parsed`。

**夹具脚本（新增）：**

- `scripts/make-fixtures.ps1`：生成 52 个文件到 `target/fixtures`（gitignored）。覆盖 SPEC §13.1：15 个格式的最小合法头、EXIF/GPS、无 EXIF、损坏 EXIF、PNG eXIf + tEXt、PNG iCCP + XMP、WebP EXIF、TIFF EXIF、GIF 注释、扩展名造假（含无扩展名 / 双扩展名 / 大写）、空 / 短 / 随机 / 截断前缀 / 仅签名 / 越界 chunk 长度 / 循环 IFD / 多 ispe / 截断 GIF、中文名 / 空格 / 特殊字符 / 深层目录 / 近 240 字符长路径、10 个文件用于 `--max-files`。另写 `manifest.tsv`（相对路径、字节数、SHA-256、mtime）。
- `scripts/verify-fixtures.ps1`：对夹具跑 `identify` / `meta`，断言 SPEC §8.2、§9.3、§13.3 的关键结果（格式、尺寸、damaged、警告码、退出码、`--redact gps`、`--max-files`、`--max-depth`、混合 partial、两次运行逐字节一致），可选地用 python + `jsonschema>=4` 校验 envelope 与 item schema，最后重算 SHA-256 / 大小 / mtime 证明只读。

**已验证（Linux 沙箱，Rust 1.75 临时副本）：**

- 以等价 Python 生成同一组字节，构建后的 Linux CLI 对 15 个 valid、8 个 meta、6 个 spoofed、9 个 damaged 样本的断言全部符合；`identify` 全量 exit 3（1 个 `DECODE_FAILED`），`meta` 全量 exit 3（同一文件无项）。
- envelope + `identify-v1` / `meta-v1` schema 用 jsonschema 4.26（Draft 2020-12）校验通过。
- 两次 `identify` 输出逐字节相等；夹具 SHA-256 / 大小 / mtime 读取前后不变（在 Python 侧核对）。

**宿主机执行（Windows PowerShell 5.1）：** `make-fixtures.ps1` 退出码 0，生成 52 个文件、3,911 B 与 `manifest.tsv`；`verify-fixtures.ps1` 退出码 0，实际 **Checks 210 / Failures 0 / Skips 0**。schema 校验被自动发现并执行，没有走 skip 分支；只读校验中文件数、SHA-256、大小与 mtime 均未变化，manifest 与磁盘一致。日志为 `target/make-fixtures.log`、`target/verify-fixtures.log`（gitignored）。

### 2.7 Skill 工作流验证（2026-12-05）

`scripts/verify-skill.ps1` 以 `skills/image-bench/SKILL.md` 和三份 references、五个 examples 为断言来源，在 Windows PowerShell 5.1 下执行。结果：**Checks 174 / Failures 0 / Skips 0**，日志 `target/verify-skill.log`（gitignored）。

- 静态引用：`SKILL.md` frontmatter、7 个 references/examples 文件与五个工作流索引齐全。
- 先决检查：`--version` 为 `image-bench 0.1.0`，与文档版本一致；`--help` 是文本且退出码 0。
- `identify-batch`：52 项、格式分布、未知项、damaged 集合、confidence、绝对正斜杠路径、partial/exit 3。
- `inspect-metadata`：JPEG EXIF/GPS 全字段与类型；`captured_at` 用原始 stdout 校验；`--redact gps` 后全 stdout 无坐标键和坐标值。
- `detect-mislabelled`：4 个扩展名不符、3 个大写/无扩展名边界；不把不符扩展名误报为损坏。
- `audit-formats`：截断前缀、空文件、仅签名、BMP 无元数据、损坏 EXIF、正常 PNG、verbose 流分离。
- `audit-privacy`：52 项批量 meta 的 partial/exit 3、37 支持 / 15 不支持、GPS 仅 `redacted`/`absent`，无设备、时间或坐标泄漏。
- `scan-and-stream`：默认非递归、max-files 截断、quiet、table、确定性。
- schema 校验：Skill 输出通过 envelope + identify/meta item schema，未 Skip。
- 只读：夹具文件数、SHA-256、大小与 mtime 前后不变。

**范围说明：** 该脚本验证 Skill 文档与实际 CLI 契约一致，不代替真实 Agent 自动调用；Skill ZIP 与独立分发仍属 Phase 6。

### 2.8 依赖安全审计（2026-12-05，Windows 宿主机）

- 工具：`cargo-audit 0.23.0`
- RustSec 公告库：加载 **1,617** 条公告
- `Cargo.lock`：32 个依赖
- `cargo audit`：退出码 0，**0 vulnerabilities / 0 warnings**
- `cargo audit -D warnings`：退出码 0
- 完整 crates.io 索引更新成功，没有出现沙箱里的 `registry: No such file or directory`；yanked 检查在完整索引下完成
- 日志：`target/cargo-audit.log`（gitignored）

审计不阻塞常规 push/PR，改为独立的每周定时 workflow：`.github/workflows/audit.yml`，每周一 `02:23 UTC` 运行 `rustsec/audit-check@v2.0.0`，并支持 `workflow_dispatch` 手动触发。

手动触发验证：[Dependency audit run #1](https://github.com/firehuzi/image-bench/actions/runs/47487412979)，`rustsec` job 成功。

### 2.9 属性测试与 fuzz target（2026-12-05，Linux 沙箱）

**属性测试：** `crates/bench-core/tests/properties.rs`，不引入属性测试依赖；用 SplitMix64 加签名种子变异，6 个测试各 2048 例（固定种子，失败信息带 case 序号与十六进制前缀）：detection 自洽、已知签名追加任意后缀不改变格式、`read_at` 不越界且不超预算、header / metadata 解析不 panic 且错误码受控、扩展名匹配大小写不敏感且总是有结论。

- 属性测试批次（并发用例前）Rust 1.85 + `cargo test --workspace --locked`：**122 passed**（core 单元 73 + 属性 6、CLI 单元 18、黑盒 25）。
- 属性测试批次（并发用例前）Rust 1.75 临时副本：同样 **122 passed**；`RUSTFLAGS="-D warnings"` 干净。
- 并发用例批次 Windows 宿主：**122 passed**（少一个 `#[cfg(unix)]` 黑盒用例）；Linux MSRV 在 CI run #21 复核为 **123 passed**。

**fuzz：** `fuzz/` 是独立 crate（根 `Cargo.toml` 用 `exclude = ["fuzz"]` 排除），`fuzz/Cargo.lock` 一并提交。两个 target：`detect_header`（detect + parse_header）与 `metadata`（metadata::scan），均以 `target/fixtures` 为种子语料。

- 工具：`cargo-fuzz 0.12.0`；沙箱用稳定版 1.85 + `RUSTC_BOOTSTRAP=1` 启用 `-Zsanitizer=address`（二进制确认链接 AddressSanitizer，`__asan` 符号 525 个）。标准路径仍是 `cargo +nightly fuzz run <target>`。fuzz 只在该 sanitizer 可用的 Linux 上跑；Windows MSVC 目标不支持 `-Zsanitizer=address`，宿主需用 WSL 或 CI。
- `detect_header`：**200,000 runs / 2 s / 无 crash**，cov 1158。
- `metadata`：**200,000 runs / 5 s / 无 crash**，cov 1592。
- 结论边界：这是短时定向 fuzz，不是持续运行；「20 万次无 crash」不等于「已证明」。

**常态运行（每周 CI，2026-12-05）：** `.github/workflows/fuzz.yml`，每周一 `03:37 UTC` 定时 + `workflow_dispatch` 手动触发（`max_total_time` 输入可调每 target 秒数，默认 300）。`ubuntu-latest` + nightly + `cargo-fuzz 0.12.0`，依次跑 `detect_header`、`metadata`；失败时把 `fuzz/artifacts/` 作为 `fuzz-artifacts` 上传后 job 失败。它**不阻塞 push/PR**（与 `audit.yml` 同一定位），失败通知走 GitHub 的计划工作流失败提醒，不另开 issue。CI 种子语料从空开始（`fuzz/corpus` 未提交），因此每周覆盖取决于 libFuzzer 自生成输入，不等同于本地带 `target/fixtures` 种子的运行。**边界：每周限时运行仍是短时 fuzz，只是换成由 CI 定时跑；不构成持续 fuzz，也不改变「未证明不 panic」的结论。**

**手动 dispatch 验证（2026-12-05）：** 第一轮在安装阶段失败，原因是 `cargo-fuzz 0.12.0` 被 nightly 编译，其旧依赖 `rustix 0.36.5` 与当前 nightly 不兼容；workflow 改为 `cargo +stable install cargo-fuzz --version 0.12.0 --locked`。[run #2](https://github.com/firehuzi/image-bench/actions/runs/47494691790) 成功：两个 target 各以 `max_total_time=10` 运行，`detect_header` 733,224 runs、`metadata` 607,540 runs，各约 11 秒、无 crash。该短跑证明 workflow 可执行，不替代每周默认 300 秒或持续 fuzz。

**默认 300 秒 dispatch 验证（2026-12-05，[run #3](https://github.com/firehuzi/image-bench/actions/runs/47501701428)）：** `workflow_dispatch` 不填输入，实际环境为 `MAX_TOTAL_TIME=300`；工具版本为 rustc `1.102.0-nightly (61893d563 2026-12-04)`、`cargo-fuzz 0.12.0`。两个 target 的命令行均显示 `-max_total_time=300`：`detect_header` 完成 16,753,845 runs in 301 second(s)，`metadata` 完成 12,185,142 runs in 301 second(s)。整个 job 绿色，耗时 10m31s，进度显示 `Upload crash artifacts` 被跳过；API 查询该 run 的 artifacts 为 0。该次验证的是 dispatch 默认值路径，不等同于定时事件没有 `inputs` 时的 `|| '300'` 兜底；定时触发仍以周一首跑为准。CI 仍从空 corpus 开始，短时无 crash 不等于持续 fuzz 或“已证明不 panic”。

### 2.10 夹具 / Skill 验证接入 CI（2026-12-05）

这两份 PowerShell 验证原先只在 Windows 宿主机手工跑。2026-12-05 起并入 `.github/workflows/ci.yml` 的 `rust` job（`windows-latest`，push / PR 阻塞）：

1. `actions/setup-python@v5` + `python -m pip install "jsonschema>=4"`，确保 schema 校验真的执行，不落到 skip 分支。
2. `cargo build --workspace` 产出 `target/debug/image-bench.exe`（脚本默认优先 release，其次 debug）。
3. `scripts/make-fixtures.ps1` 生成 52 个夹具到 `target/fixtures`（gitignored）。
4. `scripts/verify-fixtures.ps1` 与 `scripts/verify-skill.ps1` 用 Windows PowerShell 5.1（`shell: powershell`）执行；输出重定向到 `target/verify-fixtures.log` / `target/verify-skill.log`。
5. 脚本退出码非 0 时步骤失败，并额外要求日志含 `Skips: 0`——schema 被跳过也判失败，避免「绿但没校验」。失败时上传两份日志为 `verification-logs`。

**CI 首跑（run #21）：** `rust` job 实际完成 210 项夹具检查和 174 项 Skill 工作流检查，均为 0 failure、0 skip；安装 `jsonschema` 后没有走跳过分支。**边界：** 这是合成夹具 + 文档断言的自动化，不增加真实非 JPEG / RAW 或无权限输入覆盖。

## 3. Phase 3 黑盒覆盖

每个测试生成独立临时目录，不写入仓库；夹具为合成最小二进制。

- `--version` / `--help`：文本、退出码 0、stderr 为空。
- 无命令、未知参数：JSON 信封 `INVALID_ARGUMENT`、退出码 1；未知参数时 `command` 仍为 `identify`。
- 无命令而 `--format table`：stdout 为空、stderr 有错误、退出码 1。
- `.jpg` 实为 PNG：`detected_format = png`、`extension_matches = false`、尺寸正确、`consistent = true`、stderr 为空。
- 空文件与普通文本：`detected_format = null`、`confidence = none`、成功。
- 4 字节 PNG 前缀：`DECODE_FAILED`、`data = null`、退出码 2。
- 仅签名 PNG：`damaged = true`、`HEADER_PARSE_FAILED`、退出码 0、stderr 为空。
- BMP `meta`：`format_metadata_not_implemented`、无警告。
- 未知文件 `meta`：`not_an_image`、无警告。
- JPEG EXIF：`exif.state = parsed`、`camera.make` 读出；`bit_depth = 8`、`bit_depth_basis = per_channel`。
- 损坏 EXIF：基础尺寸仍返回、`exif.state = corrupt`、`METADATA_PARSE_FAILED`。
- TIFF GPS：十进制度与经纬度读出；`--redact gps` 后 `state = redacted` 且无坐标键。
- table + `--redact gps`：stdout 含 `redacted`，不含坐标。
- `--max-files 2`：排序后保留 `a.png`、`b.png`，`truncated = true`、`SCAN_TRUNCATED`。
- `--max-depth 1`：更深目录被截断，`truncated = true`。
- 重复输入：`count = 2`，两个 `inputs` 条目。
- 一个输入缺失：`partial`、退出码 3、好的项照常返回。
- 目录默认不递归；`--recursive` 后包含子目录文件。
- 符号链接（`cfg(unix)`）：跳过并记 `LINK_SKIPPED`。
- 300 MiB 逻辑大小文件：`FILE_TOO_LARGE`、退出码 2。
- PNG `tEXt`：`text.state = parsed`、`entries.Software` 读出。
- 空目录：`success`、`count = 0`。
- 相对输入：输出为绝对路径、正斜杠。
- **真实并发修改（2026-12-05 新增，半自动）：** `concurrent_modification_reports_inconsistent_with_warning` 在 `meta` 读取期间用后台线程把文件大小在 `S` / `S+1` 间切换，逐次断言 `consistent` 与 `FILE_CHANGED_DURING_READ` 互斥（即 `consistent == !warned`）。若 12 次内未观察到竞态（文件不可写，或 mtime 粒度太粗），测试打印说明后跳过，不判失败；命中时打印 `note: observed consistent=false with FILE_CHANGED_DURING_READ`（用 `--nocapture` 可见）；但若子进程没有打印 JSON 信封（如 panic 的 101、被信号杀死），直接判失败，不会被当成「未观察到」。**Windows 宿主已实际命中并观察到上述提示，单测通过。**

- **无读取权限（2026-12-05 新增，半自动）：** `unreadable_input_reports_permission_denied_or_skips` 用 Unix mode `000` 或 Windows `icacls /deny "<DOMAIN\user>:(R)"` 让夹具不可读；若环境仍能读取（root / 提升令牌）或权限设置失败，打印说明后跳过。断言：`status = error`、exit 2、`data = null`、`errors[]` 含 `PERMISSION_DENIED`、无 warnings。**Windows 宿主已实际执行并命中 ACL 拒绝分支，没有跳过；Linux CI run #25 也通过该用例。**

以上原有 25 个用例在 Linux 全部执行；Windows 上 `symlinks_are_skipped_with_a_warning` 因 `#[cfg(unix)]` 编译期排除。新增并发用例后，Windows 实际执行 25 个；Linux CI run #21 实际执行 26 个并通过。再加无权限用例后，Windows 宿主与 Linux CI run #25 分别执行 26 / 27 个并通过。

信封另外用 `python3 jsonschema` 按 `schema/envelope-v1.json` 校验通过（一次手工运行，未纳入 CI）。

## 4. 手工冒烟（Linux 沙箱，未自动化）

- `image-bench --version` → `image-bench 0.1.0`，exit 0。
- `meta` 作用于仅签名的 PNG：`metadata.supported = false`、`reason = header_damaged`，基础字段仍在，`HEADER_PARSE_FAILED`，exit 0。
- table 模式：警告写 stderr、表格写 stdout；`--quiet` 后 stderr 为空、表格仍在。
- `--max-depth 1`：根目录与第一层子目录文件进入，第二层被截断，`SCAN_TRUNCATED`。
- 300 MiB 稀疏文件：`FILE_TOO_LARGE`，exit 2。
- 一个好文件 + 一个截断前缀：`partial`，exit 3。
- GPS TIFF：`latitude = 31.2304`、`longitude ≈ 121.4737`；`--redact gps` 后无坐标。

## 5. 未覆盖 / 已知缺口

### 5.1 Windows 路径实测（2026-12-05，脚本执行）

`scripts/run-windows-checks.ps1` 已在 Windows 宿主机实际执行，退出码 0，输出 `target/windows-checks-result.md`（gitignored）。判定为 **4 PASS / 2 SKIP / 2 RECORD / 0 FAIL**。

环境：`Microsoft Windows 11 家庭版 中文版 build 26300 (10.0.26300)`；非管理员；`LongPathsEnabled = 1`；用户 `%USERDOMAIN%\%USERNAME%`；Windows PowerShell `5.1.26100.10068`。

| 用例 | exit | 关键字段 | 结论 |
| --- | ---: | --- | --- |
| 文件符号链接 | - | 无法创建符号链接：`Administrator privilege required` | **SKIP**：当前会话非管理员，未执行 |
| 目录 junction（直接输入） | 0 | `status = success`、`count = 0`、`LINK_SKIPPED` | **PASS** |
| 目录 junction（递归枚举） | 0 | `status = success`、`count = 1`、只枚举 `real.jpg`、`LINK_SKIPPED` | **PASS** |
| 长路径 ≤260 | 0 | `status = success`、`count = 1`、无 warnings | **PASS** |
| 长路径 >260（无前缀） | 0 | `status = success`、`count = 1`、无 warnings | **RECORD**：`LongPathsEnabled = 1` 下可读；仍不是契约承诺 |
| 长路径 >260（`\\?\`） | 0 | `status = success`、`count = 1`、无 warnings | **RECORD**：无前缀形式也可读；仍不是契约承诺 |
| UNC | - | 创建 SMB 共享返回 `Access is denied` | **SKIP**：当前会话权限不足，未执行 |
| 无读取权限 | 2 | `status = error`、`data = null`、`PERMISSION_DENIED`、无 warnings | **PASS** |

`RECORD` 只表示实际观察，不算规格通过；`SKIP` 也不算通过。要关闭文件符号链接与 UNC 两项，仍需在具备对应权限的环境复跑脚本。

### 5.2 发布候选干净 Windows 冒烟（2026-12-06）

在独立 VirtualBox VM `ImageBench-Win11Clean` 中执行静态 CRT 候选包 ZIP。VM 为 Windows 11 Enterprise Evaluation 26H2、`10.0.26300 build 26300`、Windows PowerShell `5.1.26100.9444`；探测结果：`cargo=False`、`rustc=False`、`cl=False`、`vcruntime140=False`、`msvcp140=False`、Visual Studio 目录不存在、Guest Additions 未安装。

| 检查 | 实际结果 | 结论 |
| --- | --- | --- |
| 候选 ZIP（VM 冒烟版） | 478,341 B；SHA-256 `8fd88704e2bb4e326c764a52276332e9a3993cc2f478538d4769d0f20854e875` | PASS |
| 静态 CRT EXE | 1,078,784 B；SHA-256 `5e824433b03373931ffec01fb935ee35ddef3159f9719cfa01efd07f1ea7645d` | PASS |
| 导入 DLL | `kernel32.dll`、`KERNEL32.dll`、`ntdll.dll`、`api-ms-win-core-synch-l1-2-0.dll` | 无 VCRuntime / MSVCP / api-ms-win-crt 依赖 |
| `--version` | `image-bench 0.1.0`，exit 0 | PASS |
| `--help` | exit 0 | PASS |
| `identify sample.jpg` | success，count 1，JPEG，2×1，未损坏，consistent | PASS |
| `meta sample.jpg --redact gps` | success，count 1，metadata.supported=true，EXIF/GPS absent | PASS |
| 缺失输入 | error，`data=null`，`FILE_NOT_FOUND`，exit 2（符合预期） | PASS |
| 只读 | 样例前后 SHA-256 相同 | PASS |

自动脚本最后输出 `RESULT=PASS`，结果文件为 VM 内 `C:\ib-smoke\result.txt`。该冒烟验证的是候选 ZIP 在无 Rust / Visual Studio / VC++ 运行库环境可运行，不代表其它未测能力已通过。

发布前重建（2026-12-06 04:22）：候选 ZIP 打包后 README 才改为 0.1.0 定版，因此以同一 `image-bench.exe`（SHA-256 `5e824433b03373931ffec01fb935ee35ddef3159f9719cfa01efd07f1ea7645d` 不变）与更新后的 README 重新打包。发布用 CLI ZIP 为 462,721 B、SHA-256 `f8dbc17c730d871abe2e8f77db5e9d83143e8a4a9a3cdfbca658493a6c5770cb`。重建后未再在 VM 内解压复跑；因二进制字节未变，上表 exe 级冒烟结论仍适用，README 变更不涉及可执行行为。

- 并发用例加入后：Windows 122、Linux MSRV 123 passed（run #21）；再加无权限用例后，Windows 123、Linux MSRV 124 passed（run #25）。Windows junction / 重解析点、长路径 ≤260 与 ACL 已实际通过，长路径 >260 仅记录，文件符号链接与 UNC 因环境权限不足跳过；结果见 §5.1。
- **MSRV 1.85 已在 CI 验证**：`Cargo.lock` 为 v4（Cargo 1.83+），且 `clap` / `clap_builder` 4.6.10、`clap_derive` 4.6.9、`windows-sys` 0.101.0 声明 `rust-version = "1.85"`（edition 2024），1.80 / 1.83 都不成立。CI 的 1.85.0 + `--locked` job 在 run #16 跑出 122 passed，并在当前 run #21 跑出 123 passed。
- 真实语料只有 356 张 JPEG（§2.2）；PNG / GIF / WebP / TIFF / BMP / ICO / AVIF / HEIC / PSD / SVG / RAW 仍无真实样本，也没有损坏、截断、扩展名造假或并发修改的真实样本。§2.6 的 52 个合成夹具覆盖了这些格式的最小结构，但仍是手写最小头部与最小 EXIF / GPS / PNG 文本结构；MakerNotes、IFD1 缩略图、厂商变体、真实 RAW 未覆盖。
- `FILE_CHANGED_DURING_READ` 的判定逻辑已有单测（§2.5），并新增半自动真实并发黑盒用例（§3）；Windows 已实际命中，Linux CI 已复核 123 项总计数，但普通日志未证明该用例命中。未命中时仍允许跳过；`finish_consistency` 只看读取前后的大小与 mtime，同秒内同大小改写检测不到（按设计接受）。
- 无权限输入已有半自动黑盒用例（§3，`unreadable_input_reports_permission_denied_or_skips`）；Windows 宿主已实际命中 ACL 拒绝分支，Linux CI run #25 也通过。
- Windows 路径边界已由 `scripts/run-windows-checks.ps1` 部分执行：junction、长路径 ≤260、ACL 通过；>260 仅记录；文件符号链接与 UNC 跳过。清单在 `docs/WINDOWS_CHECKS.md`，后两项仍待有权限环境补测。
- 属性测试与两个 fuzz target 已加入（§2.9），各跑 20 万次无 crash；fuzz 已接入每周限时 CI job（`fuzz.yml`），但仍不是持续 fuzz，CI 从空语料开始、每周只跑固定时长。「每周跑过」不等于「已证明」。
- `cargo audit` 已在宿主机跑通（§2.8），并由每周一的独立 workflow 复查；但它不在每次 push / PR 上运行，锁文件若在两次定时之间变化，最多有约 7 天的审计空窗。发行前仍应手动跑一次。
- CLI 的 `METADATA_LIMIT_REACHED` 兜底分支已有单测（§2.5），但当前 `bench-core` 不会把 limit 作为 `Err` 返回，该分支从 core 实际不可达；2026-12-05 按决策 21 保留为防御。
- item schema 已写（§2.4），由 `verify-fixtures.ps1` / `verify-skill.ps1` 校验；校验随 `rust` job 在 CI 执行（§2.10），但仍内嵌在 PowerShell 脚本里，不是单独步骤。
- PNG / GIF 文本以 JSON 对象输出，重复键保留最后一个值；schema 只能约束 `entries` 为字符串对象，折叠行为本身无法用 JSON Schema 表达。
- `--max-files` 截断警告为全局、无 `path`。
- 候选 release 已构建并完成干净 Windows VM 冒烟、静态 CRT 依赖检查与 ZIP 校验；尚未打 tag、创建 GitHub Release 或上传资产。
