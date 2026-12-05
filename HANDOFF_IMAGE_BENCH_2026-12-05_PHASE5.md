# 会话交接 — Image Bench（Phase 5 前半：PA-11 / PA-3 / item schema / 两条路径测试）

**日期：** 2026-12-05
**项目：** `D:\Projects\MicroToolsLab\image-bench`（Micro Tools Lab / 刃研社）
**规格：** `docs/SPEC_V0.1.md`（r2，已确认，唯一实现依据）
**审计：** `docs/PARSER_AUDIT.md`
**状态：** Phase 0–4 完成；Phase 5 进行中（4 项完成，其余未做）；Phase 6（发布）未开始。仓库已建私有 GitHub、CI 三个 job，run #7 全绿；未打 release。

> 这是会话交接，不是仓库长期文档。新会话先读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md`，再读本文件。本文件取代 `HANDOFF_IMAGE_BENCH_2026-12-05_PHASE4_ACCEPTED.md`。

---

## 0. 30 秒状态

- `identify` / `meta` 完整接线；`skills/image-bench/` 已落盘，但**未在宿主机按真实 CLI 输出逐例跑过**。
- **测试：Windows 113 passed、Linux MSRV 1.85 / 114 passed**（core 71、CLI 单元 18、黑盒 Windows 24 / Linux 25）；`RUSTFLAGS="-D warnings"` 干净。CI run #7 三个 job 全绿。
- **Phase 5 已关闭 4 项：**
  1. PA-11：TIFF 条目数超限时不再从 `cap*12` 读 `next`，链就地停止并记 limit；新增回归用例。
  2. PA-3：删除未使用的 `Limits::max_bmff_depth` / `MAX_BMFF_DEPTH`，注释说明 BMFF 嵌套固定三层。
  3. item schema：`schema/identify-v1.json`、`schema/meta-v1.json`（Draft 2020-12）。
  4. `FILE_CHANGED_DURING_READ` 判定与元数据兜底：7 个 CLI 单测。
- `Cargo.lock` v4；MSRV 已从 1.80 上调到 **1.85** 并在 CI 实测（原因见 §2）。
- 真实语料：356 张 JPEG；`identify` 355 项 + 1 个 OneDrive 瞬时 `IO_ERROR`（partial / exit 3），`meta` 356/356 成功。
- **仍未验证：** `cargo audit`、fuzz / 属性测试、非 JPEG 与损坏真实样本、junction / 长路径 / UNC、真实并发修改、无权限输入、release 构建。
- 仓库在 `firehuzi/image-bench`（私有），`main` 与 `origin/main` 一致。本文件与 `HANDOFF.md` 的两处状态修正尚未提交；提交后工作区才会重新变干净。

## 1. 本会话（自 Phase 4 交接之后）做了什么

1. **建仓与 CI**：`git init -b main`；首次提交 `949977a`（66 文件 / 12,085 行）；推送私有 `firehuzi/image-bench`；CI run #1（`rust` + `versions`）全绿。
2. **CI 加固**：`ci.yml` 加 job 级 `RUSTFLAGS="-D warnings"`；两个 `cargo tree` 检查先接输出再查 `$LASTEXITCODE`，避免 `cargo tree` 失败被当成「无 clap」静默通过。
3. **MSRV 定案 1.85**：发现 `Cargo.lock` 为 v4（Cargo 1.83+）与声明 1.80 冲突；逐依赖查 crates.io 元数据后确认真正地板是 1.85（见 §2）。改 `Cargo.toml`，新增 CI `msrv` job（Ubuntu + Rust 1.85.0 + `--locked`），run #3 三 job 全绿。
4. **Phase 5 第一批**：修 PA-11、删 PA-3、补 item schema（用真实 355 / 356 项输出 + 两条反例校验）。提交 `ff417c5`，run #5 三 job 全绿。
5. **Phase 5 第二批**：`commands.rs` 抽出 `metadata_failure`，新增 7 个 CLI 单测（一致性 4 + 兜底 3）。提交 `c2730ae`，run #7：Windows 113、Linux 114、versions OK。
6. **文档**：HANDOFF / TESTING / README / PARSER_AUDIT §8 / Skill `references/json-schema.md` 同步。

## 2. 已定决策（不要重开）

前几轮决策继续有效：独立仓库、只做 `identify` + `meta`、自研 EXIF / TIFF IFD、不引入 `image` crate、不解码像素、不写文件、`redacted` 只在 CLI、重复输入保留、SVG 只识别、NEF/ARW/DNG 报 `tiff`、`schema_version = 1`。详见 `HANDOFF.md` §2。

本次新增：

1. **MSRV = 1.85。** 依据：`Cargo.lock` 为 v4（Cargo 1.83+ 才稳定读取）；`clap` / `clap_builder` 4.6.10、`clap_derive` 4.6.9、`windows-sys` 0.101.0 的 crates.io 元数据均为 `rust-version = "1.85"` + edition 2024；其余依赖更低（`serde` 1.56、`serde_json` 1.71、`thiserror` 1.77、`syn` 3.0.10 1.71、`zmij` 1.71、`proc-macro2` 1.71）。1.80 / 1.83 都不成立。若坚持 1.80/1.83，只能把 clap 钉到 4.5 且降锁文件，不做。
2. **CI 三个 job：** `rust`（Windows stable，未加 `--locked`）、`msrv`（Ubuntu，1.85.0 + `--locked`，同时覆盖 `#[cfg(unix)]`）、`versions`。`msrv` job 不设 `-D warnings`，避免旧编译器 lint 差异造成假失败。
3. **PA-11 的修法**：条目数超限时只读 `cap` 条，`next` 置 0、`limit_hit = true`；截断是 limit，不是 damaged。
4. **PA-3 的处置**：删字段而不是「用上它」；BMFF 嵌套固定三层、无递归，只保留 box 数量预算。
5. **item schema 命名与严格度**：`schema/identify-v1.json`、`schema/meta-v1.json`；identify item 12 字段全必填；meta item 15 字段全必填；`metadata.supported = true` 时要求 exif / gps / icc / xmp / iptc / text 六段齐全，`false` 时必须有 reason 且禁止段对象。
6. **`exif.state = "limit"` 写进 schema**：这是 CLI 预算耗尽兜底的实现行为，SPEC §9.3 表只列了 icc/xmp/iptc；schema 里用 description 注明，不改 SPEC。
7. **CLI 的 limit 兜底保留为防御性代码**：当前 `bench-core` 不会把 `METADATA_LIMIT_REACHED` 作为 `Err` 返回（exif / container_metadata / png_text 都转成段状态），所以该分支从 core 不可达；用单测固定行为，未删。
8. **一致性判定的已知边界**：只比较读取前后大小与 mtime；同秒内同大小改写检测不到，设计接受，不改成读前读后哈希（会破坏只读轻量承诺）。
9. **schema 校验未进 CI**：仓库没有提交样例输出，CI 也没有跑 CLI 再校验；留到 make-fixtures 之后。

