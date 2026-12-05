# 工作流：批量识别与格式汇总

**适用：** 用户给一个目录，想知道里面都有什么格式、有没有异常项。

## 步骤

1. 确认目录路径与是否需要递归。用户说「整个目录 / 所有子目录」时加 `--recursive`。
2. 运行：

```bash
image-bench identify "<DIR>" --recursive
```

3. 解析 stdout 的 JSON：

- `status` 与 `errors[]`：`partial` 表示有输入或文件失败，成功项仍在 `data.items`。
- `data.count`：参与统计的项数。
- `data.truncated`：为 true 时说明结果被 `--max-files` / `--max-depth` 截断，必须告知用户统计不完整。
- `data.items[]`：逐项读 `detected_format`、`confidence`、`damaged`、`consistent`。

4. 汇总：

- 按 `detected_format` 计数；`null` 单列为「未知」。
- 统计 `is_image = false` 的数量（未知 / 非图片）。
- 列出 `damaged = true` 的路径。
- 列出 `consistent = false` 的路径。
- 列出 `confidence = "heuristic"` 的数量（当前只可能是 SVG）。

## 输出模板

```
共 <count> 个文件（<目录>，递归：是/否）
格式分布：png 120、jpeg 80、webp 12、未知 7
扩展名不符：4（见 detect-mislabelled）
头部损坏：1 — D:/photos/broken.png
读取期间变化：0
```

## 注意

- 未知格式是正常结果，不是错误，不要写成「失败」。
- `confidence = "certain"` 只表示格式识别确定，不表示文件完整或可打开。
- 结果被截断时，先报告 `truncated = true`，再给基于部分结果的统计。
- `--format table` 只用于人读；要统计就解析 JSON，不要解析表格。
