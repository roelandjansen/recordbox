//! The mask rekordbox 6 and later put on the phrase section (PSSI) of files for the players.

const KEY: [u8; 19] = [0xCB, 0xE1, 0xEE, 0xFA, 0xE5, 0xEE, 0xAD, 0xEE, 0xE9, 0xD2, 0xE9, 0xEB, 0xE1, 0xE9, 0xF3, 0xE8, 0xE9, 0xF4, 0xE1];

/// XOR the data part of a PSSI section (everything after the entry count) with rekordbox 6's
/// mask. Applying it twice restores the original.
pub fn mask_section(section: &mut [u8]) {
    if section.len() < 18 || &section[..4] != b"PSSI" {
        return;
    }
    let n = u16::from_be_bytes([section[16], section[17]]);
    for (i, b) in section[18..].iter_mut().enumerate() {
        *b ^= KEY[i % KEY.len()].wrapping_add(n as u8);
    }
}

/// The mood field of an unmasked section is 1..=3; a masked one decodes to that range.
pub fn is_masked(section: &[u8]) -> bool {
    if section.len() < 20 {
        return false;
    }
    let mood = u16::from_be_bytes([section[18], section[19]]);
    !(1..=3).contains(&mood)
}
