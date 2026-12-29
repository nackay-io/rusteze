use core::fmt;
use std::borrow::Cow;
use std::fmt::{Display, Formatter};
use std::fs::{File};
use std::io;
use std::io::Write;
use std::path::Path;
use crate::{ContentType, HeaderName, HttpVersion, StatusCode};

pub trait IntoResponse {
    fn into_response(self) -> Response;
}

pub struct ResponseHeaders {
    inner: Vec<(&'static str, Cow<'static, str>)>,
}

impl ResponseHeaders {
    pub fn new() -> Self {
        Self { inner: Vec::new() }
    }

    pub fn insert(
        &mut self,
        key: &'static str,
        value: impl Into<Cow<'static, str>>,
    ) {
        self.inner.push((key, value.into()));
    }

    pub fn get_all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.inner
            .iter()
            .filter(move |(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_ref())
    }

    pub fn contains(&self, key: &str) -> bool {
        self.inner.iter().any(|(k, _)| k.eq_ignore_ascii_case(key))
    }
}

impl Default for ResponseHeaders {
    fn default() -> Self {
        Self::new()
    }
}

impl Display for ResponseHeaders {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for (key, value) in self.inner.iter() {
            write!(f, "{key}: {value}\r\n")?;
        }
        Ok(())
    }
}

enum ResponseBody {
    Empty,
    Memory(Vec<u8>),
    File(File),
}

pub struct Response {
    http_version: HttpVersion,
    status_code: StatusCode,
    headers: ResponseHeaders,
    body: ResponseBody
}

impl Response {
    fn new(
        http_version: HttpVersion,
        status_code: StatusCode,
        headers: ResponseHeaders,
        body: ResponseBody
    ) -> Response {
        Response {
            http_version,
            status_code,
            headers,
            body
        }
    }

    pub fn html(status: StatusCode, html: impl Into<Vec<u8>>) -> Response {
        Self::default()
            .status(status)
            .header("content-type", ContentType::TextHtml.as_str())
            .body_memory(html)
    }

    pub fn text(status: StatusCode, text: impl Into<Vec<u8>>) -> Response {
        Self::default()
            .status(status)
            .header("content-type", ContentType::TextPlain.as_str())
            .body_memory(text)
    }

    pub fn file(status: StatusCode, path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        let file = File::open(path)?;
        let content_type = ContentType::from_extension(path.extension());

        Ok(Self::default()
            .status(status)
            .header("content-type", content_type.as_str())
            .body_file(file))
    }

    pub fn headers(&self) -> &ResponseHeaders {
        &self.headers
    }

    pub fn headers_mut(&mut self) -> &mut ResponseHeaders {
        &mut self.headers
    }

    pub fn version(mut self, http_version: HttpVersion) -> Self {
        self.http_version = http_version;
        self
    }

    pub fn status(mut self, status: StatusCode) -> Self {
        self.status_code = status;
        self
    }

    pub fn header(
        mut self,
        key: &'static str,
        value: impl Into<Cow<'static, str>>,
    ) -> Self {
        self.headers.insert(key, value);
        self
    }

    pub fn keep_alive(mut self, enable: bool) -> Self {
        if self.headers().contains(HeaderName::CONNECTION) {
            return self
        }
        match (self.http_version, enable) {
            (HttpVersion::Http1_1, true) => {}
            (HttpVersion::Http1_0, false) => {}
            (_, true) => self.headers.insert("Connection", "keep-alive"),
            (_, false) => self.headers.insert("Connection", "close"),
        }
        self
    }

    fn body_memory(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = ResponseBody::Memory(body.into());
        self
    }

    pub fn body_file(mut self, file: File) -> Self {
        self.body = ResponseBody::File(file);
        self
    }

    pub fn body_file_from_path(mut self, path: impl AsRef<std::path::Path>) -> io::Result<Self> {
        let file = File::open(path)?;
        self.body = ResponseBody::File(file);
        Ok(self)
    }

    fn ensure_content_length(&mut self) -> io::Result<()> {
        if self.headers.contains("Content-Length") {
            return Ok(());
        }

        let len = match &self.body {
            ResponseBody::Memory(bytes) => bytes.len() as u64,
            ResponseBody::File(file) => file.metadata()?.len(),
            ResponseBody::Empty => return Ok(()),
        };

        self.headers.insert("Content-Length", len.to_string());
        Ok(())
    }

    pub fn should_keep_alive(&self) -> bool {
        if !self.status_code.allows_keep_alive() {
            return false;
        }

        self.http_version.should_keep_alive(self.headers.get_all(HeaderName::CONNECTION))
    }

    fn write_headers_to<W: Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.ensure_content_length()?;
        write!(
            writer,
            "{} {} {}\r\n{}\r\n",
            self.http_version.as_str(),
            self.status_code as u16,
            self.status_code.as_str(),
            self.headers
        )?;
        Ok(())
    }

    fn write_body_to<W: Write>(self, writer: &mut W) -> io::Result<()> {
        match self.body {
            ResponseBody::Empty => {}
            ResponseBody::Memory(bytes) => writer.write_all(&bytes)?,
            ResponseBody::File(mut file) => {
                io::copy(&mut file, writer)?;
            }
        }
        Ok(())
    }

    pub fn write_to<W: Write>(mut self, writer: &mut W) -> io::Result<()> {
        self.write_headers_to(writer)?;
        self.write_body_to(writer)?;
        writer.flush()
    }
}

impl Default for Response {
    fn default() -> Self {
        Response::new(
            HttpVersion::Http1_1,
            StatusCode::Ok,
            ResponseHeaders::default(),
            ResponseBody::Empty
        )
    }
}

impl IntoResponse for Response {
    fn into_response(self) -> Response {
        self
    }
}

impl<'a> IntoResponse for &'a str {
    fn into_response(self) -> Response {
        Response::text(StatusCode::Ok, self)
    }
}

impl IntoResponse for String {
    fn into_response(self) -> Response {
        Response::text(StatusCode::Ok, self)
    }
}