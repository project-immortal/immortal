// SPDX-License-Identifier: AGPL-3.0
// Copyright (c) 2026 Arafat Zahan (@kuasha420)
// Corporate Stewardship & Infrastructure: Purrfect Software Limited (PSL)
// Governed by: ICARO-42/b Ordinance (Company-Supported Personal IP Framework)

//! `PComNetConn` outer packet prefixes and dedicated unsequenced control frames.

/// Outer `PComNetConn` prefix length unconditionally stripped by `UPComNetConn::ReceivedRawPacket`.
pub const PCOM_PREFIX_LEN: usize = 6;

/// Outer 10-byte prefix length for Paladins dedicated extended UDP (`?exudp>=1`).
pub const DEDICATED_PREFIX_LEN: usize = 10;

/// Length of the 6-byte outer `PComNetConn` prefix encrypted inside Seq 1 `?exudp=2`
/// payloads (`UNK-CRYPTO-001`). Retained for wire-layout compatibility.
pub const SESSION_TOKEN_LEN: usize = 6;

/// Dedicated transport subflag for sequenced gameplay datagrams (`[0x00, 0x01]`).
pub const SUBFLAG_SEQUENCED: u16 = 0x0001;

/// Dedicated transport subflag for unsequenced control/handshake/PMTU frames (`[0x00, 0x10]`).
pub const SUBFLAG_UNSEQUENCED: u16 = 0x0010;

/// Outer packet prefix stripped by UE3 network connection layers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PcomPrefix {
    /// Standalone UDP 7777 framing (6 bytes: 4-byte sequence LE + 2-byte subflag BE).
    Standalone { sequence: u32, subflag: u16 },
    /// Dedicated server sequenced gameplay datagram (10 bytes, or 16 bytes on Seq 1 with
    /// the 6-byte `?exudp=2` encrypted `PComNetConn` prefix slot).
    DedicatedSequenced {
        sequence: u32,
        subflag: u16,
        session_token: Option<[u8; 6]>,
    },
    /// Dedicated server unsequenced control / handshake / PMTU frame (10 bytes).
    DedicatedUnsequenced { magic: [u8; 4], subflag: u16 },
    /// Raw unparsed prefix fallback.
    Raw(Vec<u8>),
}

impl PcomPrefix {
    /// Creates a standalone 6-byte prefix from sequence and subflag.
    #[inline]
    pub fn standalone(sequence: u32, subflag: u16) -> Self {
        Self::Standalone { sequence, subflag }
    }

    /// Creates a dedicated sequenced prefix (`session_token` holds the optional 6-byte
    /// `?exudp=2` encrypted `PComNetConn` prefix slot on Seq 1; see `UNK-CRYPTO-001`).
    #[inline]
    pub fn dedicated_sequenced(sequence: u32, session_token: Option<[u8; 6]>) -> Self {
        Self::DedicatedSequenced {
            sequence,
            subflag: SUBFLAG_SEQUENCED,
            session_token,
        }
    }

    /// Creates a dedicated unsequenced control prefix.
    #[inline]
    pub fn dedicated_unsequenced(magic: [u8; 4], subflag: u16) -> Self {
        Self::DedicatedUnsequenced { magic, subflag }
    }

    /// Returns the sequence counter if present.
    #[inline]
    pub fn sequence(&self) -> Option<u32> {
        match self {
            Self::Standalone { sequence, .. } => Some(*sequence),
            Self::DedicatedSequenced { sequence, .. } => Some(*sequence),
            Self::DedicatedUnsequenced { .. } => Some(0),
            Self::Raw(_) => None,
        }
    }

    /// Returns the transport subflag if present.
    #[inline]
    pub fn subflag(&self) -> Option<u16> {
        match self {
            Self::Standalone { subflag, .. } => Some(*subflag),
            Self::DedicatedSequenced { subflag, .. } => Some(*subflag),
            Self::DedicatedUnsequenced { subflag, .. } => Some(*subflag),
            Self::Raw(_) => None,
        }
    }

    /// Returns the optional 6-byte Seq 1 `?exudp=2` encrypted `PComNetConn` prefix slot.
    #[inline]
    pub fn session_token(&self) -> Option<&[u8; 6]> {
        match self {
            Self::DedicatedSequenced { session_token, .. } => session_token.as_ref(),
            _ => None,
        }
    }

