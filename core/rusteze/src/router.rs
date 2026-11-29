use rusteze_http::{Request, Response, Method, StatusCode};
use linkme::distributed_slice;
use crate::matcher::RouteMatch;

type Handler = Box<dyn Fn(&mut Request, Vec<(String, String)>) -> Response + Send + Sync>;

struct Route{
    method: Method,
    pattern: String,
    handlers: Handler,
}

pub struct Router {
    routes: Vec<Route>,
}

impl Router {
    pub fn new() -> Self {
        Self { routes: Vec::new() }
    }

    pub fn register_static_routes(&mut self, plugged_routes: &[RawRoute]) {
        for raw_route in plugged_routes {
            println!("Route détectée automatiquement : [{}] {}", raw_route.method, raw_route.path);

            let method = raw_route.method.parse::<Method>().unwrap_or_default();

            self.add_route(method, raw_route.path, raw_route.handler);
        }
    }

    pub fn add_route<H>(&mut self, method: Method, path: &str, handler: H)
    where
        H: Fn(&mut Request, Vec<(String, String)>) -> Response + Send + Sync + 'static
    {
        self.routes.push(Route {
            method,
            pattern: path.to_string(),
            handlers: Box::new(handler),
        });
    }

    pub fn handle_request(&self, req: &mut Request) -> Response {
        for route in &self.routes {
            let route_match = {
                RouteMatch::match_route(route.pattern.as_str(), req.get_path())
            };
            if route.method == *req.get_method() && route_match.matches == true {
                return (route.handlers)(req, route_match.params);
            }
        }
        Response::html(StatusCode::NotFound, "<h1>404 - Page Non Trouvée</h1>".to_string())
    }
}

pub struct RawRoute {
    pub method: &'static str,
    pub path: &'static str,
    pub handler: fn(&mut Request, Vec<(String, String)>) -> Response,
}

#[distributed_slice]
pub static PLUGGED_ROUTES: [RawRoute];