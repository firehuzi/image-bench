# 工作流：找出扩展名与真实格式不符的文件

**适用：** 用户怀疑文件被改过扩展名，或想清理 `.jpg` 其实是 PNG 的情况。

## 步骤

1. 运行：

```bash
image-bench identify "<DIR>" --recursive
```

2. 从 `data.items[]` 里筛：

- 只取 `extension_matches = false` 的项。
- 跳过 `extension_matches = null`：那是无扩展名或格式未知，不算「不符」。
- 跳过 `detected_format = null`：无法识别，不是扩展名问题。

3. 每项报告三件事：`path`、`declared_extension`、`detected_format`（可附 `mime`）。

4. 可选聚合：按「声明扩展名 → 真实格式」计数，例如 `jpg→png 12、png→jpeg 3`。

## 输出模板

```
发现 4 个扩展名与实际格式不符：
- D:/photos/a.jpg   声明 jpg，实为 png
- D:/photos/b.png   声明 png，实为 jpeg
- D:/photos/c.gif   声明 gif，实为 webp
- D:/photos/d.webp  声明 webp，实为 gif
```

## 注意

- 大写扩展名（`.JPG`）在内部按小写比较，不误报。
- 一个文件名有多个点时，`declared_extension` 是最后一段。
- 扩展名不符不代表文件损坏；同时看 `damaged` 与 `consistent`。
- 若要连带看尺寸异常，可同时报告 `width` / `height` 为 null 的项，但不要把「尺寸读不出」等同于「扩展名不符」。
- 只报告，不要建议或执行重命名；本工具与 Agent 都不改文件。
