<p align="center"><img src="assets/SunShift.svg" width="88" height="88" alt=""></p>
<h1 align="center">SunShift</h1>
<p align="center"><strong>日出切换浅色，日落切换深色。</strong></p>

[English](README.md) · Windows 11 x64 · Rust · MIT · 1.0.0

[下载安装程序](https://github.com/bo-qian/SunShift/releases/download/v1.0.0/SunShift-v1.0.0-x64-setup.exe) · [便携压缩包](https://github.com/bo-qian/SunShift/releases/download/v1.0.0/SunShift-v1.0.0-x64-portable.zip) · [全部下载及校验值](https://github.com/bo-qian/SunShift/releases/tag/v1.0.0)

SunShift 根据日出日落或自定义时间切换 Windows 系统和应用的深浅外观。应用设置后可以关掉窗口，Windows 任务计划程序会在需要时短暂运行 SunShift。

| 深色 | 浅色 |
| --- | --- |
| ![深色模式](assets/screenshots/dark.png) | ![浅色模式](assets/screenshots/light.png) |

## 选择版本

本软件面向 Windows 11 x64。界面采用 Win32 和 Direct2D 自绘，无需单独安装 WinUI 运行库。云母和磨砂材质的显示效果取决于系统设置。

- **安装版**仅为当前用户安装。安装后从开始菜单启动，升级时先关闭窗口，安装到原目录。
- **便携压缩包**包含程序、文档和许可证，解压到固定可写目录即可。
- **单文件版**可独立运行。先将文件移到固定位置再应用计划。下方示例使用文件名 `SunShift.exe`。

可用 PowerShell 的 `Get-FileHash .\SunShift.exe -Algorithm SHA256` 与 `SHA256SUMS.txt` 中对应文件的值核对。本地生成的程序未签名，也可以审阅源码后自行构建。

## 开始使用

1. 首次打开默认预览上海。选择“自动”，手动选择城市或打开 Windows 定位。可用中文、拼音或英文搜索。
2. 日出日落按城市当地日期和时区计算。“自定义时间”按电脑本地时间执行，使用 24 小时制，浅色与深色时间必须不同。
3. 在“高级设置”中选择 Windows 系统、应用程序或两者。日出日落偏移量为负时提前，为正时推迟，范围为 ±120 分钟。
4. 点击“应用设置”。只有支持跟随 Windows 的应用才会响应，某些应用需要重新打开。

顶部插画反映所选城市的昼夜，窗口跟随 Windows 的应用模式。界面语言即时保存。自动定位为可选项，日出日落在本机估算。缺少完整日出日落事件的日期使用回退时间。计划在设定时间、登录、解锁、唤醒、时区变化及每日校准时运行。电脑睡眠期间错过的切换可在唤醒后同步。

![高级设置](assets/screenshots/advanced.png)

## 恢复、升级与卸载

安装版与便携版共享当前用户的设置。一次只用一个副本管理外观。更换副本或删除便携程序前，请在原副本点击“恢复原有外观”，撤销计划并还原由它管理的主题项。旧 WinUI 预览版也应先恢复。直接删除 EXE 会使程序无法清理原计划。

便携版升级时先关闭窗口，再用新版替换原路径的 EXE。若已移动程序，请重新打开并检查计划。安装版从 Windows 设置卸载，仅清理由该副本管理的计划和配置。清理失败时请先确认原因。若 EXE 丢失，请在原路径重新安装再卸载。

## 命令行与排障

在 PowerShell 中逐条执行。只读选项包括 `--help`、`--version`、`--status`、`--diagnostics` 和 `--licenses`。对图形程序使用管道可等待输出。

```powershell
.\SunShift.exe --diagnostics | Out-String
.\SunShift.exe --auto London --country GB
.\SunShift.exe --time 07:00 18:00
.\SunShift.exe --light
.\SunShift.exe --dark
.\SunShift.exe --sync
.\SunShift.exe --repair
.\SunShift.exe --restore
```

设置类命令即时生效。城市参数使用完整名称或拼音，重名可附加两位国家代码。若仍有歧义，请在界面选择。`--auto` 使用当前城市。`--sync` 执行已启用的自动计划。`--repair` 检查已保存的计划，不改变当前外观。`--status` 中主题值 0、1 依次表示深色和浅色，模式 0、1、2 依次表示固定浅色、固定深色和自动。

## 常见问题

- **定位城市不准。** 检查 Windows 定位权限。系统无法提供位置时可手动选城市。离线城市库可能只能匹配到附近城市。
- **计划任务缺失。** 用管理当前计划的程序运行 `--diagnostics`。如果之前已经应用自动模式，可在同一路径下运行 `--repair` 修复。仅预览不会创建任务。
- **只有部分窗口切换。** 检查高级设置中的两个切换范围，确认相关应用已选择跟随系统，再重新打开这些应用。

## 反馈与开发

反馈问题前请阅读[隐私说明](docs/PRIVACY.md)。手动检查更新时会通过 GitHub API 查询最新正式版本，发现新版后会询问是否用浏览器打开发布页，不自动下载或安装。未关联仓库的本地构建不发出更新请求。安装 Rust stable MSVC、Visual Studio C++ 生成工具和 Windows SDK 后，在源码根目录运行 `.\scripts\build.ps1` 即可测试和构建。详情见[维护指南](docs/RELEASE.md)。

[参与开发](.github/CONTRIBUTING.md) · [安全反馈](.github/SECURITY.md) · [更新日志](CHANGELOG.md) · [软件许可](LICENSE) · [城市数据](docs/GeoNames.txt) · [第三方声明](docs/THIRD_PARTY_NOTICES.md)
