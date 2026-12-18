use std::io::Read;
use crate::{ContentType, HttpReader};
use crate::parser::request_line::RequestLine;

#[derive(Debug)]
pub struct Headers<'a> {
    inner: Vec<(&'a str, &'a str)>,
}

impl<'a> Headers<'a> {
    pub fn parse(raw_str: &'a str) -> Self {
        let mut inner = Vec::new();
        for line in raw_str.lines() {
            if line.is_empty() {
                continue;
            }

            if let Some((key, value)) = line.split_once(':') {
                inner.push((
                    key.trim(),
                    value.trim())
                );
            }
        }

        Self { inner }
    }

    pub fn get(&self, name: &str) -> Option<&'a str> {
        self.inner
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| *v)
    }

    pub fn get_content_length(&self) -> Option<usize> {
        match self.get("content-length") {
            Some(length) => length.parse::<usize>().ok(),
            None => None,
        }
    }

    pub fn get_content_type(&self) -> Option<Result<ContentType, String>> {
        match self.get("content-type") {
            Some(content_type) => Some(content_type.parse::<ContentType>()),
            None => None,
        }
    }

    pub fn get_all(&self, name: &str) -> Vec<&'a str> {
        self.inner
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| *v)
            .collect()
    }
}