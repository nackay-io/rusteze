use std::ops::{Deref, Range};
use crate::{ContentType, Segments};
use crate::parser::error::HttpError;
use crate::parser::HttpTokens;
use crate::uri::fmt::part::{HeaderLine, HeaderParam};
// "name"="some;things";
pub struct HeaderName;

impl HeaderName {
    pub const CONTENT_TYPE: &'static str = "content-type";
    pub const CONTENT_LENGTH: &'static str = "content-length";
    pub const CONTENT_DISPOSITION: &'static str = "content-disposition";
    pub const ACCEPT: &'static str = "accept";
    pub const ACCEPT_LANGUAGE: &'static str = "accept-language";
    pub const ACCEPT_ENCODING: &'static str = "accept-encoding";
    pub const CONNECTION: &'static str = "connection";
    pub const COOKIE: &'static str = "cookie";
    pub const HOST: &'static str = "host";
    pub const USER_AGENT: &'static str = "user-agent";
    pub const ORIGIN: &'static str = "origin";
    pub const REFERER: &'static str = "referer";
}

#[derive(Debug)]
pub struct Headers<'a> {
    raw: &'a str
}

impl<'a> Headers<'a> {
    pub fn new(raw: &'a str) -> Headers<'a> {
        Headers { raw }
    }

    pub fn get(&self, key: impl AsRef<str>) -> Option<HeaderValue<'a>> {
        Segments::<HeaderLine>::new(self.raw).get(key).map(|v| HeaderValue::new(v))
    }

    pub fn get_all<'k>(&self, key: &'k str) -> impl Iterator<Item = &'a str> + 'k
    where
        'a: 'k,
    {
        self.raw.lines().filter_map(move |line| {
            let (k, v) = line.split_once(':')?;
            if k.trim().eq_ignore_ascii_case(key) {
                Some(v.trim())
            } else {
                None
            }
        })
    }

    pub fn content_type(&self) -> Option<Result<ContentType, HttpError>> {
        match self.get(HeaderName::CONTENT_TYPE) {
            Some(content_type) => Some(content_type.parse::<ContentType>()),
            None => None,
        }
    }

    pub fn content_length(&self) -> Option<usize> {
        match self.get(HeaderName::CONTENT_LENGTH) {
            Some(length) => length.parse::<usize>().ok(),
            None => None,
        }
    }
}

pub struct HeaderValue<'a> {
    raw: &'a str
}

impl<'a> HeaderValue<'a> {
    pub fn new(raw: &'a str) -> HeaderValue<'a> {
        HeaderValue { raw }
    }

    pub fn as_str(&self) -> &'a str {
        self.raw
    }

    pub fn value(&self) -> &'a str {
        Segments::<HeaderParam>::new(self.raw).iter().next().unwrap_or("").trim()
    }

    pub fn param(&self, key: impl AsRef<str>) -> Option<&'a str> {
        Segments::<HeaderParam>::new(self.raw).get(key)
    }

    pub(crate) fn param_range_from(&self, key: &str, from: &str) -> Option<Range<usize>> {
        let val = self.param(key)?;
        let base_ptr = from.as_ptr() as usize;
        let val_ptr = val.as_ptr() as usize;

        // Ensure that 'val' is a sub-slice of 'from'
        if val_ptr >= base_ptr && val_ptr + val.len() <= base_ptr + from.len() {
            let rel_start = val_ptr - base_ptr;
            Some(rel_start..(rel_start + val.len()))
        } else {
            None
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &'a str> {
        self.raw
            .split(',')
            .map(|item| item.split(";").next().unwrap_or("").trim())
            .filter(|item| !item.is_empty())
    }
}

impl<'a> Deref for HeaderValue<'a> {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        self.raw
    }
}