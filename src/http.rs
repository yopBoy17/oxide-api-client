use std::path::Path;
use std::time::Instant;

use base64::Engine;
use futures_util::StreamExt;
use reqwest::header::{CONTENT_TYPE, HeaderName, HeaderValue};

use crate::model::{ApiKeyLocation, AuthKind, BodyKind, HttpMethod, RequestSpec, ResponseSnapshot};

pub const RESPONSE_PREVIEW_LIMIT: usize = 50 * 1024 * 1024;

pub async fn execute(spec: RequestSpec) -> Result<ResponseSnapshot, String> {
    let mut client_builder = reqwest::Client::builder().tls_backend_rustls();

    if !spec.verify_tls {
        client_builder = client_builder.tls_danger_accept_invalid_certs(true);
    }

    if !spec.ca_path.trim().is_empty() {
        let bytes = std::fs::read(Path::new(spec.ca_path.trim()))
            .map_err(|error| format!("Cannot read custom CA file: {error}"))?;
        let certificate = reqwest::Certificate::from_pem(&bytes)
            .map_err(|error| format!("Invalid PEM certificate: {error}"))?;
        client_builder = client_builder.add_root_certificate(certificate);
    }

    let client = client_builder
        .build()
        .map_err(|error| format!("Cannot create HTTP client: {error}"))?;

    let request_url = build_request_url(&spec)?;
    let mut request = client.request(spec.method.into(), request_url);

    for (name, value) in &spec.headers {
        let name = HeaderName::from_bytes(name.as_bytes())
            .map_err(|error| format!("Invalid header name '{name}': {error}"))?;
        let value = HeaderValue::from_str(value)
            .map_err(|error| format!("Invalid header value: {error}"))?;
        request = request.header(name, value);
    }

    request = apply_auth(request, &spec)?;
    request = apply_body(request, &spec)?;

    let started = Instant::now();
    let response = request
        .send()
        .await
        .map_err(|error| format!("Request failed: {error}"))?;
    let elapsed_ms = started.elapsed().as_millis();

    let status = response.status();
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_owned(),
                value.to_str().unwrap_or("<binary header>").to_owned(),
            )
        })
        .collect::<Vec<_>>();

    let mut body = Vec::new();
    let mut stream = response.bytes_stream();
    let mut truncated = false;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|error| format!("Cannot read response body: {error}"))?;
        let remaining = RESPONSE_PREVIEW_LIMIT.saturating_sub(body.len());
        if chunk.len() > remaining {
            body.extend_from_slice(&chunk[..remaining]);
            truncated = true;
            break;
        }
        body.extend_from_slice(&chunk);
        if body.len() == RESPONSE_PREVIEW_LIMIT {
            truncated = true;
            break;
        }
    }

    let size_bytes = body.len();
    let mut body = String::from_utf8_lossy(&body).into_owned();
    if truncated {
        body.push_str("\n\n[Preview truncated at 50 MiB]");
    }

    Ok(ResponseSnapshot {
        status: status.as_u16(),
        status_text: status.canonical_reason().unwrap_or("").to_owned(),
        elapsed_ms,
        size_bytes,
        headers,
        body,
    })
}

fn apply_auth(
    mut request: reqwest::RequestBuilder,
    spec: &RequestSpec,
) -> Result<reqwest::RequestBuilder, String> {
    match spec.auth.kind {
        AuthKind::None => {}
        AuthKind::Bearer => {
            request = request.bearer_auth(&spec.auth.token);
        }
        AuthKind::Basic => {
            request = request.basic_auth(&spec.auth.username, Some(&spec.auth.password));
        }
        AuthKind::ApiKey => {
            if spec.auth.api_key_name.trim().is_empty() {
                return Err("API key name cannot be empty".into());
            }
            match spec.auth.api_key_location {
                ApiKeyLocation::Header => {
                    let name = HeaderName::from_bytes(spec.auth.api_key_name.as_bytes())
                        .map_err(|error| format!("Invalid API key header name: {error}"))?;
                    let value = HeaderValue::from_str(&spec.auth.api_key_value)
                        .map_err(|error| format!("Invalid API key value: {error}"))?;
                    request = request.header(name, value);
                }
                ApiKeyLocation::Query => {}
            }
        }
    }
    Ok(request)
}

