#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod http;
mod json_highlighter;
mod model;
mod storage;
mod style;

use iced::task::Handle;
use iced::widget::{
    Column, Id, button, checkbox, column, container, pick_list, row, rule, scrollable, space, text,
    text_editor, text_input,
};
use iced::{Element, Length, Subscription, Task, keyboard};

use model::{
    ApiKeyLocation, AuthKind, BodyKind, CollectionItem, HistoryItem, HttpMethod, KeyValueRow,
    RequestDraft, RequestSection, RequestSpec, ResponseSnapshot, ResponseView, SidebarSection,
    StoredRequestData,
};

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("Oxide Client")
        .theme(style::theme())
        .subscription(App::subscription)
        .window(iced::window::Settings {
            size: iced::Size::new(1360.0, 860.0),
            min_size: Some(iced::Size::new(1040.0, 680.0)),
            icon: application_icon(),
            ..iced::window::Settings::default()
        })
        .antialiasing(true)
        .run()
}

fn application_icon() -> Option<iced::window::Icon> {
    let bitmap = include_bytes!("../assets/oxide-icon.bmp");
    if bitmap.len() < 54 || &bitmap[..2] != b"BM" {
        return None;
    }

    let pixel_offset = u32::from_le_bytes(bitmap[10..14].try_into().ok()?) as usize;
    let width = i32::from_le_bytes(bitmap[18..22].try_into().ok()?);
    let height = i32::from_le_bytes(bitmap[22..26].try_into().ok()?);
    let bits_per_pixel = u16::from_le_bytes(bitmap[28..30].try_into().ok()?);
    if width <= 0 || height == 0 || bits_per_pixel != 24 {
        return None;
    }

    let width = width as usize;
    let top_down = height < 0;
    let height = height.unsigned_abs() as usize;
    let row_size = (width * 3).div_ceil(4) * 4;
    let required = pixel_offset.checked_add(row_size.checked_mul(height)?)?;
    if bitmap.len() < required {
        return None;
    }

    let mut rgba = Vec::with_capacity(width * height * 4);
    for output_y in 0..height {
        let source_y = if top_down {
            output_y
        } else {
            height - output_y - 1
        };
        let row_start = pixel_offset + source_y * row_size;
        for x in 0..width {
            let pixel = row_start + x * 3;
            rgba.extend_from_slice(&[bitmap[pixel + 2], bitmap[pixel + 1], bitmap[pixel], 255]);
        }
    }

    iced::window::icon::from_rgba(rgba, width as u32, height as u32).ok()
}

struct RequestTab {
    id: u64,
    title: String,
    draft: RequestDraft,
    response: Option<ResponseSnapshot>,
    response_content: text_editor::Content,
    saved_request_id: Option<i64>,
}

impl RequestTab {
    fn new(id: u64, first_row_id: u64) -> Self {
        Self {
            id,
            title: "GET New request".into(),
            draft: RequestDraft::new(first_row_id),
            response: None,
            response_content: text_editor::Content::new(),
            saved_request_id: None,
        }
    }

    fn from_draft(id: u64, draft: RequestDraft, saved_request_id: Option<i64>) -> Self {
        let title = draft.title();
        Self {
            id,
            title,
            draft,
            response: None,
            response_content: text_editor::Content::new(),
            saved_request_id,
        }
    }
}

struct App {
    tabs: Vec<RequestTab>,
    active_tab_id: u64,
    active_section: RequestSection,
    response_view: ResponseView,
    sidebar_section: SidebarSection,
    history: Vec<HistoryItem>,
    collections: Vec<CollectionItem>,
    selected_collection_id: Option<i64>,
    new_collection_name: String,
    next_tab_id: u64,
    next_row_id: u64,
    in_flight: Option<(u64, Handle)>,
    pending_request: Option<(u64, RequestSpec)>,
    notice: Option<String>,
    import_open: bool,
    import_content: text_editor::Content,
    response_search_open: bool,
    response_search_query: String,
    response_search_index: usize,
    response_search_input_id: Id,
    auth_secrets_visible: bool,
}

#[derive(Debug, Clone, Copy)]
enum RowGroup {
    Params,
    Headers,
    Body,
    Variables,
}

#[derive(Debug, Clone, Copy)]
enum RowField {
    Key,
    Value,
}

#[derive(Debug, Clone)]
enum Message {
    NewTab,
    ActivateTab(u64),
    CloseTab(u64),
    MethodChanged(HttpMethod),
    UrlChanged(String),
    SectionChanged(RequestSection),
    BodyKindChanged(BodyKind),
    BodyEdited(text_editor::Action),
    AuthKindChanged(AuthKind),
    AuthTokenChanged(String),
    AuthUsernameChanged(String),
    AuthPasswordChanged(String),
    ApiKeyNameChanged(String),
    ApiKeyValueChanged(String),
    ApiKeyLocationChanged(ApiKeyLocation),
    ToggleAuthSecrets,
    VerifyTlsChanged(bool),
    CaPathChanged(String),
    RowChanged(RowGroup, u64, RowField, String),
    RowToggled(RowGroup, u64, bool),
    AddRow(RowGroup),
    RemoveRow(RowGroup, u64),
    Send,
    Cancel,
    RequestFinished(u64, Result<ResponseSnapshot, String>),
    ResponseViewChanged(ResponseView),
    ResponseEdited(text_editor::Action),
    CopyResponse,
    CopyCompactResponse,
    OpenResponseSearch,
    CloseResponseSearch,
    ResponseSearchChanged(String),
    SearchNext,
    SearchPrevious,
    SidebarSectionChanged(SidebarSection),
    NewCollectionNameChanged(String),
    CreateCollection,
    SelectCollection(i64),
    SaveToCollection(i64),
    LoadCollectionRequest(i64),
    OpenImport,
    CloseImport,
    ImportEdited(text_editor::Action),
    ApplyImport,
    ExportCurl,
    LoadHistory(i64),
    ClearHistory,
}

