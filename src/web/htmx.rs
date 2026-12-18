use axum::http::header::ACCEPT;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};

pub fn is_htmx(headers: &HeaderMap) -> bool {
    headers
        .get("HX-Request")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.eq_ignore_ascii_case("true"))
}

pub fn wants_json(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.contains("application/json"))
}

pub fn should_respond_htmx(headers: &HeaderMap) -> bool {
    is_htmx(headers) && !wants_json(headers)
}

pub fn escape_html(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

pub fn htmx_alert_success(
    status: StatusCode,
    msg: &str,
    refresh: bool,
    close_dialog: bool,
) -> Response {
    let html = format!(
        "<div class=\"alert alert-success\" role=\"status\">{}</div>",
        escape_html(msg)
    );
    let mut resp = (status, Html(html)).into_response();
    if refresh {
        resp.headers_mut()
            .insert("HX-Refresh", HeaderValue::from_static("true"));
    }
    if close_dialog {
        resp.headers_mut()
            .insert("HX-Trigger", HeaderValue::from_static("erp:close-dialog"));
    }
    resp
}

pub fn htmx_alert_danger(status: StatusCode, msg: &str) -> Response {
    let html = format!(
        "<div class=\"alert alert-danger\" role=\"alert\">{}</div>",
        escape_html(msg)
    );
    (status, Html(html)).into_response()
}
