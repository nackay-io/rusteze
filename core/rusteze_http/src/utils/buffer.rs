use std::io::{Read, Write};
use std::fmt;
use std::fmt::Debug;
use std::ops::{Index, Range, RangeFrom, RangeTo};
use std::io::ErrorKind;

use crate::parser::body::FieldBodyReadState;
// Implementer as_ref sur frozen et sliding puis l'utiliser
const MAX_REQUEST_SIZE: usize = 8192;
const BUFFER_SIZE: usize = 4096;
/// RFC 2046 -> MAX_BOUNDARY_LEN = 72bytes
/// MAX_INTERNAL_BUFFER >= MAX_REQUEST_SIZE + BUFFER_SIZE + delim.len()
const MAX_INTERNAL_BUFFER: usize = MAX_REQUEST_SIZE + BUFFER_SIZE * 2;

pub trait HttpRead: Debug {
    fn fill_exact(&mut self, to_read: usize) -> Result<usize, String>;
    fn fill_until(&mut self, delim: &[u8]) -> Result<usize, String>;
    fn stream_cursor(&self) -> usize;
    fn skip_quickly(&mut self, to_skip: usize) -> Result<(), String>;
    fn next_chunk(&mut self, remaining: usize) -> Result<(), String>;
    fn next_chunk_until(&mut self, delim: &[u8], keep_bound: usize) -> Result<FieldBodyReadState, String>;
    fn ensure_has_data(&mut self) -> Result<bool, String>;
    fn buf(&self) -> &SlidingBuf;
    fn buf_mut(&mut self) -> &mut SlidingBuf;
}

pub struct FrozenBuf {
    inner: Vec<u8>,
}

impl FrozenBuf {
    pub fn new() -> Self {
        Self {
            inner: Vec::with_capacity(MAX_REQUEST_SIZE),
        }
    }

    pub fn reload(&mut self, bytes: &[u8]) {
        self.inner.clear();
        self.inner.extend_from_slice(bytes);
    }

    pub fn as_str(&self) -> Result<&str, String> {
        str::from_utf8(&self.inner).map_err(|e| e.to_string())
    }
}

impl Default for FrozenBuf {
    fn default() -> Self {
        Self::new()
    }
}

pub struct SlidingBuf {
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

    // May return an error ?
    pub fn set_cursor(&mut self, value: usize) {
        self.cursor = std::cmp::min(value, self.len());
    }

    pub fn available(&self) -> usize {
        self.inner.len().saturating_sub(self.cursor)
    }

    pub fn advance(&mut self, steps: usize) {
        self.cursor = std::cmp::min(self.cursor + steps, self.len());
    }

    pub fn find(&self, needle: &[u8], start: usize) -> Option<usize> {
        self.inner.get(start..)?
            .windows(needle.len())
            .position(|window| window == needle)
            .map(|pos| pos + start)
    }

    pub fn take_bytes(&mut self, end: usize) -> Result<&[u8], String> {
        if self.cursor > end || end > self.inner.len() {
            return Err("Index de buffer invalide ou hors limites".to_string());
        }
        let bytes = &self.inner[self.cursor..end];
        self.cursor = end;
        Ok(bytes)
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

    pub fn read_from<R: Read>(&mut self, reader: &mut R, to_read: usize) -> std::io::Result<usize> {
        let old_len = self.inner.len();
        self.inner.resize(old_len + to_read, 0);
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

impl Index<Range<usize>> for SlidingBuf {
    type Output = [u8];

    fn index(&self, range: Range<usize>) -> &Self::Output {
        &self.inner[range]
    }
}

impl Index<RangeFrom<usize>> for SlidingBuf {
    type Output = [u8];

    fn index(&self, range: RangeFrom<usize>) -> &Self::Output {
        &self.inner[range]
    }
}

impl Index<RangeTo<usize>> for SlidingBuf {
    type Output = [u8];

    fn index(&self, range: RangeTo<usize>) -> &Self::Output {
        &self.inner[range]
    }
}

pub struct HttpReader<R> {
    pub reader: R,
    buf: SlidingBuf,
    total_bytes_read: usize,
}

impl<R> HttpReader<R> {
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            buf: SlidingBuf::with_capacity(MAX_REQUEST_SIZE),
            total_bytes_read: 0,
        }
    }
}

impl<R: Read> HttpReader<R> {
    fn feed(&mut self, to_read: usize) -> std::io::Result<usize> {
        let to_read = to_read.min(BUFFER_SIZE);
        let read = self.buf.read_from(&mut self.reader, to_read)?;
        self.total_bytes_read += read;
        Ok(read)
    }
}

impl<R: Write> HttpReader<R> {
    pub fn get_mut(&mut self) -> &mut R {
        &mut self.reader
    }
}

impl<R> Debug for HttpReader<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpReader")
            .field("reader", &"<dyn Read>")
            .field("bytes_processed", &self.buf.cursor())
            .field("data_len", &self.buf.len())
            .field(
                "unprocessed_preview",
                &String::from_utf8_lossy(&self.buf[self.buf.cursor()..]),
            )
            .field(
                "data_content",
                &String::from_utf8_lossy(&self.buf.inner),
            )
            .finish()
    }
}

