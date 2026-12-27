use std::io::Read;
use std::ops::Deref;

use crate::{FrozenBuf, HttpReader, HttpVersion, Path, Segments, HttpRead};
use crate::parser::body::RequestBody;
use crate::parser::error::HttpError;
use crate::parser::HttpTokens;
use crate::parser::headers::Headers;
use crate::parser::request_line::RequestLine;
use crate::method::Method;
use crate::uri::origin::Origin;

#[derive(Debug)]
pub struct RequestParts<'r> {
    request_line: RequestLine<'r>,
    headers: Headers<'r>,
}

impl<'r> RequestParts<'r> {
    pub fn method(&self) -> Method {
        self.request_line.method
    }

    pub fn origin(&self) -> &Origin {
        &self.request_line.origin
    }

    pub fn version(&self) -> HttpVersion {
        self.request_line.http_version
    }

    pub fn path(&self) -> &Segments<'r, Path> {
        &self.request_line.origin.path
    }

    pub fn headers(&self) -> &Headers<'r> {
        &self.headers
    }

    pub fn has_body(&self) -> Option<usize> {
        if !self.method().has_body() {
            return None;
        }
        self.headers().content_length()
    }

    pub fn should_keep_alive(&self) -> bool {
        let connection_header = self.headers.get("connection");

        match self.request_line.http_version {
            HttpVersion::Http1_1 => {
                match connection_header {
                    Some(val) => !val
                        .split(',')
                        .any(|token| token.trim().eq_ignore_ascii_case("close")),
                    None => true,
                }
            }
            HttpVersion::Http1_0 => {
                match connection_header {
                    Some(val) => val
                        .split(',')
                        .any(|token| token.trim().eq_ignore_ascii_case("keep-alive")),
                    None => false,
                }
            }
            _ => false,
        }
    }

    fn parse<R: Read>(sliding_buf: &mut HttpReader<R>, frozen_buf: &'r mut FrozenBuf) -> Result<RequestParts<'r>, HttpError> {
        // todo voir pour traiter directement les u8
        let end = sliding_buf.fill_until(HttpTokens::HEADER_END)?;
        frozen_buf.reload(sliding_buf.buf_mut().take_bytes(end)?);
        sliding_buf.buf_mut().consume();
        let raw_headers = frozen_buf.as_str()?;
        let (rl_str, headers_str) = raw_headers
            .split_once("\r\n")
            .ok_or_else(|| HttpError::BadRequest("Missing CRLF after request line"))?;

        Ok(RequestParts {
            request_line: RequestLine::parse(rl_str)?,
            headers: Headers::new(headers_str)
        })
    }
}

#[derive(Debug)]
pub struct Request<'r> {
    parts: RequestParts<'r>,
    pub body: RequestBody<'r>
}

impl<'a> Request<'a> {
    pub fn join(parts: RequestParts<'a>, body: RequestBody<'a>) -> Request<'a> {
        Request {
            parts,
            body
        }
    }

    pub fn split(self) -> (RequestParts<'a>, RequestBody<'a>) {
        (self.parts, self.body)
    }

    pub fn split_mut(&mut self) -> (&RequestParts<'a>, &mut RequestBody<'a>) {
        (&self.parts, &mut self.body)
    }

    pub fn parts(&self) -> &RequestParts<'a> {
        &self.parts
    }

    pub fn parse<R: Read>(reader: &'a mut HttpReader<R>, frozen_buf: &'a mut FrozenBuf, ) -> Result<Self, HttpError> {
        let parts = RequestParts::parse(reader, frozen_buf)?;
        let body = Request::parse_body(reader, &parts)?;

        Ok(Request { parts, body })
    }

    fn parse_body<R: Read>(reader: &'a mut HttpReader<R>, parts: &RequestParts) -> Result<RequestBody<'a>, HttpError> {
        let Some(len) = parts.has_body() else {
            return Ok(RequestBody::Empty);
        };

        let content_type = parts.headers()
            .content_type()
            .transpose()?
            .unwrap_or_default();

        RequestBody::parse(reader, len, content_type)
    }

    pub fn drain(&mut self) -> Result<(), HttpError> {
        self.body.drain()
    }
}

impl<'r> Deref for Request<'r> {
    type Target = RequestParts<'r>;

    fn deref(&self) -> &Self::Target {
        &self.parts
    }
}