impl App {
    fn new() -> Self {
        let mut notice = None;
        let history = storage::load_history().unwrap_or_else(|error| {
            notice = Some(error);
            Vec::new()
        });
        let collections = storage::load_collections().unwrap_or_else(|error| {
            notice = Some(error);
            Vec::new()
        });
        let selected_collection_id = collections.first().map(|collection| collection.id);

        Self {
            tabs: vec![RequestTab::new(1, 1)],
            active_tab_id: 1,
            active_section: RequestSection::Params,
            response_view: ResponseView::Pretty,
            sidebar_section: SidebarSection::History,
            history,
            collections,
            selected_collection_id,
            new_collection_name: String::new(),
            next_tab_id: 2,
            next_row_id: 5,
            in_flight: None,
            pending_request: None,
            notice,
            import_open: false,
            import_content: text_editor::Content::new(),
            response_search_open: false,
            response_search_query: String::new(),
            response_search_index: 0,
            response_search_input_id: Id::unique(),
            auth_secrets_visible: false,
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        iced::event::listen_with(|event, _status, _window| match event {
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if modifiers.command()
                    && matches!(
                        key,
                        keyboard::Key::Character(ref value)
                            if value.as_str().eq_ignore_ascii_case("f")
                    ) =>
            {
                Some(Message::OpenResponseSearch)
            }
            iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) => Some(Message::CloseResponseSearch),
            _ => None,
        })
    }

    fn active_tab(&self) -> &RequestTab {
        self.tabs
            .iter()
            .find(|tab| tab.id == self.active_tab_id)
            .expect("active tab must exist")
    }

    fn active_tab_mut(&mut self) -> &mut RequestTab {
        self.tabs
            .iter_mut()
            .find(|tab| tab.id == self.active_tab_id)
            .expect("active tab must exist")
    }

