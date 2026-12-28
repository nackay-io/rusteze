use std::{fs, env};
use std::path::Path;
use rusteze_http::{Response, StatusCode};
use crate::respond_error;

pub fn serve_file(base_dir: impl AsRef<Path>, rel_path: impl AsRef<Path>) -> Response {
    serve_file_inner(base_dir.as_ref(), rel_path.as_ref())
}

pub fn serve_file_inner(base_dir: &Path, rel_path: &Path) -> Response {
    let Ok(base_dir) = fs::canonicalize(base_dir) else {
        return respond_error!(StatusCode::InternalServerError);
    };

    let Ok(full_path) = fs::canonicalize(base_dir.join(rel_path)) else {
        return respond_error!(StatusCode::NotFound);
    };

    if !full_path.starts_with(&base_dir) || !full_path.is_file() {
        return respond_error!(StatusCode::Forbidden);
    }

    Response::file(StatusCode::Ok, &full_path)
        .unwrap_or_else(|_| respond_error!(StatusCode::NotFound))
}