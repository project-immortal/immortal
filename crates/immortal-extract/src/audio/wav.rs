// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Standard RIFF `.wav` exporter, parser, and `.wem` stream converter.

use crate::error::ExtractError;

/// Standard RIFF magic `"RIFF"`.
pub const RIFF_MAGIC: u32 = 0x46464952;

/// Standard WAVE format identifier `"WAVE"`.
pub const WAVE_MAGIC: u32 = 0x45564157;

/// Standard fmt chunk identifier `"fmt "`.
pub const FMT_MAGIC: u32 = 0x20746D66;

/// Standard data chunk identifier `"data"`.
pub const DATA_MAGIC: u32 = 0x61746164;

/// Audio format tags for RIFF WAVE.
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_MS_ADPCM: u16 = 0x0002;
pub const WAVE_FORMAT_IMA_ADPCM: u16 = 0x0011;
pub const WAVE_FORMAT_WWISE_VORBIS: u16 = 0xFFFF;

/// WAV format specification descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavSpec {
    pub audio_format: u16,
    pub num_channels: u16,
    pub sample_rate: u32,
    pub byte_rate: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
}

impl WavSpec {
    /// Creates a PCM WAV specification.
    pub fn pcm(sample_rate: u32, num_channels: u16, bits_per_sample: u16) -> Self {
        let block_align = num_channels * (bits_per_sample / 8).max(1);
        let byte_rate = sample_rate * (block_align as u32);
        Self {
            audio_format: WAVE_FORMAT_PCM,
            num_channels,
            sample_rate,
            byte_rate,
            block_align,
            bits_per_sample,
        }
    }

    /// Creates an ADPCM WAV specification.
    pub fn adpcm(sample_rate: u32, num_channels: u16, bits_per_sample: u16) -> Self {
        let block_align = num_channels * (bits_per_sample / 8).max(1);
        let byte_rate = sample_rate * (block_align as u32);
        Self {
            audio_format: WAVE_FORMAT_MS_ADPCM,
            num_channels,
            sample_rate,
            byte_rate,
            block_align,
            bits_per_sample,
        }
    }
}

/// Wraps raw PCM or ADPCM audio samples with standard RIFF, WAVE, fmt, and data chunks.
pub fn export_to_wav(spec: &WavSpec, samples: &[u8]) -> Vec<u8> {
    let mut wav = Vec::with_capacity(44 + samples.len());

    wav.extend_from_slice(b"RIFF");
    let riff_size = (36 + samples.len()) as u32;
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&spec.audio_format.to_le_bytes());
    wav.extend_from_slice(&spec.num_channels.to_le_bytes());
    wav.extend_from_slice(&spec.sample_rate.to_le_bytes());
    wav.extend_from_slice(&spec.byte_rate.to_le_bytes());
    wav.extend_from_slice(&spec.block_align.to_le_bytes());
    wav.extend_from_slice(&spec.bits_per_sample.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    wav.extend_from_slice(samples);

    wav
}

/// Inspects and parses a RIFF WAVE file buffer, returning its spec and sample slice.
pub fn parse_wav(data: &[u8]) -> Result<(WavSpec, &[u8]), ExtractError> {
    if data.len() < 44 {
        return Err(ExtractError::InvalidAudio {
            reason: format!("WAV buffer too small: {} bytes", data.len()),
        });
    }

    let riff_magic = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    if riff_magic != RIFF_MAGIC {
        return Err(ExtractError::InvalidMagic {
            expected: RIFF_MAGIC,
            found: riff_magic,
        });
    }

    let wave_magic = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
    if wave_magic != WAVE_MAGIC {
        return Err(ExtractError::InvalidMagic {
            expected: WAVE_MAGIC,
            found: wave_magic,
        });
    }

    let mut cursor = 12;
    let mut found_fmt = None;
    let mut found_data = None;

    while cursor + 8 <= data.len() {
        let chunk_id = u32::from_le_bytes([
            data[cursor],
            data[cursor + 1],
            data[cursor + 2],
            data[cursor + 3],
        ]);
        let chunk_size = u32::from_le_bytes([
            data[cursor + 4],
            data[cursor + 5],
            data[cursor + 6],
            data[cursor + 7],
        ]) as usize;
        cursor += 8;

        if chunk_id == FMT_MAGIC && chunk_size >= 16 {
            if cursor + 16 > data.len() {
                break;
            }
            let audio_format = u16::from_le_bytes([data[cursor], data[cursor + 1]]);
            let num_channels = u16::from_le_bytes([data[cursor + 2], data[cursor + 3]]);
            let sample_rate = u32::from_le_bytes([
                data[cursor + 4],
                data[cursor + 5],
                data[cursor + 6],
                data[cursor + 7],
            ]);
            let byte_rate = u32::from_le_bytes([
                data[cursor + 8],
                data[cursor + 9],
                data[cursor + 10],
                data[cursor + 11],
            ]);
            let block_align = u16::from_le_bytes([data[cursor + 12], data[cursor + 13]]);
            let bits_per_sample = u16::from_le_bytes([data[cursor + 14], data[cursor + 15]]);

            found_fmt = Some(WavSpec {
                audio_format,
                num_channels,
                sample_rate,
                byte_rate,
                block_align,
                bits_per_sample,
            });
        } else if chunk_id == DATA_MAGIC {
            let end = (cursor + chunk_size).min(data.len());
            found_data = Some(&data[cursor..end]);
        }

        cursor += chunk_size;
        #[allow(clippy::manual_is_multiple_of)]
        if chunk_size % 2 != 0 {
            cursor += 1;
        }
    }

    let spec = found_fmt.ok_or_else(|| ExtractError::InvalidAudio {
        reason: "Missing fmt chunk in WAV buffer".to_string(),
    })?;
    let samples = found_data.ok_or_else(|| ExtractError::InvalidAudio {
        reason: "Missing data chunk in WAV buffer".to_string(),
    })?;

    Ok((spec, samples))
}

/// Converts a `.wem` stream buffer into a valid standard `.wav` file buffer.
/// If the stream already has a RIFF container, it extracts and re-wraps to ensure compatibility.
/// If raw stream, wraps with default 48kHz 16-bit stereo PCM (or provided spec).
pub fn convert_wem_to_wav(
    wem_data: &[u8],
    fallback_spec: Option<WavSpec>,
) -> Result<Vec<u8>, ExtractError> {
    if wem_data.len() >= 12 && &wem_data[0..4] == b"RIFF" && &wem_data[8..12] == b"WAVE" {
        let (spec, samples) = parse_wav(wem_data)?;
        Ok(export_to_wav(&spec, samples))
    } else {
        let spec = fallback_spec.unwrap_or_else(|| WavSpec::pcm(48000, 2, 16));
        Ok(export_to_wav(&spec, wem_data))
    }
}
