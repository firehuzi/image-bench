# Image Bench CLI 参考

版本：`image-bench 0.1.0`（`schema_version` 1）。本文件描述 V0.1 已实现的行为。

## 1. 调用形式

```bash
image-bench identify <PATH>... [选项]
image-bench meta <PATH>... [--redact gps] [选项]
image-bench --version
image-bench --help
```

`<PATH>` 可以是文件或目录，至少一个。全局选项在子命令前后都可以出现。`--redact` 只属于 `meta`。

## 2. 全局选项

| 选项 | 默认 | 合法范围 | 说明 |
| --- | --- | --- | --- |
| `--format json\|table` | `json` | — | `table` 只供人读，列不稳定 |
| `--recursive` | 关 | — | 目录输入时递归 |
| `--max-files N` | 10000 | 1–100000 | 排序后截断 |
| `--max-depth N` | 8 | 0–64 | 输入根内文件深度为 0 |
| `--quiet` | 关 | — | 只保留错误级 stderr；JSON/table 结果不受影响 |
| `--verbose` | 关 | — | 诊断写 stderr；不改变 stdout 的 JSON |
| `--version` | — | — | 输出 `image-bench 0.1.0`，退出码 0，永远是文本 |
| `--help` | — | — | 退出码 0，永远是文本 |

`meta` 专用：

| 选项 | 说明 |
| --- | --- |
| `--redact gps` | 只影响输出：有坐标的 GPS 段变为 `state = "redacted"` 且不含坐标；文件不被修改 |

## 3. 输入、遍历与排序

- 相对路径按当前工作目录解析；输出中的 `path` 一律绝对路径、正斜杠。
- 重复输入（同一文件经不同参数传入）保留重复项，不去重；顺序按输入顺序。
- 目录默认不递归；只有 `--recursive` 才进入子目录。
- 符号链接、Windows junction 与其他重解析点跳过，记 `LINK_SKIPPED`，不计错误。
- 每个输入内部的候选文件按「Unicode 小写后字节序，再按原始字节序」排序；不同输入的组按输入顺序拼接。
- 达到 `--max-files` 或 `--max-depth` 时 `data.truncated = true` 并记 `SCAN_TRUNCATED`。`--max-files` 的该警告不带 `path`；`--max-depth` 的警告带第一个被截断目录的 `path`。
- 单个输入不存在或无权限：进 `errors[]`，其余输入继续。
- 单个文件读取失败：进 `errors[]`，其余文件继续。

## 4. 输出流

- JSON 只写 stdout，一行完整信封；日志、进度、诊断只写 stderr。
- `--format table`：表格写 stdout，错误与警告写 stderr；`--quiet` 时 stderr 只留错误。
- 参数错误：默认 JSON 仍输出信封（`INVALID_ARGUMENT`，`data = null`，退出码 1）；`--format table` 时错误写 stderr、stdout 为空。
- `--help` / `--version` 永为文本、退出码 0。

## 5. 退出码

| 码 | 含义 |
| --- | --- |
| 0 | 成功，可含警告 |
| 1 | 参数或用法错误 |
| 2 | 操作失败，未产出可用结果（`data = null`） |
| 3 | 部分成功：有成功项也有失败项 |

单文件失败（例如签名前缀不完整、文件不存在）是 2；批量里一好一坏是 3；JSON 编码失败也是 2（极少见）。

## 6. 错误码（`errors[]`）

| 码 | 含义 |
| --- | --- |
| `INVALID_ARGUMENT` | 参数缺失或非法 |
| `FILE_NOT_FOUND` | 输入不存在 |
| `PATH_NOT_DIRECTORY` | 期望目录但给了文件（保留码） |
| `PERMISSION_DENIED` | 无读取权限 |
| `DECODE_FAILED` | 签名是真前缀但不完整，无法确认格式 |
| `FILE_TOO_LARGE` | 超过单文件大小上限（默认 256 MiB） |
| `IO_ERROR` | 其他文件系统错误 |
| `INTERNAL_ERROR` | 未预期错误 |

说明：`PATH_NOT_DIRECTORY` 与 `INTERNAL_ERROR` 由 SPEC 定义，但 V0.1 当前代码不会主动产生；实际遇到的非法输入多记为 `IO_ERROR`。

## 7. 警告码（`warnings[]`）

| 码 | 含义 |
| --- | --- |
| `SCAN_TRUNCATED` | 达到 `--max-files` / `--max-depth` 截断 |
| `LINK_SKIPPED` | 跳过符号链接 / junction / 重解析点 |
| `HEADER_PARSE_FAILED` | 格式已确认，但关键头部损坏或截断；尺寸可能为 null |
| `METADATA_PARSE_FAILED` | 元数据段存在但无法完整解析 |
| `METADATA_LIMIT_REACHED` | 触及内部字节 / 条目上限 |
| `FILE_CHANGED_DURING_READ` | 读取前后大小或 mtime 变化；对应项 `consistent = false` |

未知格式、无元数据格式不产生警告，由 `metadata.supported = false` 与 `reason` 表达。

## 8. 资源上限（单文件）

| 项 | 默认 |
| --- | --- |
| 单文件大小 | 256 MiB |
| 元数据读取总量 | 16 MiB |
| 单次读取块 | 1 MiB |
| PNG chunk 数 | 1024 |
| JPEG 段数 | 256 |
| EXIF IFD 条目 / 层 | 4096 / 4 |
| 单个 tag 值 | 1 MiB |
| PNG 文本条目 | 64 条 × 4 KiB |
| TIFF IFD 链 | 64 |

超限不会 panic：停止该段并记 `METADATA_LIMIT_REACHED`，基础字段照常返回。

## 9. 确定性

同一批输入重复运行，JSON 除 `mtime`（与读取期间文件真被改动时的 `consistent`）外逐字节一致。`--max-files` 截断后的文件集合由排序规则决定，可复现。

## 10. 只读

本工具不写任何文件（stdout / stderr 除外），不修改、不移动、不上传输入。`--redact gps` 只是输出过滤。
