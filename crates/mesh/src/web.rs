//! Same-origin operator dashboard and node authorization assets. No embedded credentials.
use axum::{
    Router,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
    routing::get,
};

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

fn asset(content_type: &'static str, body: &'static str) -> Response {
    let mut response = body.into_response();
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, content_type),
        (header::CACHE_CONTROL, "no-store"),
        (header::CONTENT_SECURITY_POLICY, CSP),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_FRAME_OPTIONS, "DENY"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    headers.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    response
}

fn cached_asset(content_type: &'static str, body: &'static str) -> Response {
    let mut response = asset(content_type, body);
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    response
}

pub fn router<S: Clone + Send + Sync + 'static>() -> Router<S> {
    Router::new()
        .route(
            "/login",
            get(|| async { asset("text/html; charset=utf-8", include_str!("web/login.html")) }),
        )
        .route(
            "/register",
            get(|| async {
                asset(
                    "text/html; charset=utf-8",
                    include_str!("web/register.html"),
                )
            }),
        )
        .route(
            "/register.js",
            get(|| async {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("web/register.js"),
                )
            }),
        )
        .route(
            "/login.css",
            get(|| async { asset("text/css; charset=utf-8", include_str!("web/login.css")) }),
        )
        .route(
            "/login.js",
            get(|| async {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("web/login.js"),
                )
            }),
        )
        .route(
            "/vendor/pico-1.5.13.min.css",
            get(|| async {
                cached_asset(
                    "text/css; charset=utf-8",
                    include_str!("web/vendor/pico-1.5.13.min.css"),
                )
            }),
        )
        .route(
            "/",
            get(|| async { asset("text/html; charset=utf-8", include_str!("web/index.html")) }),
        )
        .route(
            "/activate/{request_id}",
            get(|| async {
                asset(
                    "text/html; charset=utf-8",
                    include_str!("web/enrollment.html"),
                )
            }),
        )
        .route(
            "/enrollment.css",
            get(|| async {
                asset(
                    "text/css; charset=utf-8",
                    include_str!("web/enrollment.css"),
                )
            }),
        )
        .route(
            "/enrollment.js",
            get(|| async {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("web/enrollment.js"),
                )
            }),
        )
        .route(
            "/dashboard.css",
            get(|| async { asset("text/css; charset=utf-8", include_str!("web/dashboard.css")) }),
        )
        .route(
            "/dashboard.js",
            get(|| async {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("web/dashboard.js"),
                )
            }),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dashboard_assets_are_same_origin_and_never_cached() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, router::<()>()).await.unwrap();
        });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        for (path, content_type) in [
            ("/", "text/html"),
            ("/dashboard.css", "text/css"),
            ("/dashboard.js", "text/javascript"),
            ("/activate/example-request", "text/html"),
            ("/enrollment.css", "text/css"),
            ("/enrollment.js", "text/javascript"),
            ("/login", "text/html"),
            ("/login.css", "text/css"),
            ("/login.js", "text/javascript"),
            ("/register", "text/html"),
            ("/register.js", "text/javascript"),
            ("/vendor/pico-1.5.13.min.css", "text/css"),
        ] {
            let response = client
                .get(format!("http://{address}{path}"))
                .send()
                .await
                .unwrap();
            assert!(response.status().is_success());
            assert!(
                response.headers()[header::CONTENT_TYPE]
                    .to_str()
                    .unwrap()
                    .starts_with(content_type)
            );
            assert_eq!(
                response.headers()[header::CACHE_CONTROL],
                if path.starts_with("/vendor/") {
                    "public, max-age=31536000, immutable"
                } else {
                    "no-store"
                }
            );
            assert_eq!(response.headers()[header::CONTENT_SECURITY_POLICY], CSP);
            assert_eq!(response.headers()[header::X_FRAME_OPTIONS], "DENY");
            assert!(!response.headers().contains_key(header::SET_COOKIE));
            let body = response.text().await.unwrap();
            assert!(!body.contains("localStorage"));
            assert!(!body.contains("sessionStorage"));
            assert!(!body.contains("innerHTML"));
        }
        server.abort();
    }
}
