use rusteze_http::{Method, Path, PathParams, Request, RequestParts, Segments};
use crate::{router, Router};
use crate::router::Route;

pub enum RouteMatch<'a> {
    Match(&'a Route),
    Option(Vec<Method>),
    MethodNotAllowed,
    NotFound
}

impl<'a> RouteMatch<'a> {
    pub fn build(router: &'a Router, parts: & RequestParts) -> RouteMatch<'a> {

        if let Some(find) = RouteMatch::match_route(router, parts) {
            return find;
        }

        if parts.method() == Method::Options {
            return RouteMatch::Option(router.allowed_methods_for(parts.path()))
        }

        match router.exist_route_with_path(parts.path()) {
            true => RouteMatch::MethodNotAllowed,
            false => RouteMatch::NotFound
        }
    }

    fn match_route(router: &'a Router, parts: &'_ RequestParts) -> Option<RouteMatch<'a>> {
        if let Some(route) = router.iter().find(|r| RouteMatch::methods(r.method(), &parts.method()) && RouteMatch::path(r.pattern().iter(), parts.path().iter())) {
            return Some(RouteMatch::Match(route))
        }
        None
    }

    fn methods(offer: &Method, want: &Method) -> bool {
        offer.matches(*want)
    }

    pub fn path(
        mut pattern: impl Iterator<Item=&'static str>,
        mut path: impl Iterator<Item=&'a str>
    ) -> bool {
        loop {
            match (pattern.next(), path.next()) {
                (Some(pat), Some(seg)) => {
                    if pat.starts_with(PathParams::REST_SEG_PREFIX) {
                        return true
                    } else if pat.starts_with(PathParams::ONE_SEG_PREFIX) || pat == seg {
                        continue
                    } else {
                        return false
                    }
                }
                (None, None) => return true,
                _ => return false
            }
        }
    }
}