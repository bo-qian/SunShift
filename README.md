<p align="center"><img src="assets/SunShift.svg" width="88" height="88" alt=""></p>
<h1 align="center">SunShift</h1>
<p align="center"><strong>Light at sunrise. Dark at sunset.</strong></p>

[简体中文](README.zh-CN.md) · Windows 11 x64 · Rust · MIT · 1.0.0

[Download installer](https://github.com/bo-qian/SunShift/releases/download/v1.0.0/SunShift-v1.0.0-x64-setup.exe) · [Portable ZIP](https://github.com/bo-qian/SunShift/releases/download/v1.0.0/SunShift-v1.0.0-x64-portable.zip) · [All downloads and checksums](https://github.com/bo-qian/SunShift/releases/tag/v1.0.0)

SunShift changes Windows and supported apps between light and dark themes at sunrise and sunset or at two times you choose. Close the window after setup. Windows Task Scheduler runs SunShift briefly when needed.

| Dark | Light |
| --- | --- |
| ![SunShift in dark mode](assets/screenshots/dark.png) | ![SunShift in light mode](assets/screenshots/light.png) |

## Choose a build

SunShift targets Windows 11 x64 and uses a custom Win32 and Direct2D interface. Mica and Acrylic depend on your Windows settings. A separate WinUI runtime is unnecessary.

- **Setup** installs for the current user. Open SunShift from Start. Close the window before upgrading in place.
- **Portable ZIP** includes the executable, documentation and licenses. Extract the ZIP to a permanent writable folder.
- **Single EXE** works on its own. Choose a permanent filename and location before applying a schedule. For the commands below, name it `SunShift.exe`.

Check the file against the matching entry in `SHA256SUMS.txt` with `Get-FileHash .\SunShift.exe -Algorithm SHA256`. Local builds are unsigned. Review the source and build locally if needed.

## Set up a schedule

1. Start SunShift. The first launch previews Shanghai. Select **Auto** and choose a city or enable Windows location. Search in Chinese, English or pinyin.
2. For a solar schedule, SunShift uses the city's local date and time zone. To use your PC's local time, choose **Custom times**. Enter two different times in 24-hour format.
3. In **Advanced settings**, choose Windows, apps, or both. Negative offsets shift a solar event earlier. Positive offsets shift it later. Each offset is limited to 120 minutes.
4. Click **Apply**. Only apps that respect Windows appearance preferences can follow the change. Some need to be reopened.

The sky illustration follows the selected city. The window follows the Windows app theme. The language setting takes effect immediately. Location is optional. SunShift estimates solar events offline. On days without both events it uses the configured fallback times. It checks schedules on timed runs, sign-in, unlock, wake, time-zone changes and daily maintenance. A sleeping PC can apply changes after waking.

![Advanced settings](assets/screenshots/advanced.png)

## Restore, upgrade or remove

Use one copy to manage your appearance. The installer and portable builds share a per-user profile. To switch copies or delete a portable build, click **Restore original** in the active copy first. This removes scheduling and restores the managed theme values. Do this in the old WinUI preview too before switching to Rust. A directly deleted EXE cannot clean up a scheduled task.

For a portable upgrade, close the window and replace the executable at the same path. If you moved it, reopen it and check the schedule. For an installed build, uninstall through Windows Settings. Cleanup is scoped to the owning copy. If cleanup fails, resolve the problem first. If the program is missing, reinstall at its previous location before uninstalling.

## Command line

Run these examples individually in PowerShell. Read-only commands include `--help`, `--version`, `--status`, `--diagnostics` and `--licenses`. Pipe output to `Out-String` to wait for the graphical executable.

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

Settings commands apply immediately. Use a complete city name or pinyin. Specify a two-letter country code when needed. Use the city picker if a name remains ambiguous. `--auto` uses the current city. `--sync` runs the active automatic schedule. `--repair` checks the saved schedule without changing your appearance. In status output, theme values 0 and 1 mean dark and light respectively. Modes 0, 1 and 2 mean fixed light, fixed dark and automatic.

## Troubleshooting

- **The city is wrong.** Check Windows location permissions. If Windows cannot provide a fix, select your city manually. The city database is offline and may show a nearby city.
- **The task is missing.** Check the active copy with `--diagnostics`. If you already applied an automatic schedule, run `--repair` from that same location. A preview alone creates no schedule.
- **Only some windows switch.** Check both appearance targets in Advanced settings. Set individual apps to follow the system and reopen them.

## Support and development

Review the [privacy notes](docs/PRIVACY.md) before sharing diagnostics. When you request an update check, SunShift looks up the latest stable release through the GitHub API. It asks before opening a newer release in your browser. No automatic downloads or installation. An unlinked local build keeps repository actions unavailable. For build, packaging, CI and validation instructions see [Maintainer guide](docs/RELEASE.md).

[Contributing](.github/CONTRIBUTING.md) · [Security](.github/SECURITY.md) · [Changelog](CHANGELOG.md) · [License](LICENSE) · [GeoNames](docs/GeoNames.txt) · [Third-party notices](docs/THIRD_PARTY_NOTICES.md)
