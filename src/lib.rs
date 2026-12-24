pub mod audio;

use anyhow::{anyhow, Result};
pub use audio::{write_audio_file, AudioFormat, ExportOptions, ResampleMethod};
use indicatif::ProgressBar;
use mpt::module::OrderEntry;
use mpt::{parse_module, Player, RenderConfig};

fn sample_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16
}

/// Progress in percent from the current order and row.
fn song_progress(player: &Player) -> f64 {
    let module = player.module();
    let total_orders = module.orders.len();
    if total_orders == 0 {
        return 0.0;
    }
    let position = player.position();
    let order = position.order.min(total_orders - 1);
    let rows = match module.orders.get(order) {
        Some(OrderEntry::Pattern(index)) => module
            .patterns
            .get(*index as usize)
            .map(|pattern| pattern.rows.max(1) as f64)
            .unwrap_or(64.0),
        _ => 64.0,
    };
    let row_fraction = (position.row as f64 / rows).min(1.0);
    ((order as f64 + row_fraction) / total_orders as f64).clamp(0.0, 1.0) * 100.0
}

pub fn render_stem(
    buffer: &[u8],
    index: usize,
    is_instrument: bool,
    output_dir: &str,
    base_name: &str,
    options: &ExportOptions,
    progress_bar: Option<&ProgressBar>,
) -> Result<()> {
    let options = *options;
    #[cfg(feature = "opus")]
    let options = if options.format == AudioFormat::Opus
        && ![8000, 12000, 16000, 24000, 48000].contains(&options.sample_rate)
    {
        ExportOptions {
            sample_rate: 48000,
            ..options
        }
    } else {
        options
    };

    let type_label = if is_instrument {
        "instrument"
    } else {
        "sample"
    };

    if let Some(pb) = progress_bar {
        pb.set_message(format!("Rendering {} {}...", type_label, index + 1));
    } else if cfg!(test) {
        // Only print to stdout in test mode for compatibility
        println!("  Rendering {} {}...", type_label, index + 1);
    }
    // In non-test mode with no progress bar, don't print individual messages to avoid console spam

    log::info!(
        "Starting to render {} {} to {}",
        type_label,
        index + 1,
        output_dir
    );

    let module =
        parse_module(buffer).map_err(|_| anyhow!("Failed to re-load module for rendering"))?;
    let count = if is_instrument {
        module.instruments.len()
    } else {
        module.samples.len()
    };

    let mut config = RenderConfig::default();
    config.sample_rate = options.sample_rate as f64;
    config.interpolation = options.resample.to_interpolation_mode();
    config.stereo_separation = Some(options.stereo_separation_value());

    let mut player = Player::new(module, config);

    // Mute everything except the target
    for i in 0..count {
        player.set_instrument_muted(i, i != index);
    }

    let ext_str = match options.format {
        AudioFormat::Wav => "wav",
        #[cfg(feature = "vorbis")]
        AudioFormat::Vorbis => "ogg",
        #[cfg(feature = "opus")]
        AudioFormat::Opus => "opus",
        #[cfg(feature = "flac")]
        AudioFormat::Flac => "flac",
    };

    let mut output_path = std::path::PathBuf::from(output_dir);
    output_path.push(format!(
        "{}_{}_{:03}.{}",
        base_name,
        type_label,
        index + 1,
        ext_str
    ));

    log::debug!("Writing to: {}", output_path.display());

    // Use small blocks so the trailing silence after the song ends is short.
    let mut stereo_buffer = vec![0.0f32; 4096 * 2];
    let mut all_audio = Vec::new();
    let mut last_percentage = 0u64;

    while !player.is_finished() {
        player.render(&mut stereo_buffer);

        if options.channels == 2 {
            all_audio.extend(stereo_buffer.iter().map(|&sample| sample_to_i16(sample)));
        } else {
            for frame in stereo_buffer.as_chunks::<2>().0 {
                all_audio.push(sample_to_i16((frame[0] + frame[1]) * 0.5));
            }
        }

        if let Some(pb) = progress_bar {
            let percentage = song_progress(&player);
            // Only update progress bar message when the rounded percentage changes
            let rounded_percentage = (percentage as u64).min(100);
            if rounded_percentage > last_percentage {
                last_percentage = rounded_percentage;
                pb.set_message(format!(
                    "{} {} - {:.1}% complete",
                    type_label,
                    index + 1,
                    percentage
                ));
            }
        }
    }

    write_audio_file(&all_audio, &output_path, &options)?;
    log::info!(
        "Successfully rendered {} {} to {}",
        type_label,
        index + 1,
        output_path.display()
    );

    if !cfg!(test) {
        if let Some(pb) = progress_bar {
            // Clear the progress bar line and print completed stem
            pb.println(format!("  Extracted {}", output_path.display()));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mpt::InterpolationMode;

    #[test]
    fn test_resample_method_mapping() {
        assert_eq!(
            ResampleMethod::Nearest.to_interpolation_mode(),
            InterpolationMode::Nearest
        );
        assert_eq!(
            ResampleMethod::Linear.to_interpolation_mode(),
            InterpolationMode::Linear
        );
        assert_eq!(
            ResampleMethod::Cubic.to_interpolation_mode(),
            InterpolationMode::Cubic
        );
        assert_eq!(
            ResampleMethod::Sinc.to_interpolation_mode(),
            InterpolationMode::WindowedSinc8
        );
    }

    #[test]
    fn test_stereo_separation_mapping() {
        let mut options = ExportOptions {
            format: AudioFormat::Wav,
            sample_rate: 44100,
            channels: 2,
            bit_depth: 16,
            opus_bitrate: 128,
            vorbis_quality: 5,
            resample: ResampleMethod::Sinc,
            stereo_separation: 0,
        };
        assert_eq!(options.stereo_separation_value(), 0);
        options.stereo_separation = 50;
        assert_eq!(options.stereo_separation_value(), 64);
        options.stereo_separation = 100;
        assert_eq!(options.stereo_separation_value(), 128);
        options.stereo_separation = 200;
        assert_eq!(options.stereo_separation_value(), 128);
    }

    #[test]
    fn test_audio_format_parsing() {
        assert!("wav".parse::<AudioFormat>().is_ok());
        assert!("WAV".parse::<AudioFormat>().is_ok());
        #[cfg(feature = "vorbis")]
        {
            assert!("vorbis".parse::<AudioFormat>().is_ok());
            assert!("ogg".parse::<AudioFormat>().is_ok());
        }
        #[cfg(feature = "opus")]
        assert!("opus".parse::<AudioFormat>().is_ok());
        #[cfg(feature = "flac")]
        assert!("flac".parse::<AudioFormat>().is_ok());
        assert!("invalid".parse::<AudioFormat>().is_err());
    }

    #[test]
    fn test_export_options_struct() {
        let options = ExportOptions {
            format: AudioFormat::Wav,
            sample_rate: 44100,
            channels: 2,
            bit_depth: 16,
            opus_bitrate: 128,
            vorbis_quality: 5,
            resample: ResampleMethod::Sinc,
            stereo_separation: 100,
        };
        assert_eq!(options.sample_rate, 44100);
        assert_eq!(options.channels, 2);
    }

    #[test]
    fn test_render_stem_invalid_buffer() {
        let options = ExportOptions {
            format: AudioFormat::Wav,
            sample_rate: 44100,
            channels: 2,
            bit_depth: 16,
            opus_bitrate: 128,
            vorbis_quality: 5,
            resample: ResampleMethod::Sinc,
            stereo_separation: 100,
        };
        let result = render_stem(&[], 0, false, ".", "test", &options, None);
        assert!(result.is_err());
    }
}
