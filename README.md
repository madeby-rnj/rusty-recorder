# Rusty Recorder

[![Get Rusty Recorder from Microsoft Store](https://get.microsoft.com/images/en-us%20dark.svg)](https://apps.microsoft.com/detail/9N85VJVZVHQB?hl=en-us&gl=IN&ocid=pdpshare)

[Visit the official website](https://rusty-recorder.vercel.app/) · [Latest GitHub release](https://github.com/madeby-rnj/rusty-recorder/releases/tag/v0.7.15)

![Rusty Recorder: Record, Edit, Export](docs/workflow.svg)

**A lightweight, local Windows screen recorder and video editor built in Rust.** Record a window or one display, edit the take, and export it when you're ready. No account, cloud upload, or analytics.

## What's new in v0.7.15

- **Webcam recording:** choose a camera before recording, position its floating preview, and edit its size, shape and position afterward. Camera selection stays fixed during a take.
- **Separate audio tracks:** record microphone and system audio independently; optional audio ducking lowers captured system sound while you speak and restores it when you pause.
- **Cursor and zoom effects:** customize the pointer and click effects, focus Auto Zoom on recorded clicks, or choose a manual focus.
- **Multitrack editing:** trim and split clips, add video, image and text layers, animate position, scale and opacity with keyframes, and apply transitions.
- **Captions and backgrounds:** create timed captions or import local SRT subtitles; customize backgrounds with wallpapers, padding, blur and shadow.
- **Personalize the editor:** customize workspaces, keyboard shortcuts, themes, fonts and appearance. Export MP4 with audio or a silent GIF locally.

See the [v0.7.15 release notes](https://github.com/madeby-rnj/rusty-recorder/releases/tag/v0.7.15) for details.

## Install on Windows

- **[Microsoft Store](https://apps.microsoft.com/detail/9N85VJVZVHQB?hl=en-us&gl=IN&ocid=pdpshare) (recommended)** — Open the listing and select **Install**. Store updates are certified and distributed separately, so the version available there may differ from the GitHub release.
- **[GitHub Setup.exe v0.7.15](https://github.com/madeby-rnj/rusty-recorder/releases/download/v0.7.15/Setup.exe)** — Download the per-user Windows installer (approximately 7.7 MB). This installer and app are unsigned, so Windows or your browser may show a warning.

If you are upgrading an existing GitHub installation, export any open take to a folder you can find and follow the [release instructions](https://github.com/madeby-rnj/rusty-recorder/releases/tag/v0.7.15). Do not assume that drafts or preferences will transfer between the GitHub and Store versions.

## Get started

1. Open **Rusty Recorder** from the Start menu.
2. In the floating bar, select a window or individual display. Enable system audio, microphone or a webcam if you want them.
3. Press **Record**. The countdown precedes capture when enabled. Press **Stop** to open the editor.
4. Edit your take with timeline tools and effects, then choose **Save to device** to export MP4 or silent GIF. Stop does **not** create a final export.

## Audio and privacy

- The floating recording controls, hover labels and live audio picker are designed to stay out of Window and Full Screen recordings. If Windows cannot exclude the floating bar, a new take does not start.
- System Audio and Microphone start Off. Toggle them independently while recording. System Audio can capture other apps playing through the selected Windows output.
- Display mode captures the selected monitor, including visible apps. Use Window mode to limit capture to a window, and keep private content off-screen.
- Recordings and edits stay on your PC. Before switching installations or uninstalling, export any open take to a known folder. Store app-managed recovery data and preferences may be removed on uninstall; migration between installation types is not guaranteed.

## Compatibility and build

- Windows 11 x64 is the supported test target. Windows 10, low-spec hardware and other architectures are not verified.
- To build from source on Windows, run `prepare.ps1` to install the pinned Rust toolchain into the checkout, then run `build.ps1`. The toolchain download is only for building from source.
- Run `build-setup.ps1` to build the installer after building the app. The installer includes a matching source archive.
- Source is distributed under [GNU AGPL v3](LICENSE.md). See [third-party notices](NOTICES.md).
