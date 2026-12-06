# Image Bench

Image Bench 是 Micro Tools Lab（刃研社旗下）的图片文件检测与元数据读取工具，Image Viewer 的姊妹工具。

**承诺：** 按内容而非扩展名判断图片的真实格式，读出常用元数据；全程只读、不上传；同一输入产生同一 JSON。

**状态：** 0.1.0（2026-12-06）。格式检测、头部解析、元数据读取、`identify` / `meta` 的 CLI 接线（JSON 信封、退出码、遍历排序截断、`consistent`、table、`--redact gps`）与 `skills/image-bench/` 已定版；机器可读 schema 在 `schema/`（信封 + identify / meta 的 data）；`scripts/make-fixtures.ps1` 生成 52 个最小夹具，`scripts/verify-fixtures.ps1` 与 `scripts/verify-skill.ps1` 做 CLI、Skill、schema 与只读断言。测试：Windows x64 **123 passed**，Linux MSRV **124 passed**；CI 三个 job 全绿，夹具验证 **210/210**、Skill 工作流验证 **174/174**，均 0 failure、0 skip；cargo-audit **0 vulnerabilities / 0 warnings**。**MSRV 1.85 已验证；两个 fuzz target 已通过 10 秒与 300 秒 dispatch（不是持续 fuzz）；真实语料 356 张 JPEG；0.1.0 候选包已在无 Rust / Visual Studio / VC++ 运行库的独立 Windows 11 VM 中冒烟通过（`RESULT=PASS`）。** 解析器审计见 [docs/PARSER_AUDIT.md](docs/PARSER_AUDIT.md)。

## 下载

从 [Releases](https://github.com/firehuzi/image-bench/releases) 下载 `image-bench-0.1.0-x86_64-pc-windows-msvc.zip`，解压后直接运行；静态 CRT，不需要 Rust、Visual Studio 或 VC++ 运行库。Agent Skill 包为 `image-bench-skills-0.1.0.zip`，根目录为 `image-bench/`。变更与校验和见 [RELEASE_NOTES_v0.1.0.md](RELEASE_NOTES_v0.1.0.md)。

## 命令

```bash
image-bench identify ./images --recursive
image-bench meta ./photos --recursive
image-bench meta ./photo.jpg --redact gps --format table
```

完整契约见 [docs/SPEC_V0.1.md](docs/SPEC_V0.1.md)。

## 范围

V0.1 只做真实格式识别与常用元数据读取，不做转换、编辑、缩略图、缓存或写文件。`strip` 与 `favicon` 计划在 V0.2。

## 开发

- Rust stable，Windows x64。
- `cargo test --workspace`
- `node scripts/check-versions.mjs`
- `powershell -File scripts/make-fixtures.ps1` 生成 `target/fixtures`（`.gitignore` 已忽略）
- `powershell -File scripts/verify-fixtures.ps1` 对夹具跑 `identify` / `meta` 并校验输出（先 `cargo build`）
- `powershell -File scripts/verify-skill.ps1` 按五个 Skill 工作流验证真实 CLI 输出、schema 与只读性（先 `cargo build`）
- CI 的 `rust` job（windows-latest）会 `cargo build`、生成夹具并运行上述两份验证脚本，装 `jsonschema>=4`，日志缺 `Skips: 0` 即判失败
- `cargo test -p image-bench-core --test properties` 运行属性测试（`cargo test --workspace` 也会包含）
- `cargo +nightly fuzz run detect_header target/fixtures` 与 `cargo +nightly fuzz run metadata target/fixtures` 运行两个 fuzz target（需 cargo-fuzz 与 Linux / WSL；Windows MSVC 不支持 `-Zsanitizer`）
- `.github/workflows/fuzz.yml` 每周一 `03:37 UTC` 定时（也可 `workflow_dispatch` 手动）在 Ubuntu + nightly 上跑两个 target，每 target 默认 300 秒，失败上传 `fuzz/artifacts`；`workflow_dispatch` 默认 300 秒已由 run #3 验证，定时事件兜底仍待周一实测。它不阻塞 push/PR，CI 从空语料开始

规格是唯一实现依据：`docs/SPEC_V0.1.md`。

## 隐私

本地处理；不上传图片或元数据；不写任何文件（stdout / stderr 除外）；stderr 不输出 GPS 坐标。

## License

MIT，Copyright (c) 2026 刃研社。
