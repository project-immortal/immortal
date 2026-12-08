// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! Wwise audio package (`.pck`), SoundBank (`BKHD`), `.wem` stream parser,
//! and standard RIFF `.wav` exporter.

pub mod pck;
pub mod wav;

pub use pck::{
    create_bkhd, parse_bkhd, PckArchive, PckEntry, SoundBankHeader, AKPK_MAGIC, BKHD_MAGIC,
};
pub use wav::{
    convert_wem_to_wav, export_to_wav, parse_wav, WavSpec, DATA_MAGIC, FMT_MAGIC, RIFF_MAGIC,
    WAVE_FORMAT_IMA_ADPCM, WAVE_FORMAT_MS_ADPCM, WAVE_FORMAT_PCM, WAVE_FORMAT_WWISE_VORBIS,
    WAVE_MAGIC,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Seek, SeekFrom};

    #[test]
    fn test_bkhd_parsing() {
        let extra = [1, 2, 3, 4];
        let bank_data = create_bkhd(120, 98765432, &extra);
        let header = parse_bkhd(&bank_data).unwrap();
        assert_eq!(header.generator_version, 120);
        assert_eq!(header.soundbank_id, 98765432);
    }

    #[test]
    fn test_wav_export_and_parse_roundtrip() {
        let spec = WavSpec::pcm(44100, 2, 16);
        let samples = [0x12, 0x34, 0x56, 0x78].repeat(100);
        let wav = export_to_wav(&spec, &samples);

        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");

        let (parsed_spec, parsed_samples) = parse_wav(&wav).unwrap();
        assert_eq!(parsed_spec, spec);
        assert_eq!(parsed_samples, samples.as_slice());
    }

    #[test]
    fn test_pck_archive_roundtrip() {
        let bank1_data = create_bkhd(112, 1001, &[10, 20]);
        let stream1_data = export_to_wav(&WavSpec::pcm(48000, 1, 16), &[1, 2, 3, 4]);
        let stream2_data = vec![0xEE; 128];

        let mut pck_stream = Cursor::new(Vec::new());
        PckArchive::write(
            &mut pck_stream,
            1,
            &[(1001, &bank1_data)],
            &[(2001, &stream1_data), (2002, &stream2_data)],
        )
        .unwrap();

        pck_stream.seek(SeekFrom::Start(0)).unwrap();
        let archive = PckArchive::read(&mut pck_stream).unwrap();

        assert_eq!(archive.soundbanks.len(), 1);
        assert_eq!(archive.streams.len(), 2);

        let bank_entry = archive.get_soundbank(1001).expect("Bank 1001 not found");
        let stream_entry = archive.get_stream(2001).expect("Stream 2001 not found");

        let extracted_bank = archive.extract_entry(&mut pck_stream, bank_entry).unwrap();
        assert_eq!(extracted_bank, bank1_data);

        let extracted_stream = archive
            .extract_entry(&mut pck_stream, stream_entry)
            .unwrap();
        assert_eq!(extracted_stream, stream1_data);

        let converted_wav = convert_wem_to_wav(&extracted_stream, None).unwrap();
        let (spec, _) = parse_wav(&converted_wav).unwrap();
        assert_eq!(spec.sample_rate, 48000);
        assert_eq!(spec.num_channels, 1);
    }
}
