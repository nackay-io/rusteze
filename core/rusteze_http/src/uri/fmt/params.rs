use std::collections::HashMap;
use std::convert::{Infallible, TryFrom};
use crate::uri::fmt::part::{Query, Segments};

#[derive(Debug, PartialEq)]
pub struct Params<'a>(pub HashMap<&'a str, &'a str>);

#[derive(Debug, PartialEq)]
pub struct ParamsError;

impl<'a> TryFrom<&'a str> for Params<'a> {
    type Error = Infallible;

    fn try_from(raw_query: &'a str) -> Result<Self, Infallible> {
        let mut map = HashMap::new();

        let query_segments = Segments::<Query>::new(raw_query);

        for segment in query_segments.iter() {
            if let Some((key, value)) = segment.split_once('=') {
                map.insert(key, value);
            } else if !segment.is_empty() {
                map.insert(segment, "");
            }
        }

        Ok(Params(map))
    }
}

impl<'a> Params<'a> {
    /// Récupère la valeur d'un paramètre
    pub fn get(&self, key: &str) -> Option<&'a str> {
        self.0.get(key).copied()
    }

    /// Vérifie si une clé existe
    pub fn contains(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    /// Nombre de paramètres
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<'a, 'b> IntoIterator for &'b Params<'a> {
    type Item = (&'b &'a str, &'b &'a str);
    type IntoIter = std::collections::hash_map::Iter<'b, &'a str, &'a str>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}