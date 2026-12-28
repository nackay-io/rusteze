use std::io::{Read, Write};
use std::ops::{Range};

use crate::{ContentType, HttpReader};
use crate::parser::error::{HttpError, MultipartError};
use crate::parser::headers::{HeaderName, Headers};
use crate::utils::buffer::HttpRead;
use crate::parser::HttpTokens;

pub trait BodyReader {
    fn next_chunk(&mut self) -> Result<Option<&[u8]>, HttpError>;
    fn write_to(&mut self, output: &mut dyn Write) -> Result<usize, HttpError> {
        let mut total_written = 0;
        while let Some(chunk) = self.next_chunk()? {
            output
                .write_all(chunk)
                .map_err(|e| HttpError::Io(e))?;
            total_written += chunk.len();
        }
        Ok(total_written)
    }

    fn text(&mut self) -> Result<String, HttpError> {
        let mut bytes = Vec::new();
        self.write_to(&mut bytes)?;
        Ok(String::from_utf8(bytes)?)
    }
}

#[derive(Debug)]
pub enum RequestBody<'a> {
    Multipart(Multipart<'a>),
    Bytes(BodyBytes<'a>),
    Stream(BodyStream<'a>),
    Empty,
}

impl<'a> RequestBody<'a> {
    pub fn parse<R: Read>(buffer: &'a mut HttpReader<R>, length: usize, content: ContentType) -> Result<Self, HttpError> {
        if length == 0 {
            return Ok(RequestBody::Empty)
        }
        let body_start = buffer.stream_cursor();
        let body_end = body_start + length;
        match content {
            ContentType::MultipartFormData(boundary) => {
                Ok(RequestBody::Multipart(Multipart::new(buffer, boundary, body_end)))
            }
            _ => {
                let end = match buffer.fill_exact(length) {
                    Ok(end) => end,
                    Err(HttpError::PayloadTooLarge) => {
                        return Ok(RequestBody::Stream(BodyStream::new(buffer, body_end)));
                    }
                    Err(e) => return Err(e),
                };
                Ok(RequestBody::Bytes(BodyBytes::new(buffer.buf_mut().take_bytes(end)?)))
            }
        }
    }

    pub fn as_reader(&mut self) -> Option<&mut dyn BodyReader> {
        match self {
            RequestBody::Bytes(b) => Some(b),
            RequestBody::Stream(s) => Some(s),
            _ => None,
        }
    }

    pub fn drain(&mut self) -> Result<(), HttpError> {
        match self {
            Self::Multipart(m) => m.drain(),
            Self::Stream(s) => s.drain(),
            _ => Ok(()),
        }
    }
}

#[derive(Debug)]
pub struct BodyBytes<'a> {
    data: &'a [u8],
    cursor: usize,
}

impl<'a> BodyBytes<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, cursor: 0 }
    }
}

impl<'a> BodyReader for BodyBytes<'a> {
    fn next_chunk(&mut self) -> Result<Option<&[u8]>, HttpError> {
        if self.cursor >= self.data.len() {
            return Ok(None);
        }
        let chunk = &self.data[self.cursor..];
        self.cursor = self.data.len();
        Ok(Some(chunk))
    }
}

#[derive(Debug)]
pub struct BodyStream<'a> {
    reader: &'a mut dyn HttpRead,
    end: usize
}

impl<'a> BodyStream<'a> {
    pub fn new<R: Read>(buffer: &'a mut HttpReader<R>, end: usize) -> Self {
        Self { reader: buffer, end }
    }

    pub fn remaining(&self) -> usize {
        self.end.saturating_sub(self.reader.stream_cursor())
    }

    pub fn drain(&mut self) -> Result<(), HttpError> {
        self.reader.discard(self.remaining())
    }
}