    fn rows_mut(&mut self, group: RowGroup) -> &mut Vec<KeyValueRow> {
        let tab = self.active_tab_mut();
        match group {
            RowGroup::Params => &mut tab.draft.params,
            RowGroup::Headers => &mut tab.draft.headers,
            RowGroup::Body => &mut tab.draft.body_fields,
            RowGroup::Variables => &mut tab.draft.variables,
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let mut autosave = false;

        match message {
            Message::NewTab => {
                let tab_id = self.next_tab_id;
                self.next_tab_id += 1;
                let first_row_id = self.next_row_id;
                self.next_row_id += 4;
                self.tabs.push(RequestTab::new(tab_id, first_row_id));
                self.active_tab_id = tab_id;
                self.active_section = RequestSection::Params;
                self.response_view = ResponseView::Pretty;
                self.auth_secrets_visible = false;
            }
            Message::ActivateTab(id) => {
                if self.tabs.iter().any(|tab| tab.id == id) {
                    self.active_tab_id = id;
                    self.refresh_response_content();
                    self.auth_secrets_visible = false;
                }
            }
            Message::CloseTab(id) => {
                if self.tabs.len() > 1 && self.in_flight.as_ref().map(|item| item.0) != Some(id) {
                    let removed_index = self.tabs.iter().position(|tab| tab.id == id);
                    self.tabs.retain(|tab| tab.id != id);
                    if self.active_tab_id == id {
                        let next_index = removed_index
                            .unwrap_or(0)
                            .min(self.tabs.len().saturating_sub(1));
                        self.active_tab_id = self.tabs[next_index].id;
                    }
                }
            }
            Message::MethodChanged(method) => {
                let tab = self.active_tab_mut();
                tab.draft.method = method;
                tab.title = tab.draft.title();
                autosave = true;
            }
            Message::UrlChanged(url) => {
                let tab = self.active_tab_mut();
                tab.draft.url = url;
                tab.title = tab.draft.title();
                autosave = true;
            }
            Message::SectionChanged(section) => self.active_section = section,
            Message::BodyKindChanged(kind) => {
                self.active_tab_mut().draft.body_kind = kind;
                autosave = true;
            }
            Message::BodyEdited(action) => {
                autosave = action.is_edit();
                self.active_tab_mut().draft.body.perform(action);
            }
            Message::AuthKindChanged(kind) => {
                self.active_tab_mut().draft.auth.kind = kind;
                autosave = true;
            }
            Message::AuthTokenChanged(value) => {
                self.active_tab_mut().draft.auth.token = value;
                autosave = true;
            }
            Message::AuthUsernameChanged(value) => {
                self.active_tab_mut().draft.auth.username = value;
                autosave = true;
            }
            Message::AuthPasswordChanged(value) => {
                self.active_tab_mut().draft.auth.password = value;
                autosave = true;
            }
            Message::ApiKeyNameChanged(value) => {
                self.active_tab_mut().draft.auth.api_key_name = value;
                autosave = true;
            }
            Message::ApiKeyValueChanged(value) => {
                self.active_tab_mut().draft.auth.api_key_value = value;
                autosave = true;
            }
            Message::ApiKeyLocationChanged(value) => {
                self.active_tab_mut().draft.auth.api_key_location = value;
                autosave = true;
            }
            Message::ToggleAuthSecrets => {
                self.auth_secrets_visible = !self.auth_secrets_visible;
            }
            Message::VerifyTlsChanged(value) => {
                self.active_tab_mut().draft.verify_tls = value;
                autosave = true;
            }
            Message::CaPathChanged(value) => {
                self.active_tab_mut().draft.ca_path = value;
                autosave = true;
            }
            Message::RowChanged(group, id, field, value) => {
                if let Some(row) = self.rows_mut(group).iter_mut().find(|row| row.id == id) {
                    match field {
                        RowField::Key => row.key = value,
                        RowField::Value => row.value = value,
                    }
                    autosave = true;
                }
            }
            Message::RowToggled(group, id, enabled) => {
                if let Some(row) = self.rows_mut(group).iter_mut().find(|row| row.id == id) {
                    row.enabled = enabled;
                    autosave = true;
                }
            }
            Message::AddRow(group) => {
                let id = self.next_row_id;
                self.next_row_id += 1;
                self.rows_mut(group).push(KeyValueRow::empty(id));
                autosave = true;
            }
            Message::RemoveRow(group, id) => {
                let rows = self.rows_mut(group);
                if rows.len() > 1 {
                    rows.retain(|row| row.id != id);
                } else if let Some(row) = rows.first_mut() {
                    row.key.clear();
                    row.value.clear();
                    row.enabled = true;
                }
                autosave = true;
            }
            Message::Send => return self.start_request(),
            Message::Cancel => {
                if let Some((_, handle)) = self.in_flight.take() {
                    handle.abort();
                    self.pending_request = None;
                    self.notice = Some("Request cancelled".into());
                }
            }
            Message::RequestFinished(tab_id, result) => {
                self.in_flight = None;
                let request = self
                    .pending_request
                    .take()
                    .filter(|(pending_tab_id, _)| *pending_tab_id == tab_id)
                    .map(|(_, request)| request);

                match result {
                    Ok(response) => {
                        let history_error = request.as_ref().and_then(|request| {
                            storage::save_history(request, Some(&response)).err()
                        });
                        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == tab_id) {
                            tab.response = Some(response);
                        }
                        self.notice = history_error.or_else(|| Some("Request completed".into()));
                    }
                    Err(error) => {
                        if let Some(request) = &request {
                            let _ = storage::save_history(request, None);
                        }
                        self.notice = Some(error);
                    }
                }
                self.history = storage::load_history().unwrap_or_default();
                self.refresh_response_content();
            }
            Message::ResponseViewChanged(view) => {
                self.response_view = view;
                self.refresh_response_content();
            }
            Message::ResponseEdited(action) => {
                self.active_tab_mut().response_content.perform(action);
            }
            Message::CopyResponse => {
                let response = self.active_tab().response_content.text();
                if response.is_empty() {
                    self.notice = Some("Нет ответа для копирования".into());
                } else {
                    self.notice = Some("Ответ скопирован".into());
                    return iced::clipboard::write(response);
                }
            }
            Message::CopyCompactResponse => {
                let response = self
                    .active_tab()
                    .response
                    .as_ref()
                    .map(|response| response.body.as_str())
                    .unwrap_or_default();
                if response.is_empty() {
                    self.notice = Some("Нет ответа для копирования".into());
                } else {
                    let compact = serde_json::from_str::<serde_json::Value>(response)
                        .and_then(|value| serde_json::to_string(&value))
                        .unwrap_or_else(|_| {
                            response
                                .chars()
                                .filter(|value| !value.is_whitespace())
                                .collect()
                        });
                    self.notice = Some("Сжатый ответ скопирован".into());
                    return iced::clipboard::write(compact);
                }
            }
            Message::OpenResponseSearch => {
                if self.active_tab().response.is_some() {
                    self.response_search_open = true;
                    self.select_response_match();
                    return iced::widget::operation::focus(self.response_search_input_id.clone());
                }
            }
            Message::CloseResponseSearch => {
                self.response_search_open = false;
                self.response_search_query.clear();
                self.response_search_index = 0;
            }
            Message::ResponseSearchChanged(query) => {
                self.response_search_query = query;
                self.response_search_index = 0;
                self.select_response_match();
            }
            Message::SearchNext => {
                let matches = self.response_matches();
                if !matches.is_empty() {
                    self.response_search_index = (self.response_search_index + 1) % matches.len();
                    self.select_response_match();
                }
            }
            Message::SearchPrevious => {
                let matches = self.response_matches();
                if !matches.is_empty() {
                    self.response_search_index = self
                        .response_search_index
                        .checked_sub(1)
                        .unwrap_or(matches.len() - 1);
                    self.select_response_match();
                }
            }
            Message::SidebarSectionChanged(section) => self.sidebar_section = section,
            Message::NewCollectionNameChanged(name) => self.new_collection_name = name,
            Message::CreateCollection => {
                let name = self.new_collection_name.trim().to_owned();
                match storage::create_collection(&name) {
                    Ok(id) => {
                        self.new_collection_name.clear();
                        self.selected_collection_id = Some(id);
                        self.collections = storage::load_collections().unwrap_or_default();
                        self.notice = Some(format!("Коллекция «{name}» создана"));
                    }
                    Err(error) => self.notice = Some(error),
                }
            }
            Message::SelectCollection(id) => self.selected_collection_id = Some(id),
            Message::SaveToCollection(collection_id) => {
                let request = StoredRequestData::from_draft(&self.active_tab().draft);
                let name = self.active_tab().draft.title();
                let saved_request_id = self.active_tab().saved_request_id;
                let result = if let Some(id) = saved_request_id {
                    storage::update_collection_request(id, &name, &request).map(|()| id)
                } else {
                    storage::save_collection_request(collection_id, &name, &request)
                };
                match result {
                    Ok(id) => {
                        self.active_tab_mut().saved_request_id = Some(id);
                        self.collections = storage::load_collections().unwrap_or_default();
                        self.selected_collection_id = Some(collection_id);
                        self.notice = Some("Запрос сохранён локально".into());
                    }
                    Err(error) => self.notice = Some(error),
                }
            }
            Message::LoadCollectionRequest(id) => match storage::load_collection_request(id) {
                Ok(request) => {
                    let (draft, next_row_id) = request.into_draft(self.next_row_id);
                    self.next_row_id = next_row_id;
                    let tab_id = self.next_tab_id;
                    self.next_tab_id += 1;
                    self.tabs
                        .push(RequestTab::from_draft(tab_id, draft, Some(id)));
                    self.active_tab_id = tab_id;
                    self.active_section = RequestSection::Params;
                    self.response_view = ResponseView::Pretty;
                    self.auth_secrets_visible = false;
                    self.notice = Some("Сохранённый запрос открыт в новой вкладке".into());
                }
                Err(error) => self.notice = Some(error),
            },
            Message::OpenImport => {
                self.import_open = true;
                self.import_content = text_editor::Content::new();
            }
            Message::CloseImport => self.import_open = false,
            Message::ImportEdited(action) => self.import_content.perform(action),
            Message::ApplyImport => {
                if self.apply_import() {
                    autosave = true;
                }
            }
            Message::ExportCurl => return self.export_curl(),
            Message::LoadHistory(id) => {
                if let Some(item) = self.history.iter().find(|item| item.id == id).cloned() {
                    let tab = self.active_tab_mut();
                    tab.draft.method = parse_history_method(&item.method);
                    tab.draft.url = item.url;
                    tab.title = tab.draft.title();
                    self.notice = Some("Метод и URL загружены из истории".into());
                    autosave = true;
                }
            }
            Message::ClearHistory => match storage::clear_history() {
                Ok(()) => {
                    self.history.clear();
                    self.notice = Some("История очищена".into());
                }
                Err(error) => self.notice = Some(error),
            },
        }

        if autosave {
            self.autosave_active_collection_request();
        }

        Task::none()
    }

    fn start_request(&mut self) -> Task<Message> {
        if self.in_flight.is_some() {
            return Task::none();
        }

        let tab_id = self.active_tab_id;
        let spec = match RequestSpec::from_draft(&self.active_tab().draft) {
            Ok(spec) => spec,
            Err(error) => {
                self.notice = Some(error);
                return Task::none();
            }
        };

        self.active_tab_mut().response = None;
        self.pending_request = Some((tab_id, spec.clone()));
        self.notice = Some("Sending request…".into());

        let task = Task::perform(http::execute(spec), move |result| {
            Message::RequestFinished(tab_id, result)
        });
        let (task, handle) = task.abortable();
        self.in_flight = Some((tab_id, handle));
        task
    }

    fn export_curl(&mut self) -> Task<Message> {
        match RequestSpec::from_draft(&self.active_tab().draft) {
            Ok(spec) => {
                self.notice = Some("curl copied to clipboard".into());
                iced::clipboard::write(http::export_curl(&spec))
            }
            Err(error) => {
                self.notice = Some(error);
                Task::none()
            }
        }
    }

