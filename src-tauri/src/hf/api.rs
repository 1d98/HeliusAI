use crate::error::{AppError, Result};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const HF_BASE_URL: &str = "https://huggingface.co";
pub const HF_API_BASE_URL: &str = "https://huggingface.co/api";
const MAX_RETRIES: u32 = 3;
const INITIAL_BACKOFF_MS: u64 = 500;

#[derive(Debug, Clone)]
pub struct HfClient {
    http: reqwest::Client,
    base_url: String,
    api_base_url: String,
    token: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SearchOpts {
    pub query: Option<String>,
    pub library: Option<String>,
    pub sort: Option<String>,
    pub direction: Option<i32>,
    pub limit: Option<u32>,
    pub cursor: Option<String>,
    pub full: Option<bool>,
    pub config: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSummary {
    pub id: String, // "Qwen/Qwen2.5-7B-Instruct-GGUF"
    #[serde(default)]
    pub author: Option<String>, // "Qwen"
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub likes: u64,
    #[serde(default, rename = "lastModified")]
    pub last_modified: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub pipeline_tag: Option<String>,
    #[serde(default)]
    pub library_name: Option<String>,
    #[serde(default, rename = "trendingScore")]
    pub trending_score: Option<f64>,
    #[serde(default)]
    pub gated: bool,
    #[serde(default)]
    pub siblings: Vec<FileEntry>,
}

impl ModelSummary {
    /// True если в этом репо есть хотя бы один `.gguf` файл.
    pub fn has_gguf(&self) -> bool {
        self.siblings.iter().any(|f| f.rfilename.ends_with(".gguf"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub models: Vec<ModelSummary>,
    #[serde(default, rename = "nextCursor")]
    pub next_cursor: Option<String>,
}

impl SearchResponse {
    pub fn from_raw(raw: RawSearchResponse) -> Self {
        match raw {
            RawSearchResponse::Array(models) => Self {
                models,
                next_cursor: None,
            },
            RawSearchResponse::Object {
                models,
                next_cursor,
            } => Self {
                models,
                next_cursor,
            },
        }
    }
}

/// HF API: на старом endpoint возвращал `{"models": [...]}`, на новом — массив напрямую.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum RawSearchResponse {
    Object {
        #[serde(default)]
        models: Vec<ModelSummary>,
        #[serde(default, rename = "nextCursor")]
        next_cursor: Option<String>,
    },
    Array(Vec<ModelSummary>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub rfilename: String,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default, rename = "oid")]
    pub oid: Option<String>,
    #[serde(default)]
    pub lfs: Option<LfsInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LfsInfo {
    #[serde(default)]
    pub oid: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    #[serde(default)]
    pub siblings: Vec<FileEntry>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub likes: u64,
    #[serde(default, rename = "lastModified")]
    pub last_modified: String,
}

#[derive(Debug, Clone, Default)]
pub struct HeadInfo {
    pub size: Option<u64>,
    pub etag: Option<String>,
    pub accept_ranges: bool,
}

impl HfClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("HeliusAI/0.1.0")
            .build()
            .expect("reqwest client");
        Self {
            http,
            base_url: HF_BASE_URL.to_string(),
            api_base_url: HF_API_BASE_URL.to_string(),
            token: std::env::var("HF_TOKEN").ok(),
        }
    }

    pub fn with_token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    fn auth_headers(&self) -> HeaderMap {
        let mut h = HeaderMap::new();
        if let Some(tok) = &self.token {
            if let Ok(v) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                h.insert(AUTHORIZATION, v);
            }
        }
        h
    }

    async fn get_json_with_retry<T: for<'de> Deserialize<'de>>(&self, url: String) -> Result<T> {
        let mut attempt = 0u32;
        loop {
            let resp_result = self
                .http
                .get(&url)
                .headers(self.auth_headers())
                .send()
                .await;
            let resp = match resp_result {
                Ok(r) => r,
                Err(e) => {
                    if attempt < MAX_RETRIES {
                        let backoff = INITIAL_BACKOFF_MS * 2u64.pow(attempt);
                        tracing::warn!(
                            "HF API transport error on {url}: {e}, retry in {backoff}ms (attempt {attempt})"
                        );
                        tokio::time::sleep(Duration::from_millis(backoff)).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(AppError::Internal(format!("GET {url}: {e}")));
                }
            };
            let status = resp.status();
            if status == reqwest::StatusCode::TOO_MANY_REQUESTS && attempt < MAX_RETRIES {
                let backoff = INITIAL_BACKOFF_MS * 2u64.pow(attempt);
                tracing::warn!("HF API 429 on {url}, retry in {backoff}ms (attempt {attempt})");
                tokio::time::sleep(Duration::from_millis(backoff)).await;
                attempt += 1;
                continue;
            }
            if status.is_server_error() && attempt < MAX_RETRIES {
                let backoff = INITIAL_BACKOFF_MS * 2u64.pow(attempt);
                tracing::warn!(
                    "HF API {status} on {url}, retry in {backoff}ms (attempt {attempt})"
                );
                tokio::time::sleep(Duration::from_millis(backoff)).await;
                attempt += 1;
                continue;
            }
            if !status.is_success() {
                let body = resp.text().await.unwrap_or_default();
                // Если ответ HTML — это скорее всего Cloudflare/лимитинг/ошибка сети, не JSON-API.
                let preview = if body.len() > 200 {
                    format!("{}…[truncated]", &body[..200])
                } else {
                    body
                };
                return Err(AppError::Internal(format!(
                    "GET {url}: {status} body: {preview}"
                )));
            }
            // Сначала читаем тело как bytes — чтобы при ошибке парсинга показать содержимое.
            let bytes = match resp.bytes().await {
                Ok(b) => b,
                Err(e) => {
                    return Err(AppError::Internal(format!("read body {url}: {e}")));
                }
            };
            // Проверяем что это JSON (иногда HF редиректит на HTML).
            let trimmed = bytes.as_ref().iter().take(64).copied().collect::<Vec<u8>>();
            let preview = String::from_utf8_lossy(&trimmed);
            if !preview.trim_start().starts_with('[') && !preview.trim_start().starts_with('{') {
                let body_str = String::from_utf8_lossy(&bytes);
                let snippet: String = body_str.chars().take(200).collect();
                tracing::warn!("HF API {url} returned non-JSON (status {status}): {snippet}");
                if attempt < MAX_RETRIES {
                    let backoff = INITIAL_BACKOFF_MS * 2u64.pow(attempt);
                    tokio::time::sleep(Duration::from_millis(backoff)).await;
                    attempt += 1;
                    continue;
                }
                return Err(AppError::Internal(format!(
                    "parse {url}: non-JSON response, body starts with: {snippet}"
                )));
            }
            return serde_json::from_slice::<T>(&bytes).map_err(|e| {
                let body_str = String::from_utf8_lossy(&bytes);
                let snippet: String = body_str.chars().take(200).collect();
                AppError::Internal(format!("parse {url}: {e}, body: {snippet}"))
            });
        }
    }

    pub async fn search(&self, opts: SearchOpts) -> Result<SearchResponse> {
        let mut params: Vec<(&str, String)> = Vec::new();
        if let Some(q) = &opts.query {
            params.push(("search", q.clone()));
        }
        if let Some(l) = &opts.library {
            params.push(("library", l.clone()));
        }
        if let Some(s) = &opts.sort {
            params.push(("sort", s.clone()));
        }
        if let Some(d) = opts.direction {
            params.push(("direction", d.to_string()));
        }
        if let Some(l) = opts.limit {
            params.push(("limit", l.to_string()));
        }
        if let Some(c) = &opts.cursor {
            params.push(("cursor", c.clone()));
        }
        if opts.full.unwrap_or(false) {
            params.push(("full", "true".to_string()));
        }
        if let Some(c) = &opts.config {
            params.push(("config", c.clone()));
        }

        let qs = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(params.iter().map(|(k, v)| (*k, v.as_str())))
            .finish();
        let url = format!("{}/models?{}", self.api_base_url, qs);
        let raw: RawSearchResponse = self.get_json_with_retry(url).await?;
        let mut resp = SearchResponse::from_raw(raw);
        // Доп. фильтр: если запрошен library=gguf, отбрасываем модели, у которых нет .gguf файлов.
        if opts.library.as_deref() == Some("gguf") {
            resp.models.retain(|m| m.has_gguf());
        }
        Ok(resp)
    }

    pub async fn model_info(&self, repo: &str) -> Result<ModelInfo> {
        let url = format!("{}/models/{}", self.api_base_url, repo);
        self.get_json_with_retry(url).await
    }

    pub async fn model_files(&self, repo: &str) -> Result<Vec<FileEntry>> {
        let info = self.model_info(repo).await?;
        let mut entries: Vec<FileEntry> = info
            .siblings
            .into_iter()
            .filter(|f| {
                f.rfilename.ends_with(".gguf")
                    || f.rfilename.ends_with(".mmproj")
                    || f.rfilename.ends_with(".md")
            })
            .collect();

        // Определяем файлы, у которых неизвестен размер
        let need_size: Vec<String> = entries
            .iter()
            .filter(|e| e.size.is_none() && e.lfs.as_ref().and_then(|l| l.size).is_none())
            .map(|e| e.rfilename.clone())
            .collect();

        if !need_size.is_empty() {
            // Параллельный HEAD с ограничением (max 6 одновременно)
            let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(6));
            let mut tasks = Vec::new();
            for filename in need_size {
                let url = self.resolve_url(repo, &filename);
                let http = self.http.clone();
                let headers = self.auth_headers();
                let sem = sem.clone();
                tasks.push(tokio::spawn(async move {
                    let _permit = sem.acquire().await.ok()?;
                    let resp = http.head(&url).headers(headers).send().await.ok()?;
                    let size = resp
                        .headers()
                        .get(reqwest::header::CONTENT_LENGTH)
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.parse::<u64>().ok());
                    Some((filename, size))
                }));
            }
            for t in tasks {
                if let Ok(Some((filename, size))) = t.await {
                    if let Some(e) = entries.iter_mut().find(|e| e.rfilename == filename) {
                        e.size = size;
                    }
                }
            }
        }

        Ok(entries)
    }

