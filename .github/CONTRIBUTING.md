# Contributing · 参与开发

English and Chinese reports and pull requests are welcome. For sensitive reports follow [Security](SECURITY.md).

1. Describe the Windows build, installation type, expected behavior and steps to reproduce. Review [Privacy](../docs/PRIVACY.md) before attaching diagnostics.
2. Follow the [build guide](../docs/RELEASE.md) in a source checkout. Keep the change focused and add regression coverage. Use a disposable account for tests that change appearance or scheduled tasks.
3. Run `cargo fmt --check`, `cargo clippy --release --locked --all-targets -- -D warnings` and `./scripts/build.ps1`. Include tests performed and any gaps. Update both languages for user-facing changes and regenerate notices when dependencies change.

## 中文

欢迎用中文或英文反馈和提交改动。安全问题请按[安全反馈](SECURITY.md)私下报告。普通问题请提供 Windows 版本、安装方式、预期行为和复现步骤，上传诊断前先阅读[隐私说明](../docs/PRIVACY.md)。

在源码目录按[构建指南](../docs/RELEASE.md)操作，补充回归测试，运行上面的检查并说明未覆盖的情况。涉及系统外观和计划任务的测试请使用单独的测试账户。界面与文档同步更新中英文，依赖变化时重新生成许可声明。
