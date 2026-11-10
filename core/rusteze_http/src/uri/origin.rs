use std::borrow::Cow;
use std::convert::TryFrom;

use crate::uri::fmt::part::{Part, Path, Segments};
use crate::uri::fmt::params::Params;

#[derive(Debug)]
pub struct Origin<'a> {
    pub raw: &'a str,
    pub path: Segments<'a, Path>,
    pub query: Option<Cow<'a, str>>,
}

impl Part for Origin<'_> {
    const DELIMITER: char = '?';
}

impl<'a> Origin<'a> {

    // Generate Hashmap
    pub fn query_params(&'a self) -> Option<Params<'a>> {
        let query_str: &'a str = match self.query {
            Some(Cow::Borrowed(s)) => s,
            Some(Cow::Owned(ref s)) => s.as_str(),
            None => return None,
        };

        Params::try_from(query_str).ok()
    }
}

#[derive(Debug, PartialEq)]
pub struct OriginError;

impl<'a> TryFrom<&'a str> for Origin<'a> {
    type Error = OriginError;

    // Generation during the parsing
    fn try_from(raw: &'a str) -> Result<Self, Self::Error> {
        if !raw.starts_with(Path::DELIMITER) {
            return Err(OriginError);
        }

        let (path_str, query_str) = match raw.split_once(Origin::DELIMITER) {
            Some((p, q)) => (p, Some(Cow::Borrowed(q))),
            None => (raw, None),
        };

        Ok(Origin {
            raw,
            path: Segments::new(path_str),
            query: query_str,
        })
    }
}