use std::collections::HashMap;
use std::io::BufRead;
use rusteze_http::{Segments, Path};

pub struct RouteMatch {
    pub matches: bool,
    pub params: Vec<(String, String)>,
}

impl <'a> RouteMatch {
    pub fn match_route(pattern: &'a str, path: &'a Segments<'a, Path>) -> RouteMatch {
        let mut params = Vec::new();

        let pattern_segments: Vec<&str> = pattern.split("/").filter(|s| !s.is_empty()).collect();
        let path_segments: Vec<&'a str> = path.iter().collect();

        if pattern_segments.len() != path_segments.len() {
            return RouteMatch { matches: false, params: Vec::new() };
        }

        for (pat, segment) in pattern_segments.iter().zip(path_segments.iter()) {
            if let Some(param_name) = pat.strip_prefix(':') {
                params.push((param_name.to_string(), segment.to_string()));
            } else if pat != segment {
                return RouteMatch { matches: false, params: Vec::new() };
            }
        }

        RouteMatch { matches: true, params }
    }
}

/*pub struct RouteMatch {
    pub matches: bool,
    pub params: HashMap<String, String>,
}

impl RouteMatch {
    pub fn match_route(pattern: &str, path: &Segments<Path>) -> RouteMatch {
        let mut params = HashMap::new();

        let pattern_segments: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
        let path_segments: Vec<&str> = path.iter().collect();

        if pattern_segments.len() != path_segments.len() {
            return RouteMatch { matches: false, params };
        }

        for (pat, segment) in pattern_segments.iter().zip(path_segments.iter()) {
            if let Some(param_name) = pat.strip_prefix(':') {
                params.insert(param_name.to_string(), segment.to_string());
            } else if pat != segment {
                return RouteMatch { matches: false, params: HashMap::new() };
            }
        }

        RouteMatch { matches: true, params }
    }
}*/