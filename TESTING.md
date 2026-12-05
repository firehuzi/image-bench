# Image Bench — Testing

## 1. 环境

- Phase 1 / 2（2026-12-05）：Linux 沙箱，Rust 1.75.0（Ubuntu jammy 包解包到 `/tmp`），cargo 1.75。副本把 `thiserror` 钉 `2.0.0`（2.0.21 的 `thiserror-impl` 需要 1.77 才稳定的 API）。
- Phase 3（2026-12-05）：同一沙箱与工具链，副本 `/tmp/bench-p3` 另把 `clap` 钉 `4.4.18`、`serde` 钉 `1.0.197`、`serde_json` 钉 `1.0.114`，仅为 1.75 可编译。**仓库声明不变**：`thiserror = "2"`、`clap = "4"`、`serde = "1"`、`serde_json = "1"`。
- **宿主机验收（2026-12-05）：** Windows 11 x64，cargo 1.100.1、rustc 1.100.1。`Cargo.lock` 已刷新，`serde_json = 1.0.154`（同时加入 itoa 1.0.19、memchr 2.8.3、zmij 1.0.23）。原始日志 `target/host-acceptance.txt`（gitignored）。
- 沙箱三轮与宿主机两轮均在 `RUSTFLAGS="-D warnings"` 下跑过，**无 rustc warning**。宿主第一次运行有 2 条 manifest 警告（`workspace.package.authors` / `rust-version` 未被成员继承）；给两个成员补继承后复跑，警告消失（`target/host-acceptance-rerun.txt`）。
- MSRV 见 §2.3：声明已由 1.80 改为 1.85，并已在 CI 的 Rust 1.85.0 Linux job 通过；真实图片语料已跑（§2.2）。

## 2. 结果

```text
Linux 沙箱（Rust 1.75 临时副本，Phase 5 第二批后）: 114 passed; 0 failed
Linux MSRV（Rust 1.85，Phase 5 第二批后）: 114 passed; 0 failed
Windows x64（Rust stable，Phase 5 第二批后）: 113 passed; 0 failed
```

第二批（`commands.rs` 7 个单测）已在 Windows、Linux MSRV 1.85 与 CI 跑过。

分布：

| 层 / 模块 | 数量 | 覆盖 |
| --- | ---: | --- |
| core `reader::bounded` | 8 | 精确读取、越界、总预算、单次上限、硬上限钳制、前缀跨块 |
| core `detection::magic` | 9 | 固定签名、CR2 优先于 TIFF、WebP RIFF、ISO BMFF 品牌、SVG 启发式、空 / 随机 / 前缀不完整 |
| core `headers` | 15 | PNG IHDR/tRNS/acTL/上限、JPEG SOF、GIF 帧与透明、WebP VP8L、TIFF IFD、TIFF 条目超限（PA-11 回归）、BMP、ICO、AVIF ispe、PSD、SVG 空头 |
| core `errors` | 1 | 错误码与显示 |
| core `metadata::exif` | 13 | 常用字段与 GPS、大小端、缺失字段省略、坏头 / 截断 IFD、自指 Exif 指针、条目上限、类型错误、分母为零、日期归一化、GPS 指针越界 |
| core `metadata::gps` | 6 | 北纬东经为正、南纬西经为负、海拔负值、缺半球参考不猜、分秒越界、空段 absent |
| core `metadata::png_text` | 6 | tEXt / iTXt、XMP 关键字视为存在性、压缩 iTXt 跳过并 partial、条目上限、chunk 长度越界、畸形文本 |
| core `metadata::container_metadata` | 4 | JPEG APP1 / APP2 / APP13 定位、截断段、GIF 注释、WebP EXIF / ICCP / XMP |
| core `metadata::mod` | 3 | 无元数据格式的 reason 与无警告、警告码去重、JPEG 容器与 EXIF 组合 |
| core `models` | 6 | 信封字段形状、usage error、未知项 null 字段、EXIF 省略语义、metadata.supported=false、text 对象 |
| CLI 单元 | 18 | 扩展名、Unicode 小写排序、遍历（缺失输入、重复输入、max-files、深度）、ISO 时间（epoch / 闰日 / 早于 epoch）、table 转义；`commands` 的 7 个：一致性判定（未变 / 大小变 / mtime 变 / 消失）与元数据失败兜底（limit / corrupt / IO） |
| CLI 黑盒（`crates/cli/tests/cli.rs`） | 25（Linux）/ 24（Windows） | 见 §3 |

