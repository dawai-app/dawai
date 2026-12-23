//! Telling HE-AAC from plain AAC. `symphonia` only notices one of the three ways a file can say it.

pub const HE: &str = "HE-AAC";

/// Bits from the front of some bytes, as a number. None past the end.
fn bits(bytes: &[u8], from: usize, count: usize) -> Option<u32> {
    (from..from + count).try_fold(0, |sum, at| {
        let bit = bytes.get(at / 8)? >> (7 - at % 8) & 1;
        Some(sum << 1 | u32::from(bit))
    })
}

/// Whether the decoder's settings end with a note that there's a top half. Programs that don't know it pass over it.
pub fn says_he(settings: &[u8]) -> bool {
    let noted = || {
        // The sort of AAC, the rate, which is spelled out when it's not a usual one, the channels, and three more bits.
        let rate = if bits(settings, 5, 4)? == 15 { 28 } else { 4 };
        let note = 5 + rate + 4 + 3;
        // 5 is the top half. 29 is that and stereo made from one channel. Then whether it's used.
        let what = bits(settings, note + 11, 5)?;
        Some(
            bits(settings, note, 11)? == 0x2b7
                && matches!(what, 5 | 29)
                && bits(settings, note + 16, 1)? == 1,
        )
    };
    noted().unwrap_or(false)
}

/// Whether a packet seems to end with a top half. It's a filler, which starts with a 6 and its length in bytes, then a 13
/// or 14 that says what it is. A 7 and less than a byte of zeros close the packet. By chance about one in a hundred
/// others looks like this too.
pub fn carries_he(packet: &[u8]) -> bool {
    let end = packet.len() * 8;
    // The longest is 269 bytes.
    (end.saturating_sub(270 * 8 + 32)..end).any(|at| {
        let filler = || {
            if bits(packet, at, 3)? != 6 {
                return None;
            }
            let (length, inside) = match bits(packet, at + 3, 4)? {
                15 => (14 + bits(packet, at + 7, 8)?, at + 15),
                length => (length, at + 7),
            };
            let close = inside + 8 * length as usize;
            let left = end.checked_sub(close + 3)?;
            Some(
                length > 0
                    && matches!(bits(packet, inside, 4)?, 13 | 14)
                    && bits(packet, close, 3)? == 7
                    && left < 8
                    && bits(packet, close + 3, left)? == 0,
            )
        };
        filler().unwrap_or(false)
    })
}
