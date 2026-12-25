use assert_cmd::Command as AssertCommand;
use hound::WavReader;
use predicates::prelude::*;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_mod_extraction() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    let out_dir = tempdir()?;
    let out_path = out_dir.path().to_str().unwrap();

    cmd.arg("-i")
        .arg("tests/modules/cndmcrrp.mod")
        .arg("-o")
        .arg(out_path);

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Extracting 31 sample stems"));

    let entries = fs::read_dir(out_path)?.count();
    assert_eq!(entries, 31);

    // Check one filename
    let expected_file = out_dir.path().join("cndmcrrp_sample_001.wav");
    assert!(expected_file.exists());

    // Basic format check: WAV files start with "RIFF"
    let content = fs::read(&expected_file)?;
    assert!(content.starts_with(b"RIFF"));

    // Verify WAV properties
    let reader = WavReader::open(expected_file)?;
    let spec = reader.spec();
    assert_eq!(spec.channels, 2);
    assert_eq!(spec.sample_rate, 44100);
    assert_eq!(spec.bits_per_sample, 16);

    Ok(())
}

#[test]
fn test_s3m_extraction() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    let out_dir = tempdir()?;
    let out_path = out_dir.path().to_str().unwrap();

    cmd.arg("-i")
        .arg("tests/modules/nova.s3m")
        .arg("-o")
        .arg(out_path);

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Extracting 31 sample stems"));

    let entries = fs::read_dir(out_path)?.count();
    assert_eq!(entries, 31);

    let expected_file = out_dir.path().join("nova_sample_001.wav");
    assert!(expected_file.exists());

    // Verify WAV properties
    let reader = WavReader::open(expected_file)?;
    let spec = reader.spec();
    assert_eq!(spec.channels, 2);
    assert_eq!(spec.sample_rate, 44100);
    assert_eq!(spec.bits_per_sample, 16);

    Ok(())
}

#[test]
fn test_xm_extraction() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    let out_dir = tempdir()?;
    let out_path = out_dir.path().to_str().unwrap();

    cmd.arg("-i")
        .arg("tests/modules/zalza-karate_muffins.xm")
        .arg("-o")
        .arg(out_path);

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Extracting 47 instrument stems"));

    let entries = fs::read_dir(out_path)?.count();
    assert_eq!(entries, 47);

    let expected_file = out_dir
        .path()
        .join("zalza-karate_muffins_instrument_001.wav");
    assert!(expected_file.exists());

    // Verify WAV properties
    let reader = WavReader::open(expected_file)?;
    let spec = reader.spec();
    assert_eq!(spec.channels, 2);
    assert_eq!(spec.sample_rate, 44100);
    assert_eq!(spec.bits_per_sample, 16);

    Ok(())
}

#[test]
fn test_complex_options() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    let out_dir = tempdir()?;
    let out_path = out_dir.path().to_str().unwrap();

    // Use a small module to keep test fast
    cmd.arg("-i")
        .arg("tests/modules/cndmcrrp.mod")
        .arg("-o")
        .arg(out_path)
        .arg("--sample-rate")
        .arg("22050")
        .arg("--channels")
        .arg("1")
        .arg("--resample")
        .arg("nearest")
        .arg("--bit-depth")
        .arg("24")
        .arg("--stereo-separation")
        .arg("0");

    cmd.assert().success();

    let expected_file = out_dir.path().join("cndmcrrp_sample_001.wav");
    assert!(expected_file.exists());

    // Basic format check: WAV files start with "RIFF"
    let content = fs::read(&expected_file)?;
    assert!(content.starts_with(b"RIFF"));

    // Verify WAV properties
    let reader = WavReader::open(expected_file)?;
    let spec = reader.spec();
    assert_eq!(spec.channels, 1);
    assert_eq!(spec.sample_rate, 22050);
    assert_eq!(spec.bits_per_sample, 24);

    Ok(())
}

