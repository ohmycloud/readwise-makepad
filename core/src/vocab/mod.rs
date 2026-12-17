pub mod annotate;
pub mod dictionary;
pub mod fsrs;
pub mod lemma;
pub mod models;
mod queries;
pub mod reader_lexicon;

pub use queries::*;

pub(crate) fn parse_compressed_json<T: serde::de::DeserializeOwned>(
    compressed: &[u8],
) -> Result<T, serde_json::Error> {
    let decoder = flate2::read::DeflateDecoder::new(compressed);
    serde_json::from_reader(std::io::BufReader::new(decoder))
}
