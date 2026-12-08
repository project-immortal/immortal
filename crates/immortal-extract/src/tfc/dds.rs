// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! DirectDraw Surface (`.dds`) header builder and binary texture exporter.

/// DirectDraw Surface (DDS) Magic identifier (`0x20534444` -> `"DDS "`).
pub const DDS_MAGIC: u32 = 0x20534444;

/// DDS Header size (124 bytes).
pub const DDS_HEADER_SIZE: u32 = 124;

/// DDS PixelFormat size (32 bytes).
pub const DDS_PIXELFORMAT_SIZE: u32 = 32;

// DDS Flags
pub const DDSD_CAPS: u32 = 0x00000001;
pub const DDSD_HEIGHT: u32 = 0x00000002;
pub const DDSD_WIDTH: u32 = 0x00000004;
pub const DDSD_PITCH: u32 = 0x00000008;
pub const DDSD_PIXELFORMAT: u32 = 0x00001000;
pub const DDSD_MIPMAPCOUNT: u32 = 0x00020000;
pub const DDSD_LINEARSIZE: u32 = 0x00080000;

// DDS Caps
pub const DDSCAPS_COMPLEX: u32 = 0x00000008;
pub const DDSCAPS_TEXTURE: u32 = 0x00001000;
pub const DDSCAPS_MIPMAP: u32 = 0x00400000;

// DDS Pixel Format Flags
pub const DDPF_ALPHAPIXELS: u32 = 0x00000001;
pub const DDPF_FOURCC: u32 = 0x00000004;
pub const DDPF_RGB: u32 = 0x00000040;
pub const DDPF_LUMINANCE: u32 = 0x00020000;

/// FourCC codes for texture formats.
pub const FOURCC_DXT1: u32 = 0x31545844; // "DXT1"
pub const FOURCC_DXT3: u32 = 0x33545844; // "DXT3"
pub const FOURCC_DXT5: u32 = 0x35545844; // "DXT5"
pub const FOURCC_DX10: u32 = 0x30315844; // "DX10"

/// DXGI format identifier for `BC7_UNORM` in `DDS_HEADER_DXT10`.
pub const DXGI_FORMAT_BC7_UNORM: u32 = 98;
/// `D3D10_RESOURCE_DIMENSION_TEXTURE2D` in `DDS_HEADER_DXT10`.
pub const D3D10_RESOURCE_DIMENSION_TEXTURE2D: u32 = 3;

/// Supported texture formats for DDS export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureFormat {
    Dxt1,
    Dxt3,
    Dxt5,
    Bc7,
    Rgba8,
    Bgra8,
    G8,
}

impl TextureFormat {
    pub fn four_cc(&self) -> Option<u32> {
        match self {
            Self::Dxt1 => Some(FOURCC_DXT1),
            Self::Dxt3 => Some(FOURCC_DXT3),
            Self::Dxt5 => Some(FOURCC_DXT5),
            Self::Bc7 => Some(FOURCC_DX10),
            Self::Rgba8 | Self::Bgra8 | Self::G8 => None,
        }
    }

    /// Returns `true` if this format requires the 20-byte `DDS_HEADER_DXT10` extension.
    pub fn uses_dx10_header(&self) -> bool {
        matches!(self, Self::Bc7)
    }
}