    fn apply_import(&mut self) -> bool {
        match http::import_curl(&self.import_content.text()) {
            Ok(imported) => {
                let start_id = self.next_row_id;
                self.next_row_id += imported.headers.len() as u64 + 1;
                let tab = self.active_tab_mut();
                tab.draft.method = imported.method;
                tab.draft.url = imported.url;
                tab.draft.headers = if imported.headers.is_empty() {
                    vec![KeyValueRow::empty(start_id)]
                } else {
                    imported
                        .headers
                        .into_iter()
                        .enumerate()
                        .map(|(index, (key, value))| KeyValueRow {
                            id: start_id + index as u64,
                            enabled: true,
                            key,
                            value,
                        })
                        .collect()
                };
                tab.draft.body_kind = imported.body_kind;
                tab.draft.body = text_editor::Content::with_text(&imported.body);
                tab.draft.verify_tls = imported.verify_tls;
                tab.title = tab.draft.title();
                self.import_open = false;
                self.notice = Some("curl imported".into());
                true
            }
            Err(error) => {
                self.notice = Some(error);
                false
            }
        }
    }

    fn autosave_active_collection_request(&mut self) {
        let tab = self.active_tab();
        let Some(id) = tab.saved_request_id else {
            return;
        };

        let name = tab.draft.title();
        let method = tab.draft.method;
        let url = tab.draft.url.clone();
        let request = StoredRequestData::from_draft(&tab.draft);

        if let Err(error) = storage::update_collection_request(id, &name, &request) {
            self.notice = Some(format!("Не удалось автосохранить запрос: {error}"));
            return;
        }

        for collection in &mut self.collections {
            if let Some(saved) = collection
                .requests
                .iter_mut()
                .find(|request| request.id == id)
            {
                saved.name.clone_from(&name);
                saved.method = method;
                saved.url.clone_from(&url);
                break;
            }
        }
    }

    fn response_matches(&self) -> Vec<(usize, usize)> {
        let query = self.response_search_query.trim();
        if query.is_empty() {
            return Vec::new();
        }

        let response = self.active_tab().response_content.text();
        case_insensitive_ranges(&response, query)
    }

    fn select_response_match(&mut self) {
        let matches = self.response_matches();
        if matches.is_empty() {
            self.response_search_index = 0;
            return;
        }

        self.response_search_index %= matches.len();
        let (start, end) = matches[self.response_search_index];
        let response = self.active_tab().response_content.text();
        let start = text_position(&response, start);
        let end = text_position(&response, end);
        self.active_tab_mut()
            .response_content
            .move_to(text_editor::Cursor {
                position: end,
                selection: Some(start),
            });
    }

