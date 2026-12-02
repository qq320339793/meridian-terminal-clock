# 子午线 · Meridian

基于 Rust 和 Ratatui 的中文终端时钟，提供世界时钟、单次与每日闹钟、分圈秒表和倒计时。支持键盘、鼠标和 Catppuccin 主题。

## 运行

在支持 Unicode 的终端中运行。Windows x64 可下载 ZIP，解压后运行 `meridian-terminal-clock.exe`。 [GitHub Releases](https://github.com/qq320339793/meridian-terminal-clock/releases)

从源码运行需要 Rust 1.89 或更新版本及 Cargo。

```sh
cargo run
```

## 操作

点击顶部标签或按 `1`–`4`、`Tab` 切页。按 `T` 切换主题，按 `?` 查看快捷键，按 `Q` 退出。

城市、闹钟和主题会自动保存。多个窗口编辑同一份配置时，如果其他窗口已更新配置，当前窗口会提示冲突，修改仅保留在该窗口。记录修改后可重启读取最新配置。闹钟在应用运行时弹窗提醒。

## 发布

在 GitHub Actions 手动运行 **Build and release**。留空 `source_ref` 时构建所选分支或标签，也可填写 `main` 或 `v0.3.2` 指定源码。填写 `0.3.2` 时，工作流先查找同名分支或标签，再查找 `v0.3.2`。如果都找不到，就构建所选分支并校验 `Cargo.toml` 中的版本。

工作流运行测试，按 `Cargo.toml` 的版本发布 Windows x64 ZIP 和 SHA-256 校验文件。缺少 `v<版本号>` 标签时会自动创建，已有标签须指向本次构建的提交。推送匹配的标签也会触发发布。