fn apply_body(
    mut request: reqwest::RequestBuilder,
    spec: &RequestSpec,
) -> Result<reqwest::RequestBuilder, String> {
    match spec.body_kind {
        BodyKind::None => {}
        BodyKind::Json => {
            serde_json::from_str::<serde_json::Value>(&spec.body)
                .map_err(|error| format!("Invalid JSON body: {error}"))?;
            request = request
                .header(CONTENT_TYPE, "application/json")
                .body(spec.body.clone());
        }
        BodyKind::Text => {
            request = request
                .header(CONTENT_TYPE, "text/plain; charset=utf-8")
                .body(spec.body.clone());
        }
        BodyKind::Form => {
            let encoded = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(&spec.body_fields)
                .finish();
            request = request
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(encoded);
        }
        BodyKind::Multipart => {
            let form = spec
                .body_fields
                .iter()
                .fold(reqwest::multipart::Form::new(), |form, (name, value)| {
                    form.text(name.clone(), value.clone())
                });
            request = request.multipart(form);
        }
    }
    Ok(request)
}

fn build_request_url(spec: &RequestSpec) -> Result<url::Url, String> {
    let mut url = url::Url::parse(&spec.url).map_err(|error| format!("Invalid URL: {error}"))?;
    url.query_pairs_mut().extend_pairs(&spec.params);

    if spec.auth.kind == AuthKind::ApiKey && spec.auth.api_key_location == ApiKeyLocation::Query {
        url.query_pairs_mut()
            .append_pair(&spec.auth.api_key_name, &spec.auth.api_key_value);
    }

    Ok(url)
}

pub fn export_curl(spec: &RequestSpec) -> String {
    let mut parts = vec!["curl".to_owned(), "-X".to_owned(), spec.method.to_string()];

    let mut url = url::Url::parse(&spec.url).ok();
    if let Some(url) = &mut url {
        url.query_pairs_mut().extend_pairs(&spec.params);
        if spec.auth.kind == AuthKind::ApiKey && spec.auth.api_key_location == ApiKeyLocation::Query
        {
            url.query_pairs_mut()
                .append_pair(&spec.auth.api_key_name, &spec.auth.api_key_value);
        }
    }
    parts.push(shell_quote(
        url.as_ref().map(url::Url::as_str).unwrap_or(&spec.url),
    ));

    for (name, value) in &spec.headers {
        parts.push("-H".into());
        parts.push(shell_quote(&format!("{name}: {value}")));
    }

    match spec.auth.kind {
        AuthKind::Bearer => {
            parts.push("-H".into());
            parts.push(shell_quote(&format!(
                "Authorization: Bearer {}",
                spec.auth.token
            )));
        }
        AuthKind::Basic => {
            let encoded = base64::engine::general_purpose::STANDARD
                .encode(format!("{}:{}", spec.auth.username, spec.auth.password));
            parts.push("-H".into());
            parts.push(shell_quote(&format!("Authorization: Basic {encoded}")));
        }
        AuthKind::ApiKey if spec.auth.api_key_location == ApiKeyLocation::Header => {
            parts.push("-H".into());
            parts.push(shell_quote(&format!(
                "{}: {}",
                spec.auth.api_key_name, spec.auth.api_key_value
            )));
        }
        AuthKind::ApiKey | AuthKind::None => {}
    }

    match spec.body_kind {
        BodyKind::Json | BodyKind::Text => {
            parts.push("--data-raw".into());
            parts.push(shell_quote(&spec.body));
        }
        BodyKind::Form => {
            for (name, value) in &spec.body_fields {
                parts.push("--data-urlencode".into());
                parts.push(shell_quote(&format!("{name}={value}")));
            }
        }
        BodyKind::Multipart => {
            for (name, value) in &spec.body_fields {
                parts.push("-F".into());
                parts.push(shell_quote(&format!("{name}={value}")));
            }
        }
        BodyKind::None => {}
    }

    if !spec.verify_tls {
        parts.push("--insecure".into());
    }

    parts.join(" ")
}

