use std::fmt;
use std::str::FromStr;

use iced::widget::text_editor;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum HttpMethod {
    #[default]
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

impl HttpMethod {
    pub const ALL: [Self; 7] = [
        Self::Get,
        Self::Post,
        Self::Put,
        Self::Patch,
        Self::Delete,
        Self::Head,
        Self::Options,
    ];
}

impl fmt::Display for HttpMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
        })
    }
}

impl FromStr for HttpMethod {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_ascii_uppercase().as_str() {
            "GET" => Ok(Self::Get),
            "POST" => Ok(Self::Post),
            "PUT" => Ok(Self::Put),
            "PATCH" => Ok(Self::Patch),
            "DELETE" => Ok(Self::Delete),
            "HEAD" => Ok(Self::Head),
            "OPTIONS" => Ok(Self::Options),
            _ => Err(format!("Unsupported HTTP method: {value}")),
        }
    }
}

impl From<HttpMethod> for reqwest::Method {
    fn from(value: HttpMethod) -> Self {
        match value {
            HttpMethod::Get => Self::GET,
            HttpMethod::Post => Self::POST,
            HttpMethod::Put => Self::PUT,
            HttpMethod::Patch => Self::PATCH,
            HttpMethod::Delete => Self::DELETE,
            HttpMethod::Head => Self::HEAD,
            HttpMethod::Options => Self::OPTIONS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RequestSection {
    #[default]
    Params,
    Headers,
    Body,
    Auth,
    Environment,
}

impl RequestSection {
    pub const ALL: [Self; 5] = [
        Self::Params,
        Self::Headers,
        Self::Body,
        Self::Auth,
        Self::Environment,
    ];
}

impl fmt::Display for RequestSection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Params => "Params",
            Self::Headers => "Headers",
            Self::Body => "Body",
            Self::Auth => "Auth",
            Self::Environment => "Environment",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BodyKind {
    #[default]
    None,
    Json,
    Text,
    Form,
    Multipart,
}

impl BodyKind {
    pub const ALL: [Self; 5] = [
        Self::None,
        Self::Json,
        Self::Text,
        Self::Form,
        Self::Multipart,
    ];
}

impl fmt::Display for BodyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::None => "None",
            Self::Json => "JSON",
            Self::Text => "Text",
            Self::Form => "Form URL Encoded",
            Self::Multipart => "Multipart",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AuthKind {
    #[default]
    None,
    Bearer,
    Basic,
    ApiKey,
}

impl AuthKind {
    pub const ALL: [Self; 4] = [Self::None, Self::Bearer, Self::Basic, Self::ApiKey];
}

impl fmt::Display for AuthKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::None => "No Auth",
            Self::Bearer => "Bearer Token",
            Self::Basic => "Basic Auth",
            Self::ApiKey => "API Key",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ApiKeyLocation {
    #[default]
    Header,
    Query,
}

impl ApiKeyLocation {
    pub const ALL: [Self; 2] = [Self::Header, Self::Query];
}

impl fmt::Display for ApiKeyLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Header => "Header",
            Self::Query => "Query",
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyValueRow {
    pub id: u64,
    pub enabled: bool,
    pub key: String,
    pub value: String,
}

impl KeyValueRow {
    pub fn empty(id: u64) -> Self {
        Self {
            id,
            enabled: true,
            key: String::new(),
            value: String::new(),
        }
    }

    pub fn is_effective(&self) -> bool {
        self.enabled && !self.key.trim().is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    pub kind: AuthKind,
    pub token: String,
    pub username: String,
    pub password: String,
    pub api_key_name: String,
    pub api_key_value: String,
    pub api_key_location: ApiKeyLocation,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            kind: AuthKind::None,
            token: String::new(),
            username: String::new(),
            password: String::new(),
            api_key_name: "X-API-Key".into(),
            api_key_value: String::new(),
            api_key_location: ApiKeyLocation::Header,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RequestDraft {
    pub method: HttpMethod,
    pub url: String,
    pub params: Vec<KeyValueRow>,
    pub headers: Vec<KeyValueRow>,
    pub body_kind: BodyKind,
    pub body: text_editor::Content,
    pub body_fields: Vec<KeyValueRow>,
    pub auth: AuthConfig,
    pub verify_tls: bool,
    pub ca_path: String,
    pub variables: Vec<KeyValueRow>,
}

impl RequestDraft {
    pub fn new(first_row_id: u64) -> Self {
        Self {
            method: HttpMethod::Get,
            url: String::new(),
            params: vec![KeyValueRow::empty(first_row_id)],
            headers: vec![KeyValueRow::empty(first_row_id + 1)],
            body_kind: BodyKind::None,
            body: text_editor::Content::new(),
            body_fields: vec![KeyValueRow::empty(first_row_id + 2)],
            auth: AuthConfig::default(),
            verify_tls: true,
            ca_path: String::new(),
            variables: vec![KeyValueRow::empty(first_row_id + 3)],
        }
    }

    pub fn title(&self) -> String {
        let endpoint = self
            .url
            .split('?')
            .next()
            .and_then(|url| url.rsplit('/').find(|part| !part.is_empty()))
            .unwrap_or("New request");
        format!("{} {endpoint}", self.method)
    }
}

#[derive(Debug, Clone)]
pub struct RequestSpec {
    pub method: HttpMethod,
    pub url: String,
    pub params: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body_kind: BodyKind,
    pub body: String,
    pub body_fields: Vec<(String, String)>,
    pub auth: AuthConfig,
    pub verify_tls: bool,
    pub ca_path: String,
}

impl RequestSpec {
    pub fn from_draft(draft: &RequestDraft) -> Result<Self, String> {
        let variables = draft
            .variables
            .iter()
            .filter(|row| row.is_effective())
            .map(|row| (row.key.trim().to_owned(), row.value.clone()))
            .collect::<Vec<_>>();

        let expand = |value: &str| substitute_variables(value, &variables);
        let url = expand(draft.url.trim());
        if url.is_empty() {
            return Err("Enter a URL before sending the request".into());
        }
        url::Url::parse(&url).map_err(|error| format!("Invalid URL: {error}"))?;

        Ok(Self {
            method: draft.method,
            url,
            params: effective_pairs(&draft.params, &expand),
            headers: effective_pairs(&draft.headers, &expand),
            body_kind: draft.body_kind,
            body: expand(&draft.body.text()),
            body_fields: effective_pairs(&draft.body_fields, &expand),
            auth: AuthConfig {
                kind: draft.auth.kind,
                token: expand(&draft.auth.token),
                username: expand(&draft.auth.username),
                password: expand(&draft.auth.password),
                api_key_name: expand(&draft.auth.api_key_name),
                api_key_value: expand(&draft.auth.api_key_value),
                api_key_location: draft.auth.api_key_location,
            },
            verify_tls: draft.verify_tls,
            ca_path: expand(&draft.ca_path),
        })
    }
}

fn effective_pairs(
    rows: &[KeyValueRow],
    expand: &impl Fn(&str) -> String,
) -> Vec<(String, String)> {
    rows.iter()
        .filter(|row| row.is_effective())
        .map(|row| (expand(row.key.trim()), expand(&row.value)))
        .collect()
}

pub fn substitute_variables(input: &str, variables: &[(String, String)]) -> String {
    variables
        .iter()
        .fold(input.to_owned(), |text, (name, value)| {
            text.replace(&format!("{{{{{name}}}}}"), value)
        })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseSnapshot {
    pub status: u16,
    pub status_text: String,
    pub elapsed_ms: u128,
    pub size_bytes: usize,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl ResponseSnapshot {
    pub fn pretty_body(&self) -> String {
        serde_json::from_str::<serde_json::Value>(&self.body)
            .and_then(|value| serde_json::to_string_pretty(&value))
            .unwrap_or_else(|_| self.body.clone())
    }
}

#[derive(Debug, Clone)]
pub struct HistoryItem {
    pub id: i64,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub elapsed_ms: Option<u128>,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResponseView {
    #[default]
    Pretty,
    Raw,
    Headers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarSection {
    #[default]
    History,
    Collections,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredKeyValue {
    pub enabled: bool,
    pub key: String,
    pub value: String,
}

impl StoredKeyValue {
    fn from_row(row: &KeyValueRow) -> Self {
        Self {
            enabled: row.enabled,
            key: row.key.clone(),
            value: row.value.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredRequestData {
    pub method: HttpMethod,
    pub url: String,
    pub params: Vec<StoredKeyValue>,
    pub headers: Vec<StoredKeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    pub body_fields: Vec<StoredKeyValue>,
    pub auth_kind: AuthKind,
    #[serde(default)]
    pub auth_token: String,
    pub auth_username: String,
    #[serde(default)]
    pub auth_password: String,
    pub api_key_name: String,
    #[serde(default)]
    pub api_key_value: String,
    pub api_key_location: ApiKeyLocation,
    pub verify_tls: bool,
    pub ca_path: String,
    pub variables: Vec<StoredKeyValue>,
}

impl StoredRequestData {
    pub fn from_draft(draft: &RequestDraft) -> Self {
        Self {
            method: draft.method,
            url: draft.url.clone(),
            params: store_rows(&draft.params),
            headers: store_rows(&draft.headers),
            body_kind: draft.body_kind,
            body: draft.body.text(),
            body_fields: store_rows(&draft.body_fields),
            auth_kind: draft.auth.kind,
            auth_token: draft.auth.token.clone(),
            auth_username: draft.auth.username.clone(),
            auth_password: draft.auth.password.clone(),
            api_key_name: draft.auth.api_key_name.clone(),
            api_key_value: draft.auth.api_key_value.clone(),
            api_key_location: draft.auth.api_key_location,
            verify_tls: draft.verify_tls,
            ca_path: draft.ca_path.clone(),
            variables: store_rows(&draft.variables),
        }
    }

    pub fn into_draft(self, first_row_id: u64) -> (RequestDraft, u64) {
        let mut next_row_id = first_row_id;
        let params = restore_rows(self.params, &mut next_row_id);
        let headers = restore_rows(self.headers, &mut next_row_id);
        let body_fields = restore_rows(self.body_fields, &mut next_row_id);
        let variables = restore_rows(self.variables, &mut next_row_id);

        (
            RequestDraft {
                method: self.method,
                url: self.url,
                params,
                headers,
                body_kind: self.body_kind,
                body: text_editor::Content::with_text(&self.body),
                body_fields,
                auth: AuthConfig {
                    kind: self.auth_kind,
                    token: self.auth_token,
                    username: self.auth_username,
                    password: self.auth_password,
                    api_key_name: self.api_key_name,
                    api_key_value: self.api_key_value,
                    api_key_location: self.api_key_location,
                },
                verify_tls: self.verify_tls,
                ca_path: self.ca_path,
                variables,
            },
            next_row_id,
        )
    }
}

fn store_rows(rows: &[KeyValueRow]) -> Vec<StoredKeyValue> {
    rows.iter().map(StoredKeyValue::from_row).collect()
}

fn restore_rows(rows: Vec<StoredKeyValue>, next_row_id: &mut u64) -> Vec<KeyValueRow> {
    let rows = if rows.is_empty() {
        vec![StoredKeyValue {
            enabled: true,
            key: String::new(),
            value: String::new(),
        }]
    } else {
        rows
    };

    rows.into_iter()
        .map(|row| {
            let id = *next_row_id;
            *next_row_id += 1;
            KeyValueRow {
                id,
                enabled: row.enabled,
                key: row.key,
                value: row.value,
            }
        })
        .collect()
}

#[derive(Debug, Clone)]
pub struct SavedRequestItem {
    pub id: i64,
    pub name: String,
    pub method: HttpMethod,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct CollectionItem {
    pub id: i64,
    pub name: String,
    pub requests: Vec<SavedRequestItem>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutes_known_variables() {
        let result = substitute_variables(
            "{{base_url}}/users/{{id}}",
            &[
                ("base_url".into(), "https://example.com".into()),
                ("id".into(), "7".into()),
            ],
        );
        assert_eq!(result, "https://example.com/users/7");
    }

    #[test]
    fn keeps_unknown_variables() {
        assert_eq!(substitute_variables("{{missing}}", &[]), "{{missing}}");
    }

    #[test]
    fn stored_request_keeps_local_secrets() {
        let mut draft = RequestDraft::new(1);
        draft.headers = vec![KeyValueRow {
            id: 1,
            enabled: true,
            key: "Authorization".into(),
            value: "Bearer secret".into(),
        }];
        draft.auth.token = "secret".into();
        draft.auth.password = "password".into();

        let stored = StoredRequestData::from_draft(&draft);
        assert_eq!(stored.headers[0].value, "Bearer secret");

        let (restored, _) = stored.into_draft(10);
        assert_eq!(restored.auth.token, "secret");
        assert_eq!(restored.auth.password, "password");
    }
}