core 合计 71；CLI 合计 43（Linux，含 1 个 `#[cfg(unix)]` 黑盒）/ 42（Windows）；总计 **Linux 114、Windows 113**。Windows 少的那一个是 `symlinks_are_skipped_with_a_warning`，编译期排除，不是失败。

PA-11 已修：TIFF 条目数超过上限时不再从 `cap*12` 读 `next`，链就地停止并记 limit，新增 1 个回归用例。PA-3 已关闭：删除未使用的 `max_bmff_depth`，在 `limits.rs` 与 `iso_bmff.rs` 注明嵌套是固定三层、无递归。

### 2.1 宿主机验收（Windows 11 x64，cargo / rustc 1.100.1，2026-12-05）

- `cargo test --workspace`：exit 0，**113 passed / 0 failed**（core 71、CLI 单元 18、CLI 黑盒 24）。
- `RUSTFLAGS="-D warnings" cargo test --workspace`：exit 0，无 rustc warning。第一次运行有 2 条 manifest 警告：
  - `workspace.package.authors` 未被任何成员继承；
  - `workspace.package.rust-version` 未被任何成员继承（意味着 MSRV 1.80 之前并未被 cargo 执行）。
  - 处置：两个成员 crate 的 `[package]` 已补 `authors.workspace = true` 与 `rust-version.workspace = true`。Phase 5 第二批复跑为 **113 passed / exit 0**，无警告。
- `cargo run -p image-bench-cli -- --version` → `image-bench 0.1.0`，exit 0；复跑同样为 exit 0。
- `cargo audit`：`cargo-audit` 未安装，跳过；发行前必须补跑。
- MSRV：原声明 1.80 不成立 —— `Cargo.lock` 为 v4（Cargo 1.83+ 才稳定读取），且 `clap` / `clap_builder` 4.6.10、`clap_derive` 4.6.9、`windows-sys` 0.101.0 的 `rust-version = "1.85"`（edition 2024）。`Cargo.toml` 已改为 1.85；CI run #3 的 `msrv` job 使用 Rust 1.85.0 与 `--locked`，Linux 106 passed。
- 真实照片的 `identify` / `meta` 已跑，见 §2.2。

### 2.2 真实语料验收（2026-12-05）

**语料：** `C:/Users/xheih/OneDrive/Pictures/已保存的图片`，递归，356 个 JPEG，大小 5,184–707,476 B。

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
- **局限：** 语料只有 JPEG，未覆盖 PNG / GIF / WebP / TIFF / BMP / ICO / AVIF / HEIC / PSD / SVG / RAW；没有损坏或头部截断的真实样本；没有扩展名造假；没有无元数据格式；`LINK_SKIPPED = 0`，Windows 重解析点 / junction 分支仍未被真实触发；未做并发修改与 `FILE_CHANGED_DURING_READ` 实测。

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
- Windows 的 `rust` job 仍只跑 stable，且 `cargo test` 未加 `--locked`。

### 2.4 item schema 校验（2026-12-05，本地手工）

- `schema/identify-v1.json`、`schema/meta-v1.json`（Draft 2020-12）用 `jsonschema` 4.26 校验通过。
- 输入是 `target/identify.json`（`data.count = 355`，含 1 个 `IO_ERROR` 的 partial 信封）与 `target/meta.json`（`data.count = 356`）；信封按 `schema/envelope-v1.json`、`data` 按对应 item schema 分别校验。
- 反例：给 identify item 加未知字段、把 meta item 的 `supported` 改成 `false` 同时保留段对象，两者都被拒绝，说明 schema 不是空壳。
- **未进 CI**：仓库里没有提交样例输出，CI 也没有跑 CLI 后再校验的步骤。