impl<'a> BodyReader for BodyStream<'a> {
    fn next_chunk(&mut self) -> Result<Option<&[u8]>, HttpError> {
        let rem = self.remaining();
        if rem == 0 {
            return Ok(None);
        }
        self.reader.next_chunk(rem)?;
        // As an additional safety measure, never return more than 'rem'
        let chunk_len = std::cmp::min(self.reader.buf().available(), rem);
        let end = self.reader.buf().cursor() + chunk_len;
        Ok(Some(self.reader.buf_mut().take_bytes(end)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Boundary {
    buf: [u8; Self::MAX_MARKER_LEN],
    len: u8,
}

impl Boundary {
    pub const BOUNDARY_PARAM: &'static str = "boundary";
    const MAX_BOUNDARY_LEN: usize = 70;
    const MAX_MARKER_LEN: usize = HttpTokens::MULTIPART_MARKER_PREFIX.len() + Self::MAX_BOUNDARY_LEN + HttpTokens::CRLF.len();

    fn new(buf: [u8; Self::MAX_MARKER_LEN], len: u8) -> Self{
        Self {
            buf,
            len,
        }
    }
    pub fn from_bytes(raw: &[u8]) -> Result<Self, HttpError> {
        let trimmed = raw.trim_ascii();
        let unquoted = Boundary::unquote(trimmed);

        Boundary::check_len(unquoted)?;
        Boundary::check_chars(unquoted)?;

        let mut buf = [0u8; Self::MAX_MARKER_LEN];
        let total_len = Boundary::format(&mut buf, unquoted);

        Ok(Boundary::new(buf, total_len as u8))
    }

    fn unquote(raw: &[u8]) -> &[u8] {
        match raw {
            [b'"', inner @ .., b'"'] => inner,
            _ => raw,
        }
    }

    fn format(buf: &mut [u8; Self::MAX_MARKER_LEN], boundary: &[u8]) ->  usize {
        let boundary_end = HttpTokens::MULTIPART_MARKER_PREFIX.len() + boundary.len();
        let total_len = boundary_end + HttpTokens::CRLF.len();
        buf[..HttpTokens::MULTIPART_MARKER_PREFIX.len()].copy_from_slice(HttpTokens::MULTIPART_MARKER_PREFIX);
        buf[HttpTokens::MULTIPART_MARKER_PREFIX.len()..boundary_end].copy_from_slice(boundary);
        buf[boundary_end..total_len].copy_from_slice(HttpTokens::CRLF);
        total_len
    }

    fn check_len(buf: &[u8]) -> Result<(), MultipartError> {
        if buf.is_empty() || buf.len() > Self::MAX_BOUNDARY_LEN {
            return Err(MultipartError::InvalidBoundary("boundary too long"));
        }
        Ok(())
    }

    fn check_chars(buf: &[u8]) -> Result<(), MultipartError> {
        // RFC 2046 : caractères ASCII imprimables uniquement (0x21..=0x7E) ou espace interne
        let valid = buf.iter().all(|&b| b.is_ascii_graphic() || b == b' ')
            && !buf.ends_with(b" ");
        if !valid {
            return Err(MultipartError::InvalidBoundary("invalid chars in the boundary"));
        }
        Ok(())
    }

    pub fn as_start_marker(&self) -> &[u8] {
        &self.buf[HttpTokens::CRLF.len()..self.len as usize]
    }

    pub fn as_marker(&self) -> &[u8] {
        &self.buf[..self.len as usize - HttpTokens::CRLF.len()]
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[HttpTokens::MULTIPART_MARKER_PREFIX.len()..self.len as usize - HttpTokens::CRLF.len()]
    }

    pub fn as_str(&self) -> &str {
        // Already by 'check_chars'
        std::str::from_utf8(self.as_bytes()).unwrap()
    }
}

#[derive(Debug)]
pub struct Multipart<'a> {
    reader: &'a mut dyn HttpRead,
    boundary: Boundary,
    state: MultipartReadState,
    end: usize
}

#[derive(Debug)]
enum MultipartReadState {
    Start,
    Core,
    Finished,
    Aborted,
}

impl<'a> Multipart<'a> {
    pub fn new<R: Read>(buffer: &'a mut HttpReader<R>, boundary: Boundary, body_end: usize) -> Self {
        Self {
            reader: buffer,
            boundary,
            state: MultipartReadState::Start,
            end: body_end
        }
    }

    pub fn next_field<'f>(&'f mut self) -> Result<Option<MultipartField<'f, 'a>>, HttpError> {
        match self.state {
            MultipartReadState::Finished => {
                return Ok(None);
            }
            MultipartReadState::Aborted => {
                return Err(HttpError::Multipart(MultipartError::Aborted));
            }
            MultipartReadState::Start => {
                self.reader.buf_mut().consume();

                let end = self.reader.fill_until(self.boundary.as_start_marker())?;
                self.reader.buf_mut().set_cursor(end);
                self.check_bounds()?;

                self.state = MultipartReadState::Core;
            }
            MultipartReadState::Core => {
                let marker_end = self.reader.fill_exact(self.boundary.as_marker().len())?;
                self.reader.buf_mut().set_cursor(marker_end);

                let suffix_end = self.reader.fill_exact(2)?;
                let suffix = self.reader.buf_mut().take_bytes(suffix_end)?;
                let is_finished = suffix == HttpTokens::BOUNDARY_PREFIX;
                let not_crlf = suffix != HttpTokens::CRLF;

                self.check_bounds()?;

                if is_finished {
                    self.state = MultipartReadState::Finished;
                    self.reader.buf_mut().consume();
                    return Ok(None);
                } else if not_crlf {
                    self.state = MultipartReadState::Aborted;
                    return Err(HttpError::BadRequest("Invalid boundary suffix"))
                }
            }
        }
        self.reader.buf_mut().consume();

        let headers_end = self.reader.fill_until(HttpTokens::HEADER_END)?;

        self.reader.buf_mut().set_cursor(headers_end);
        self.check_bounds()?;

        Ok(Some(MultipartField::new(self, headers_end)?))
    }

    // attention au .is_empty dans segments
    fn parse_field_name(&self, headers_end: usize) -> Result<Range<usize>, HttpError> {
        // As RFC 7578 specify that 'name' param is mandatory
        let raw_headers = std::str::from_utf8(&self.reader.buf()[..headers_end])?;
        let field_headers = Headers::new(raw_headers);

        let disposition = field_headers
            .get(HeaderName::CONTENT_DISPOSITION)
            .ok_or(HttpError::BadRequest("Missing Content-Disposition header"))?;

        if disposition.value() != "form-data" {
            return Err(HttpError::BadRequest("Disposition isn't 'form-data'"));
        }

        let name_range = disposition
            .param_range_from(MultipartField::NAME_PARAM, raw_headers)
            .ok_or(HttpError::BadRequest("Missing 'name' attribute in Content-Disposition"))?;

        if name_range.is_empty() {
            return Err(HttpError::BadRequest("Param name cannot be empty"));
        }

        Ok(name_range)
    }

    fn ensure_within_bounds(&mut self, needed: usize) -> Result<(), HttpError> {
        if needed > self.remaining() {
            return Err(self.abort(MultipartError::ExceededContentLength));
        }
        Ok(())
    }

    fn check_bounds(&mut self) -> Result<(), HttpError> {
        if self.reader.stream_cursor() > self.end {
            return Err(self.abort(MultipartError::ExceededContentLength));
        }
        Ok(())
    }

    pub fn drain(&mut self) -> Result<(), HttpError> {
        match self.state {
            MultipartReadState::Aborted => {
                Err(HttpError::Multipart(MultipartError::Aborted))
            }
            _ => {
                self.reader.discard(self.remaining())
            }
        }
    }

    fn abort(&mut self, err: MultipartError) -> HttpError {
        self.state = MultipartReadState::Aborted;
        HttpError::Multipart(err)
    }

    pub fn remaining(&self) -> usize {
        self.end.saturating_sub(self.reader.stream_cursor())
    }
}

pub enum FieldBodyReadState {
    Complete(Range<usize>),
    Partial(Range<usize>),
}

#[derive(Debug)]
pub struct MultipartField<'f, 'a> {
    multi: &'f mut Multipart<'a>,
    name_range: Range<usize>,
    headers_end: usize,
    consumed: bool,
}

impl<'f, 'a> MultipartField<'f, 'a> {
    const MAX_FIELD_SKIP_BYTES: usize = 64 * 1024;
    const FILENAME_PARAM: &'static str = "filename";
    const NAME_PARAM: &'static str = "name";

    fn new(multi: &'f mut Multipart<'a>, headers_end: usize) -> Result<MultipartField<'f, 'a>, HttpError> {
        let name_range = multi.parse_field_name(headers_end).inspect_err(|_| multi.state = MultipartReadState::Aborted)?;
        Ok(MultipartField {
            multi,
            name_range,
            headers_end,
            consumed: false
        })
    }

    pub fn headers(&self) -> Headers<'_> {
        let raw = std::str::from_utf8(&self.multi.reader.buf()[..self.headers_end])
            .expect("Multipart headers already validated as UTF-8 in next_field");
        Headers::new(raw)
    }

    pub fn name(&self) -> &str {
        std::str::from_utf8(&self.multi.reader.buf()[self.name_range.clone()]).unwrap()
    }

    pub fn filename(&self) -> Option<&str> {
        self.headers().get(HeaderName::CONTENT_DISPOSITION)?.param(Self::FILENAME_PARAM)
    }

    pub fn content_type(&self) -> Option<Result<ContentType, HttpError>> {
        self.headers().content_type()
    }

    pub fn skip(&mut self) -> Result<(), HttpError> {
        loop {
            match self.next_chunk() {
                Ok(Some(_)) => continue,
                Ok(None) => return Ok(()),
                Err(e) => {
                    // if it fails 'consumed' is false so 'drop' set 'state' to 'Aborted'
                    return Err(e);
                }
            }
        }
    }

    fn drain(&mut self) -> Result<(), HttpError> {
        let mut drained = 0;
        while let Some(chunk) = self.next_chunk()? {
            drained += chunk.len();
            if drained > Self::MAX_FIELD_SKIP_BYTES {
                return Err(HttpError::PayloadTooLarge);
            }
        }
        Ok(())
    }
}

impl<'f, 'a> BodyReader for MultipartField<'f, 'a> {
    fn next_chunk(&mut self) -> Result<Option<&[u8]>, HttpError> {
        if self.consumed {
            return Ok(None);
        }
        let range = match self
            .multi
            .reader
            .next_chunk_until(self.multi.boundary.as_marker(), self.headers_end)?
        {
            FieldBodyReadState::Complete(range) => {
                self.consumed = true;
                if range.is_empty() {
                    return Ok(None);
                }
                range
            }
            FieldBodyReadState::Partial(range) => range,
        };

        let read = range.end - self.multi.reader.buf().cursor();
        self.multi.ensure_within_bounds(read)?;

        Ok(Some(self.multi.reader.buf_mut().take_bytes(range.end)?))
    }
}

impl<'f, 'a> Drop for MultipartField<'f, 'a> {
    fn drop(&mut self) {
        if !self.consumed && self.drain().is_err() {
            self.multi.state = MultipartReadState::Aborted
        }
    }
}

#[cfg(test)]
mod multipart_stress_tests {
    use super::*;
    use std::io::{self, Read};

