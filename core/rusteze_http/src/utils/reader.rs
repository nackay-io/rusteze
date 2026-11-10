use std::io::{Read, Write};

const BUFFER_SIZE: usize = 4096;

pub struct DynBuf<R: Read> {
    reader: R,
    pub buf: Vec<u8>,
    bytes_processed: usize,
}

impl <R: Read> DynBuf<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            buf: Vec::new(),
            bytes_processed: 0,
        }
    }

    fn feed(&mut self, to_read: usize) -> std::io::Result<usize> {
        let to_read = std::cmp::min(to_read, BUFFER_SIZE);
        let mut chunk = vec![0u8; to_read];
        let read = self.reader.read(&mut chunk)?;

        if read > 0 {
            self.buf.extend_from_slice(&chunk[..read]);
        }
        Ok(read)
    }

    fn consume(&mut self, n: usize) {
        self.buf.drain(..n);
        self.bytes_processed += n;
    }

    fn find_subsequence(&self, needle: &[u8]) -> Option<usize> {
        self.buf.windows(needle.len()).position(|window| window == needle)
    }

    pub fn processed(&self) -> usize { self.bytes_processed }

    pub fn reset(&mut self) { self.bytes_processed = 0; }

    pub fn read_exact(&mut self, to_read: usize) -> Result<Vec<u8>, String> {
        let mut needed = to_read;
        while self.buf.len() < to_read {
            match self.feed(needed) {
                Ok(0) => {
                    return Err("Stream ended unexpectedly before reading total bytes".to_string())
                }
                Ok(read) => {
                    needed -= read;
                    continue
                }
                Err(e) => return Err(format!("Error while reading: {}", e)),
            }
        }
        let bytes = self.buf[..to_read].to_vec();
        self.consume(to_read);
        Ok(bytes)
    }

    pub fn read_until(&mut self, delim: &[u8], to_read: Option<usize>) -> Result<Vec<u8>, String> {
        if delim.is_empty() {
            return Err("Delimiter cannot be empty".to_string())
        }
        loop {
            if let Some(pos) = self.find_subsequence(delim) {
                let end_pos = pos + delim.len();
                let bytes = self.buf[..pos].to_vec();

                self.consume(end_pos);
                return Ok(bytes)
            }

            match self.feed(to_read.unwrap_or(BUFFER_SIZE)) {
                Ok(0) => {
                    return Err("Stream ended unexpectedly before the delimiter was found".to_string())
                }
                Ok(_) => {
                    continue
                }
                Err(e) => {
                    return Err(format!("Network error while reading {}", e))
                }
            }
        }
    }

    pub fn write_until<T: Write>(&mut self, delim: &[u8], output: &mut T, to_read: Option<usize>) -> Result<(), String> {
        if delim.is_empty() {
            return Err("Delimiter cannot be empty".to_string())
        }
        loop {
            if let Some(pos) = self.find_subsequence(delim) {
                output.write_all(&self.buf[..pos])
                    .map_err(|e| format!("Cannot to write data {}", e))?;
                self.consume(pos + delim.len());
                return Ok(())
            }

            let safe_limit = delim.len() -1;
            if self.buf.len() > safe_limit {
                let byte_to_write = self.buf.len() - safe_limit;
                output.write_all(&self.buf[..byte_to_write])
                    .map_err(|e| format!("Failed to write data {}", e))?;

                self.consume(byte_to_write);
            }

            match self.feed(to_read.unwrap_or(BUFFER_SIZE)) {
                Ok(0) => {
                    return Err("Stream ended unexpectedly before the delimiter was found".to_string())
                }
                Ok(_) => {
                    continue
                }
                Err(e) => {
                    return Err(format!("Network error while writing {}", e))
                }
            }
        }
    }
}