### 2.5 一致性与元数据兜底（Phase 5 第二批，CLI 单元测试）

`crates/cli/src/commands.rs` 新增 7 个单测，不依赖并发竞态或真实 CLI 进程：

- `finish_consistency`（`FILE_CHANGED_DURING_READ` 判定）：文件未变 → `consistent = true` 且无警告；大小变化 → `false` + `FILE_CHANGED_DURING_READ`；用 `File::set_modified` 把 mtime 调早 60 秒 → `false` + 警告；读取前文件被删除 → `false` + 警告。
- `metadata_failure`（原 `metadata_output` 的 Err 分支，已抽成函数以便直接测）：`METADATA_LIMIT_REACHED` → 保留基础字段、`exif.state = "limit"`、其余段 `absent`、记 `METADATA_LIMIT_REACHED`；其它非 IO 错误 → `exif.state = "corrupt"`、记 `METADATA_PARSE_FAILED`；`IO_ERROR` → 进 `errors[]`、不产生 item、无警告。

**重要发现：** 当前 `bench-core` 的 `metadata::scan` 不会把 limit 作为 `Err` 返回——`exif`、`container_metadata`、`png_text` 都把 `METADATA_LIMIT_REACHED` 转成 `Ok` + 段状态 `limit`/`partial`。所以 CLI 的 `limit` 兜底分支目前从 core 实际不可达，属于防御性代码；本测试固定了它一旦被触发时的行为。是否收敛这层防御，留到 Phase 5 余项决定。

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

以上 25 个用例在 Linux 全部执行；Windows 上 `symlinks_are_skipped_with_a_warning` 因 `#[cfg(unix)]` 编译期排除，实际执行 24 个。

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

- Windows x64 在第二批后跑通 113 个测试（Rust stable）；但 **junction / 重解析点（`FILE_ATTRIBUTE_REPARSE_POINT` 分支）仍只编译未执行**（真实语料 `LINK_SKIPPED = 0`），长路径与 UNC 未测。
- **MSRV 1.85 已在 CI 验证**：`Cargo.lock` 为 v4（Cargo 1.83+），且 `clap` / `clap_builder` 4.6.10、`clap_derive` 4.6.9、`windows-sys` 0.101.0 声明 `rust-version = "1.85"`（edition 2024），1.80 / 1.83 都不成立。CI 的 1.85.0 + `--locked` job 在 Linux 跑出 106 passed。
- 真实语料只有 356 张 JPEG（§2.2）；PNG / GIF / WebP / TIFF / BMP / ICO / AVIF / HEIC / PSD / SVG / RAW 仍无真实样本，也没有损坏、截断、扩展名造假或并发修改的真实样本。夹具仍是手写最小头部与最小 EXIF / GPS / PNG 文本结构；MakerNotes、IFD1 缩略图、厂商变体未覆盖。
- `FILE_CHANGED_DURING_READ` 的判定逻辑已有单测（§2.5），但没有真实并发修改的黑盒用例；`finish_consistency` 只看读取前后的大小与 mtime，同秒内同大小改写检测不到（按设计接受）。
- 无权限输入未测（沙箱以高权限运行）。
- 无 fuzz / 属性测试（Phase 5）。「未发现 panic」不等于「已证明」。
- 未跑 `cargo audit`（宿主机未安装 `cargo-audit`）；`serde_json 1.0.154` 已进入锁文件，发行前必须审计。
- CLI 的 `METADATA_LIMIT_REACHED` 兜底分支已有单测（§2.5），但当前 `bench-core` 不会把 limit 作为 `Err` 返回，该分支从 core 实际不可达。
- item schema 已写（§2.4），但只在本地手工校验过一次，未进 CI / 脚本。
- PNG / GIF 文本以 JSON 对象输出，重复键保留最后一个值；schema 只能约束 `entries` 为字符串对象，折叠行为本身无法用 JSON Schema 表达。
- `--max-files` 截断警告为全局、无 `path`。
- 未构建 release、未做静态 CRT 检查、未发布。
