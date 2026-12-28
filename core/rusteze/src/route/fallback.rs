use std::fmt::Display;
use linkme::distributed_slice;
use rusteze_http::{Request, Response, StatusCode};

#[macro_export]
macro_rules! respond_error {
    // Cas 1 : (status, req: <expr>, msg: <expr>) -> tout est fourni
    ($status:expr, req: $req:expr, msg: $msg:expr $(,)?) => {
        $crate::Fallback::catch($status, $crate::ErrorContext {
            request: Some($req),
            message: Some(&$msg),
        })
    };

    // Cas 2 : (status, req: <expr>) -> requête fournie, sans message
    ($status:expr, req: $req:expr $(,)?) => {
        $crate::Fallback::catch($status, &$crate::ErrorContext {
            request: Some($req),
            message: None,
        })
    };

    // Cas 3 : (status, msg: <expr>) -> message fourni, sans requête
    ($status:expr, msg: $msg:expr $(,)?) => {
        $crate::Fallback::catch($status, &$crate::ErrorContext {
            request: None,
            message: Some(&$msg),
        })
    };

    // Cas 4 : (status) -> juste le code d'erreur
    ($status:expr $(,)?) => {
        $crate::Fallback::catch($status, &$crate::ErrorContext {
            request: None,
            message: None,
        })
    };
}

// into_response
pub struct Fallback;

impl Fallback {
    pub fn catch(status: StatusCode, ctx: &ErrorContext) -> Response {
        for catcher in PLUGGED_CATCHERS {
            if catcher.status == status {
                return catcher.call(ctx);
            }
        }

        Fallback::default_fallback(status, ctx)
    }

    fn default_fallback(status: StatusCode, ctx: &ErrorContext) -> Response {
        if cfg!(debug_assertions) {
            let (method, path) = match ctx.request {
                Some(req) => (format!("{:?}", req.method()), req.path().to_string()),
                None => ("N/A".to_string(), "N/A".to_string()),
            };

            let detail = match ctx.message {
                Some(msg) => format!("<p><strong>Détail :</strong> {msg}</p>"),
                None => String::new(),
            };

            let body = format!(
                "<h1>Erreur {} - {:?}</h1>
                 <p><strong>Méthode :</strong> {method}</p>
                 <p><strong>Chemin :</strong> {path}</p>
                 {detail}
                 <hr>
                 <small>Mode debug : ajoutez <code>#[catch({})]</code> pour personnaliser cette page.</small>",
                status.as_u16(),
                status,
                status.as_u16(),
            );
            Response::html(status, body)
        } else {
            Response::html(status, status.as_str().to_string())
        }
    }
}

pub struct ErrorContext<'a, 'r> {
    pub message: Option<&'a dyn Display>,
    pub request: Option<&'a Request<'r>>,
}

pub struct Catcher {
    pub status: StatusCode,
    pub handler: fn(&ErrorContext) -> Response,
}

impl Catcher {
    pub fn call(&self, ctx: &ErrorContext<'_, '_>) -> Response {
        (self.handler)(ctx)
    }
}

#[distributed_slice]
pub static PLUGGED_CATCHERS: [Catcher];