use anyhow::{anyhow, Result};
use hound::{WavSpec, WavWriter};
use log::info;
use mpt::InterpolationMode;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioFormat {
    Wav,
    #[cfg(feature = "vorbis")]
    Vorbis,
    #[cfg(feature = "opus")]
    Opus,
    #[cfg(feature = "flac")]
    Flac,
}

impl std::str::FromStr for AudioFormat {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "wav" => Ok(AudioFormat::Wav),
            #[cfg(feature = "vorbis")]
            "vorbis" | "ogg" => Ok(AudioFormat::Vorbis),
            #[cfg(feature = "opus")]
            "opus" => Ok(AudioFormat::Opus),
            #[cfg(feature = "flac")]
            "flac" => Ok(AudioFormat::Flac),
            _ => Err(anyhow!("Unsupported or disabled audio format: {}", s)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleMethod {
    Nearest,
    Linear,
    Cubic,
    Sinc,
}

impl ResampleMethod {
    pub fn to_interpolation_mode(self) -> InterpolationMode {
        match self {
            ResampleMethod::Nearest => InterpolationMode::Nearest,
            ResampleMethod::Linear => InterpolationMode::Linear,
            ResampleMethod::Cubic => InterpolationMode::Cubic,
            ResampleMethod::Sinc => InterpolationMode::WindowedSinc8,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ExportOptions {
    pub format: AudioFormat,
    pub sample_rate: u32,
    pub channels: u32,
    pub bit_depth: u32,
    pub opus_bitrate: u32,
    pub vorbis_quality: u32,
    pub resample: ResampleMethod,
    /// Stereo separation in percent (0-200).
    pub stereo_separation: i32,
}

impl ExportOptions {
    /// Map stereo separation in percent (0-200) to the `mpt` range (0-128).
    /// Values above 100 percent clamp to full stereo.
    pub fn stereo_separation_value(&self) -> u8 {
        ((self.stereo_separation.clamp(0, 100) * 128 + 50) / 100) as u8
    }
}

pub fn write_audio_file<P: AsRef<Path>>(
    samples: &[i16],
    filename: P,
    options: &ExportOptions,
) -> Result<()> {
    let filename_path = filename.as_ref();
    let filename_str = filename_path.to_string_lossy();

    info!(
        "Writing audio file: {} ({} samples, {}Hz)",
        filename_str,
        samples.len(),
        options.sample_rate
    );
    let result = match options.format {
        AudioFormat::Wav => write_wav_file(samples, filename_path, options),
        #[cfg(feature = "vorbis")]
        AudioFormat::Vorbis => write_vorbis_file(samples, filename_path, options),
        #[cfg(feature = "opus")]
        AudioFormat::Opus => write_opus_file(samples, filename_path, options),
        #[cfg(feature = "flac")]
        AudioFormat::Flac => write_flac_file(samples, filename_path, options),
    };

    match &result {
        Ok(_) => info!("Successfully wrote audio file: {}", filename_str),
        Err(e) => log::error!("Failed to write audio file {}: {}", filename_str, e),
    }

    result
}

fn write_wav_file(samples: &[i16], filename: &Path, options: &ExportOptions) -> Result<()> {
    let spec = WavSpec {
        channels: options.channels as u16,
        sample_rate: options.sample_rate,
        bits_per_sample: options.bit_depth as u16,
        sample_format: hound::SampleFormat::Int,
    };

    let mut writer = WavWriter::create(filename, spec)?;
    for &sample in samples {
        // If we want 24-bit, we need to shift. Hound's write_sample for i16 into 24-bit spec might need care.
        // Actually hound supports i32 for 24-bit.
        if options.bit_depth == 24 {
            writer.write_sample((sample as i32) << 8)?;
        } else {
            writer.write_sample(sample)?;
        }
    }
    writer.finalize()?;
    Ok(())
}

#[cfg(feature = "vorbis")]
fn write_vorbis_file(samples: &[i16], filename: &Path, options: &ExportOptions) -> Result<()> {
    use oxivorbis::{Channels, Options, Quality, SampleRate};

    let rate = SampleRate::new(options.sample_rate).ok_or_else(|| {
        anyhow!(
            "Vorbis requires a sample rate between 1 and 200000 Hz (got {})",
            options.sample_rate
        )
    })?;
    let channels = u16::try_from(options.channels)
        .ok()
        .and_then(Channels::new)
        .ok_or_else(|| {
            anyhow!(
                "Vorbis requires between 1 and 255 channels (got {})",
                options.channels
            )
        })?;
    let quality = Quality::new(options.vorbis_quality as f32)
        .ok_or_else(|| anyhow!("Vorbis quality must be between -1 and 10"))?;

    let encoder_options = Options::default().with_quality(quality);
    let ogg = oxivorbis::encode(samples, rate, channels, &encoder_options);
    std::fs::write(filename, ogg)?;
    Ok(())
}

#[cfg(feature = "opus")]
fn write_opus_file(samples: &[i16], filename: &Path, options: &ExportOptions) -> Result<()> {
    use ogg::{PacketWriteEndInfo, PacketWriter};
    use opus::{Application, Channels, Encoder};
    use std::fs::File;

    let channels = match options.channels {
        1 => Channels::Mono,
        2 => Channels::Stereo,
        _ => return Err(anyhow!("Opus only supports 1 or 2 channels")),
    };

    // Opus supports 8, 12, 16, 24, or 48 kHz.
    let rate = options.sample_rate;
    if ![8000, 12000, 16000, 24000, 48000].contains(&rate) {
        return Err(anyhow!("Opus only supports 8, 12, 16, 24, or 48 kHz sample rates. Please use --sample-rate 48000."));
    }

    let mut encoder = Encoder::new(rate, channels, Application::Audio)?;
    encoder.set_bitrate(opus::Bitrate::Bits(options.opus_bitrate as i32 * 1000))?;

    let file = File::create(filename)?;
    let mut packet_writer = PacketWriter::new(file);

    let pre_skip = 312u64;

    // 1. OpusHead
    let mut head = Vec::with_capacity(19);
    head.extend_from_slice(b"OpusHead");
    head.push(1); // version
    head.push(options.channels as u8);
    head.extend_from_slice(&(pre_skip as u16).to_le_bytes()); // pre-skip
    head.extend_from_slice(&rate.to_le_bytes());
    head.extend_from_slice(&0i16.to_le_bytes()); // gain
    head.push(0); // mapping family

    packet_writer.write_packet(head, 0x01, PacketWriteEndInfo::EndPage, 0)?;

    // 2. OpusTags
    let mut tags = Vec::new();
    tags.extend_from_slice(b"OpusTags");
    let vendor = "untracker";
    tags.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    tags.extend_from_slice(vendor.as_bytes());
    tags.extend_from_slice(&0u32.to_le_bytes()); // user comment list length

    packet_writer.write_packet(tags, 0x01, PacketWriteEndInfo::EndPage, 0)?;

    // 3. Audio packets
    let frame_size = (rate / 50) as usize; // 20ms
    let samples_per_frame = frame_size * options.channels as usize;
    let granule_mult = 48000 / rate;

    let mut granule_pos = pre_skip;
    for chunk in samples.chunks(samples_per_frame) {
        let packet = if chunk.len() < samples_per_frame {
            let mut padded = chunk.to_vec();
            padded.resize(samples_per_frame, 0);
            encoder.encode_vec(&padded, 4000)?
        } else {
            encoder.encode_vec(chunk, 4000)?
        };
        granule_pos += (chunk.len() / options.channels as usize) as u64 * granule_mult as u64;
        packet_writer.write_packet(packet, 0x01, PacketWriteEndInfo::EndPage, granule_pos)?;
    }

    Ok(())
}

#[cfg(feature = "flac")]
fn write_flac_file(samples: &[i16], filename: &Path, options: &ExportOptions) -> Result<()> {
    use flacenc::bitsink::ByteSink;
    use flacenc::component::BitRepr;
    use flacenc::error::Verify;
    use flacenc::source::MemSource;

    if options.bit_depth != 16 && options.bit_depth != 24 {
        return Err(anyhow!(
            "FLAC only supports 16 or 24 bit depth (got {})",
            options.bit_depth
        ));
    }
    if options.channels == 0 || options.channels > 8 {
        return Err(anyhow!(
            "FLAC only supports 1 to 8 channels (got {})",
            options.channels
        ));
    }

    // 24-bit FLAC uses the same high-bit scaling as the 24-bit WAV path.
    let pcm: Vec<i32> = if options.bit_depth == 24 {
        samples.iter().map(|&s| (s as i32) << 8).collect()
    } else {
        samples.iter().map(|&s| s as i32).collect()
    };

    let source = MemSource::from_samples(
        &pcm,
        options.channels as usize,
        options.bit_depth as usize,
        options.sample_rate as usize,
    );
    let config = flacenc::config::Encoder::default()
        .into_verified()
        .map_err(|(_, e)| anyhow!("Invalid FLAC encoder config: {e}"))?;
    let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
        .map_err(|e| anyhow!("FLAC encoding failed: {e}"))?;

    let mut sink = ByteSink::new();
    stream
        .write(&mut sink)
        .map_err(|e| anyhow!("FLAC stream writing failed: {e}"))?;
    std::fs::write(filename, sink.as_slice())?;
    Ok(())
}