#[test]
fn test_invalid_input() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    cmd.arg("-i")
        .arg("non_existent_file.mod")
        .arg("-o")
        .arg(".");

    cmd.assert().failure();

    Ok(())
}

#[test]
#[cfg(feature = "vorbis")]
fn test_vorbis_format() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    let out_dir = tempdir()?;
    let out_path = out_dir.path().to_str().unwrap();

    cmd.arg("-i")
        .arg("tests/modules/cndmcrrp.mod")
        .arg("-o")
        .arg(out_path)
        .arg("--format")
        .arg("vorbis")
        .arg("--vorbis-quality")
        .arg("7");

    cmd.assert().success();

    let expected_file = out_dir.path().join("cndmcrrp_sample_001.ogg");
    assert!(expected_file.exists());

    let content = fs::read(expected_file)?;
    // Ogg page header: capture pattern, version 0, then the BOS flag.
    assert!(content.starts_with(b"OggS"));
    assert_eq!(content[4], 0);
    assert_ne!(content[5] & 0x02, 0);
    // The identification header names the Vorbis codec.
    assert!(content[..64].windows(6).any(|w| w == b"vorbis"));

    Ok(())
}

#[test]
fn test_invalid_vorbis_quality() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    cmd.arg("-i")
        .arg("tests/modules/cndmcrrp.mod")
        .arg("-o")
        .arg(".")
        .arg("--vorbis-quality")
        .arg("11");

    cmd.assert().failure();
    Ok(())
}

#[test]
#[cfg(feature = "opus")]
fn test_opus_format() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    let out_dir = tempdir()?;
    let out_path = out_dir.path().to_str().unwrap();

    cmd.arg("-i")
        .arg("tests/modules/cndmcrrp.mod")
        .arg("-o")
        .arg(out_path)
        .arg("--format")
        .arg("opus")
        .arg("--sample-rate")
        .arg("48000")
        .arg("--opus-bitrate")
        .arg("64");

    cmd.assert().success();

    let expected_file = out_dir.path().join("cndmcrrp_sample_001.opus");
    assert!(expected_file.exists());

    // Basic format check: Ogg-encapsulated Opus files start with "OggS"
    let content = fs::read(expected_file)?;
    assert!(content.starts_with(b"OggS"));
    // And should contain "OpusHead" early on
    assert!(content[..100].windows(8).any(|w| w == b"OpusHead"));

    Ok(())
}

#[test]
#[cfg(feature = "flac")]
fn test_flac_format() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    let out_dir = tempdir()?;
    let out_path = out_dir.path().to_str().unwrap();

    cmd.arg("-i")
        .arg("tests/modules/cndmcrrp.mod")
        .arg("-o")
        .arg(out_path)
        .arg("--format")
        .arg("flac");

    cmd.assert().success();

    let expected_file = out_dir.path().join("cndmcrrp_sample_001.flac");
    assert!(expected_file.exists());

    let content = fs::read(&expected_file)?;
    let info = flac_stream_info(&content);
    assert_eq!(info.sample_rate, 44100);
    assert_eq!(info.channels, 2);
    assert_eq!(info.bits_per_sample, 16);
    assert!(info.total_samples > 0);
    // Compressed output must be smaller than raw PCM.
    let raw_bytes = info.total_samples * info.channels * (info.bits_per_sample / 8);
    assert!((content.len() as u64) < raw_bytes);

    // 24-bit FLAC output must use the same high-bit sample scaling as 24-bit WAV.
    let out_dir_24 = tempdir()?;
    let out_path_24 = out_dir_24.path().to_str().unwrap();
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    cmd.arg("-i")
        .arg("tests/modules/cndmcrrp.mod")
        .arg("-o")
        .arg(out_path_24)
        .arg("--format")
        .arg("flac")
        .arg("--bit-depth")
        .arg("24");
    cmd.assert().success();

    let expected_file_24 = out_dir_24.path().join("cndmcrrp_sample_001.flac");
    let content_24 = fs::read(&expected_file_24)?;
    let info_24 = flac_stream_info(&content_24);
    assert_eq!(info_24.sample_rate, 44100);
    assert_eq!(info_24.channels, 2);
    assert_eq!(info_24.bits_per_sample, 24);
    assert_eq!(info_24.total_samples, info.total_samples);
    let raw_bytes_24 = info_24.total_samples * info_24.channels * (info_24.bits_per_sample / 8);
    assert!((content_24.len() as u64) < raw_bytes_24);

    Ok(())
}

