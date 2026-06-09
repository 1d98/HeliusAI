use crate::error::{AppError, Result};
use std::time::{Duration, Instant};

pub enum HealthStatus {
    Ready,
    Timeout,
}

const REQUEST_TIMEOUT_SECS: u64 = 2;

pub async fn wait_ready(
    base_url: &str,
    timeout_secs: u64,
    interval_ms: u64,
) -> Result<HealthStatus> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
        .build()
        .map_err(|e| AppError::Internal(format!("reqwest build: {e}")))?;

    let models_url = format!("{base_url}/v1/models");
    let health_url = format!("{base_url}/health");
    let start = Instant::now();
    let timeout = Duration::from_secs(timeout_secs);
    let poll = Duration::from_millis(interval_ms);

    while start.elapsed() < timeout {
        if let Ok(resp) = client.get(&models_url).send().await {
            if resp.status().is_success() {
                return Ok(HealthStatus::Ready);
            }
        }
        if let Ok(resp) = client.get(&health_url).send().await {
            if resp.status().is_success() {
                return Ok(HealthStatus::Ready);
            }
        }
        tokio::time::sleep(poll).await;
    }

    Ok(HealthStatus::Timeout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn wait_ready_returns_ready_when_models_endpoint_responds() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v1/models"))
            .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"data":[]}"#))
            .expect(1..)
            .mount(&server)
            .await;

        let url = server.uri();
        let status = wait_ready(&url, 5, 50).await.unwrap();
        assert!(matches!(status, HealthStatus::Ready));
    }

    #[tokio::test]
    async fn wait_ready_returns_timeout_when_server_unreachable() {
        let status = wait_ready("http://127.0.0.1:1", 1, 100).await.unwrap();
        assert!(matches!(status, HealthStatus::Timeout));
    }

    #[tokio::test]
    async fn wait_ready_returns_ready_via_health_endpoint() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/health"))
            .respond_with(ResponseTemplate::new(200).set_body_string("ok"))
            .mount(&server)
            .await;

        let status = wait_ready(&server.uri(), 5, 50).await.unwrap();
        assert!(matches!(status, HealthStatus::Ready));
    }
}