    fn refresh_response_content(&mut self) {
        let view = self.response_view;
        let tab = self.active_tab_mut();
        let content = match &tab.response {
            Some(response) => match view {
                ResponseView::Pretty => response.pretty_body(),
                ResponseView::Raw => response.body.clone(),
                ResponseView::Headers => response
                    .headers
                    .iter()
                    .map(|(name, value)| format!("{name}: {value}"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            },
            None => String::new(),
        };
        tab.response_content = text_editor::Content::with_text(&content);
    }

    fn view(&self) -> Element<'_, Message> {
        let sidebar = self.view_sidebar();
        let tabs = self.view_tab_bar();
        let request_line = self.view_request_line();
        let request_editor = self.view_request_editor();
        let response = self.view_response();

        let mut workspace = column![tabs, request_line]
            .spacing(10)
            .width(Length::Fill)
            .height(Length::Fill);

        if self.import_open {
            workspace = workspace.push(self.view_import());
        }

        workspace = workspace.push(request_editor).push(response);

        if let Some(notice) = &self.notice {
            workspace = workspace.push(
                container(
                    row![
                        container(text("i").size(11).font(style::SEMIBOLD))
                            .padding([3, 7])
                            .style(style::accent_badge),
                        text(notice).size(12).color(style::TEXT_MUTED),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                )
                .padding([7, 10])
                .style(style::notice),
            );
        }

        container(row![sidebar, workspace].spacing(16))
            .padding(14)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(style::app_background)
            .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let history_tab = button(text("История").size(11).font(style::MEDIUM))
            .on_press(Message::SidebarSectionChanged(SidebarSection::History))
            .padding([7, 10]);
        let history_tab = if self.sidebar_section == SidebarSection::History {
            history_tab.style(style::active_segment)
        } else {
            history_tab.style(style::ghost_button)
        };
        let collections_tab = button(text("Коллекции").size(11).font(style::MEDIUM))
            .on_press(Message::SidebarSectionChanged(SidebarSection::Collections))
            .padding([7, 10]);
        let collections_tab = if self.sidebar_section == SidebarSection::Collections {
            collections_tab.style(style::active_segment)
        } else {
            collections_tab.style(style::ghost_button)
        };

        let content = match self.sidebar_section {
            SidebarSection::History => self.view_history(),
            SidebarSection::Collections => self.view_collections(),
        };

        container(
            column![
                row![
                    container(
                        text("O")
                            .size(16)
                            .font(style::SEMIBOLD)
                            .color(style::ACCENT_HOVER)
                    )
                    .padding([7, 11])
                    .style(style::accent_badge),
                    column![
                        text("OXIDE")
                            .size(18)
                            .font(style::SEMIBOLD)
                            .color(style::TEXT),
                        text("LOCAL API CLIENT")
                            .size(9)
                            .font(style::MEDIUM)
                            .color(style::TEXT_FAINT),
                    ]
                    .spacing(2),
                ]
                .spacing(10)
                .align_y(iced::Alignment::Center),
                rule::horizontal(1).style(style::divider),
                row![history_tab, collections_tab].spacing(4),
                content,
                rule::horizontal(1).style(style::divider),
                row![
                    text("◆").size(9).color(style::ACCENT),
                    text("100% local · no telemetry")
                        .size(10)
                        .color(style::TEXT_FAINT),
                ]
                .spacing(7)
                .align_y(iced::Alignment::Center),
            ]
            .spacing(14),
        )
        .padding(16)
        .width(260)
        .height(Length::Fill)
        .style(style::sidebar)
        .into()
    }

    fn view_history(&self) -> Element<'_, Message> {
        let mut history = column![
            row![
                text("ПОСЛЕДНИЕ ЗАПРОСЫ")
                    .size(10)
                    .font(style::SEMIBOLD)
                    .color(style::TEXT_FAINT),
                space::horizontal(),
                button(text("Очистить").size(11))
                    .on_press(Message::ClearHistory)
                    .padding([5, 8])
                    .style(style::ghost_button)
            ]
            .align_y(iced::Alignment::Center)
        ]
        .spacing(7);

        if self.history.is_empty() {
            history = history.push(
                container(
                    column![
                        text("Пока нет запросов")
                            .size(13)
                            .font(style::MEDIUM)
                            .color(style::TEXT_MUTED),
                        text("Отправленные запросы появятся здесь")
                            .size(11)
                            .color(style::TEXT_FAINT),
                    ]
                    .spacing(4),
                )
                .padding(12)
                .width(Length::Fill)
                .style(style::inset),
            );
        } else {
            for item in &self.history {
                let status = item
                    .status
                    .map(|status| status.to_string())
                    .unwrap_or_else(|| "ERR".into());
                let elapsed = item
                    .elapsed_ms
                    .map(|value| format!(" · {value} ms"))
                    .unwrap_or_default();
                let method = parse_history_method(&item.method);
                let method_color = style::method_color(method);
                let status_color = item
                    .status
                    .map(style::response_status_color)
                    .unwrap_or(style::RED);
                let label = column![
                    row![
                        container(
                            text(&item.method)
                                .size(10)
                                .font(style::SEMIBOLD)
                                .color(method_color)
                        )
                        .padding([3, 6])
                        .style(style::method_badge(method_color)),
                        space::horizontal(),
                        text(format!("{status}{elapsed}"))
                            .size(10)
                            .font(style::MEDIUM)
                            .color(status_color),
                    ]
                    .align_y(iced::Alignment::Center),
                    text(shorten(&item.url, 30))
                        .size(12)
                        .font(style::MEDIUM)
                        .color(style::TEXT),
                    text(&item.created_at).size(10).color(style::TEXT_FAINT),
                ]
                .spacing(5);
                history = history.push(
                    button(label)
                        .on_press(Message::LoadHistory(item.id))
                        .padding(10)
                        .width(Length::Fill)
                        .style(style::history_button),
                );
            }
        }

        scrollable(history).height(Length::Fill).into()
    }

    fn view_collections(&self) -> Element<'_, Message> {
        let create = row![
            text_input("Название коллекции", &self.new_collection_name)
                .on_input(Message::NewCollectionNameChanged)
                .on_submit(Message::CreateCollection)
                .padding([8, 9])
                .size(11)
                .style(style::input)
                .width(Length::Fill),
            button(text("+").size(14).font(style::SEMIBOLD))
                .on_press(Message::CreateCollection)
                .padding([7, 10])
                .style(style::primary_button),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);
        let mut collections = column![create].spacing(7);

        if self.collections.is_empty() {
            collections = collections.push(
                container(
                    column![
                        text("Пока нет коллекций")
                            .size(13)
                            .font(style::MEDIUM)
                            .color(style::TEXT_MUTED),
                        text("Создайте коллекцию для сохранения запросов")
                            .size(11)
                            .color(style::TEXT_FAINT),
                    ]
                    .spacing(4),
                )
                .padding(12)
                .width(Length::Fill)
                .style(style::inset),
            );
        }

        for collection in &self.collections {
            let selected = self.selected_collection_id == Some(collection.id);
            let collection_button = button(
                row![
                    text(if selected { "▾" } else { "▸" })
                        .size(11)
                        .color(style::ACCENT_HOVER),
                    text(&collection.name).size(12).font(style::MEDIUM),
                    space::horizontal(),
                    container(
                        text(collection.requests.len().to_string())
                            .size(9)
                            .font(style::MEDIUM)
                    )
                    .padding([2, 6])
                    .style(style::badge),
                ]
                .spacing(7)
                .align_y(iced::Alignment::Center),
            )
            .on_press(Message::SelectCollection(collection.id))
            .padding([8, 9])
            .width(Length::Fill);
            collections = collections.push(if selected {
                collection_button.style(style::active_segment)
            } else {
                collection_button.style(style::history_button)
            });

            if selected {
                let mut requests = column![
                    button(
                        text("＋  Сохранить текущий запрос")
                            .size(10)
                            .font(style::MEDIUM)
                    )
                    .on_press(Message::SaveToCollection(collection.id))
                    .padding([7, 9])
                    .width(Length::Fill)
                    .style(style::secondary_button)
                ]
                .spacing(5);

                if collection.requests.is_empty() {
                    requests = requests.push(
                        text("Нет сохранённых запросов")
                            .size(10)
                            .color(style::TEXT_FAINT),
                    );
                } else {
                    for request in &collection.requests {
                        let method_color = style::method_color(request.method);
                        requests = requests.push(
                            button(
                                column![
                                    row![
                                        container(
                                            text(request.method.to_string())
                                                .size(9)
                                                .font(style::SEMIBOLD)
                                                .color(method_color)
                                        )
                                        .padding([2, 5])
                                        .style(style::method_badge(method_color)),
                                        text(shorten(&request.name, 20))
                                            .size(10)
                                            .font(style::MEDIUM),
                                    ]
                                    .spacing(6)
                                    .align_y(iced::Alignment::Center),
                                    text(shorten(&request.url, 27))
                                        .size(9)
                                        .color(style::TEXT_FAINT),
                                ]
                                .spacing(4),
                            )
                            .on_press(Message::LoadCollectionRequest(request.id))
                            .padding([7, 9])
                            .width(Length::Fill)
                            .style(style::history_button),
                        );
                    }
                }

                collections = collections.push(
                    container(requests)
                        .padding([4, 8])
                        .width(Length::Fill)
                        .style(style::inset),
                );
            }
        }

        scrollable(collections).height(Length::Fill).into()
    }

