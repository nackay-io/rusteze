use std::io::{Read, Write};
use std::fmt;
use std::fmt::Debug;
use std::ops::Range;
use std::io::ErrorKind;

use crate::parser::body::FieldBodyReadState;

const MAX_REQUEST_SIZE: usize = 8192;
const BUFFER_SIZE: usize = 4096;
// RFC 2046 -> MAX_BOUNDARY_LEN = 72bytes
// MAX_INTERNAL_BUFFER >= MAX_REQUEST_SIZE + BUFFER_SIZE + delim.len()
const MAX_INTERNAL_BUFFER: usize = MAX_REQUEST_SIZE + BUFFER_SIZE * 2;

pub struct FrozenBuf {
    data: Vec<u8>,
}

impl FrozenBuf {
    pub fn new() -> Self {
        Self {
            data: Vec::with_capacity(MAX_REQUEST_SIZE),
        }
    }

    pub fn reload(&mut self, bytes: &[u8]) {
        self.data.clear();
        self.data.extend_from_slice(bytes);
    }

    pub fn as_str(&self) -> Result<&str, String> {
        str::from_utf8(&self.data).map_err(|e| e.to_string())
    }
}

struct SlidingBuf {
    inner: Vec<u8>,
    cursor: usize,
}

impl SlidingBuf {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            inner: Vec::with_capacity(cap),
            cursor: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn available(&self) -> usize {
        self.inner.len().saturating_sub(self.cursor)
    }

    pub fn advance(&mut self, steps: usize) {
        self.cursor = (self.cursor + steps).min(self.inner.len());
    }

    pub fn find(&self, needle: &[u8], start: usize) -> Option<usize> {
        // todo enlever start et mettre cursor
        self.inner.get(start..)?
            .windows(needle.len())
            .position(|window| window == needle)
            .map(|pos| pos + start)
    }

    pub fn slice(&self, range: Range<usize>) -> &[u8] {
        &self.inner[range]
    }

    pub fn take_bytes(&mut self, end: usize) -> Result<&[u8], String> {
        if self.cursor > end || end > self.inner.len() {
            return Err("Index de buffer invalide ou hors limites".to_string());
        }
        let bytes = &self.inner[self.cursor..end];
        self.cursor = end;
        Ok(bytes)
    }

    pub fn take_str(&mut self, end: usize) -> Result<&str, String> {
        let bytes = self.take_bytes(end)?;
        std::str::from_utf8(bytes).map_err(|_| "Error while reading string".to_string())
    }

    pub fn consume(&mut self) {
        if self.cursor >= self.inner.len() {
            self.inner.clear();
        } else {
            self.inner.drain(..self.cursor);
        }
        self.cursor = 0;
    }

    pub fn consume_window(&mut self, from: usize) {
        if self.cursor > from {
            self.inner.drain(from..self.cursor);
            self.cursor = from;
        }
    }

    pub fn read_from<R: Read>(&mut self, reader: &mut R, max_bytes: usize) -> std::io::Result<usize> {
        let old_len = self.inner.len();
        self.inner.resize(old_len + max_bytes, 0);

        match reader.read(&mut self.inner[old_len..]) {
            Ok(read) => {
                self.inner.truncate(old_len + read);
                Ok(read)
            }
            Err(e) => {
                self.inner.truncate(old_len);
                Err(e)
            }
        }
    }
}

pub struct HttpBuffer<R> {
    pub reader: R,
    data: Vec<u8>,
    bytes_processed: usize,
    total_bytes_read: usize,
}

impl<R> Debug for HttpBuffer<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpBuffer")
            .field("reader", &"<dyn Read>")
            .field("bytes_processed", &self.bytes_processed)
            .field("data_len", &self.data.len())
            .field(
                "unprocessed_preview",
                &String::from_utf8_lossy(&self.data[self.bytes_processed..]),
            )
            .field(
                "data_content",
                &String::from_utf8_lossy(&self.data),
            )
            .finish()
    }
}

