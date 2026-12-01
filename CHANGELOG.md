# Changelog

## 0.5.2

### Added / 新增

- Add the OnePlus Ace 5 Pro (`hummer`) build for `PKR110_16.0.5.701(CN01)` (ColorOS 16 / Android 16), based on that package's stock recovery image.
- Add 一加 Ace 5 Pro（`hummer`）的 `PKR110_16.0.5.701(CN01)`（ColorOS 16 / Android 16）构建，使用该版本卡刷包中的原厂 recovery 镜像。
- Publish the recovery as a raw `.img` and checksum; install it directly, including through the in-recovery updater.
- 构建与发布原始 `.img` 和校验文件，安装器与 recovery 内更新均直接处理 `.img`，不再套 zip。

### Changed / 修改

- Rename the fork to `Skyward-for-PKR110` and point in-recovery update checks and release links there.
- 将 fork 仓库改名为 `Skyward-for-PKR110`，并将 recovery 内更新检查和下载链接指向新仓库。

### Validation / 验证状态

- The image has not been tested on a physical phone.
- 尚未在真机上验证镜像。
