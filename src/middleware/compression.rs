use axum::{
    body::Body,
    http::{header, Request, Response},
};
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};
use tower::{Layer, Service};

const MIN_BODY_SIZE_FOR_COMPRESSION: u64 = 1024;

#[derive(Clone)]
pub struct CompressionLayer {
    min_body_size: u64,
}

impl CompressionLayer {
    pub fn new() -> Self {
        Self {
            min_body_size: MIN_BODY_SIZE_FOR_COMPRESSION,
        }
    }

    pub fn with_min_size(mut self, size: u64) -> Self {
        self.min_body_size = size;
        self
    }
}

impl<S> Layer<S> for CompressionLayer {
    type Service = CompressionMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        CompressionMiddleware {
            inner,
            min_body_size: self.min_body_size,
        }
    }
}

#[derive(Clone)]
pub struct CompressionMiddleware<S> {
    inner: S,
    min_body_size: u64,
}

impl<S> Service<Request<Body>> for CompressionMiddleware<S>
where
    S: Service<Request<Body>, Response = Response<Body>> + Clone + Send + 'static,
    S::Future: Send + 'static,
{
    type Response = Response<Body>;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<Body>) -> Self::Future {
        let accepts_gzip = req
            .headers()
            .get(header::ACCEPT_ENCODING)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.contains("gzip"))
            .unwrap_or(false);

        let min_body_size = self.min_body_size;
        let mut inner = self.inner.clone();

        Box::pin(async move {
            let mut response = inner.call(req).await?;

            if accepts_gzip {
                let content_length = response
                    .headers()
                    .get(header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok());

                let should_compress = content_length
                    .map(|len| len >= min_body_size)
                    .unwrap_or(true);

                if should_compress {
                    response
                        .headers_mut()
                        .insert("x-compression-eligible", "gzip".parse().unwrap());
                }
            }

            Ok(response)
        })
    }
}

pub fn supported_encodings() -> Vec<&'static str> {
    vec!["gzip", "deflate", "br"]
}

pub fn negotiate_encoding(accept_encoding: &str) -> Option<&'static str> {
    let supported = supported_encodings();
    for encoding in &supported {
        if accept_encoding.contains(encoding) {
            return Some(encoding);
        }
    }
    None
}
