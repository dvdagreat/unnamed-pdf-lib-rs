//! Builds an ICC version 4 profile for sRGB (IEC 61966-2-1).

const HEADER_LENGTH: usize = 128;
const TAG_COUNT_LENGTH: usize = 4;
const TAG_ENTRY_LENGTH: usize = 12;

const D50_WHITE: [f64; 3] = [0.9642, 1.0, 0.8249];
const RED: [f64; 3] = [0.436_065_7, 0.222_488_4, 0.013_916_0];
const GREEN: [f64; 3] = [0.385_147_1, 0.716_873_2, 0.097_076_4];
const BLUE: [f64; 3] = [0.143_066_4, 0.060_607_9, 0.714_096_1];

const D65_TO_D50: [f64; 9] = [
    1.047_885_9,
    0.022_918_7,
    -0.050_216_7,
    0.029_586_8,
    0.990_478_5,
    -0.017_059_3,
    -0.009_231_6,
    0.015_075_7,
    0.751_678_5,
];

/// The parameters g, a, b, c and d of the sRGB transfer curve.
const TRANSFER_CURVE: [f64; 5] = [2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045];
const CURVE_WITH_LINEAR_START: u16 = 3;

pub(crate) fn profile() -> Vec<u8> {
    let curve = parametric_curve(TRANSFER_CURVE);
    let tags = [
        (*b"desc", localized_text("sRGB")),
        (*b"cprt", localized_text("No copyright, use freely")),
        (*b"wtpt", xyz(D50_WHITE)),
        (*b"chad", fixed_array(D65_TO_D50)),
        (*b"rXYZ", xyz(RED)),
        (*b"gXYZ", xyz(GREEN)),
        (*b"bXYZ", xyz(BLUE)),
        (*b"rTRC", curve.clone()),
        (*b"gTRC", curve.clone()),
        (*b"bTRC", curve),
    ];
    assemble(&tags)
}

fn assemble(tags: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let data_start = HEADER_LENGTH + TAG_COUNT_LENGTH + tags.len() * TAG_ENTRY_LENGTH;
    let mut table = be_u32(tags.len()).to_vec();
    let mut data = Vec::new();

    for (signature, value) in tags {
        table.extend(signature);
        table.extend(be_u32(data_start + data.len()));
        table.extend(be_u32(value.len()));
        data.extend(value);
        data.resize(data.len().next_multiple_of(4), 0);
    }

    let mut profile = header(data_start + data.len());
    profile.extend(table);
    profile.extend(data);
    profile
}

fn header(profile_length: usize) -> Vec<u8> {
    const CREATED: [u16; 6] = [2026, 1, 1, 0, 0, 0];

    let mut header = Vec::with_capacity(HEADER_LENGTH);
    header.extend(be_u32(profile_length));
    header.extend([0; 4]);
    header.extend([4, 0x30, 0, 0]);
    header.extend(b"mntrRGB XYZ ");
    header.extend(CREATED.iter().flat_map(|part| part.to_be_bytes()));
    header.extend(b"acsp");
    header.extend([0; 28]);
    header.extend(D50_WHITE.iter().flat_map(|&value| fixed(value)));
    header.resize(HEADER_LENGTH, 0);
    header
}

fn localized_text(text: &str) -> Vec<u8> {
    const RECORD_COUNT: usize = 1;
    const RECORD_LENGTH: usize = 12;
    const TEXT_START: usize = 28;

    let encoded: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let mut value = b"mluc\0\0\0\0".to_vec();
    value.extend(be_u32(RECORD_COUNT));
    value.extend(be_u32(RECORD_LENGTH));
    value.extend(b"enUS");
    value.extend(be_u32(encoded.len()));
    value.extend(be_u32(TEXT_START));
    value.extend(encoded);
    value
}

fn xyz(values: [f64; 3]) -> Vec<u8> {
    let mut value = b"XYZ \0\0\0\0".to_vec();
    value.extend(values.iter().flat_map(|&component| fixed(component)));
    value
}

fn fixed_array(values: [f64; 9]) -> Vec<u8> {
    let mut value = b"sf32\0\0\0\0".to_vec();
    value.extend(values.iter().flat_map(|&component| fixed(component)));
    value
}

fn parametric_curve(parameters: [f64; 5]) -> Vec<u8> {
    let mut value = b"para\0\0\0\0".to_vec();
    value.extend(CURVE_WITH_LINEAR_START.to_be_bytes());
    value.extend([0; 2]);
    value.extend(parameters.iter().flat_map(|&parameter| fixed(parameter)));
    value
}

/// Signed fixed point with 16 fraction bits.
#[allow(clippy::cast_possible_truncation)]
fn fixed(value: f64) -> [u8; 4] {
    ((value * 65536.0).round() as i32).to_be_bytes()
}

#[allow(clippy::cast_possible_truncation)]
fn be_u32(value: usize) -> [u8; 4] {
    (value as u32).to_be_bytes()
}

#[cfg(test)]
mod tests {
    use xxhash_rust::xxh3::xxh3_64;

    /// `LittleCMS` shows random colors with this profile as in its own one for
    /// sRGB, with a difference of at most 1 of 255. Repeat that after a change.
    #[test]
    fn the_profile_is_the_one_that_was_checked() {
        let profile = super::profile();
        assert_eq!(profile.len(), 584);
        assert_eq!(xxh3_64(&profile), 0x700d_0812_b478_ba57);
    }
}