    pub fn resolve_url(&self, repo: &str, file: &str) -> String {
        format!("{}/{}/resolve/main/{}", self.base_url, repo, file)
    }

    pub async fn head(&self, url: &str) -> Result<HeadInfo> {
        let resp = self
            .http
            .head(url)
            .headers(self.auth_headers())
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("HEAD {url}: {e}")))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(AppError::Internal(format!("HEAD {url}: {status}")));
        }
        let headers = resp.headers();
        let size = headers
            .get(reqwest::header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok());
        let etag = headers
            .get(reqwest::header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let accept_ranges = headers
            .get("accept-ranges")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_lowercase() == "bytes")
            .unwrap_or(false);
        Ok(HeadInfo {
            size,
            etag,
            accept_ranges,
        })
    }
}

impl Default for HfClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    const HF_FIXTURE: &str = include_str!("../../tests/fixtures/hf_search.json");

    #[test]
    fn parse_search_response_from_array() {
        // HF API сейчас возвращает массив напрямую, не объект.
        let raw: RawSearchResponse = serde_json::from_str(HF_FIXTURE).unwrap();
        let resp = SearchResponse::from_raw(raw);
        assert!(
            resp.models.len() >= 3,
            "fixture should have at least 3 models, got {}",
            resp.models.len()
        );
        let first = &resp.models[0];
        assert!(!first.id.is_empty());
        assert_eq!(first.id, "Qwen/Qwen2.5-7B-Instruct-GGUF");
        assert_eq!(first.author.as_deref(), Some("Qwen"));
        assert!(first.downloads > 0);
        assert!(first.trending_score.is_some());
        // has_gguf работает по siblings
        let gguf_models: Vec<_> = resp.models.iter().filter(|m| m.has_gguf()).collect();
        assert!(gguf_models.len() >= 3);
        // Репо без .gguf ("SomeOrg/no-gguf-here") — has_gguf() == false
        let no_gguf = resp.models.iter().find(|m| m.id == "SomeOrg/no-gguf-here");
        assert!(no_gguf.is_some());
        assert!(!no_gguf.unwrap().has_gguf());
    }

    #[test]
    fn parse_search_response_from_object_legacy() {
        // Старый формат: {"models":[...], "nextCursor":"..."}
        let json = r#"{"models":[{"id":"foo/bar","downloads":100}],"nextCursor":"abc"}"#;
        let raw: RawSearchResponse = serde_json::from_str(json).unwrap();
        let resp = SearchResponse::from_raw(raw);
        assert_eq!(resp.models.len(), 1);
        assert_eq!(resp.next_cursor.as_deref(), Some("abc"));
    }

    #[test]
    fn parse_model_info_with_siblings() {
        let json = r#"{
            "id": "Qwen/Qwen2.5-7B-Instruct-GGUF",
            "siblings": [
                {"rfilename": "qwen2.5-7b-instruct-q5_k_m.gguf", "size": 4930000000, "lfs": {"oid": "sha256:abc", "size": 4930000000}},
                {"rfilename": "README.md"}
            ],
            "tags": ["gguf"],
            "downloads": 1000,
            "likes": 50,
            "lastModified": "2024-12-01T00:00:00.000Z"
        }"#;
        let info: ModelInfo = serde_json::from_str(json).unwrap();
        assert_eq!(info.siblings.len(), 2);
        let gguf = info
            .siblings
            .iter()
            .find(|f| f.rfilename.ends_with(".gguf"))
            .unwrap();
        assert!(gguf.size.unwrap() > 4_000_000_000);
    }

    #[test]
    fn resolve_url_format() {
        let client = HfClient::new();
        let url = client.resolve_url(
            "Qwen/Qwen2.5-7B-Instruct-GGUF",
            "qwen2.5-7b-instruct-q4_k_m.gguf",
        );
        assert_eq!(
            url,
            "https://huggingface.co/Qwen/Qwen2.5-7B-Instruct-GGUF/resolve/main/qwen2.5-7b-instruct-q4_k_m.gguf"
        );
    }

    #[test]
    fn model_files_filters_extensions() {
        let json = r#"{
            "id": "org/repo",
            "siblings": [
                {"rfilename": "model.gguf"},
                {"rfilename": "model.mmproj"},
                {"rfilename": "README.md"},
                {"rfilename": "config.json"},
                {"rfilename": "tokenizer.model"}
            ]
        }"#;
        let info: ModelInfo = serde_json::from_str(json).unwrap();
        let keep: Vec<String> = info
            .siblings
            .iter()
            .filter(|f| {
                f.rfilename.ends_with(".gguf")
                    || f.rfilename.ends_with(".mmproj")
                    || f.rfilename.ends_with(".md")
            })
            .map(|f| f.rfilename.clone())
            .collect();
        assert_eq!(keep.len(), 3);
        assert!(keep.iter().any(|n| n == "model.gguf"));
        assert!(keep.iter().any(|n| n == "model.mmproj"));
        assert!(keep.iter().any(|n| n == "README.md"));
    }

    #[tokio::test]
    async fn search_calls_correct_endpoint() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/models"))
            .and(query_param("library", "gguf"))
            .respond_with(ResponseTemplate::new(200).set_body_string(HF_FIXTURE))
            .expect(1..)
            .mount(&server)
            .await;

        let client = HfClient {
            http: reqwest::Client::new(),
            base_url: server.uri(),
            api_base_url: format!("{}/api", server.uri()),
            token: None,
        };
        let resp = client
            .search(SearchOpts {
                library: Some("gguf".into()),
                ..Default::default()
            })
            .await
            .unwrap();
        assert!(!resp.models.is_empty());
    }

    #[tokio::test]
    async fn search_retries_on_429() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/models"))
            .respond_with(ResponseTemplate::new(429))
            .up_to_n_times(2)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/models"))
            .respond_with(ResponseTemplate::new(200).set_body_string(r#"{"models":[]}"#))
            .mount(&server)
            .await;

        let client = HfClient {
            http: reqwest::Client::new(),
            base_url: server.uri(),
            api_base_url: format!("{}/api", server.uri()),
            token: None,
        };
        let resp = client.search(SearchOpts::default()).await.unwrap();
        assert!(resp.models.is_empty());
    }

    #[tokio::test]
    async fn search_retries_on_non_json_response() {
        let server = MockServer::start().await;
        // Первые 2 раза — HTML-страница (Cloudflare-like), третий — нормальный JSON.
        Mock::given(method("GET"))
            .and(path("/api/models"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("content-type", "text/html")
                    .set_body_string("<html><body>Rate limited</body></html>"),
            )
            .up_to_n_times(2)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/models"))
            .respond_with(ResponseTemplate::new(200).set_body_string("[]"))
            .mount(&server)
            .await;

        let client = HfClient {
            http: reqwest::Client::new(),
            base_url: server.uri(),
            api_base_url: format!("{}/api", server.uri()),
            token: None,
        };
        let resp = client.search(SearchOpts::default()).await.unwrap();
        assert!(resp.models.is_empty());
    }
}