/// Builds a DirectDraw Surface (`.dds`) header (128 bytes for legacy formats,
/// or 148 bytes with the 20-byte `DDS_HEADER_DXT10` extension for DX10 formats such as `Bc7`).
pub fn build_dds_header(width: u32, height: u32, format: TextureFormat, mip_count: u32) -> Vec<u8> {
    let total_len = if format.uses_dx10_header() { 148 } else { 128 };
    let mut header = vec![0u8; total_len];
    let mut cursor = 0;

    header[0..4].copy_from_slice(&DDS_MAGIC.to_le_bytes());
    cursor += 4;

    header[cursor..cursor + 4].copy_from_slice(&DDS_HEADER_SIZE.to_le_bytes());
    cursor += 4;

    let mut flags = DDSD_CAPS | DDSD_HEIGHT | DDSD_WIDTH | DDSD_PIXELFORMAT;
    if mip_count > 1 {
        flags |= DDSD_MIPMAPCOUNT;
    }
    match format {
        TextureFormat::Dxt1 | TextureFormat::Dxt3 | TextureFormat::Dxt5 | TextureFormat::Bc7 => {
            flags |= DDSD_LINEARSIZE;
        }
        TextureFormat::Rgba8 | TextureFormat::Bgra8 | TextureFormat::G8 => {
            flags |= DDSD_PITCH;
        }
    }
    header[cursor..cursor + 4].copy_from_slice(&flags.to_le_bytes());
    cursor += 4;

    header[cursor..cursor + 4].copy_from_slice(&height.to_le_bytes());
    cursor += 4;

    header[cursor..cursor + 4].copy_from_slice(&width.to_le_bytes());
    cursor += 4;

    let pitch_or_linear = match format {
        TextureFormat::Dxt1 => {
            let blocks_x = width.div_ceil(4).max(1);
            let blocks_y = height.div_ceil(4).max(1);
            blocks_x * blocks_y * 8
        }
        TextureFormat::Dxt3 | TextureFormat::Dxt5 | TextureFormat::Bc7 => {
            let blocks_x = width.div_ceil(4).max(1);
            let blocks_y = height.div_ceil(4).max(1);
            blocks_x * blocks_y * 16
        }
        TextureFormat::Rgba8 | TextureFormat::Bgra8 => width * 4,
        TextureFormat::G8 => width,
    };
    header[cursor..cursor + 4].copy_from_slice(&pitch_or_linear.to_le_bytes());
    cursor += 4;

    header[cursor..cursor + 4].copy_from_slice(&0u32.to_le_bytes());
    cursor += 4;

    let mips = if mip_count > 0 { mip_count } else { 1 };
    header[cursor..cursor + 4].copy_from_slice(&mips.to_le_bytes());
    cursor += 4;

    // 32..76: dwReserved1 (11 * 4 = 44 bytes) - zeroed
    cursor += 44;

    header[cursor..cursor + 4].copy_from_slice(&DDS_PIXELFORMAT_SIZE.to_le_bytes());
    cursor += 4;

    let pf_flags = if format.four_cc().is_some() {
        DDPF_FOURCC
    } else if format == TextureFormat::G8 {
        DDPF_LUMINANCE
    } else {
        DDPF_RGB | DDPF_ALPHAPIXELS
    };
    header[cursor..cursor + 4].copy_from_slice(&pf_flags.to_le_bytes());
    cursor += 4;

    let four_cc = format.four_cc().unwrap_or(0);
    header[cursor..cursor + 4].copy_from_slice(&four_cc.to_le_bytes());
    cursor += 4;

    let rgb_bits = match format {
        TextureFormat::Rgba8 | TextureFormat::Bgra8 => 32u32,
        TextureFormat::G8 => 8u32,
        _ => 0u32,
    };
    header[cursor..cursor + 4].copy_from_slice(&rgb_bits.to_le_bytes());
    cursor += 4;

    let r_mask = match format {
        TextureFormat::Rgba8 | TextureFormat::G8 => 0x000000FFu32,
        TextureFormat::Bgra8 => 0x00FF0000u32,
        _ => 0,
    };
    header[cursor..cursor + 4].copy_from_slice(&r_mask.to_le_bytes());
    cursor += 4;

    let g_mask = match format {
        TextureFormat::Rgba8 | TextureFormat::Bgra8 => 0x0000FF00u32,
        _ => 0,
    };
    header[cursor..cursor + 4].copy_from_slice(&g_mask.to_le_bytes());
    cursor += 4;

    let b_mask = match format {
        TextureFormat::Rgba8 => 0x00FF0000u32,
        TextureFormat::Bgra8 => 0x000000FFu32,
        _ => 0,
    };
    header[cursor..cursor + 4].copy_from_slice(&b_mask.to_le_bytes());
    cursor += 4;

    let a_mask = match format {
        TextureFormat::Rgba8 | TextureFormat::Bgra8 => 0xFF000000u32,
        _ => 0,
    };
    header[cursor..cursor + 4].copy_from_slice(&a_mask.to_le_bytes());
    cursor += 4;

    let mut caps = DDSCAPS_TEXTURE;
    if mip_count > 1 {
        caps |= DDSCAPS_COMPLEX | DDSCAPS_MIPMAP;
    }
    header[cursor..cursor + 4].copy_from_slice(&caps.to_le_bytes());

    if format == TextureFormat::Bc7 {
        header[128..132].copy_from_slice(&DXGI_FORMAT_BC7_UNORM.to_le_bytes());
        header[132..136].copy_from_slice(&D3D10_RESOURCE_DIMENSION_TEXTURE2D.to_le_bytes());
        header[136..140].copy_from_slice(&0u32.to_le_bytes());
        header[140..144].copy_from_slice(&1u32.to_le_bytes());
        header[144..148].copy_from_slice(&0u32.to_le_bytes());
    }

    header
}

/// Exports raw mip data into a valid `.dds` binary buffer.
pub fn export_dds(width: u32, height: u32, format: TextureFormat, mip_data: &[u8]) -> Vec<u8> {
    let header = build_dds_header(width, height, format, 1);
    let mut output = Vec::with_capacity(header.len() + mip_data.len());
    output.extend_from_slice(&header);
    output.extend_from_slice(mip_data);
    output
}

/// Exports multiple mips into a single mipmapped `.dds` binary buffer.
pub fn export_dds_with_mips(
    width: u32,
    height: u32,
    format: TextureFormat,
    mip_chain: &[&[u8]],
) -> Vec<u8> {
    let total_len: usize = mip_chain.iter().map(|m| m.len()).sum();
    let header = build_dds_header(width, height, format, mip_chain.len() as u32);
    let mut output = Vec::with_capacity(header.len() + total_len);
    output.extend_from_slice(&header);
    for mip in mip_chain {
        output.extend_from_slice(mip);
    }
    output
}
