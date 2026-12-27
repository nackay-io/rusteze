use crate::uri::fmt::part::{Part, Query, Segments};
use crate::{Path};

pub trait UriParams {
    fn as_slice(&self) -> &[(&str, &str)];

    fn get(&self, key: &str) -> Option<&str> {
        self.as_slice()
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| *v)
    }

    fn iter(&self) -> std::slice::Iter<'_, (&str, &str)> {
        self.as_slice().iter()
    }

    fn contains(&self, key: &str) -> bool {
        self.as_slice().iter().any(|(k, _)| *k == key)
    }

    fn len(&self) -> usize {
        self.as_slice().len()
    }

    fn is_empty(&self) -> bool {
        self.as_slice().is_empty()
    }
}

pub struct QueryParams<'r>(Vec<(&'r str, &'r str)>);

impl Part for QueryParams<'_> { const DELIMITER: char = '='; }

impl<'r> QueryParams<'r> {
    pub fn build(query: Segments<'r, Query>) -> QueryParams<'r> {
        let mut params: Vec<(&'r str, &'r str)> = Vec::new();

        for segment in query.iter() {
            if let Some((key, value)) = segment.split_once(Self::DELIMITER) {
                params.push((
                    key.trim(),
                    value.trim()
                ))
            }
        }

        QueryParams(params)
    }
}

impl UriParams for QueryParams<'_> {
    fn as_slice(&self) -> &[(&str, &str)] {
        self.0.as_slice()
    }
}


impl<'r> IntoIterator for &'r QueryParams<'r> {
    type Item = &'r (&'r str, &'r str);
    type IntoIter = std::slice::Iter<'r, (&'r str, &'r str)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

pub struct PathParams<'p, 'r>(Vec<(&'p str, &'r str)>);

impl<'p, 'r> PathParams<'p, 'r> {
    pub const ONE_SEG_PREFIX: char = ':';
    pub const REST_SEG_PREFIX: char = '*';

    pub fn build(pattern: &'p Segments<Path>, path: &'r Segments<Path>) -> PathParams<'p, 'r> {
        let mut params: Vec<(&'p str, &'r str)> = Vec::new();
        let mut path_iter = path.iter();

        for (pat, seg) in pattern.iter().zip(&mut path_iter) {
            if let Some(name) = pat.strip_prefix(Self::ONE_SEG_PREFIX) {
                params.push((name, seg));
            } else if let Some(name) = pat.strip_prefix(Self::REST_SEG_PREFIX) {
                params.push((name, path.rest_from(seg)));
                break;
            }
        }

        PathParams(params)
    }
}

impl UriParams for PathParams<'_, '_> {
    fn as_slice(&self) -> &[(&str, &str)] {
        self.0.as_slice()
    }
}

impl<'p, 'r> IntoIterator for &'r PathParams<'p, 'r> {
    type Item = &'r (&'p str, &'r str);
    type IntoIter = std::slice::Iter<'r, (&'p str, &'r str)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}