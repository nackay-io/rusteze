use std::fmt::{Display, Formatter};
use std::marker::PhantomData;

#[derive(Debug)]
pub struct Path;
pub struct Query;

pub trait Part {
    const DELIMITER: char;
}

impl Part for Path { const DELIMITER: char = '/'; }
impl Part for Query { const DELIMITER: char = '&'; }

pub struct HeaderLine;
impl Part for HeaderLine {
    const DELIMITER: char = '\n';
}
impl KeyValuePart for HeaderLine {
    const KV_DELIMITER: char = ':';
    const CASE_SENSITIVE: bool = false;
    const PARSE_QUOTES_AND_WHITESPACE: bool = false;
}

pub struct HeaderParam;
impl Part for HeaderParam {
    const DELIMITER: char = ';';
}
impl KeyValuePart for HeaderParam {
    const KV_DELIMITER: char = '=';
    const CASE_SENSITIVE: bool = true;
    const PARSE_QUOTES_AND_WHITESPACE: bool = true;
}

pub struct HeadLine;
impl Part for HeadLine {
    const DELIMITER: char = ' ';
}

#[derive(Debug)]
pub struct Segments<'a, P: Part> {
    raw: &'a str,
    _marker: PhantomData<P>,
}

impl<'a, P: Part> Segments<'a, P> {
    pub fn iter(&self) -> impl Iterator<Item = &'a str> {
        self.raw.split(P::DELIMITER).filter(|s| !s.is_empty())
    }

    pub fn rest_from(&self, seg: &'a str) -> &'a str {
        // Safe while 'seg' provide from 'self'
        let offset = seg.as_ptr() as usize - self.raw.as_ptr() as usize;
        &self.raw[offset..]
    }

    pub fn as_str(&self) -> &str {
        self.raw
    }

    pub const fn new(raw: &'a str) -> Self {
        Self {
            raw,
            _marker: PhantomData,
        }
    }
}

pub trait KeyValuePart: Part {
    const KV_DELIMITER: char;
    const CASE_SENSITIVE: bool;
    const PARSE_QUOTES_AND_WHITESPACE: bool;
}

impl<'a, P: KeyValuePart> Segments<'a, P> {
    pub fn kv_iter(&self) -> impl Iterator<Item = (&'a str, &'a str)> {
        self.iter().filter_map(|part| {
            let (raw_key, raw_val) = part.split_once(P::KV_DELIMITER)?;
            let key = raw_key.trim();
            let val = raw_val.trim();

            let clean_val = if P::PARSE_QUOTES_AND_WHITESPACE {
                if let Some(after_quote) = val.strip_prefix('"') {
                    after_quote.split('"').next()?
                } else {
                    val.split_whitespace().next().unwrap_or("")
                }
            } else {
                val
            };

            Some((key, clean_val))
        })
    }

    pub fn get(&self, key: impl AsRef<str>) -> Option<&'a str> {
        let key = key.as_ref();
        self.kv_iter()
            .find(|(k, _)| {
                if P::CASE_SENSITIVE {
                    *k == key
                } else {
                    k.eq_ignore_ascii_case(key)
                }
            })
            .map(|(_, v)| v)
    }
}

impl<P: Part> Display for Segments<'_, P> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.raw)
    }
}