fn shell_quote(value: &str) -> String {
    if value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-._~:/?&=%".contains(&byte))
    {
        return value.to_owned();
    }
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[derive(Debug, Clone)]
pub struct ImportedCurl {
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub body_kind: BodyKind,
    pub verify_tls: bool,
}

pub fn import_curl(command: &str) -> Result<ImportedCurl, String> {
    let tokens = shlex::split(command)
        .ok_or_else(|| "Cannot parse curl: check quotes and backslashes".to_owned())?;
    if tokens.first().map(String::as_str) != Some("curl") {
        return Err("Command must start with curl".into());
    }

    let mut method = HttpMethod::Get;
    let mut url = String::new();
    let mut headers = Vec::new();
    let mut body = String::new();
    let mut body_kind = BodyKind::None;
    let mut verify_tls = true;
    let mut index = 1;

    while index < tokens.len() {
        match tokens[index].as_str() {
            "-X" | "--request" => {
                index += 1;
                let value = tokens.get(index).ok_or("Missing method after -X")?;
                method = parse_method(value)?;
            }
            "-H" | "--header" => {
                index += 1;
                let value = tokens.get(index).ok_or("Missing header after -H")?;
                let (name, value) = value
                    .split_once(':')
                    .ok_or("Header must have the form 'Name: value'")?;
                headers.push((name.trim().to_owned(), value.trim().to_owned()));
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" => {
                index += 1;
                body = tokens
                    .get(index)
                    .ok_or("Missing body after --data")?
                    .clone();
                body_kind = if serde_json::from_str::<serde_json::Value>(&body).is_ok() {
                    BodyKind::Json
                } else {
                    BodyKind::Text
                };
                if method == HttpMethod::Get {
                    method = HttpMethod::Post;
                }
            }
            "-k" | "--insecure" => verify_tls = false,
            "--url" => {
                index += 1;
                url = tokens.get(index).ok_or("Missing URL after --url")?.clone();
            }
            token if token.starts_with("http://") || token.starts_with("https://") => {
                url = token.to_owned();
            }
            token if token.starts_with('-') => {
                return Err(format!(
                    "Unsupported curl option in the first version: {token}"
                ));
            }
            token if url.is_empty() => url = token.to_owned(),
            _ => {}
        }
        index += 1;
    }

    if url.is_empty() {
        return Err("curl command does not contain a URL".into());
    }

    Ok(ImportedCurl {
        method,
        url,
        headers,
        body,
        body_kind,
        verify_tls,
    })
}

fn parse_method(value: &str) -> Result<HttpMethod, String> {
    match value.to_ascii_uppercase().as_str() {
        "GET" => Ok(HttpMethod::Get),
        "POST" => Ok(HttpMethod::Post),
        "PUT" => Ok(HttpMethod::Put),
        "PATCH" => Ok(HttpMethod::Patch),
        "DELETE" => Ok(HttpMethod::Delete),
        "HEAD" => Ok(HttpMethod::Head),
        "OPTIONS" => Ok(HttpMethod::Options),
        _ => Err(format!("Unsupported HTTP method: {value}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AuthConfig;

    #[test]
    fn imports_basic_curl() {
        let imported = import_curl(
            "curl -X POST 'https://example.com/items' -H 'Content-Type: application/json' --data '{\"ok\":true}'",
        )
        .unwrap();

        assert_eq!(imported.method, HttpMethod::Post);
        assert_eq!(imported.url, "https://example.com/items");
        assert_eq!(imported.body_kind, BodyKind::Json);
        assert_eq!(imported.headers.len(), 1);
    }

    #[test]
    fn exports_query_and_body() {
        let spec = RequestSpec {
            method: HttpMethod::Post,
            url: "https://example.com/items".into(),
            params: vec![("page".into(), "1".into())],
            headers: vec![],
            body_kind: BodyKind::Json,
            body: "{\"ok\":true}".into(),
            body_fields: vec![],
            auth: AuthConfig::default(),
            verify_tls: true,
            ca_path: String::new(),
        };

        let curl = export_curl(&spec);
        assert!(curl.contains("page=1"));
        assert!(curl.contains("--data-raw"));
    }
}
