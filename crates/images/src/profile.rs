/// An ICC color profile that says how the colors of an image should look.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorProfile(Vec<u8>);

impl ColorProfile {
    /// Accepts only profiles that PDF/A-2 allows. Others are ignored, and the
    /// image is shown as sRGB.
    pub(crate) fn new(bytes: Vec<u8>, channels: usize) -> Option<Self> {
        const HEADER_LENGTH: usize = 128;
        const NEWEST_MAJOR_VERSION: u8 = 4;

        let header = bytes.get(..HEADER_LENGTH)?;
        let length = u32::from_be_bytes(header[..4].try_into().ok()?);
        let color_space: &[u8] = if channels == 1 { b"GRAY" } else { b"RGB " };
        let is_usable = usize::try_from(length).is_ok_and(|length| length == bytes.len())
            && header[8] <= NEWEST_MAJOR_VERSION
            && [b"scnr", b"mntr", b"prtr", b"spac"].contains(&&header[12..16].try_into().ok()?)
            && &header[16..20] == color_space
            && &header[36..40] == b"acsp";
        is_usable.then_some(Self(bytes))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}
