use std::collections::HashMap;
use std::convert::{TryFrom};
use std::borrow::Cow;
use crate::uri::fmt::part::{Part, Query, Segments};
use crate::{UriCodecExt, UriDecodeError};


// mettre en lazy
#[derive(Debug, PartialEq)]
pub struct QueryParams<'a>(pub HashMap<Cow<'a, str>, Cow<'a, str>>);

impl<'a> Part for QueryParams<'_> { const DELIMITER: char = '='; }

impl<'a> TryFrom<Segments<'a, Query>> for QueryParams<'a> {
    type Error = UriDecodeError;

    fn try_from(query_segment: Segments<'a, Query>) -> Result<Self, Self::Error> {
        let mut map: HashMap<Cow<'a, str>, Cow<'a, str>> = HashMap::new();

        for segment in query_segment.iter() {
            if let Some((key, value)) = segment.split_once(Self::DELIMITER) {
                map.insert(
                    key.trim().process_encoded()?,
                    value.trim().process_encoded()?);
            }
        }

        Ok(QueryParams(map))
    }
}

impl<'a> QueryParams<'a> {
    pub(crate) fn new() -> Self {
        Self(HashMap::new())
    }

    pub fn get(&self, key: &str) -> Option<Cow<'a, str>> {
        self.0.get(key).cloned()
    }

    pub fn contains(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<'a> IntoIterator for &'a QueryParams<'a> {
    type Item = (&'a Cow<'a, str>, &'a Cow<'a, str>);
    type IntoIter = std::collections::hash_map::Iter<'a, Cow<'a, str>, Cow<'a, str>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for QueryParams<'a> {
    type Item = (Cow<'a, str>, Cow<'a, str>);
    type IntoIter = std::collections::hash_map::IntoIter<Cow<'a, str>, Cow<'a, str>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}