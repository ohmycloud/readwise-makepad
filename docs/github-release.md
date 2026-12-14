# GitHub Release 发布

工作流 `.github/workflows/release.yml` 在推送 `v<版本>` 标签时，在各平台原生 runner 构建全部安装包，校验全部产物齐全后生成 `SHA256SUMS.txt` 与自更新清单 `latest.json`，并自动发布 GitHub Release（含 `-` 后缀如 `v0.2.0-beta.1` 自动标记为 Pre-release）。手动运行（`workflow_dispatch`）默认只生成 Actions artifacts 及 `release-metadata` 供先期验证，也可选勾选 `publish` 直接发布（可选 `draft`）。标签版本必须与 `app/Cargo.toml` 一致。

自更新清单固定地址（非草稿、非 Pre-release 发布后生效）：

```text
https://github.com/<owner>/<repo>/releases/latest/download/latest.json
```

| 平台 | 清单键 | 产物 | 架构 |
| --- | --- | --- | --- |
| Windows | `windows-x64` | `ReadWise-windows-x64-<版本>.zip`（内含 EXE） | x64 |
| Linux | `linux-x86_64` | `ReadWise-linux-x86_64-<版本>.tar.gz`（内含用户级安装器） | x86_64 |
| macOS | `macos-arm64` / `macos-x86_64` | `ReadWise-macOS-<arch>-<版本>.zip`（内含 APP） | arm64 / x86_64 |
| Android | `android-aarch64` | `ReadWise-android-aarch64-<版本>.apk` | arm64 |
| iOS | `ios-arm64` | `ReadWise-iOS-arm64-<版本>-unsigned.ipa`（或 `-signed.ipa`） | arm64 |

首次使用：提交发布相关改动，推送到 GitHub，先在 Actions → Release → Run workflow（不勾选 `publish`）验证全部 6 平台产物与 `release-metadata` 中的 `latest.json`；验证通过后创建并推送与 Cargo 版本一致的标签，例如 `git tag v0.1.0`、`git push origin v0.1.0`，工作流会自动发布正式 Release 并更新 `/releases/latest/download/latest.json`。重复触发同一标签工作流时会自动覆盖更新附件。

构建工具从 Cargo.lock 提取 Makepad 提交，避免安装漂移的 dev 分支。`python3 scripts/install_release_tools.py` 会在 target/release-tools 内安装匹配的工具，并增加 `apple ios build-device` 命令：上游 `build` 只构建模拟器，此命令仅切换到真机 target，保留原有资源、图标和 plist 打包。Python 需要 3.11+。

本地 iOS 打包：安装 Xcode，执行上述工具安装，将 `target/release-tools/installed/bin` 加入 PATH，再执行 `cargo makepad apple ios install-toolchain`、`cargo fetch --locked --target aarch64-apple-ios`、`bash scripts/package_ios.sh`。默认输出 `target/dist/ReadWise-iOS-arm64-<版本>-unsigned.ipa`，需要自行签名后安装。

如需本地签名 IPA，同时设置 `READWISE_IOS_CODESIGN_IDENTITY`（钥匙串已有身份）、`READWISE_IOS_PROFILE`（mobileprovision 绝对路径），可选 `READWISE_IOS_BUNDLE_ID`（默认 org.ohmycloud.readwise）。脚本校验 profile 有效期和 App ID，使用 profile 的 entitlements 签名。设备必须满足 profile 的分发与设备限制；此流程不创建 App Store archive 或上传 TestFlight。CI 默认不接触 Apple 证书。

默认 Windows 未签名，macOS 临时签名且未经公证，Android 使用 Makepad 开发证书；这些是测试分发包。正式分发签名参数见 README 中既有平台打包说明。Android 开发证书不能作为长期升级身份，生产发布前应固定私有 keystore。Linux 包未捆绑系统动态库，基线为 Ubuntu 22.04。

本机只能直接验收 macOS、Android 和 iOS 构建；Windows、Linux 与 Intel Mac 需对应 runner 实际构建并验收。Actions 成功不代表已完成各系统的安装和交互验收。

Mac 架构使用 GitHub 官方列出的 `macos-15`（arm64）和 `macos-15-intel`（Intel），见 [GitHub runner 参考](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)。
