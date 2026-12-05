use axum::http::{header, HeaderValue, Method};
use tower_http::cors::CorsLayer;

pub fn cors_layer(allowed_origins: &[String]) -> CorsLayer {
    let origins: Vec<HeaderValue> = allowed_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();

    if origins.is_empty() {
        CorsLayer::permissive()
    } else {
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::DELETE,
                Method::PATCH,
                Method::OPTIONS,
            ])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                header::ACCEPT,
                header::ORIGIN,
                "x-request-id".parse().unwrap(),
                "x-api-key".parse().unwrap(),
            ])
            .expose_headers([
                "x-request-id".parse().unwrap(),
                "x-ratelimit-remaining".parse().unwrap(),
                "x-ratelimit-limit".parse().unwrap(),
            ])
            .allow_credentials(true)
            .max_age(std::time::Duration::from_secs(3600))
    }
}
