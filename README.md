# 子午线 · Meridian

基于 Rust 和 Ratatui 的中文终端时钟，提供世界时钟、单次与每日闹钟、分圈秒表和倒计时。支持键盘、鼠标和 Catppuccin 主题。

## 运行

在支持 Unicode 的终端中运行。Windows x64 可下载 ZIP，解压后运行 `meridian-terminal-clock.exe`。 [GitHub Releases](https://github.com/qq320339793/meridian-terminal-clock/releases)

从源码运行需要 Rust 和 Cargo。

```sh
cargo run
```

## 操作

点击顶部标签或按 `1`–`4`、`Tab` 切页。按 `T` 切换主题，按 `?` 查看快捷键，按 `Q` 退出。

城市、闹钟和主题会自动保存。闹钟在应用运行时弹窗提醒。

## 发布

在 GitHub Actions 手动运行 **Build and release**，可用 `source_ref` 指定分支或标签。工作流运行测试，按 `Cargo.toml` 的版本发布 Windows x64 ZIP 和 SHA-256 校验文件。缺少 `v<版本号>` 标签时会自动创建，已有标签须指向本次构建的提交。推送匹配的标签也会触发发布。
