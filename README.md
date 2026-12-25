# Untracker

Untracker is a stem extraction tool for tracker music modules (MOD, S3M, XM, IT and MPTM). It uses the pure Rust `mpt` crate and its instrument/sample mute control to isolate each instrument or sample into its own stem.

## Features

- **True Isolation**: Uses `mpt`'s instrument/sample mute control to mute all other instruments or samples during playback.
- **Format Support**: Supports MOD, S3M, XM, IT and MPTM modules.
- **Flexible Output**: Supports WAV, Ogg Vorbis, Opus, and FLAC (feature-gated).
- **Smart Detection**: Automatically detects whether to use instrument-based or sample-based isolation.
- **Parallel Processing**: Extract multiple stems simultaneously with the `--parallel` flag.
- **High-Quality Resampling**: Multiple resampling methods available (nearest, linear, cubic, sinc).
- **Customizable Audio Quality**: Adjustable sample rate, bit depth, and format-specific settings.

## Installation

### Prerequisites

- Rust 1.88 or newer
- No system libraries are needed for the default build, the `vorbis` feature, or the `flac` feature. Vorbis uses the pure-Rust `oxivorbis` encoder, and FLAC uses the pure-Rust `flacenc` encoder.
- The `opus` feature needs the libopus library and `pkg-config` (for example, install `libopus-dev pkg-config` on Debian or Ubuntu).

### Building

Standard build:
```bash
cargo build --release
```

Static build (static C runtime on the host target, or fully static with musl):
```bash
make static
make musl
```

The `musl` target requires the musl Rust target: `rustup target add x86_64-unknown-linux-musl`.

## Usage

```bash
untracker --input my_module.xm --output-dir ./stems --format wav
```

### Command Line Options

```text
  -i, --input <INPUT>
          Input module file path
  -o, --output-dir <OUTPUT_DIR>
          Output directory for stem files
      --sample-rate <SAMPLE_RATE>
          Sample rate [default: 44100]
      --channels <CHANNELS>
          Number of channels (1 or 2) [default: 2]
      --resample <RESAMPLE>
          Resampling method [default: sinc] [possible values: nearest, linear, cubic, sinc]
      --format <FORMAT>
          Output format: wav, vorbis, opus, flac [default: wav]
      --bit-depth <BIT_DEPTH>
          Bit depth for lossless formats (16 or 24) [default: 16]
      --opus-bitrate <OPUS_BITRATE>
          Bitrate for Opus format in kbps [default: 128]
      --vorbis-quality <VORBIS_QUALITY>
          Vorbis quality level (0-10) [default: 5]
      --stereo-separation <STEREO_SEPARATION>
          Stereo separation in percent (0-200, values above 100 clamp to full stereo) [default: 100]
  -p, --parallel
          Render stems in parallel
  -h, --help
          Print help
  -V, --version
          Print version
```

#### Audio Formats

- **WAV**: Uncompressed PCM audio (default format)
- **Vorbis**: Ogg Vorbis compressed audio (requires `vorbis` feature; encoded with the pure-Rust `oxivorbis` encoder)
- **Opus**: Opus compressed audio (requires `opus` feature; uses libopus)
- **FLAC**: Lossless compressed audio (requires `flac` feature; encoded with the pure-Rust `flacenc` encoder, 16-bit or 24-bit)

#### Advanced Options

- **Sample Rate**: Supports any sample rate (though Opus is limited to 8, 12, 16, 24, or 48 kHz)
- **Channels**: 1 (mono) or 2 (stereo). Mono is the average of the left and right channels.
- **Resampling**: Choose from nearest neighbor, linear, cubic, or sinc interpolation
- **Stereo Separation**: 0% = mono, 100% = full stereo. Values between 0 and 100 scale linearly. Values above 100% are clamped to full stereo.
- **Bit Depth**: 16-bit or 24-bit for lossless formats
- **Opus Bitrate**: Custom bitrate from 64 kbps to 512 kbps
- **Vorbis Quality**: Scale from 0 (lowest) to 10 (highest). Values outside 0 to 10 are rejected.

## Notes

- Untracker uses `mpt` for parsing and playback. Playback is close to libopenmpt, but it is not identical in every case.
- `mpt` does not implement glissando, S3M/IT finetune, full IT MIDI output, Startrekker AM, or MPTM OPL FM instruments.

## Examples

Extract stems in WAV format:
```bash
untracker -i song.xm -o stems/
```

Extract with high-quality 24-bit FLAC output:
```bash
untracker -i song.it -o stems/ --format flac --bit-depth 24
```

Extract with parallel processing for faster results:
```bash
untracker -i song.mod -o stems/ --parallel
```

Extract with custom settings (48kHz, stereo, high quality):
```bash
untracker -i song.s3m -o stems/ --sample-rate 48000 --format vorbis --vorbis-quality 9
```

## License

This project is licensed under the BSD-3-Clause-Attribution License.