    fn view_tab_bar(&self) -> Element<'_, Message> {
        let mut bar = row![
            text("REQUESTS")
                .size(10)
                .font(style::SEMIBOLD)
                .color(style::TEXT_FAINT)
        ]
        .spacing(5)
        .align_y(iced::Alignment::Center);
        for tab in &self.tabs {
            let color = style::method_color(tab.draft.method);
            let tab_button = button(
                row![
                    text("●").size(8).color(color),
                    text(shorten(&tab.title, 21)).size(12).font(style::MEDIUM),
                ]
                .spacing(7)
                .align_y(iced::Alignment::Center),
            )
            .on_press(Message::ActivateTab(tab.id))
            .padding([7, 10])
            .style(if tab.id == self.active_tab_id {
                style::active_tab
            } else {
                style::inactive_tab
            });
            bar = bar.push(tab_button).push(
                button(text("×").size(14))
                    .on_press(Message::CloseTab(tab.id))
                    .padding([5, 7])
                    .style(style::ghost_button),
            );
        }
        bar = bar.push(
            button(text("+").size(16).font(style::MEDIUM))
                .on_press(Message::NewTab)
                .padding([5, 10])
                .style(style::secondary_button),
        );
        container(scrollable(bar).height(40))
            .padding([4, 8])
            .width(Length::Fill)
            .style(style::toolbar)
            .into()
    }

    fn view_request_line(&self) -> Element<'_, Message> {
        let tab = self.active_tab();
        let is_running = self.in_flight.as_ref().map(|item| item.0) == Some(tab.id);
        let action = if is_running {
            button(text("Cancel").size(13).font(style::SEMIBOLD))
                .on_press(Message::Cancel)
                .padding([10, 18])
                .style(style::danger_button)
        } else {
            button(text("Send  →").size(13).font(style::SEMIBOLD))
                .on_press(Message::Send)
                .padding([10, 18])
                .style(style::primary_button)
        };

        container(
            row![
                pick_list(
                    HttpMethod::ALL,
                    Some(tab.draft.method),
                    Message::MethodChanged
                )
                .padding([10, 10])
                .text_size(12)
                .style(style::picker)
                .width(108),
                text_input("https://api.example.com/v1/resource", &tab.draft.url)
                    .on_input(Message::UrlChanged)
                    .on_submit(Message::Send)
                    .padding([10, 12])
                    .style(style::input)
                    .font(style::MONO)
                    .size(13)
                    .width(Length::Fill),
                action,
                button(text("Import cURL").size(12).font(style::MEDIUM))
                    .on_press(Message::OpenImport)
                    .padding([10, 12])
                    .style(style::secondary_button),
                button(text("Copy cURL").size(12).font(style::MEDIUM))
                    .on_press(Message::ExportCurl)
                    .padding([10, 12])
                    .style(style::secondary_button),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        )
        .padding(9)
        .width(Length::Fill)
        .style(style::toolbar)
        .into()
    }

    fn view_request_editor(&self) -> Element<'_, Message> {
        let mut section_bar = row![
            text("REQUEST")
                .size(10)
                .font(style::SEMIBOLD)
                .color(style::TEXT_FAINT)
        ]
        .spacing(5)
        .align_y(iced::Alignment::Center);
        for section in RequestSection::ALL {
            let section_button = button(text(section.to_string()).size(11).font(style::MEDIUM))
                .on_press(Message::SectionChanged(section))
                .padding([6, 10]);
            let section_button = if section == self.active_section {
                section_button.style(style::active_segment)
            } else {
                section_button.style(style::ghost_button)
            };
            section_bar = section_bar.push(section_button);
        }

        let content = match self.active_section {
            RequestSection::Params => self.view_key_value_rows(
                &self.active_tab().draft.params,
                RowGroup::Params,
                "Query parameter",
                "Value",
            ),
            RequestSection::Headers => self.view_headers_section(),
            RequestSection::Body => self.view_body_section(),
            RequestSection::Auth => self.view_auth_section(),
            RequestSection::Environment => self.view_key_value_rows(
                &self.active_tab().draft.variables,
                RowGroup::Variables,
                "Variable, e.g. base_url",
                "Value",
            ),
        };

        container(
            column![
                section_bar,
                rule::horizontal(1).style(style::divider),
                content
            ]
            .spacing(10),
        )
        .padding(12)
        .height(Length::FillPortion(3))
        .width(Length::Fill)
        .style(style::panel)
        .into()
    }

    fn view_headers_section(&self) -> Element<'_, Message> {
        let draft = &self.active_tab().draft;
        column![
            self.view_key_value_rows(
                &draft.headers,
                RowGroup::Headers,
                "Header name",
                "Header value"
            ),
            row![
                checkbox(draft.verify_tls)
                    .label("Verify TLS certificates")
                    .on_toggle(Message::VerifyTlsChanged)
                    .size(16)
                    .text_size(12)
                    .style(style::check),
                text_input("Optional custom CA certificate (.pem)", &draft.ca_path)
                    .on_input(Message::CaPathChanged)
                    .padding([8, 10])
                    .font(style::MONO)
                    .size(12)
                    .style(style::input)
                    .width(Length::Fill),
            ]
            .spacing(12)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(10)
        .into()
    }

    fn view_body_section(&self) -> Element<'_, Message> {
        let draft = &self.active_tab().draft;
        let selector = pick_list(
            BodyKind::ALL,
            Some(draft.body_kind),
            Message::BodyKindChanged,
        )
        .padding([7, 9])
        .text_size(12)
        .style(style::picker)
        .width(190);

        let body: Element<'_, Message> = match draft.body_kind {
            BodyKind::None => container(
                column![
                    text("No request body")
                        .size(13)
                        .font(style::MEDIUM)
                        .color(style::TEXT_MUTED),
                    text("Choose another body type to add content")
                        .size(11)
                        .color(style::TEXT_FAINT),
                ]
                .spacing(4),
            )
            .padding(14)
            .height(Length::Fill)
            .width(Length::Fill)
            .style(style::inset)
            .into(),
            BodyKind::Json | BodyKind::Text => text_editor(&draft.body)
                .placeholder(if draft.body_kind == BodyKind::Json {
                    "{\n  \"key\": \"value\"\n}"
                } else {
                    "Request body"
                })
                .on_action(Message::BodyEdited)
                .padding(12)
                .font(style::MONO)
                .size(13)
                .style(style::editor)
                .height(Length::Fill)
                .into(),
            BodyKind::Form | BodyKind::Multipart => self.view_key_value_rows(
                &draft.body_fields,
                RowGroup::Body,
                "Field name",
                if draft.body_kind == BodyKind::Multipart {
                    "Text value (file picker comes next)"
                } else {
                    "Value"
                },
            ),
        };

        column![selector, body]
            .spacing(8)
            .height(Length::Fill)
            .into()
    }

    fn view_auth_section(&self) -> Element<'_, Message> {
        let auth = &self.active_tab().draft.auth;
        let selector = pick_list(AuthKind::ALL, Some(auth.kind), Message::AuthKindChanged)
            .padding([7, 9])
            .text_size(12)
            .style(style::picker)
            .width(190);

        let fields: Element<'_, Message> = match auth.kind {
            AuthKind::None => container(
                column![
                    text("No authorization")
                        .size(13)
                        .font(style::MEDIUM)
                        .color(style::TEXT_MUTED),
                    text("The request will be sent without credentials")
                        .size(11)
                        .color(style::TEXT_FAINT),
                ]
                .spacing(4),
            )
            .padding(14)
            .width(Length::Fill)
            .style(style::inset)
            .into(),
            AuthKind::Bearer => row![
                text_input("Bearer token", &auth.token)
                    .on_input(Message::AuthTokenChanged)
                    .secure(!self.auth_secrets_visible)
                    .padding([9, 10])
                    .font(style::MONO)
                    .size(12)
                    .style(style::input)
                    .width(Length::Fill),
                button(
                    text(if self.auth_secrets_visible {
                        "Скрыть"
                    } else {
                        "Показать"
                    })
                    .size(11)
                    .font(style::MEDIUM)
                )
                .on_press(Message::ToggleAuthSecrets)
                .padding([9, 11])
                .style(style::secondary_button),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center)
            .into(),
            AuthKind::Basic => row![
                text_input("Username", &auth.username)
                    .on_input(Message::AuthUsernameChanged)
                    .padding([9, 10])
                    .style(style::input)
                    .width(Length::FillPortion(1)),
                text_input("Password", &auth.password)
                    .on_input(Message::AuthPasswordChanged)
                    .secure(!self.auth_secrets_visible)
                    .padding([9, 10])
                    .style(style::input)
                    .width(Length::FillPortion(1)),
                button(
                    text(if self.auth_secrets_visible {
                        "Скрыть"
                    } else {
                        "Показать"
                    })
                    .size(11)
                    .font(style::MEDIUM)
                )
                .on_press(Message::ToggleAuthSecrets)
                .padding([9, 11])
                .style(style::secondary_button),
            ]
            .spacing(8)
            .into(),
            AuthKind::ApiKey => row![
                text_input("Key name", &auth.api_key_name)
                    .on_input(Message::ApiKeyNameChanged)
                    .padding([9, 10])
                    .font(style::MONO)
                    .style(style::input)
                    .width(Length::FillPortion(1)),
                text_input("Key value", &auth.api_key_value)
                    .on_input(Message::ApiKeyValueChanged)
                    .secure(!self.auth_secrets_visible)
                    .padding([9, 10])
                    .font(style::MONO)
                    .style(style::input)
                    .width(Length::FillPortion(2)),
                button(
                    text(if self.auth_secrets_visible {
                        "Скрыть"
                    } else {
                        "Показать"
                    })
                    .size(11)
                    .font(style::MEDIUM)
                )
                .on_press(Message::ToggleAuthSecrets)
                .padding([9, 11])
                .style(style::secondary_button),
                pick_list(
                    ApiKeyLocation::ALL,
                    Some(auth.api_key_location),
                    Message::ApiKeyLocationChanged
                )
                .padding([9, 10])
                .text_size(12)
                .style(style::picker)
                .width(120),
            ]
            .spacing(8)
            .into(),
        };

        column![selector, fields].spacing(12).into()
    }

    fn view_key_value_rows<'a>(
        &'a self,
        rows: &'a [KeyValueRow],
        group: RowGroup,
        key_placeholder: &'static str,
        value_placeholder: &'static str,
    ) -> Element<'a, Message> {
        let mut list = Column::new().spacing(6);
        for item in rows {
            let id = item.id;
            list = list.push(
                row![
                    checkbox(item.enabled)
                        .on_toggle(move |value| Message::RowToggled(group, id, value))
                        .size(16)
                        .style(style::check),
                    text_input(key_placeholder, &item.key)
                        .on_input(move |value| {
                            Message::RowChanged(group, id, RowField::Key, value)
                        })
                        .padding([8, 10])
                        .font(style::MONO)
                        .size(12)
                        .style(style::input)
                        .width(Length::FillPortion(2)),
                    text_input(value_placeholder, &item.value)
                        .on_input(move |value| {
                            Message::RowChanged(group, id, RowField::Value, value)
                        })
                        .padding([8, 10])
                        .font(style::MONO)
                        .size(12)
                        .style(style::input)
                        .width(Length::FillPortion(3)),
                    button(text("−").size(14))
                        .on_press(Message::RemoveRow(group, id))
                        .padding([7, 10])
                        .style(style::ghost_button),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            );
        }
        list = list.push(
            button(text("＋  Add row").size(11).font(style::MEDIUM))
                .on_press(Message::AddRow(group))
                .padding([7, 10])
                .style(style::secondary_button),
        );
        scrollable(list).height(Length::Fill).into()
    }

    fn view_response(&self) -> Element<'_, Message> {
        let tab = self.active_tab();
        let mut controls = row![
            text("RESPONSE")
                .size(10)
                .font(style::SEMIBOLD)
                .color(style::TEXT_FAINT)
        ]
        .spacing(7)
        .align_y(iced::Alignment::Center);

        if let Some(response) = &tab.response {
            let status_color = style::response_status_color(response.status);
            controls = controls
                .push(
                    container(
                        text(format!("{} {}", response.status, response.status_text))
                            .size(10)
                            .font(style::SEMIBOLD)
                            .color(status_color),
                    )
                    .padding([4, 8])
                    .style(style::status_badge(status_color)),
                )
                .push(
                    container(
                        text(format!("{} ms", response.elapsed_ms))
                            .size(10)
                            .font(style::MEDIUM)
                            .color(style::TEXT_MUTED),
                    )
                    .padding([4, 8])
                    .style(style::badge),
                )
                .push(
                    container(
                        text(format_bytes(response.size_bytes))
                            .size(10)
                            .font(style::MEDIUM)
                            .color(style::TEXT_MUTED),
                    )
                    .padding([4, 8])
                    .style(style::badge),
                );
        }

        controls = controls.push(space::horizontal());
        for (view, label) in [
            (ResponseView::Pretty, "Pretty"),
            (ResponseView::Raw, "Raw"),
            (ResponseView::Headers, "Headers"),
        ] {
            let view_button = button(text(label).size(11).font(style::MEDIUM))
                .on_press(Message::ResponseViewChanged(view))
                .padding([6, 9]);
            let view_button = if self.response_view == view {
                view_button.style(style::active_segment)
            } else {
                view_button.style(style::ghost_button)
            };
            controls = controls.push(view_button);
        }
        if tab.response.is_some() {
            controls = controls
                .push(
                    button(text("Копировать").size(11).font(style::MEDIUM))
                        .on_press(Message::CopyResponse)
                        .padding([6, 9])
                        .style(style::secondary_button),
                )
                .push(
                    button(text("Копировать сжато").size(11).font(style::MEDIUM))
                        .on_press(Message::CopyCompactResponse)
                        .padding([6, 9])
                        .style(style::secondary_button),
                )
                .push(
                    button(text("Найти").size(11).font(style::MEDIUM))
                        .on_press(Message::OpenResponseSearch)
                        .padding([6, 9])
                        .style(style::secondary_button),
                );
        }

        let content: Element<'_, Message> = if let Some(response) = &tab.response {
            let is_json = self.response_view != ResponseView::Headers
                && serde_json::from_str::<serde_json::Value>(&response.body).is_ok();
            let editor = text_editor(&tab.response_content)
                .on_action(Message::ResponseEdited)
                .highlight_with::<json_highlighter::JsonHighlighter>(
                    json_highlighter::Settings {
                        json: is_json,
                        search: if self.response_search_open {
                            self.response_search_query.clone()
                        } else {
                            String::new()
                        },
                    },
                    json_highlighter::format,
                )
                .padding(12)
                .font(style::MONO)
                .size(12)
                .style(style::editor)
                .height(Length::Fill);

            let mut response_content = column![].spacing(8).height(Length::Fill);
            if self.response_search_open {
                let matches = self.response_matches();
                let position = if matches.is_empty() {
                    "0 / 0".into()
                } else {
                    format!(
                        "{} / {}",
                        self.response_search_index.min(matches.len() - 1) + 1,
                        matches.len()
                    )
                };
                response_content = response_content.push(
                    row![
                        text_input("Найти в ответе", &self.response_search_query)
                            .id(self.response_search_input_id.clone())
                            .on_input(Message::ResponseSearchChanged)
                            .on_submit(Message::SearchNext)
                            .padding([7, 9])
                            .size(12)
                            .style(style::input)
                            .width(Length::Fill),
                        text(position)
                            .size(11)
                            .font(style::MEDIUM)
                            .color(style::TEXT_MUTED),
                        button(text("↑").size(13))
                            .on_press(Message::SearchPrevious)
                            .padding([6, 9])
                            .style(style::ghost_button),
                        button(text("↓").size(13))
                            .on_press(Message::SearchNext)
                            .padding([6, 9])
                            .style(style::ghost_button),
                        button(text("×").size(14))
                            .on_press(Message::CloseResponseSearch)
                            .padding([5, 9])
                            .style(style::ghost_button),
                    ]
                    .spacing(7)
                    .align_y(iced::Alignment::Center),
                );
            }
            response_content.push(editor).into()
        } else if self.in_flight.as_ref().map(|item| item.0) == Some(tab.id) {
            container(
                column![
                    text("Sending request…")
                        .size(14)
                        .font(style::MEDIUM)
                        .color(style::TEXT_MUTED),
                    text("The response will appear here")
                        .size(11)
                        .color(style::TEXT_FAINT),
                ]
                .spacing(4),
            )
            .padding(16)
            .height(Length::Fill)
            .width(Length::Fill)
            .style(style::inset)
            .into()
        } else {
            container(
                column![
                    text("Ready when you are")
                        .size(14)
                        .font(style::MEDIUM)
                        .color(style::TEXT_MUTED),
                    text("Send a request to inspect its response")
                        .size(11)
                        .color(style::TEXT_FAINT),
                ]
                .spacing(4),
            )
            .padding(16)
            .height(Length::Fill)
            .width(Length::Fill)
            .style(style::inset)
            .into()
        };

        container(column![controls, rule::horizontal(1).style(style::divider), content].spacing(10))
            .padding(12)
            .height(Length::FillPortion(4))
            .width(Length::Fill)
            .style(style::panel)
            .into()
    }

    fn view_import(&self) -> Element<'_, Message> {
        container(
            column![
                row![
                    column![
                        text("IMPORT cURL")
                            .size(10)
                            .font(style::SEMIBOLD)
                            .color(style::TEXT_FAINT),
                        text("Paste a command to fill the current request")
                            .size(11)
                            .color(style::TEXT_MUTED),
                    ]
                    .spacing(2),
                    space::horizontal(),
                    button(text("×").size(14))
                        .on_press(Message::CloseImport)
                        .padding([5, 8])
                        .style(style::ghost_button),
                ]
                .align_y(iced::Alignment::Center),
                text_editor(&self.import_content)
                    .placeholder(
                        "curl 'https://api.example.com/items' -H 'Accept: application/json'"
                    )
                    .on_action(Message::ImportEdited)
                    .padding(10)
                    .font(style::MONO)
                    .size(12)
                    .style(style::editor)
                    .height(110),
                button(
                    text("Import into current tab")
                        .size(12)
                        .font(style::SEMIBOLD)
                )
                .on_press(Message::ApplyImport)
                .padding([8, 12])
                .style(style::primary_button),
            ]
            .spacing(10),
        )
        .padding(12)
        .width(Length::Fill)
        .style(style::panel)
        .into()
    }
}

