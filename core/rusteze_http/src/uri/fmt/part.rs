use std::marker::PhantomData;

#[derive(Debug)]
pub struct Path;
pub struct Query;

pub trait Part {
    const DELIMITER: char;
}

impl Part for Path { const DELIMITER: char = '/'; }
impl Part for Query { const DELIMITER: char = '&'; }

#[derive(Debug)]
pub struct Segments<'a, P: Part> {
    pub raw: &'a str,
    _marker: PhantomData<P>,
}

impl<'a, P: Part> Segments<'a, P> {
    pub fn iter(&self) -> impl Iterator<Item = &'a str> {
        self.raw.split(P::DELIMITER).filter(|s| !s.is_empty())
    }

    pub fn new(raw: &'a str) -> Self {
        Self {
            raw,
            _marker: PhantomData,
        }
    }
}