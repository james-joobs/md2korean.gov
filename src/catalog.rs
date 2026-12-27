use anyhow::Result;
use serde::de::DeserializeOwned;
use std::io::Read;
pub fn unpack<T: DeserializeOwned>(data: &[u8]) -> Result<T> {
    let mut json = Vec::with_capacity(data.len() * 6);
    flate2::read::DeflateDecoder::new(data).read_to_end(&mut json)?;
    Ok(serde_json::from_slice(&json)?)
}