    /// Serializes this prefix to its wire byte representation.
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Self::Standalone { sequence, subflag } => {
                let mut b = Vec::with_capacity(6);
                b.extend_from_slice(&sequence.to_le_bytes());
                b.extend_from_slice(&subflag.to_be_bytes());
                b
            }
            Self::DedicatedSequenced {
                sequence,
                subflag,
                session_token,
            } => {
                let mut b = Vec::with_capacity(if session_token.is_some() { 16 } else { 10 });
                b.extend_from_slice(&[0x01, 0x00, 0x00, 0x00]);
                b.extend_from_slice(&sequence.to_le_bytes());
                b.extend_from_slice(&subflag.to_be_bytes());
                if let Some(token) = session_token {
                    b.extend_from_slice(token);
                }
                b
            }
            Self::DedicatedUnsequenced { magic, subflag } => {
                let mut b = Vec::with_capacity(10);
                b.extend_from_slice(magic);
                b.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
                b.extend_from_slice(&subflag.to_be_bytes());
                b
            }
            Self::Raw(bytes) => bytes.clone(),
        }
    }

    /// Returns a borrowed or owned slice of bytes representing this prefix.
    #[inline]
    pub fn as_bytes(&self) -> std::borrow::Cow<'_, [u8]> {
        match self {
            Self::Raw(b) => std::borrow::Cow::Borrowed(b.as_slice()),
            _ => std::borrow::Cow::Owned(self.to_bytes()),
        }
    }

    /// Returns the byte length of this prefix on the wire.
    #[inline]
    pub fn len(&self) -> usize {
        match self {
            Self::Standalone { .. } => 6,
            Self::DedicatedSequenced { session_token, .. } => {
                if session_token.is_some() {
                    16
                } else {
                    10
                }
            }
            Self::DedicatedUnsequenced { .. } => 10,
            Self::Raw(bytes) => bytes.len(),
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for PcomPrefix {
    fn default() -> Self {
        Self::Standalone {
            sequence: 0,
            subflag: SUBFLAG_SEQUENCED,
        }
    }
}

impl From<[u8; PCOM_PREFIX_LEN]> for PcomPrefix {
    fn from(arr: [u8; PCOM_PREFIX_LEN]) -> Self {
        let sequence = u32::from_le_bytes(arr[0..4].try_into().unwrap());
        let subflag = u16::from_be_bytes(arr[4..6].try_into().unwrap());
        Self::Standalone { sequence, subflag }
    }
}

impl From<[u8; 10]> for PcomPrefix {
    fn from(arr: [u8; 10]) -> Self {
        let magic = [arr[0], arr[1], arr[2], arr[3]];
        let sequence = u32::from_le_bytes(arr[4..8].try_into().unwrap());
        let subflag = u16::from_be_bytes(arr[8..10].try_into().unwrap());
        if subflag == SUBFLAG_UNSEQUENCED || sequence == 0 {
            Self::DedicatedUnsequenced { magic, subflag }
        } else {
            Self::DedicatedSequenced {
                sequence,
                subflag,
                session_token: None,
            }
        }
    }
}

impl PartialEq<[u8; PCOM_PREFIX_LEN]> for PcomPrefix {
    fn eq(&self, other: &[u8; PCOM_PREFIX_LEN]) -> bool {
        self.to_bytes().as_slice() == other.as_slice()
    }
}

impl PartialEq<PcomPrefix> for [u8; PCOM_PREFIX_LEN] {
    fn eq(&self, other: &PcomPrefix) -> bool {
        self.as_slice() == other.to_bytes().as_slice()
    }
}

impl PartialEq<[u8; 10]> for PcomPrefix {
    fn eq(&self, other: &[u8; 10]) -> bool {
        self.to_bytes().as_slice() == other.as_slice()
    }
}

impl PartialEq<PcomPrefix> for [u8; 10] {
    fn eq(&self, other: &PcomPrefix) -> bool {
        self.as_slice() == other.to_bytes().as_slice()
    }
}

/// Dedicated server unsequenced control frame representations (`subflags == 0x0010`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DedicatedControlFrame {
    /// Client Hello (570 bytes) - Initial connection request
    ClientHello {
        magic: [u8; 4],
        connection_nonce: [u8; 6],
        sub_version: [u8; 6],
        descriptor_len: u16,
        ticket_payload: Vec<u8>,
        hmac: [u8; 32],
    },
    /// Server Challenge / Cookie Reply (46 bytes)
    ServerChallenge {
        magic: [u8; 4],
        handshake_flag: u8,
        client_cookie: [u8; 5],
        server_cookie: [u8; 6],
        challenge: [u8; 24],
    },
    /// Path MTU Discovery (PMTU) Probes (1440 bytes)
    PmtuProbe {
        magic: [u8; 4],
        probe_token: [u8; 6],
        probe_marker: [u8; 6],
        total_len: usize,
    },
    /// Handshake Completion (46 bytes)
    HandshakeComplete {
        magic: [u8; 4],
        handshake_flag: u8,
        session_tokens: [u8; 11],
        confirmation: [u8; 24],
    },
    /// Generic or unparsed unsequenced control frame
    Other {
        magic: [u8; 4],
        subflags: u16,
        payload: Vec<u8>,
    },
}

impl DedicatedControlFrame {
    /// Parses an unsequenced control frame from raw datagram bytes.
    pub fn parse(datagram: &[u8]) -> Option<Self> {
        if datagram.len() < 10 {
            return None;
        }
        let magic = [datagram[0], datagram[1], datagram[2], datagram[3]];
        let subflags = u16::from_be_bytes([datagram[8], datagram[9]]);
        if subflags != SUBFLAG_UNSEQUENCED {
            return None;
        }
        let payload = &datagram[10..];

        if datagram.len() == 570 {
            let mut connection_nonce = [0u8; 6];
            let mut sub_version = [0u8; 6];
            let mut hmac = [0u8; 32];
            connection_nonce.copy_from_slice(&payload[0..6]);
            sub_version.copy_from_slice(&payload[6..12]);
            let descriptor_len = u16::from_le_bytes(payload[12..14].try_into().unwrap());
            let ticket_end = 14 + (descriptor_len as usize).min(payload.len().saturating_sub(46));
            let ticket_payload = payload[14..ticket_end].to_vec();
            hmac.copy_from_slice(&datagram[538..570]);
            Some(Self::ClientHello {
                magic,
                connection_nonce,
                sub_version,
                descriptor_len,
                ticket_payload,
                hmac,
            })
        } else if datagram.len() == 46 {
            let handshake_flag = payload[0];
            if (handshake_flag & 0x05) == 0x05 {
                let mut client_cookie = [0u8; 5];
                let mut server_cookie = [0u8; 6];
                let mut challenge = [0u8; 24];
                client_cookie.copy_from_slice(&payload[1..6]);
                server_cookie.copy_from_slice(&payload[6..12]);
                challenge.copy_from_slice(&payload[12..36]);
                Some(Self::ServerChallenge {
                    magic,
                    handshake_flag,
                    client_cookie,
                    server_cookie,
                    challenge,
                })
            } else {
                let mut session_tokens = [0u8; 11];
                let mut confirmation = [0u8; 24];
                session_tokens.copy_from_slice(&payload[1..12]);
                confirmation.copy_from_slice(&payload[12..36]);
                Some(Self::HandshakeComplete {
                    magic,
                    handshake_flag,
                    session_tokens,
                    confirmation,
                })
            }
        } else if datagram.len() == 1440 {
            let mut probe_token = [0u8; 6];
            let mut probe_marker = [0u8; 6];
            probe_token.copy_from_slice(&payload[0..6]);
            probe_marker.copy_from_slice(&payload[6..12]);
            Some(Self::PmtuProbe {
                magic,
                probe_token,
                probe_marker,
                total_len: datagram.len(),
            })
        } else {
            Some(Self::Other {
                magic,
                subflags,
                payload: payload.to_vec(),
            })
        }
    }

    /// Serializes this unsequenced control frame into raw wire datagram bytes.
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::ClientHello {
                magic,
                connection_nonce,
                sub_version,
                descriptor_len,
                ticket_payload,
                hmac,
            } => {
                let mut buf = vec![0u8; 570];
                buf[0..4].copy_from_slice(magic);
                buf[4..8].copy_from_slice(&[0x00, 0x00, 0x00, 0x00]);
                buf[8..10].copy_from_slice(&SUBFLAG_UNSEQUENCED.to_be_bytes());
                buf[10..16].copy_from_slice(connection_nonce);
                buf[16..22].copy_from_slice(sub_version);
                buf[22..24].copy_from_slice(&descriptor_len.to_le_bytes());
                let t_len = ticket_payload.len().min(510);
                buf[24..24 + t_len].copy_from_slice(&ticket_payload[..t_len]);
                buf[534..538].copy_from_slice(&32u32.to_le_bytes());
                buf[538..570].copy_from_slice(hmac);
                buf
            }
            Self::ServerChallenge {
                magic,
                handshake_flag,
                client_cookie,
                server_cookie,
                challenge,
            } => {
                let mut buf = Vec::with_capacity(46);
                buf.extend_from_slice(magic);
                buf.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
                buf.extend_from_slice(&SUBFLAG_UNSEQUENCED.to_be_bytes());
                buf.push(*handshake_flag);
                buf.extend_from_slice(client_cookie);
                buf.extend_from_slice(server_cookie);
                buf.extend_from_slice(challenge);
                buf
            }
            Self::PmtuProbe {
                magic,
                probe_token,
                probe_marker,
                total_len,
            } => {
                let len = (*total_len).max(22);
                let mut buf = vec![0u8; len];
                buf[0..4].copy_from_slice(magic);
                buf[4..8].copy_from_slice(&[0x00, 0x00, 0x00, 0x00]);
                buf[8..10].copy_from_slice(&SUBFLAG_UNSEQUENCED.to_be_bytes());
                buf[10..16].copy_from_slice(probe_token);
                buf[16..22].copy_from_slice(probe_marker);
                buf
            }
            Self::HandshakeComplete {
                magic,
                handshake_flag,
                session_tokens,
                confirmation,
            } => {
                let mut buf = Vec::with_capacity(46);
                buf.extend_from_slice(magic);
                buf.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
                buf.extend_from_slice(&SUBFLAG_UNSEQUENCED.to_be_bytes());
                buf.push(*handshake_flag);
                buf.extend_from_slice(session_tokens);
                buf.extend_from_slice(confirmation);
                buf
            }
            Self::Other {
                magic,
                subflags,
                payload,
            } => {
                let mut buf = Vec::with_capacity(10 + payload.len());
                buf.extend_from_slice(magic);
                buf.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
                buf.extend_from_slice(&subflags.to_be_bytes());
                buf.extend_from_slice(payload);
                buf
            }
        }
    }
}