**提交序列（`main`）：**

```text
949977a  Phase 0-4: core, CLI, skill, host acceptance
aba34d6  Document initial CI verification
8c35199  Set MSRV to 1.85 and add msrv CI job
9c906d9  Record MSRV CI verification
ff417c5  Phase 5: fix PA-11, drop PA-3, add item schemas
dcf91d4  Record Phase 5 CI verification
c2730ae  Phase 5: test consistency and metadata fallback paths
75a6b17  Record Phase 5 consistency CI results
```

## 3. 目录与本次改动

```text
crates/bench-core/src/headers/tiff.rs        # PA-11：截断时 next=0、limit_hit
crates/bench-core/src/headers/mod.rs         # PA-11 回归用例（headers 14 → 15）
crates/bench-core/src/reader/limits.rs       # 删除 max_bmff_depth / MAX_BMFF_DEPTH
crates/bench-core/src/headers/iso_bmff.rs    # 注释：固定三层、无递归
crates/cli/src/commands.rs                   # 抽出 metadata_failure；新增 7 个单测
schema/identify-v1.json                      # 新增
schema/meta-v1.json                          # 新增
skills/image-bench/references/json-schema.md # 指向三个 schema
.github/workflows/ci.yml                     # RUSTFLAGS、$LASTEXITCODE、msrv job
Cargo.toml                                   # rust-version 1.85
HANDOFF.md / TESTING.md / README.md / docs/PARSER_AUDIT.md
HANDOFF_IMAGE_BENCH_2026-12-05_PHASE5.md     # 本文件
```

## 4. 验证记录

**测试（2026-12-05，Phase 5 第二批后）**

