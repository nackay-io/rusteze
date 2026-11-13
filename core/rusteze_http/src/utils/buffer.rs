use std::io::{Read};

const MAX_REQUEST_SIZE: usize = 8192;
const BUFFER_SIZE: usize = 4096;

pub struct HttpBuffer<R: Read> {
    reader: R,
    data: Vec<u8>,
    bytes_processed: usize,
}

impl <R: Read> HttpBuffer<R> {
    // Crée un nouveau buffer pré-alloué (ex: 8 Ko)
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            data: Vec::with_capacity(MAX_REQUEST_SIZE),
            bytes_processed: 0,
        }
    }

    fn feed(&mut self, to_read: usize) -> Result<usize, String> {
        let to_read = std::cmp::min(to_read, BUFFER_SIZE);
        let mut chunk = [0u8; BUFFER_SIZE];

        let read = self.reader.read(&mut chunk[..to_read])
            .map_err(|_| "Error while reading")?;
        if read > 0 {
            self.data.extend_from_slice(&chunk[..read]);
        }
        Ok(read)
    }

    fn find_subsequence(&self, needle: &[u8], start: usize) -> Option<usize> {
        self.data[start..].windows(needle.len()).position(|window| window == needle).map(|pos| pos + start)
    }

    pub fn fill_exact(&mut self, to_read: usize) -> Result<(), String> {
        if to_read + self.data.len() >= MAX_REQUEST_SIZE {
            return Err("Request too large".to_string());
        }
        let mut needed = to_read;
        let mut readed = 0;
        while readed < to_read {
            match self.feed(needed) {
                Ok(0) => {
                    return Err("Stream ended unexpectedly before reading total bytes".to_string())
                }
                Ok(read) => {
                    needed -= read;
                    readed += read;
                    continue;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    pub fn fill_until(&mut self, delim: &[u8]) -> Result<usize, String> {
        loop {
            let current_len = self.data.len();

            if current_len + BUFFER_SIZE >= MAX_REQUEST_SIZE{
                return Err("Request too large".to_string());
            }
            match self.feed(BUFFER_SIZE) {
                Ok(0) => return Err("Stream ended before find out the needle".to_string()),
                Ok(n) => {},
                Err(e) => return Err(e.to_string()),
            };

            let start = current_len.checked_sub(delim.len()).unwrap_or(0);

            if let Some(pos) = self.find_subsequence(&delim, start) {
                let end_pos = pos + delim.len();
                return Ok(end_pos);
            }
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }


}