# 子午线 · Meridian

一款用 Rust 和 [Ratatui](https://ratatui.rs/) 编写的中文终端时钟。它把世界时钟、闹钟、秒表和倒计时放在同一块深海蓝色仪表盘中，并支持鼠标和键盘操作。

## 功能

- 世界时钟：查看上海、东京、伦敦、纽约和洛杉矶的时间，搜索并添加 IANA 时区，显示日期和 UTC 偏移，并自动适配夏令时。
- 闹钟：创建、编辑、启用和停用闹钟，支持单次提醒和每日重复。
- 秒表：开始、暂停、继续和记录单圈，精确显示百分之一秒。
- 倒计时：使用 5、15、25 分钟预设，或设置最长 99 小时 59 分 59 秒的自定义时长。
- 提醒：闹钟或倒计时结束时弹出提醒，并尝试发送终端铃声信号。
- 主题：保留「子午线」默认主题，也可选择 Catppuccin Latte、Frappé、Macchiato 和 Mocha。
- 鼠标：点击页面标签、列表、按钮和预设；在列表和选择器中使用滚轮。

## 运行

请使用支持 Unicode 的交互式终端。需要 Rust 和 Cargo。

```sh
cargo run
```

## 操作

### 通用

| 操作 | 按键 |
| --- | --- |
| 切换页面 | 点击顶部标签、按 `1`–`4` 或按 `Tab` |
| 打开主题选择器 | 按 `T` |
| 查看快捷键 | 按 `?` |
| 退出 | 按 `Q` 或 `Ctrl+C` |
| 浏览列表或选择器 | 使用 `↑` / `↓`、滚轮，或点击条目 |

### 世界时钟

按 `A` 搜索城市名称或 IANA 时区，再按 `Enter` 添加。选择城市后按 `Delete` 删除。

### 闹钟

按 `A` 新建，按 `E` 编辑，按 `Space` 启用或停用，按 `Delete` 删除。时间使用 24 小时制，格式为 `HH:MM`。在编辑窗口中按 `Tab` 切换字段。

### 秒表

按 `Space` 开始、暂停或继续。运行中按 `L` 记录圈次。按 `R` 清零。

### 倒计时

按 `←` 或 `→` 切换预设。按 `E` 输入 `HH:MM:SS` 时长。按 `Space` 开始、暂停或继续。按 `R` 恢复设定时长。

### 主题

按 `T` 打开选择器，使用 `↑` 和 `↓` 预览，按 `Enter` 保存，按 `Esc` 取消。

## 配置

城市、闹钟和主题会自动保存在用户数据目录的 `settings.json` 中。Windows 上位于 `%LOCALAPPDATA%\MeridianClock\data\`，macOS 上位于 `~/Library/Application Support/MeridianClock/`，Linux 上位于 `$XDG_DATA_HOME/meridianclock/`（默认是 `~/.local/share/meridianclock/`）。秒表圈次和倒计时进度只保留在当前会话中。

## 发布

向 GitHub 推送以 `v` 开头的版本标签后，GitHub Actions 会运行测试、构建 Windows x64 程序、生成包含可执行文件和本 README 的 ZIP，并自动发布 Release 与 SHA-256 校验文件。也可以在 Actions 页面手动运行 “Build and release”，输入已有版本标签来构建或重试发布。

```sh
git tag v0.3.0
git push origin v0.3.0
```
