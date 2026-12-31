# Release Notes

--------------------------------------------------------------
## Unreleased
- Core: Qt 6.12 support.
- Core: The menubar can be hidden and it is hidden in the fullscreen mode by default. Not available on macOS. \[[#20](https://github.com/vookimedlo/vooki-image-viewer/issues/20)\]
- Core: Panels can be shown and hidden from the context menu of the image.
- Core: Images can be moved to the trash. \[[#18](https://github.com/vookimedlo/vooki-image-viewer/issues/18)\]
- Build: Wix7 used for Windows installer.
- Build: Minimal macOS version set to 26.0 (the last two major versions are supported).
- Components: Updated to the latest versions.
- Image: The FF & TIM format support added.
- Image: The frame around the image removed. \[[#20](https://github.com/vookimedlo/vooki-image-viewer/issues/20)\]
--------------------------------------------------------------
## v2025.11.30
- Core: Minor bug fixes.
- Build: Wix6 used for Windows installer.
- Build: Windows ARM64 support \[GitHub Actions\].
- Components: Updated to the latest versions.
- Components: The KDMacTouchBar was removed because it is not maintained anymore.
--------------------------------------------------------------
## v2025.02.15
- Core: Minor bug fixes.
- Build: Wix5 used for Windows installer.
- Build: Windows ARM64 support.
- Build: Linux ARM64 support \[GitHub Actions\].
- Components: Updated to the latest versions.
- Image: The SCT, PFM & PXR format support added.
- Translations: Translation loading fixed.
- Fix: Minimal macOS version set to the last but one major version. \[[#44](https://github.com/vookimedlo/vooki-image-viewer/issues/44)\]
--------------------------------------------------------------
## v2024.05.12
- Components: Updated to the latest versions.
- Image: Minor bug fixes.
--------------------------------------------------------------
## v2023.12.24
- Components: Updated to the latest versions.
- Core: Minor bug fixes.
- Image: The JPEG XL & QOI format support added.
- Image: Minor bug fixes.
- Tests: The application's core functionality covered by unit tests.
--------------------------------------------------------------
## v2023.07.07
- Components: Updated to the latest versions.
- Translations: Czech updated. (Looking for translators to other languages).
- Core: Minor bug fixes.
- Image: Metadata information.
- Image: Image transformations redesigned.
- Build: Prebuilt components were removed and now they are built as a part of the build process.
--------------------------------------------------------------
## v2023.01.08
- Components: Updated to the latest versions.
- Translations: Czech (Looking for translators to other languages).
- Core: Minor bug fixes.
--------------------------------------------------------------
## v2022.10.13
- Components: Fully ported to the Qt6.
- Components: Updated to the latest versions.
- Image: Images supporting multiple frames are animated now.
- Image: ANI format supported.
- Image: Old HEIC/HEIF implementation replaced by the new one.
- MacOS: Touch bar support.
- MacOS: Fully compatible with arm architecture.
- Build: GitHub's Actions CI introduced.
- Build: Packaging completely refactored.
- Build: Build definitions revised.
--------------------------------------------------------------
## v2020.11.25
- Components: updated to the latest versions.
--------------------------------------------------------------
## v2019.11.10
- Debian: DEB packages introduced.
- Fedora: RPM packages introduced.
- Components: updated to the latest versions.
--------------------------------------------------------------
## v2019.04.07
- Image: HEIC could be viewed on Windows platform.
- Image: Zoom could be controlled by the Mouse wheel + CTRL.
- UI: Navigation buttons for Home, Docs. and Picture buttons added.
- MacOS: Dark mode fully supported.
- Components: updated to the latest versions.
--------------------------------------------------------------
## v2018.01.19
- Image: Movement improved.
- Components: updated to the latest versions.
--------------------------------------------------------------
## v2017.12.09
- Image: Smooth transformation applied.
- Components: updated to the latest versions.
--------------------------------------------------------------
## v2017.11.24
- Windows: Problems with files over a shared network (\\server\...) fixed.
- MacOS:  Could be used as a default program for specific image formats.
--------------------------------------------------------------
## v2017.10.27
- First stable release.
- Transformations:
    - Flip (horizontal, vertical).
    - Rotation (clockwise and counterclockwise in 90° steps).
    - Zoom (in, out, original size, fit to window).
    - Fullscreen or Window mode.
    - Custom background color.
    - Custom image border color.
    - Remembers recent files.
    - Supports Apple high definition trackpad gestures.
- Image: Multiple formats supported including the RAW ones.
--------------------------------------------------------------
