use std::io::Read;
use crate::uri::fmt::part::HeadLine;
use crate::{HttpReader, HttpVersion, Segments};
use crate::parser::error::HttpError;
use crate::uri::origin::Origin;
use crate::method::Method;

#[derive(Debug)]
pub struct RequestLine<'a> {
    pub method: Method,
    pub origin: Origin<'a>,
    pub http_version: HttpVersion,
}

impl<'a> RequestLine<'a> {
    pub fn parse(raw_line: &'a str) -> Result<Self, HttpError> {
        let segments = Segments::<HeadLine>::new(raw_line);
        let mut parts = segments.iter();

        let raw_method = parts
            .next()
            .ok_or(HttpError::BadRequest("Method is missing"))?;
        let raw_origin = parts
            .next()
            .ok_or(HttpError::BadRequest("URI is missing"))?;
        let raw_http_version = parts
            .next()
            .ok_or(HttpError::BadRequest("HTTP version is missing"))?;

        if parts.next().is_some() {
            return Err(HttpError::BadRequest("Unexpected trailing tokens in request line"));
        }

        let method = raw_method
            .parse::<Method>()
            .map_err(HttpError::BadRequest)?;

        let origin = Origin::try_from(raw_origin)
            .map_err(|_| HttpError::BadRequest("Invalid URI"))?;

        let http_version = raw_http_version
            .parse::<HttpVersion>()
            .map_err(|_| HttpError::BadRequest("Invalid HTTP version"))?;

        Ok(RequestLine {
            method,
            origin,
            http_version,
        })
    }
}