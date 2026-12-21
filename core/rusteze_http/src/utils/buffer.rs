use std::io::{Read, Write};
use std::fmt;
use std::ops::{Index, Range, RangeFrom, RangeTo};
use std::io::ErrorKind;

use crate::parser::body::FieldBodyReadState;
use crate::parser::error::HttpError;

const MAX_REQUEST_SIZE: usize = 8192;
const BUFFER_SIZE: usize = 4096;
/// RFC 2046 -> MAX_BOUNDARY_LEN = 72bytes
/// MAX_INTERNAL_BUFFER >= MAX_REQUEST_SIZE + BUFFER_SIZE + delim.len()
const MAX_INTERNAL_BUFFER: usize = MAX_REQUEST_SIZE + BUFFER_SIZE * 2;

pub trait HttpRead: fmt::Debug {
    fn fill_exact(&mut self, to_read: usize) -> Result<usize, HttpError>;
    fn fill_until(&mut self, delim: &[u8]) -> Result<usize, HttpError>;
    fn stream_cursor(&self) -> usize;
    fn discard(&mut self, to_skip: usize) -> Result<(), HttpError>;
    fn next_chunk(&mut self, remaining: usize) -> Result<(), HttpError>;
    fn next_chunk_until(&mut self, delim: &[u8], keep_bound: usize) -> Result<FieldBodyReadState, HttpError>;
    fn ensure_has_data(&mut self) -> Result<bool, HttpError>;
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