```text
Windows x64（Rust stable）: 113 passed / 0 failed（core 71、CLI 单元 18、黑盒 24）
Linux MSRV（Rust 1.85.0，--locked）: 114 passed / 0 failed（core 71、CLI 单元 18、黑盒 25）
Linux 沙箱（Rust 1.75 临时副本）: 114 passed / 0 failed
```

- `RUSTFLAGS="-D warnings"` 在宿主机与沙箱均为 0 warning；CI `rust` job 也带 `-D warnings`。
- 第二批 7 个单测：`finish_consistency`（未变 / 大小变 / mtime 变 / 文件消失）、`metadata_failure`（limit / corrupt / IO）。

**CI（私有仓库 `firehuzi/image-bench`）**

- [run #1](https://github.com/firehuzi/image-bench/actions/runs/47470155037)：`rust` 105、`versions` OK。
- [run #3](https://github.com/firehuzi/image-bench/actions/runs/47474323568)：`rust` 105、`msrv` 106、`versions` OK（MSRV 首次进入 CI）。
- [run #5](https://github.com/firehuzi/image-bench/actions/runs/47475738215)：`rust` 106、`msrv` 107、`versions` OK（Phase 5 第一批）。
- [run #7](https://github.com/firehuzi/image-bench/actions/runs/47479305466)：`rust` 113、`msrv` 114、`versions` OK（Phase 5 第二批）。

**item schema（本地手工，未进 CI）**

- `jsonschema` 4.26（Draft 2020-12）校验 `target/identify.json`（355 项，含 1 个 `IO_ERROR` 的 partial 信封）与 `target/meta.json`（356 项）通过。
- 反例：identify item 加未知字段、meta item `supported=false` 仍带段对象，均被拒绝。

**真实语料（Windows，Phase 4 末）**

- `OneDrive/Pictures/已保存的图片`，356 张 JPEG。`identify` 355 + 1 `IO_ERROR`（partial / exit 3）；`meta` 356/356。
- EXIF parsed 169 / absent 187 / corrupt 0；GPS redacted 31 / absent 325；ICC 16、XMP 49、IPTC 31；`damaged` 0、`consistent=false` 0、扩展名不符 0。
- 产物哈希见 `TESTING.md` §2.2。

## 5. 已知问题 / 待决

- **PA-11 / PA-3 已关闭**；PARSER_AUDIT §8 有记录。PA-1 / PA-2 / PA-4 / PA-6–PA-9 结论不变；PA-10（fuzz）仍未关闭。
- **CLI limit 兜底从 core 不可达**（§2.7）。是否收敛这层防御未定。
- `schema/` 已有三个 schema，但校验只手工跑过一次，未进 CI / 脚本。
- `FILE_CHANGED_DURING_READ` 无真实并发黑盒用例；同秒同大小改写检测不到。
- 真实语料只有 JPEG；PNG / GIF / WebP / TIFF / BMP / ICO / AVIF / HEIC / PSD / SVG / RAW、损坏 / 截断 / 扩展名造假均无真实样本。
- junction / 重解析点 Windows 分支仍只编译未执行（真实语料 `LINK_SKIPPED = 0`）；长路径 / UNC / 无权限输入未测。
- 文本条目重复键折叠、`--max-files` 警告无 path、table 列不稳定。
- **SPEC §6.2 与实现差异**：SPEC 说 TIFF-based RAW 分流是 `heuristic`；实现只对 SVG 返回 `heuristic`，CR2 / ORF / RW2 有独立签名、报 `certain`。文档按实现写，待决定改 SPEC 措辞还是改实现（后者会改 `identify` 输出，必须先改 SPEC）。
- `cargo audit` 未跑（宿主机未装 `cargo-audit`）；未打 release；Skill 未实测、`verify-skill.ps1` 与 Skill ZIP 未做。
- Windows `rust` job 未加 `--locked`；`msrv` job 不设 `-D warnings`。

## 6. 下一步（按顺序）

1. **`cargo audit`（宿主机）**：`cargo install cargo-audit --locked`，在仓库跑 `cargo audit`；把摘要写进 `TESTING.md`。发行前必须。
2. **Skill 实测（宿主机）**：用真实二进制按五个 `skills/image-bench/examples/*.md` 逐例跑，核对文档与 JSON；写 `scripts/verify-skill.ps1`；Phase 6 再打 Skill ZIP。
3. **`scripts/make-fixtures`（PowerShell）**：生成各格式最小样本、损坏 / 截断 / 扩展名造假样本；随后把 schema 校验接进脚本或 CI（对生成输出校验）。
4. **确定性与只读证明**：同一输入跑两次，除 mtime / `consistent` 外逐字节相等；读取前后仓库 / 输入文件哈希不变。
5. **其余测试**：真实并发修改用例、`metadata::scan` 预算兜底的可达性决定（收敛或保留）、无权限输入、junction / 长路径实测。
6. **fuzz / 属性测试**：两个 target（identify / meta）+ `BoundedReader` 属性；本地至少一次有记录的运行；CI 按周或手动。
7. **性能实测**：大目录遍历、单文件大头部。
8. **Phase 6 发布**：0.1.0 构建、静态 CRT、`dumpbin`、SHA256SUMS、Skill ZIP、Release、干净环境冒烟。

## 7. 环境与坑

- **沙箱没有 cargo**，宿主机命令由用户在 Windows PowerShell 5.1 执行。沙箱的 Rust 1.75 工具链在 `/tmp/rustroot`（apt 解包，历次会话保留）；`CARGO_HOME` 用 `/tmp/cargo-home3`，不要写 FUSE 上的 home。
- **沙箱跑测试的临时副本配方**（1.75 不认新版依赖，也不认 1.85 的 `rust-version`）：
  ```bash
  rm -rf /tmp/bench-p5 && cp -a <mount>/image-bench /tmp/bench-p5
  cd /tmp/bench-p5 && rm -f Cargo.lock
  sed -i 's|serde = { version = "1"|serde = { version = "=1.0.197"|' Cargo.toml
  sed -i 's|serde_json = "1"|serde_json = "=1.0.114"|' Cargo.toml
  sed -i 's|thiserror = "2"|thiserror = "=2.0.0"|' Cargo.toml
  sed -i 's|clap = { version = "4"|clap = { version = "=4.4.18"|' Cargo.toml
  sed -i 's|rust-version = "1.85"|rust-version = "1.75"|' Cargo.toml   # 只改副本
  export PATH=/tmp/rustroot/usr/bin:$PATH
  export LD_LIBRARY_PATH=/tmp/rustroot/usr/lib/x86_64-linux-gnu:/tmp/rustroot/usr/lib/rustlib/x86_64-unknown-linux-gnu/lib
  export CARGO_HOME=/tmp/cargo-home3
  RUSTFLAGS="-D warnings" cargo test --workspace
  ```
- **不要在沙箱里对 FUSE 挂载跑 `git init` / `git status`**（易留 `.git/index.lock`）；只读 `.git/refs`、`.git/logs/HEAD` 是安全的，可用于核对提交，但不要执行写操作。
- **查依赖 MSRV**：沙箱可直接 `mcp__workspace__web_fetch` 取 `https://crates.io/api/v1/crates/<name>/<version>`，看 `rust_version` / `edition`。
- **OneDrive 按需物化**：首次读取可能报 `os error 389`，记成文件级 `IO_ERROR`；重跑通常成功，不要据此判损坏。
- **PowerShell 5.1**：`$ErrorActionPreference="Stop"` 下原生命令 stderr 抛 `NativeCommandError`；`Join-Path` 不认绝对子路径；写 JSON 用 `[IO.File]::WriteAllText` + 无 BOM UTF-8。
- 验收日志与 `identify.json` / `meta.json` 在 `target/`（gitignored）。

## 8. 边界

- 不改 `image-viewer`。
- 不引入 `image` crate；不解码像素；不写文件。
- 不与 Image Viewer 共享代码，只共享契约。
- 不改已确认的 SPEC 语义；要改先改 SPEC 并写修订记录，再改代码。
- 不把「有代码 / 有骨架 / 跑过一次」写成「已验证」；未测试项明确标未测试。

## 9. 新会话第一步

1. 读 `HANDOFF.md`、`docs/SPEC_V0.1.md`、`TESTING.md`、`docs/PARSER_AUDIT.md`、本文件。
2. 宿主机确认 `cargo test --workspace` 仍为 **113 passed**、`--version` = `image-bench 0.1.0`；不要重做 Phase 4 / Phase 5 已完成项。
3. 从 §6 第 1 步（`cargo audit`）或第 3 步（`make-fixtures`）继续。
