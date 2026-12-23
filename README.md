# Rusty Recorder

[![Get Rusty Recorder from Microsoft Store](https://get.microsoft.com/images/en-us%20dark.svg)](https://apps.microsoft.com/detail/9N85VJVZVHQB?hl=en-us&gl=IN&ocid=pdpshare)

[Visit the website and download Rusty Recorder](https://rusty-recorder.vercel.app/)

![Rusty Recorder: Record, Edit, Export](docs/workflow.svg)

**A local Windows screen recorder and editor.** Capture a window or one display, edit the take, and save it when you are ready. No account, cloud upload, or analytics.

## Get started

Choose how to install Rusty Recorder on Windows.

- **[Microsoft Store](https://apps.microsoft.com/detail/9N85VJVZVHQB?hl=en-us&gl=IN&ocid=pdpshare) (recommended)** — Open the listing and select **Install**.
- **[GitHub Releases](../../releases)** — Download and run `Setup.exe` for your Windows account. This installer is unsigned, so Windows or your browser may show a warning.

1. Open **Rusty Recorder** from the Start menu.
2. In the floating bar, choose a window or an individual display. Enable the monitor or microphone icon only if you want that audio.
3. Press **Record**. Capture starts after **3–2–1**. The floating **Stop** button ends the take and opens the editor.
4. Trim, reframe, or add zooms; choose **Save to device** to export MP4 or silent GIF. Stop does not automatically export a video. Export before discarding a take or closing the editor.

## Audio and privacy

- The floating controls, hover labels, and live audio picker stay out of Window and Full Screen recordings. If Windows cannot exclude the floating bar, a new take does not start.

- System Audio and Microphone start Off. Toggle them independently while recording. System Audio can capture other apps playing through the selected Windows output.
- Display mode captures your selected monitor, including visible apps. Use Window mode to limit capture to a window, and keep private content off-screen.
- Uninstall through **Settings → Apps → Installed apps**. Recordings, exports, and preferences are kept.

## Compatibility and build

- The first release targets Windows 11 x64. Windows 10, low-spec hardware, and other architectures are not verified. The installer and app distributed through GitHub Releases are unsigned.
- To build from source on Windows, run `prepare.ps1` to install the pinned Rust toolchain into the checkout, then run `build.ps1`. The toolchain download is only for building from source.
- Run `build-setup.ps1` to build the installer after building the app. The installer includes a matching source archive.
- Source is distributed under [GNU AGPL v3](LICENSE.md). See [third-party notices](NOTICES.md).