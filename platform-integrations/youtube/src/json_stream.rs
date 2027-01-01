//! Розбирає масив JSON, який надходить частинами: `[{…},\n{…}`.

use serde_json::Value;

use crate::{Error, Result};

const MAX_BUFFER: usize = 16 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct JsonStream {
    buffer: Vec<u8>,
}

impl JsonStream {
    /// Повертає всі об'єкти, які вже надійшли повністю.
    pub fn push(&mut self, chunk: &[u8]) -> Result<Vec<Value>> {
        self.buffer.extend_from_slice(chunk);
        let mut values = Vec::new();
        loop {
            let separator = |b: &u8| b.is_ascii_whitespace() || b"[,]".contains(b);
            let skip = self.buffer.iter().take_while(|b| separator(b)).count();
            self.buffer.drain(..skip);
            let mut parser = serde_json::Deserializer::from_slice(&self.buffer).into_iter();
            let next = parser.next();
            let used = parser.byte_offset();
            match next {
                Some(Ok(value)) => values.push(value),
                Some(Err(error)) if !error.is_eof() => {
                    return Err(Error::Protocol(error.to_string()));
                }
                _ if self.buffer.len() > MAX_BUFFER => {
                    return Err(Error::Protocol("answer is too large".into()));
                }
                _ => return Ok(values),
            }
            self.buffer.drain(..used);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_are_found_at_any_split() {
        let text = "[{\"a\":\"дві ] , [ {\"}\n,\n{\"b\":[1,2]}]".as_bytes();
        for size in 1..text.len() {
            let mut stream = JsonStream::default();
            let found: Vec<_> =
                text.chunks(size).flat_map(|part| stream.push(part).unwrap()).collect();
            assert_eq!(found.len(), 2, "chunk size {size}");
            assert_eq!(found[1]["b"][1], 2);
        }
    }

    #[test]
    fn rubbish_is_an_error() {
        assert!(JsonStream::default().push(b"<html>").is_err());
    }
}
