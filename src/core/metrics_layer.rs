//! src/core/metrics_layer.rs
//! Tower layer that records HTTP request metrics (counter, histogram, gauge).

use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
    time::Instant,
};

use axum::{extract::MatchedPath, http::Request, response::Response};
use metrics::{counter, gauge, histogram};
use tower::{Layer, Service};

/// Tower layer that wraps handlers with HTTP metrics collection.
#[derive(Clone, Default)]
pub struct MetricsLayer;

impl<S> Layer<S> for MetricsLayer {
    type Service = MetricsMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        MetricsMiddleware { inner }
    }
}

/// The middleware service produced by [`MetricsLayer`].
#[derive(Clone)]
pub struct MetricsMiddleware<S> {
    inner: S,
}

impl<S, B> Service<Request<B>> for MetricsMiddleware<S>
where
    S: Service<Request<B>, Response = Response> + Send + Clone + 'static,
    S::Future: Send + 'static,
    B: Send + 'static,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<B>) -> Self::Future {
        let method = req.method().to_string();
        let path = req
            .extensions()
            .get::<MatchedPath>()
            .map(|p| p.as_str().to_string())
            .unwrap_or_else(|| req.uri().path().to_string());

        gauge!("http_requests_in_flight").increment(1.0);
        let start = Instant::now();
        let mut inner = self.inner.clone();

        Box::pin(async move {
            let response = inner.call(req).await?;

            let status = response.status().as_u16().to_string();
            let duration = start.elapsed().as_secs_f64();

            let labels = [
                ("method", method),
                ("path", path),
                ("status", status),
            ];

            counter!("http_requests_total", &labels).increment(1);
            histogram!("http_request_duration_seconds", &labels).record(duration);
            gauge!("http_requests_in_flight").decrement(1.0);

            Ok(response)
        })
    }
}

// End of File
