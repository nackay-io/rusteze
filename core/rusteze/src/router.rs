use std::fs::copy;
use std::slice::Iter;
use rusteze_http::{Request, Response, Method, StatusCode, Segments, Path, PathParams, RequestParts, RequestBody};
use linkme::distributed_slice;
use crate::matcher::RouteMatch;

pub enum Handler {
    Static(fn(&mut Request) -> Response),
    Dynamic(Box<dyn Fn(&mut Request) -> Response + Send + Sync>),
}

impl Handler {
    pub fn call(&self, req: &mut Request) -> Response {
        match self {
            Handler::Static(f) => f(req),
            Handler::Dynamic(f) => f(req),
        }
    }
}

pub struct Route {
    method: Method,
    pattern: &'static Segments<'static, Path>,
    handler: Handler,
}

impl Route {
    pub fn method(&self) -> &Method {
        &self.method
    }
    pub fn pattern(&self) -> &Segments<'static, Path> {
        &self.pattern
    }
}

pub struct Router {
    routes: Vec<Route>,
}

impl Router {
    pub fn new() -> Self {
        Self { routes: Vec::new() }
    }

    pub fn from_static(plugged_routes: &[RawRoute]) -> Self {
        let mut router = Self::new();
        router.register_static_routes(plugged_routes);
        router
    }

    pub fn register_static_routes(&mut self, plugged_routes: &[RawRoute]) {
        for raw_route in plugged_routes {
            println!("Route détectée automatiquement : [{:?}] {:?}", raw_route.method, raw_route.path);
            self.routes.push(Route {
                method: raw_route.method,
                pattern: raw_route.path,
                handler: Handler::Static(raw_route.handler),
            });
        }
    }

    pub fn add_route<H>(
        &mut self,
        method: Method,
        path: &'static Segments<'static, Path>,
        handler: H,
    ) where
        H: Fn(&mut Request) -> Response + Send + Sync + 'static,
    {
        self.routes.push(Route {
            method,
            pattern: path,
            handler: Handler::Dynamic(Box::new(handler)),
        });
    }

    pub fn catch(&self, req: &mut Request) -> Response {
        match RouteMatch::build(&self, req.parts()) {
            RouteMatch::Match(route) => route.handler.call(req),
            RouteMatch::Option(allowed) => Response::error(StatusCode::NotImplemented),
            RouteMatch::MethodNotAllowed => Response::error(StatusCode::MethodNotAllowed),
            RouteMatch::NotFound => Response::error(StatusCode::NotFound)
        }
    }

    pub fn iter(&self) -> Iter<'_, Route> {
        self.routes.iter()
    }

    pub fn allowed_methods_for(&self, path: &Segments<Path>) -> Vec<Method> {
        let mut allowed: Vec<Method> = self
            .iter()
            .filter(|r| RouteMatch::path(r.pattern().iter(), path.iter()))
            .map(|r| r.method).collect();

        if allowed.contains(&Method::Get) && !allowed.contains(&Method::Head) {
            allowed.push(Method::Head);
        }
        if !allowed.contains(&Method::Options) {
            allowed.push(Method::Options);
        }

        allowed
    }

    pub fn exist_route_with_path(&self, path: &Segments<Path>) -> bool {
        self.iter().find(|r| RouteMatch::path(r.pattern().iter(), path.iter()) ).is_some()
    }
}

pub struct RawRoute {
    pub method: Method,
    pub path: &'static Segments<'static, Path>,
    pub handler: fn(&mut Request) -> Response,
}

#[distributed_slice]
pub static PLUGGED_ROUTES: [RawRoute];