impl<R: Read> HttpRead for HttpReader<R> {
    fn fill_exact(&mut self, to_read: usize) -> Result<usize, String> {
        let target = self.buf.cursor() + to_read;
        if target <= self.buf.len() {
            return Ok(target);
        } else if target > MAX_REQUEST_SIZE {
            return Err("Request too large".to_string());
        }

        let needed = target - self.buf.len();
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
        let mut start = self.buf.cursor();
        loop {
            if let Some(pos) = self.buf.find(&delim, start) {
                return Ok(pos + delim.len());
            }

            let current_len = self.buf.len();
            if current_len >= MAX_REQUEST_SIZE {
                return Err("Request too large".to_string());
            }

            start = current_len
                .saturating_sub(delim.len() - 1)
                .max(self.buf.cursor());

            match self.feed(BUFFER_SIZE) {
                Ok(0) => {
                    return Err("Stream ended before finding delimiter".to_string());
                },
                Ok(_) => {},
                Err(e) => return Err(e.to_string()),
            };
        }
    }

    fn stream_cursor(&self) -> usize {
        let unread_in_buffer = self.buf.len() - self.buf.cursor();
        self.total_bytes_read - unread_in_buffer
    }

    fn skip_quickly(&mut self, to_skip: usize) -> Result<(), String> {
        if to_skip == 0 {
            return Ok(());
        }

        let available = self.buf.len().saturating_sub(self.buf.cursor());
        if to_skip <= available {
            self.buf.advance(to_skip);
            self.buf.consume();
            return Ok(());
        }

        let remaining_to_read = to_skip - available;
        self.buf.set_cursor(self.buf.len());
        self.buf.consume();

        let end = self.fill_exact(remaining_to_read)?;
        self.buf.set_cursor(end);
        self.buf.consume();
        Ok(())
    }

    fn next_chunk(&mut self, remaining: usize) -> Result<(), String> {
        self.buf.consume();
        if self.buf.is_empty() {
            match self.feed(remaining) {
                Ok(0) => return Err("Stream ended unexpectedly before reading total bytes".to_string()),
                Ok(_) => {},
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(())
    }

    fn next_chunk_until(&mut self, delim: &[u8], headers_end: usize) -> Result<FieldBodyReadState, String> {
        if delim.is_empty() { return Err("Delimiter cannot be empty".to_string()); }
        if self.buf.cursor() > headers_end {
            self.buf.consume_window(headers_end);
            self.buf.set_cursor(headers_end);
        }
        loop {
            match self.buf.find(delim, self.buf.cursor()) {
                Some(pos) => {
                    return Ok(FieldBodyReadState::Complete(self.buf.cursor()..pos))
                }
                None => {
                    let upper_bound = self.buf.len().saturating_sub(delim.len() - 1);
                    if upper_bound <= self.buf.cursor() {
                        if self.buf.len() + BUFFER_SIZE > MAX_INTERNAL_BUFFER {
                            return Err("Internal buffer limit exceeded".to_string());
                        }

                        match self.feed(BUFFER_SIZE) {
                            Ok(0) => return Err("Stream ended unexpectedly before reading total bytes".to_string()),
                            Ok(_) => continue,
                            Err(e) => return Err(e.to_string()),
                        }
                    } else {
                        return Ok(FieldBodyReadState::Partial(self.buf.cursor()..upper_bound))
                    }
                }
            }
        }
    }

    fn ensure_has_data(&mut self) -> Result<bool, String> {
        if self.buf.cursor() < self.buf.len() {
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

    fn buf(&self) -> &SlidingBuf {
        &self.buf
    }
    fn buf_mut(&mut self) -> &mut SlidingBuf {
        &mut self.buf
    }
}