# Privacy · 隐私说明

SunShift computes solar events and city matches on the device. It has no telemetry or automatic update downloads. Windows location services and browser links are separate system features.

## Location and storage

- Automatic location is optional. Windows may use online services to estimate your position. SunShift uses the returned fix in memory to look up a nearby city offline. New automatic matches store public city coordinates. Older preview profiles and their backup files may contain rounded device coordinates.
- The per-user folder `%LOCALAPPDATA%\SunShift-Rust` can contain preferences, a profile and backup, language choice, ownership path, saved theme values, a lock file, quarantined profiles and local error messages. Windows Task Scheduler stores the account, command path and triggers. Treat these files and task definitions as private.
- Restore from the owning copy before deleting it. Language preferences, old backups or logs may remain. After restoring and closing all copies, you can inspect and remove leftover files in that folder.
- The support report omits usernames, file paths, city names and coordinates. It can include times and task status. Review it before sharing. Raw status and configuration can identify your location. Choosing to copy diagnostics uses the Windows clipboard and its configured history and sync settings.
- In builds linked to a repository, a manual update check requests the latest stable release from api.github.com/repos/{owner}/SunShift/releases/latest. GitHub receives connection details such as your IP address. SunShift asks before opening a newer release in a browser. It never downloads or installs updates on its own.
- Repository, feedback and release links open in the default browser on request. GitHub and the browser may process connection information.

## 中文

SunShift 在电脑上计算日出日落并匹配城市，无遥测，不会自动下载更新。自动定位为可选项，Windows 可能联网估算位置。程序在内存中用设备位置匹配附近城市，新的自动定位结果只保存城市公开坐标。旧预览版的设置和备份中可能仍有已取整的设备坐标。

当前用户的 `%LOCALAPPDATA%\SunShift-Rust` 目录中可能有配置、备份、语言偏好、程序路径、原有主题值、锁文件、损坏配置副本和错误日志。Windows 计划任务中包含运行账户、文件路径和触发时间。删除程序前先恢复原有外观，关闭所有副本后可检查并清理残留文件。

诊断报告不含用户名、路径、城市名和坐标，但含时间和任务状态。分享前请自行复核，避免公开原始配置和状态输出。复制诊断信息时会用到 Windows 剪贴板，遵循本机剪贴板历史和同步设置。已关联仓库的构建仅在用户手动检查更新时向 GitHub API 请求最新正式版本，GitHub 可接收 IP 地址等连接信息。发现新版后会询问是否打开浏览器，不会自行下载安装。手动打开源码、反馈或发布页时，浏览器和 GitHub 可能处理连接信息。



## Issue reports · 问题反馈

Public issues and attachments are visible to others. Share a sample city and a cropped screenshot when possible. For sensitive issues, see [Security](../.github/SECURITY.md).

公开问题及附件对其他人可见。建议使用示例城市并裁剪截图。涉及安全问题请参阅[安全反馈](../.github/SECURITY.md)。
