# Bundled FFmpeg

HOGNET Linux voice recording expects an LGPL-compatible FFmpeg executable to be
packaged beside the app.

Distribution requirements:

- Build without `--enable-gpl`.
- Build without `--enable-nonfree`.
- Include FFmpeg license and notice files in the package.
- Retain the exact FFmpeg build configuration.
- Provide or link to corresponding FFmpeg source for the distributed binary.

The app hides the microphone button when the bundled executable is missing or
cannot run.
