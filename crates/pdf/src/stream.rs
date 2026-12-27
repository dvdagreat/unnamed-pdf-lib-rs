use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use pdf_writer::{Chunk, Filter, Ref, Stream};

/// Starts a compressed stream. `compressed` must come from [`compress`].
pub(crate) fn compressed_stream<'a>(
    chunk: &'a mut Chunk,
    id: Ref,
    compressed: &'a [u8],
) -> Stream<'a> {
    let mut stream = chunk.stream(id, compressed);
    stream.filter(Filter::FlateDecode);
    stream
}

pub(crate) fn compress(data: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::with_capacity(data.len() / 2), Compression::default());
    // Writing to memory does not fail.
    let _ = encoder.write_all(data);
    encoder.finish().unwrap_or_default()
}
