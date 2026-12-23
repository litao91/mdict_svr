use super::AppState;
use crate::auth::SESSION_SECONDS;
use axum::{
    extract::{Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Json, Router,
};
use serde_json::json;
use std::sync::Arc;

const SECURE_COOKIE: &str = "__Host-mdict";
const HTTP_COOKIE: &str = "mdict-http";

fn session_cookie(name: &str, value: &str, lifetime: i64) -> String {
    let secure = if name == SECURE_COOKIE {
        "; Secure"
    } else {
        ""
    };
    format!("{name}={value}; Path=/; HttpOnly; SameSite=Strict{secure}; Max-Age={lifetime}")
}

fn session_response(headers: &HeaderMap, name: &str, value: &str, lifetime: i64) -> Response {
    let set = session_cookie(name, value, lifetime);
    let mut response = (StatusCode::NO_CONTENT, [(header::SET_COOKIE, set)]).into_response();
    // A browser can send both cookies on HTTPS. Clear the HTTP cookie too
    // so an older session cannot silently sign the reader back in.
    if name == SECURE_COOKIE && cookie(headers, HTTP_COOKIE).is_some() {
        response.headers_mut().append(
            header::SET_COOKIE,
            HeaderValue::from_str(&session_cookie(HTTP_COOKIE, "", 0)).unwrap(),
        );
    }
    response
}

pub(crate) fn page(html: impl Into<String>) -> Response {
    let policy = "default-src 'self'; frame-ancestors 'none'; object-src 'none'; \
                  img-src 'self' data: blob:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; base-uri 'self'; form-action 'none'";
    (
        [(header::CONTENT_SECURITY_POLICY, policy)],
        Html(html.into()),
    )
        .into_response()
}

pub(super) fn public_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/login",
            get(async |State(st): State<Arc<AppState>>| {
                let shell = include_str!("../web/index.html");
                if st.web.is_some() {
                    page(shell.replace("<body>", "<body data-external>"))
                } else {
                    page(shell)
                }
            }),
        )
        .route("/session", post(login).delete(logout))
        .route(
            "/_mdict/login.js",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("../web/dist/login.js"),
                )
            }),
        )
        .route(
            "/_mdict/style.css",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!("../web/style.css"),
                )
            }),
        )
        .route(
            "/_mdict/books.svg",
            get(async || {
                (
                    [(header::CONTENT_TYPE, "image/svg+xml")],
                    include_str!("../web/books.svg"),
                )
            }),
        )
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    let (scheme, value) = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then_some(value.trim())
}

fn cookie<'a>(headers: &'a HeaderMap, key: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|h| h.to_str().ok())
        .flat_map(|h| h.split(';'))
        .filter_map(|part| part.trim().split_once('='))
        .find_map(|(name, value)| (name == key).then_some(value))
}

fn session(headers: &HeaderMap) -> Option<(&'static str, &str)> {
    [SECURE_COOKIE, HTTP_COOKIE]
        .into_iter()
        .find_map(|name| cookie(headers, name).map(|value| (name, value)))
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, "Bearer")],
        Json(json!({"error": "unauthorized"})),
    )
        .into_response()
}

fn unavailable(err: anyhow::Error) -> Response {
    tracing::error!("access store unavailable: {err}");
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({"error": "authentication unavailable"})),
    )
        .into_response()
}

pub(super) async fn require_access(
    State(st): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let headers = request.headers();
    let authorized = if headers.contains_key(header::AUTHORIZATION) {
        match bearer(headers) {
            Some(token) => st.auth.valid_token(token).await,
            None => Ok(false),
        }
    } else if let Some((_, value)) = session(headers) {
        st.auth.valid_session(value).await
    } else {
        Ok(false)
    };
    match authorized {
        Ok(true) => next.run(request).await,
        Ok(false)
            if matches!(request.uri().path(), "/" | "/index.html")
                && !headers.contains_key(header::AUTHORIZATION) =>
        {
            // Preserve a shared lookup through sign-in. Never forward tokens
            // or arbitrary redirect targets from the incoming query.
            let query = request.uri().query().unwrap_or_default();
            let params = form_urlencoded::parse(query.as_bytes())
                .filter(|(key, _)| matches!(key.as_ref(), "word" | "dict"));
            let query = form_urlencoded::Serializer::new(String::new())
                .extend_pairs(params)
                .finish();
            if query.is_empty() {
                Redirect::to("/login").into_response()
            } else {
                Redirect::to(&format!("/login?{query}")).into_response()
            }
        }
        Ok(false) => unauthorized(),
        Err(err) => unavailable(err),
    }
}

async fn login(State(st): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(token) = bearer(&headers) else {
        return unauthorized();
    };
    match st.auth.start_session(token).await {
        Ok(Some(value)) => {
            // A TLS proxy can forward over HTTP. Use the browser's origin
            // on the login POST and keep the secure default if it is absent.
            let http = headers
                .get(header::ORIGIN)
                .is_some_and(|origin| origin.as_bytes().starts_with(b"http://"));
            let name = if http { HTTP_COOKIE } else { SECURE_COOKIE };
            session_response(&headers, name, &value, SESSION_SECONDS)
        }
        Ok(None) => unauthorized(),
        Err(err) => unavailable(err),
    }
}

async fn logout(State(st): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some((name, value)) = session(&headers) else {
        return unauthorized();
    };
    match st.auth.end_session(value).await {
        Ok(true) => session_response(&headers, name, "", 0),
        Ok(false) => unauthorized(),
        Err(err) => unavailable(err),
    }
}

pub(super) async fn response_headers(mut response: Response) -> Response {
    let headers = response.headers_mut();
    // Dictionary HTML and resources can also be opened directly outside the UI.
    headers.entry(header::CONTENT_SECURITY_POLICY).or_insert(HeaderValue::from_static(
        "default-src 'none'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
         media-src 'self'; font-src 'self' data:; base-uri 'self'; form-action 'none'; frame-ancestors 'self'",
    ));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}
