# Image Bench 0.1.0

Image Bench 按内容而非扩展名判断图片的真实格式，并读取常用元数据；全程只读、不上传，同一输入产生同一 JSON。

## 下载

| 资产 | 内容 |
| --- | --- |
| `image-bench-0.1.0-x86_64-pc-windows-msvc.zip` | Windows x64 CLI、LICENSE、README |
| `image-bench-skills-0.1.0.zip` | Agent Skill，根目录为 `image-bench/` |
| `SHA256SUMS.txt` | 上述两个 ZIP 的 SHA-256 |

## 快速开始

```powershell
Expand-Archive .\image-bench-0.1.0-x86_64-pc-windows-msvc.zip .\image-bench
.\image-bench\image-bench.exe identify .\images --recursive
.\image-bench\image-bench.exe meta .\photo.jpg --redact gps
```

## 格式

- 完整头部与尺寸：JPEG、PNG / APNG、GIF、WebP、TIFF、CR2、ORF、RW2、BMP、ICO / CUR、AVIF / HEIC、PSD。
- SVG 只做文本特征识别，不解码 XML 或像素。
- RAF 只识别格式，不读取尺寸和元数据。
- NEF / ARW / DNG 与普通 TIFF 不做厂商分流，统一报告为 `tiff`。

## 验证摘要

- Windows x64：123 passed；Linux MSRV 1.85：124 passed。
- 夹具验证：210/210；Skill 工作流验证：174/174；均为 0 failure、0 skip。
- Windows 路径 / ACL：4 PASS、2 SKIP、2 RECORD、0 FAIL。
- 静态 CRT 依赖：无 `VCRUNTIME140*`、`MSVCP140*`、`api-ms-win-crt-*`。
- 独立 Windows 11 Enterprise Evaluation 26H2 VM：无 Rust、Visual Studio、VC++ 运行库和 Guest Additions；CLI 冒烟 `RESULT=PASS`，样例只读哈希不变。

## 校验

```text
8fd88704e2bb4e326c764a52276332e9a3993cc2f478538d4769d0f20854e875  image-bench-0.1.0-x86_64-pc-windows-msvc.zip
57f5313ae445fee89ad9f8dab3d721cf31a7d6206efbd6255bb8d748faaf69b1  image-bench-skills-0.1.0.zip
```

## 已知限制

- 仅发布 Windows x64 二进制；Linux 只在 CI 用源码测试。
- 不解码像素、不写文件、不上传；JSON `schema_version` 为 `1`。
- 真实语料只有 356 张 JPEG；其它格式主要使用合成夹具，ORF / RW2 没有真机样本。
- 文件符号链接和 UNC 路径在当前验证环境为 `SKIP`；超过 260 字符的路径只记录实际行为，不作为契约承诺。
- Skill 包经过脚本级工作流验证，不代表已被真实 Agent 自动调用。
- 短时 fuzz 与属性测试不等于“已证明不会 panic”。
- 未做性能基准，不对大目录吞吐作承诺。

## License

MIT，Copyright (c) 2026 刃研社。