    pub fn as_str(&self) -> Result<&str, HttpError> {
        Ok(std::str::from_utf8(&self.inner)?)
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

    pub fn take_bytes(&mut self, end: usize) -> Result<&[u8], HttpError> {
        if self.cursor > end || end > self.inner.len() {
            return Err(HttpError::InvalidBufferState("Cursor or end out of bounds"));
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

impl<R> fmt::Debug for HttpReader<R> {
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
    fn fill_exact(&mut self, to_read: usize) -> Result<usize, HttpError> {
        let target = self.buf.cursor() + to_read;
        if target <= self.buf.len() {
            return Ok(target);
        } else if target > MAX_REQUEST_SIZE {
            return Err(HttpError::PayloadTooLarge);
        }

        let needed = target - self.buf.len();
        let mut total_read = 0;

        while total_read < needed {
            match self.feed(needed - total_read) {
                Ok(0) => {
                    return Err(HttpError::UnexpectedEof);
                }
                Ok(read) => {
                    total_read += read;
                }
                Err(e) => return Err(HttpError::Io(e)),
            }
        }

        Ok(target)
    }

    fn fill_until(&mut self, delim: &[u8]) -> Result<usize, HttpError> {
        if delim.is_empty() {
            return Err(HttpError::InvalidBufferState("Delimiter cannot be empty"))
        }
        let mut start = self.buf.cursor();
        loop {
            if let Some(pos) = self.buf.find(&delim, start) {
                return Ok(pos + delim.len());
            }

            let current_len = self.buf.len();
            if current_len >= MAX_REQUEST_SIZE {
                return Err(HttpError::PayloadTooLarge);
            }

            start = current_len
                .saturating_sub(delim.len() - 1)
                .max(self.buf.cursor());

            match self.feed(BUFFER_SIZE) {
                Ok(0) => {
                    return Err(HttpError::UnexpectedEof);
                },
                Ok(_) => {},
                Err(e) => return Err(HttpError::Io(e)),
            };
        }
    }

    fn stream_cursor(&self) -> usize {
        let unread_in_buffer = self.buf.len() - self.buf.cursor();
        self.total_bytes_read - unread_in_buffer
    }

    fn discard(&mut self, to_skip: usize) -> Result<(), HttpError> {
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

    fn next_chunk(&mut self, remaining: usize) -> Result<(), HttpError> {
        if remaining == 0 { return Ok(()); }
        self.buf.consume();
        if self.buf.is_empty() {
            match self.feed(remaining) {
                Ok(0) => return Err(HttpError::UnexpectedEof),
                Ok(_) => {},
                Err(e) => return Err(HttpError::Io(e)),
            }
        }
        Ok(())
    }

    fn next_chunk_until(&mut self, delim: &[u8], keep_bound: usize) -> Result<FieldBodyReadState, HttpError> {
        if self.buf.len() < keep_bound { return Err(HttpError::InvalidBufferState("Invalide parameters 'keep' is larger than the buffer"))}
        if delim.is_empty() { return Err(HttpError::InvalidBufferState("Delimiter cannot be empty")); }
        if self.buf.cursor() > keep_bound {
            self.buf.consume_window(keep_bound);
            self.buf.set_cursor(keep_bound);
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
                            return Err(HttpError::PayloadTooLarge);
                        }

                        match self.feed(BUFFER_SIZE) {
                            Ok(0) => return Err(HttpError::UnexpectedEof),
                            Ok(_) => continue,
                            Err(e) => return Err(HttpError::Io(e)),
                        }
                    } else {
                        return Ok(FieldBodyReadState::Partial(self.buf.cursor()..upper_bound))
                    }
                }
            }
        }
    }

    fn ensure_has_data(&mut self) -> Result<bool, HttpError> {
        if self.buf.cursor() < self.buf.len() {
            return Ok(true);
        }
        match self.feed(BUFFER_SIZE) {
            Ok(0) => Ok(false),
            Ok(_) => Ok(true),
            Err(e) => {
                match e.kind() {
                    ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted | ErrorKind::WouldBlock | ErrorKind::TimedOut => Ok(false),
                    _ => Err(HttpError::Io(e))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, Error, ErrorKind, Read};

    /// Simule un réseau capricieux : livre au maximum `chunk_size` octets par appel à `read()`.
    struct SlowReader {
        data: Vec<u8>,
        pos: usize,
        chunk_size: usize,
    }

    impl SlowReader {
        fn new(data: &[u8], chunk_size: usize) -> Self {
            Self {
                data: data.to_vec(),
                pos: 0,
                chunk_size,
            }
        }
    }

    impl Read for SlowReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let n = (self.data.len() - self.pos)
                .min(self.chunk_size)
                .min(buf.len());
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    /// Lecteur qui renvoie toujours une erreur I/O donnée.
    struct FailingReader(ErrorKind);

    impl Read for FailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            Err(Error::new(self.0, "simulated error"))
        }
    }

    #[test]
    fn test_frozen_buf_reload_and_utf8() {
        let mut fbuf = FrozenBuf::new();
        fbuf.reload(b"GET /hello HTTP/1.1");
        assert_eq!(fbuf.as_str().unwrap(), "GET /hello HTTP/1.1");

        // Reload avec des données plus courtes : ne doit pas garder d'anciens octets
        fbuf.reload(b"OK");
        assert_eq!(fbuf.as_str().unwrap(), "OK");

        // UTF-8 invalide
        fbuf.reload(&[0xff, 0xfe]);
        assert!(matches!(fbuf.as_str(), Err(HttpError::InvalidUtf8(_))));
    }

    #[test]
    fn test_sliding_buf_bounds_and_consume() {
        let mut sbuf = SlidingBuf::with_capacity(16);
        let mut reader = SlowReader::new(b"abcdef", 6);
        assert_eq!(sbuf.read_from(&mut reader, 6).unwrap(), 6);

        // Hors limites
        assert!(matches!(
            sbuf.take_bytes(10),
            Err(HttpError::InvalidBufferState(_))
        ));

        // Lecture partielle + consume
        assert_eq!(sbuf.take_bytes(2).unwrap(), b"ab");
        assert_eq!(sbuf.cursor(), 2);
        assert_eq!(sbuf.available(), 4);

        sbuf.consume();
        assert_eq!(sbuf.cursor(), 0);
        assert_eq!(sbuf.len(), 4);
        assert_eq!(&sbuf.take_bytes(sbuf.len()).unwrap(), b"cdef");
    }

    #[test]
    fn test_fill_exact_fragmented_1_byte() {
        let payload = b"0123456789ABCDEF";
        let mut hr = HttpReader::new(SlowReader::new(payload, 1));

        let end = hr.fill_exact(10).unwrap();
        assert_eq!(hr.buf_mut().take_bytes(end).unwrap(), b"0123456789");
        assert_eq!(hr.stream_cursor(), 10);

        let end = hr.fill_exact(6).unwrap();
        assert_eq!(hr.buf_mut().take_bytes(end).unwrap(), b"ABCDEF");
        assert_eq!(hr.stream_cursor(), 16);

        // EOF sur le suivant
        assert!(matches!(hr.fill_exact(1), Err(HttpError::UnexpectedEof)));
    }

    #[test]
    fn test_fill_exact_payload_too_large() {
        let payload = vec![b'a'; MAX_REQUEST_SIZE + 10];
        let mut hr = HttpReader::new(SlowReader::new(&payload, 512));

        assert!(matches!(
            hr.fill_exact(MAX_REQUEST_SIZE + 1),
            Err(HttpError::PayloadTooLarge)
        ));
    }

    #[test]
    fn test_fill_until_delimiter_split_across_reads() {
        // Délimiteur "\r\n\r\n" coupé octet par octet
        let payload = b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\nBODY";
        let mut hr = HttpReader::new(SlowReader::new(payload, 1));

        let end = hr.fill_until(b"\r\n\r\n").unwrap();
        assert_eq!(
            hr.buf_mut().take_bytes(end).unwrap(),
            b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n"
        );
        // "BODY" ne doit pas encore avoir été consommé
        assert_eq!(hr.stream_cursor(), payload.len() - 4);
    }

    #[test]
    fn test_fill_until_empty_delimiter_and_eof() {
        let mut hr = HttpReader::new(SlowReader::new(b"hello", 5));
        assert!(matches!(
            hr.fill_until(b""),
            Err(HttpError::InvalidBufferState(_))
        ));
        assert!(matches!(
            hr.fill_until(b"\r\n\r\n"),
            Err(HttpError::UnexpectedEof)
        ));
    }

    #[test]
    fn test_next_chunk_until_keeps_headers_window() {
        // Simule des headers (10 octets) suivis d'un body multipart fragmenté
        let headers = b"HEADERS123";
        let body = b"hello_world_long_content--BOUND";
        let mut payload = headers.to_vec();
        payload.extend_from_slice(body);

        let mut hr = HttpReader::new(SlowReader::new(&payload, 3));
        let headers_end = hr.fill_exact(headers.len()).unwrap();
        hr.buf_mut().set_cursor(headers_end);

        let mut collected = Vec::new();
        loop {
            match hr.next_chunk_until(b"--BOUND", headers_end).unwrap() {
                FieldBodyReadState::Partial(range) => {
                    collected.extend_from_slice(&hr.buf()[range.clone()]);
                    hr.buf_mut().set_cursor(range.end);
                }
                FieldBodyReadState::Complete(range) => {
                    collected.extend_from_slice(&hr.buf()[range.clone()]);
                    hr.buf_mut().set_cursor(range.end);
                    break;
                }
            }
        }

        // Les headers doivent toujours être intacts au début du buffer
        assert_eq!(&hr.buf()[..headers_end], headers);
        // Et tout le corps avant "--BOUND" a été reconstitué
        assert_eq!(collected, b"hello_world_long_content");
    }

    #[test]
    fn test_ensure_has_data_error_kinds() {
        let mut hr_reset = HttpReader::new(FailingReader(ErrorKind::ConnectionReset));
        assert_eq!(hr_reset.ensure_has_data().unwrap(), false);

        let mut hr_timeout = HttpReader::new(FailingReader(ErrorKind::TimedOut));
        assert_eq!(hr_timeout.ensure_has_data().unwrap(), false);

        let mut hr_fatal = HttpReader::new(FailingReader(ErrorKind::PermissionDenied));
        assert!(matches!(hr_fatal.ensure_has_data(), Err(HttpError::Io(_))));
    }

    #[test]
    fn test_skip_quickly_small_and_exact() {
        let payload = b"0123456789NEXT";
        let mut hr = HttpReader::new(SlowReader::new(payload, 2));

        hr.discard(10).unwrap();
        assert_eq!(hr.stream_cursor(), 10);

        let end = hr.fill_exact(4).unwrap();
        assert_eq!(hr.buf_mut().take_bytes(end).unwrap(), b"NEXT");
    }

    #[test]
    fn test_skip_quickly_larger_than_max_request_size() {
        // Ce test échouera tant que skip_quickly appelle fill_exact() en une seule fois !
        let mut payload = vec![b'x'; MAX_REQUEST_SIZE + 500];
        payload.extend_from_slice(b"END");
        let mut hr = HttpReader::new(SlowReader::new(&payload, 1024));

        assert!(matches!(
            hr.discard(MAX_REQUEST_SIZE + 500),
            Err(HttpError::PayloadTooLarge)
        ));
    }
}