impl<R: Read> HttpBuffer<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            data: Vec::with_capacity(MAX_REQUEST_SIZE),
            bytes_processed: 0,
            total_bytes_read: 0,
        }
    }

    fn feed(&mut self, to_read: usize) -> Result<usize, std::io::Error> {
        let to_read = std::cmp::min(to_read, BUFFER_SIZE);
        let old_len = self.data.len();
        self.data.resize(old_len + to_read, 0);

        match self.reader.read(&mut self.data[old_len..]) {
            Ok(read) => {
                self.data.truncate(old_len + read);
                self.total_bytes_read += read;
                Ok(read)
            }
            Err(e) => {
                self.data.truncate(old_len);
                Err(e)
            }
        }
    }

    fn find_subsequence(&self, needle: &[u8], start: usize) -> Option<usize> {
        self.data[start..]
            .windows(needle.len())
            .position(|window| window == needle)
            .map(|pos| pos + start)
    }
}

pub trait HttpReader: Debug {
    fn fill_exact(&mut self, to_read: usize) -> Result<usize, String>;
    fn fill_until(&mut self, delim: &[u8]) -> Result<usize, String>;
    fn as_bytes(&mut self, end: usize) -> Result<&[u8], String>;
    fn as_str(&mut self, end: usize) -> Result<&str, String>;
    fn consume(&mut self);
    fn bytes_processed(&self) -> usize;
    fn go_forward(&mut self, steps: usize);
    fn stream_cursor(&self) -> usize;
    fn skip_quickly(&mut self, to_skip: usize) -> Result<(), String>;
    fn next_chunk(&mut self, remaining: usize) -> Result<(), String>;
    fn available(&self) -> usize;
    fn next_chunk_until(&mut self, delim: &[u8], keep_bound: usize) -> Result<FieldBodyReadState, String>;
    fn slice(&self, range: Range<usize>) -> &[u8];
    fn ensure_has_data(&mut self) -> Result<bool, String>;
}

impl<R: Read> HttpReader for HttpBuffer<R> {
    fn fill_exact(&mut self, to_read: usize) -> Result<usize, String> {
        let target = self.bytes_processed + to_read;
        if target <= self.data.len() {
            return Ok(target);
        } else if target > MAX_REQUEST_SIZE {
            return Err("Request too large".to_string());
        }

        let needed = target - self.data.len();
        let mut total_read = 0;

        while total_read < needed {
            match self.feed(needed - total_read) {
                Ok(0) => {
                    return Err("Stream ended unexpectedly before reading total bytes".to_string());
                }
                Ok(read) => {
                    total_read += read;
                }
                Err(e) => return Err(e.to_string()),
            }
        }

        Ok(target)
    }

    fn fill_until(&mut self, delim: &[u8]) -> Result<usize, String> {
        if delim.is_empty() {
            return Err("Delimiter cannot be empty".to_string())
        }
        let mut start = self.bytes_processed;
        loop {
            if let Some(pos) = self.find_subsequence(&delim, start) {
                return Ok(pos + delim.len());
            }

            let current_len = self.data.len();
            if current_len >= MAX_REQUEST_SIZE{
                return Err("Request too large".to_string());
            }

            start = current_len
                .saturating_sub(delim.len() - 1)
                .max(self.bytes_processed);

            match self.feed(BUFFER_SIZE) {
                Ok(0) => {
                    return Err("Stream ended before finding delimiter".to_string());
                },
                Ok(_) => {},
                Err(e) => return Err(e.to_string()),
            };
        }
    }

    fn as_bytes(&mut self, end: usize) -> Result<&[u8], String> {
        if self.bytes_processed > end || end > self.data.len() {
            return Err("Index de buffer invalide ou hors limites".to_string());
        }

        let bytes = &self.data[self.bytes_processed..end];
        self.bytes_processed = end;
        Ok(bytes)
    }