fn parse_history_method(value: &str) -> HttpMethod {
    match value {
        "POST" => HttpMethod::Post,
        "PUT" => HttpMethod::Put,
        "PATCH" => HttpMethod::Patch,
        "DELETE" => HttpMethod::Delete,
        "HEAD" => HttpMethod::Head,
        "OPTIONS" => HttpMethod::Options,
        _ => HttpMethod::Get,
    }
}

fn shorten(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let prefix = chars.by_ref().take(max_chars).collect::<String>();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

fn text_position(value: &str, byte_index: usize) -> text_editor::Position {
    let mut byte_index = byte_index.min(value.len());
    while !value.is_char_boundary(byte_index) {
        byte_index -= 1;
    }
    let prefix = &value[..byte_index];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count();
    let column = prefix
        .rsplit_once('\n')
        .map_or(prefix, |(_, last_line)| last_line)
        .chars()
        .count();

    text_editor::Position { line, column }
}

fn case_insensitive_ranges(value: &str, query: &str) -> Vec<(usize, usize)> {
    let mut folded = String::new();
    let mut boundaries = vec![(0, 0)];
    for (original_start, character) in value.char_indices() {
        folded.extend(character.to_lowercase());
        boundaries.push((folded.len(), original_start + character.len_utf8()));
    }

    let needle = query.to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }

    let mut ranges = Vec::new();
    let mut offset = 0;
    while let Some(index) = folded[offset..].find(&needle) {
        let folded_start = offset + index;
        let folded_end = folded_start + needle.len();
        let original_start = boundaries
            .iter()
            .find_map(|(folded, original)| (*folded == folded_start).then_some(*original));
        let original_end = boundaries
            .iter()
            .find_map(|(folded, original)| (*folded == folded_end).then_some(*original));
        if let (Some(start), Some(end)) = (original_start, original_end) {
            ranges.push((start, end));
        }
        offset = folded_end;
    }

    ranges
}

fn format_bytes(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