#[cfg(feature = "flac")]
struct FlacStreamInfo {
    sample_rate: u64,
    channels: u64,
    bits_per_sample: u64,
    total_samples: u64,
}

#[cfg(feature = "flac")]
fn flac_stream_info(content: &[u8]) -> FlacStreamInfo {
    assert!(content.starts_with(b"fLaC"));
    // The first metadata block must be STREAMINFO with a 34-byte payload.
    assert_eq!(content[4] & 0x7f, 0);
    assert_eq!(&content[5..8], &[0, 0, 34]);
    let bits = u64::from_be_bytes(content[18..26].try_into().unwrap());
    FlacStreamInfo {
        sample_rate: (bits >> 44) & 0xF_FFFF,
        channels: ((bits >> 41) & 0x7) + 1,
        bits_per_sample: ((bits >> 36) & 0x1F) + 1,
        total_samples: bits & 0xF_FFFF_FFFF,
    }
}

#[test]
fn test_all_resample_methods() -> Result<(), Box<dyn std::error::Error>> {
    for method in &["nearest", "linear", "cubic", "sinc"] {
        let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
        let out_dir = tempdir()?;
        let out_path = out_dir.path().to_str().unwrap();

        // Render only 1 stem to be fast
        // Wait, the app currently renders ALL stems.
        // I should probably add an option to render only specific stems to speed up tests.
        // For now I'll just run it, but it will be slow.
        cmd.arg("-i")
            .arg("tests/modules/cndmcrrp.mod")
            .arg("-o")
            .arg(out_path)
            .arg("--resample")
            .arg(method);

        cmd.assert().success();
    }
    Ok(())
}

#[test]
fn test_stereo_separation_options() -> Result<(), Box<dyn std::error::Error>> {
    for sep in &["0", "100", "200"] {
        let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
        let out_dir = tempdir()?;
        let out_path = out_dir.path().to_str().unwrap();

        cmd.arg("-i")
            .arg("tests/modules/cndmcrrp.mod")
            .arg("-o")
            .arg(out_path)
            .arg("--stereo-separation")
            .arg(sep);

        cmd.assert().success();
    }
    Ok(())
}

#[test]
fn test_invalid_channels() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    cmd.arg("-i")
        .arg("tests/modules/cndmcrrp.mod")
        .arg("-o")
        .arg(".")
        .arg("--channels")
        .arg("3");

    cmd.assert().failure();
    Ok(())
}

#[test]
fn test_invalid_bit_depth() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    cmd.arg("-i")
        .arg("tests/modules/cndmcrrp.mod")
        .arg("-o")
        .arg(".")
        .arg("--bit-depth")
        .arg("32");

    cmd.assert().failure();
    Ok(())
}

#[test]
fn test_parallel_rendering() -> Result<(), Box<dyn std::error::Error>> {
    let mut cmd = AssertCommand::new(assert_cmd::cargo::cargo_bin("untracker"));
    let out_dir = tempdir()?;
    let out_path = out_dir.path().to_str().unwrap();

    cmd.arg("-i")
        .arg("tests/modules/cndmcrrp.mod")
        .arg("-o")
        .arg(out_path)
        .arg("--parallel");

    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Extracting 31 sample stems"));

    let entries = fs::read_dir(out_path)?.count();
    assert_eq!(entries, 31);

    Ok(())
}
