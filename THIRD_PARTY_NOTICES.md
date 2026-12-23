# Third-party notices

`src/input.rs` is adapted from the GPUI 0.2.2 `examples/input.rs` text input implementation by the Zed contributors, licensed under Apache License 2.0.

Source: https://github.com/zed-industries/zed/tree/main/crates/gpui/examples

Changes include Windows clipboard shortcuts, dark styling, password masking, reusable field constructors, and application integration. The license is included in `licenses/GPUI-APACHE-2.0.txt`.

Nunito is the app’s active typeface (Copyright 2014 The Nunito Project Authors; https://github.com/googlefonts/nunito). Instrument Sans, Mulish, and Spline Sans Mono remain with the earlier design assets. All are distributed under the SIL Open Font License 1.1. Their full license and copyright notices accompany the fonts in `assets/fonts/`.

Album artwork and screen exports originate from the specified Stitch project and retain their original ownership.
# Android fonts

Android uses Nunito headings and Lato body/label fonts, matching the user-provided reference app. Lato is distributed under the SIL Open Font License; see `licenses/LATO-OFL.txt`. Nunito's license is retained in `crates/muscx-desktop/assets/fonts/nunito-OFL.txt`.

# Android audio engine (`libmpv`)

Android playback dynamically links against the prebuilt LGPL audio-only `libmpv.so` (`v1.1.9-rnmedia.8`, `default` flavor) from `afkcodes/libmpv-android-audio-build` (fork of `media-kit/libmpv-android-audio-build`). It bundles:

- **mpv 0.41.0** — LGPL-2.1-or-later
- **FFmpeg n8.1.2** (LGPL audio configuration, no `--enable-gpl` / `--enable-nonfree`) — LGPL-2.1-or-later
- **libplacebo 6.338.2** — LGPL-2.1-or-later
- **mbedTLS 3.6.7** — Apache-2.0 or GPL-2.0-or-later
- **GNU libiconv 1.19** (statically linked inside `libmpv.so`) — LGPL-2.1-or-later

`libmpv.so` is loaded dynamically at runtime via `android-native/app/src/main/cpp/muscx_mpv_jni.c` and the vendored header `android-native/app/src/main/cpp/include/mpv/client.h` (ISC/LGPL). `android-native/build-mpv.ps1` verifies each jar's SHA-256 digest before extracting `libmpv.so` and compiling `libmuscx_mpv.so`.

# Project license

This repository is licensed under the GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`); see `LICENSE`. Earlier third-party files retain their original licenses as noted above.

