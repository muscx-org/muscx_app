# Bundled desktop audio runtime

The Windows desktop candidate bundles the official **mpv 0.42.0 x64 GPL**
libmpv build. `packaging/desktop-runtime.json` pins the archive URL, its published
SHA-256 and every installed upstream payload file. The DLL SHA-256 is
`59d68b9670699b30d2c3d47bd29b1856dbde92ade136fa57711413a5c3e07b10`.
This is the exact DLL tested by the owner at `C:\libmpv\libmpv-2.dll`.

## Included files

- `libmpv-2.dll` beside `muscx_app.exe`, found automatically by Muscx.
- The two upstream `libbluray-*.jar` helper files, preserving their upstream
  layout. These are optional Blu-ray helpers; ordinary music playback does not
  require a Java installation.
- The archive's original `LICENSE.GPL`, FFmpeg's GPLv3 text, this notice and the pinned runtime
  policy under `licenses/libmpv/`.

The development headers and import library are omitted; Muscx loads the DLL's
C API dynamically and does not need them at runtime. The pinned upstream build
links FFmpeg and its media libraries statically into the DLL; Windows system
components remain operating-system dependencies.

## License and source provenance

The [upstream release](https://github.com/mpv-player/mpv/releases/tag/v0.42.0)
designates this **GPLv3**, with GPL-enabled FFmpeg. This is not the separate
LGPL release asset. The archive's `LICENSE.GPL` contains the upstream GPLv2
license text and is preserved unmodified; that file alone does not establish
the effective license of the combined DLL. Muscx's own source license is
recorded separately in the application's `LICENSE`.

Source/build references:

- [mpv source, v0.42.0](https://github.com/mpv-player/mpv/tree/v0.42.0)
- [Upstream Windows build recipe](https://github.com/mpv-player/mpv/blob/v0.42.0/ci/build-mingw64-full.sh)
- [FFmpeg commit baa68e6](https://github.com/FFmpeg/FFmpeg/commit/baa68e6), identified
  by this DLL's `ffmpeg-version` property (`git-2026-11-04-baa68e6`).
- [Dependency build project](https://github.com/BtbN/FFmpeg-Builds).

These references document provenance; they are not a complete corresponding
source bundle for the DLL's statically linked dependency graph. The release
owner must make the required corresponding source, dependency notices and
build materials available before public redistribution. The automatically
versioned GitHub release remains a draft for that review and signing/acceptance.
An explicitly requested `alpha` release is published as an unsigned prerelease
for testing; it does not certify completion of those acceptance checks.

## Updating

Choose an explicit upstream release, compare the published archive digest,
inspect its payload/build/license information, update the runtime policy and
this notice, then run `scripts/test-desktop-audio.ps1` against the selected DLL.
Packaging and verification fail if a supplied local directory contains a
different runtime or is missing any pinned payload file. CI downloads exactly
the pinned release; it does not select a floating latest build.
