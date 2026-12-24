# Build and release checklist

The target is Windows 11 x64. Build with PowerShell 7, Rust stable for x86_64-pc-windows-msvc, Visual Studio C++ Build Tools and the Windows SDK. Packaging needs Inno Setup 6 with x64compatible architecture support.

## Build locally

```powershell
cargo fetch --locked
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
.\scripts\build.ps1 -TargetDir "$env:TEMP\SunShiftBuild"
.\tests\Smoke.ps1 -Binary "$env:TEMP\SunShiftBuild\release\SunShift.exe"
.\scripts\build.ps1 -TargetDir "$env:TEMP\SunShiftBuild" -Package -OutputDir "$env:TEMP\SunShiftArtifacts"
```

Use an empty output folder for each package. Specify `-Compiler` with the path to ISCC.exe if necessary. The build runs the test suite and compiles the executable. Packaging verifies the notices, builds the portable ZIP, standalone executable and installer, writes SHA-256 digests and compares ZIP contents with the executable. Run `scripts/New-Notices.ps1` after reviewing changes to dependencies and their licenses. Check the resulting diff, including transitive licenses.

The owner/repository slug is supplied by `SUNSHIFT_REPOSITORY` at build time. Local builds leave links disabled unless explicitly configured. For a release, confirm the repository belongs to the intended owner and its name is SunShift.

## Test before distribution

1. On a disposable Windows 11 account, record original theme values. Run both forms as a standard user. Confirm first-launch preview, placement on a low-resolution screen, a secondary display, high contrast and keyboard operation. Test English and Chinese.
2. Exercise fixed and automatic modes, custom times, both independent targets, inaccurate or denied location, daylight saving changes, sleep, sign-in and time-zone changes. Compare the next trigger with the app and verify that the task fires with the window closed.
3. Test the owner switching process and a moved portable executable. Disable or remove the task, then check repair. Test recovery from a corrupt primary and an intact backup. Never use production profiles for fault injection.
4. Test a new installation, upgrade in place and uninstall. Check that a pre-existing folder with unrelated files is rejected. With a portable schedule active, uninstall the installed copy and verify the portable schedule survives. Verify that cleanup failure blocks uninstall. Confirm the original appearance and task state afterward.
5. Review screenshots, notices, clipboard diagnostics, file metadata and the archive for private information. Record unavailable checks separately. Check versions and signatures before distribution.

## Manual publishing

The CI workflow runs checks only. For validation only, dispatch the release workflow with build_only on main. To create a draft, use a tag matching Cargo.toml and leave build_only unchecked. Only the installer, portable ZIP and standalone EXE are attached to the release. The digest manifest stays in the build artifacts. It validates the artifacts before handing them to a limited write-permission job. The release remains a draft. Review the tag, checksums, notes and prerelease flag before publishing. Do not create tags or dispatch the workflow for a local candidate.


Before tagging, update both README version headers and CHANGELOG.md, review private vulnerability reporting settings, then inspect the public source tree. Dependabot checks monthly and groups routine version updates into at most one open pull request each for Cargo and GitHub Actions. Merged branches are automatically deleted. Review each change, regenerate notices as needed and rerun checks.

If distributing a separate source archive, name it SunShift-v{version}-source.zip and append its SHA-256 line to the manifest. Recheck the final folder with ./tests/Package.Tests.ps1 -OutputDir <folder> after adding it. GitHub-generated source archives are separate from manually attached files.