    fn as_str(&mut self, end: usize) -> Result<&str, String> {
        if self.bytes_processed > end || end > self.data.len() {
            return Err("Index de buffer invalide ou hors limites".to_string());
        }

        let raw = str::from_utf8(&self.data[self.bytes_processed..end])
            .map_err(|_| "Error while reading string".to_string())?;
        self.bytes_processed = end;
        Ok(raw)
    }

    fn consume(&mut self) {
        if self.bytes_processed >= self.data.len() {
            self.data.clear();
        } else {
            self.data.drain(..self.bytes_processed);
        }
        self.bytes_processed = 0;
    }

    fn bytes_processed(&self) -> usize {
        self.bytes_processed
    }

    fn go_forward(&mut self, steps: usize) {
        self.bytes_processed = std::cmp::min(self.bytes_processed + steps, self.data.len());
    }
    fn stream_cursor(&self) -> usize {
        let unread_in_buffer = self.data.len() - self.bytes_processed;
        self.total_bytes_read - unread_in_buffer
    }

    fn skip_quickly(&mut self, to_skip: usize) -> Result<(), String> {
        if to_skip == 0 {
            return Ok(());
        }

        let available = self.data.len() - self.bytes_processed;
        if to_skip <= available {
            self.bytes_processed += to_skip;
            self.consume();
            return Ok(());
        }

        let remaining_to_read = to_skip - available;
        self.bytes_processed = self.data.len();
        self.consume();

        let end = self.fill_exact(remaining_to_read)?;
        self.bytes_processed = end;
        self.consume();
        Ok(())
    }

    fn next_chunk(&mut self, remaining: usize) -> Result<(), String> {
        self.consume();
        if self.data.is_empty() {
            match self.feed(remaining) {
                Ok(0) => return Err("Stream ended unexpectedly before reading total bytes".to_string()),
                Ok(_) => {},
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(())
    }

    fn available(&self) -> usize {
        self.data.len().saturating_sub(self.bytes_processed)
    }

    fn next_chunk_until(&mut self, delim: &[u8], headers_end: usize) -> Result<FieldBodyReadState, String> {
        if delim.is_empty() { return Err("Delimiter cannot be empty".to_string()); }
        if self.bytes_processed > headers_end {
            self.data.drain(headers_end..self.bytes_processed);
            self.bytes_processed = headers_end;
        }
        loop {
            match self.find_subsequence(delim, self.bytes_processed) {
                Some(pos) => {
                    return Ok(FieldBodyReadState::Complete(self.bytes_processed..pos))
                }
                None => {
                    let upper_bound = self.data.len().saturating_sub(delim.len()-1);
                    if upper_bound <= self.bytes_processed {

                        if self.data.len() + BUFFER_SIZE > MAX_INTERNAL_BUFFER {
                            return Err("Internal buffer limit exceeded".to_string());
                        }

                        match self.feed(BUFFER_SIZE) {
                            Ok(0) => return Err("Stream ended unexpectedly before reading total bytes".to_string()),
                            Ok(_) => continue,
                            Err(e) => return Err(e.to_string()),
                        }

                    } else {
                        return Ok(FieldBodyReadState::Partial(self.bytes_processed..upper_bound))
                    }
                }
            }
        }
    }

    fn slice(&self, range: Range<usize>) -> &[u8] {
        &self.data[range]
    }

    fn ensure_has_data(&mut self) -> Result<bool, String> {
        if self.bytes_processed < self.data.len() {
            return Ok(true);
        }
        match self.feed(BUFFER_SIZE) {
            Ok(0) => Ok(false),
            Ok(_) => Ok(true),
            Err(e) => {
                match e.kind() {
                    ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::WouldBlock | ErrorKind::TimedOut => Ok(false),
                    _ => Err(e.to_string())
                }
            }
        }
    }
}

impl<R: Write> HttpBuffer<R> {
    pub fn get_mut(&mut self) -> &mut R {
        &mut self.reader
    }
}