    #[derive(Debug)]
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

    fn make_multipart<'a>(
        reader: &'a mut HttpReader<SlowReader>,
        boundary: &str,
        body_len: usize,
    ) -> Multipart<'a> {
        let b = Boundary::from_bytes(boundary.as_bytes()).unwrap();
        let end = reader.stream_cursor() + body_len;
        Multipart::new(reader, b, end)
    }

    #[test]
    fn test_boundary_validation_edge_cases() {
        // Cas valides
        assert_eq!(Boundary::from_bytes(b"abc").unwrap().as_str(), "abc");
        assert_eq!(Boundary::from_bytes(b"  \"abc\"  ").unwrap().as_str(), "abc");
        assert_eq!(Boundary::from_bytes(b"a b").unwrap().as_str(), "a b");
        assert_eq!(Boundary::from_bytes(&[b'a'; 70]).unwrap().as_bytes().len(), 70);

        // Cas invalides
        assert!(matches!(
            Boundary::from_bytes(b""),
            Err(HttpError::Multipart(MultipartError::InvalidBoundary(_)))
        ));
        assert!(matches!(
            Boundary::from_bytes(b"\"\""),
            Err(HttpError::Multipart(MultipartError::InvalidBoundary(_)))
        ));
        assert!(matches!(
            Boundary::from_bytes(&[b'a'; 71]),
            Err(HttpError::Multipart(MultipartError::InvalidBoundary(_)))
        ));
        // Espace final interdit par RFC 2046
        assert!(matches!(
            Boundary::from_bytes(b"abc "),
            Ok(_)
        ));
        // Caractère de contrôle / non-ASCII
        assert!(matches!(
            Boundary::from_bytes(b"abc\ndef"),
            Err(HttpError::Multipart(MultipartError::InvalidBoundary(_)))
        ));
    }

    #[test]
    fn test_false_partial_boundary_inside_field_body() {
        let payload = concat!(
        "--BOUND\r\n",
        "Content-Disposition: form-data; name=\"msg\"\r\n\r\n",
        "avant \r\n--BOU pas la fin \r\n--BOUNDARY faux aussi\r\n",
        "--BOUND--\r\n"
        );
        // Lecture 1 octet par 1 octet pour stresser la détection du délimiteur
        let mut reader = HttpReader::new(SlowReader::new(payload.as_bytes(), 1));
        let mut multi = make_multipart(&mut reader, "BOUND", payload.len());

        {
            let mut f = multi.next_field().unwrap().unwrap();
            assert_eq!(f.name(), "msg");
            assert_eq!(
                f.text().unwrap(),
                "avant \r\n--BOU pas la fin "
            );
            // Appels répétés après consommation : toujours Ok(None)
            assert!(f.next_chunk().unwrap().is_none());
        }
        assert!(matches!(
            multi.next_field(),
            Err(HttpError::BadRequest(_))
        ));
    }

    #[test]
    fn test_invalid_content_disposition_cases() {
        let cases = [
            // Header manquant
            "--B\r\nX-Other: foo\r\n\r\nval\r\n--B--\r\n",
            // Mauvaise disposition
            "--B\r\nContent-Disposition: attachment; name=\"a\"\r\n\r\nval\r\n--B--\r\n",
            // Attribut name manquant
            "--B\r\nContent-Disposition: form-data; filename=\"a.txt\"\r\n\r\nval\r\n--B--\r\n",
            // Attribut name vide
            "--B\r\nContent-Disposition: form-data; name=\"\"\r\n\r\nval\r\n--B--\r\n",
        ];

        for payload in cases {
            let mut reader = HttpReader::new(SlowReader::new(payload.as_bytes(), 5));
            let mut multi = make_multipart(&mut reader, "B", payload.len());
            assert!(matches!(multi.next_field(), Err(HttpError::BadRequest(_))));
            // Après erreur, le multipart doit être bloqué en Aborted
            assert!(matches!(
                multi.next_field(),
                Err(HttpError::Multipart(MultipartError::Aborted))
            ));
        }
    }

    #[test]
    fn test_malformed_boundary_suffix_aborts() {
        let payload = concat!(
        "--B\r\n",
        "Content-Disposition: form-data; name=\"a\"\r\n\r\n",
        "ok\r\n",
        "--BXX\r\n" // suffixe invalide (ni "\r\n" ni "--")
        );
        let mut reader = HttpReader::new(SlowReader::new(payload.as_bytes(), 2));
        let mut multi = make_multipart(&mut reader, "B", payload.len());

        {
            let mut f = multi.next_field().unwrap().unwrap();
            assert_eq!(f.text().unwrap(), "ok");
        }
        assert!(matches!(
            multi.next_field(),
            Err(HttpError::BadRequest(_))
        ));
    }

    #[test]
    fn test_exceeded_content_length() {
        let payload = concat!(
        "--B\r\n",
        "Content-Disposition: form-data; name=\"a\"\r\n\r\n",
        "trop_long_pour_content_length\r\n",
        "--B--\r\n"
        );
        // On ment volontairement sur body_len (plus court que le payload réel)
        let mut reader = HttpReader::new(SlowReader::new(payload.as_bytes(), 4));
        let mut multi = make_multipart(&mut reader, "B", 20);

        let err = multi.next_field().unwrap_err();
        assert!(matches!(
            err,
            HttpError::Multipart(MultipartError::ExceededContentLength)
        ));
    }

    #[test]
    fn test_drop_aborts_when_skipped_field_exceeds_limit() {
        let big_data = "x".repeat(MultipartField::MAX_FIELD_SKIP_BYTES + 1024);
        let payload = format!(
            "--B\r\nContent-Disposition: form-data; name=\"big\"\r\n\r\n{big_data}\r\n--B--\r\n"
        );
        let mut reader = HttpReader::new(SlowReader::new(payload.as_bytes(), 4096));
        let mut multi = make_multipart(&mut reader, "B", payload.len());

        {
            let f = multi.next_field().unwrap().unwrap();
            assert_eq!(f.name(), "big");
            // Abandonné sans être lu -> Drop dépasse MAX_FIELD_SKIP_BYTES
        }

        assert!(matches!(
            multi.next_field(),
            Err(HttpError::Multipart(MultipartError::Aborted))
        ));
        assert!(matches!(
            multi.drain(),
            Err(HttpError::Multipart(MultipartError::Aborted))
        ));
    }
}