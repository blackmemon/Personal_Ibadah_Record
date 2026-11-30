//! Query state: the module id, search text, filter tree, sort, page and the last response.
//! Builds the `QueryRequest`. Outdated responses are dropped by a sequence number.

use iced::Task;
use shared::query::{
    FieldSchema, FilterNode, ModuleSchema, PageRequest, QueryRequest, QueryResponse, SavedQuery, SavedQueryInput, SearchMode, SearchTerm, SortKey,
};

use super::filter_builder::{self, Builder};
use super::saved;
use crate::services::api::{Api, ApiResult, Failure, Opts};

pub const DEBOUNCE_MS: u32 = 250;

#[derive(Debug, Clone)]
pub enum Msg {
    SchemaLoaded(ApiResult<ModuleSchema>),
    SearchInput(String),
    SearchDebounced(u64),
    SearchNow,
    Sort(String),
    Page(u32),
    ToggleFilters,
    Builder(filter_builder::Event),
    ApplyFilters,
    ClearFilters,
    RemoveChip(usize),
    Loaded(u64, ApiResult<QueryResponse>),
    SavedLoaded(ApiResult<Vec<SavedQuery>>),
    SaveNameInput(String),
    SaveCurrent,
    Saved(ApiResult<SavedQuery>),
    RunSaved(i64),
    DeleteSaved(i64),
    SavedDeleted(ApiResult<()>),
    Reload,
}

pub struct QueryPanel {
    pub module: &'static str,
    pub schema: Option<ModuleSchema>,
    pub search: String,
    pub filter: Option<FilterNode>,
    pub builder: Builder,
    pub filters_open: bool,
    pub filter_error: Option<String>,
    pub sort: Vec<SortKey>,
    pub page: u32,
    pub page_size: u32,
    pub response: Option<QueryResponse>,
    pub loading: bool,
    pub failure: Option<Failure>,
    pub saved: Vec<SavedQuery>,
    pub save_name: String,
    seq: u64,
    pub with_totals: bool,
    /// A filter the screen always adds (for example "this year"), invisible in the chips.
    pub base_filter: Option<FilterNode>,
}

impl QueryPanel {
    pub fn new(module: &'static str, page_size: u32, with_totals: bool) -> Self {
        Self {
            module,
            schema: None,
            search: String::new(),
            filter: None,
            builder: Builder::default(),
            filters_open: false,
            filter_error: None,
            sort: vec![],
            page: 1,
            page_size,
            response: None,
            loading: false,
            failure: None,
            saved: vec![],
            save_name: String::new(),
            seq: 0,
            with_totals,
            base_filter: None,
        }
    }

    /// The request for the current state (also used by export, which ignores the page).
    pub fn request(&self) -> QueryRequest {
        let filter = match (&self.base_filter, &self.filter) {
            (Some(a), Some(b)) => Some(FilterNode::and(vec![a.clone(), b.clone()])),
            (Some(a), None) => Some(a.clone()),
            (None, b) => b.clone(),
        };
        QueryRequest {
            search: (!self.search.trim().is_empty()).then(|| SearchTerm { text: self.search.trim().to_string(), mode: SearchMode::Fuzzy, fields: None }),
            filter,
            sort: self.sort.clone(),
            page: PageRequest::Offset { page: self.page, size: self.page_size },
            columns: None,
            totals: self.with_totals,
        }
    }

    pub fn fields(&self) -> &[FieldSchema] {
        self.schema.as_ref().map(|s| s.fields.as_slice()).unwrap_or(&[])
    }

    /// Fetch the schema and the saved queries, then the first page.
    pub fn start(&mut self, api: &Api) -> Task<Msg> {
        let (a, b) = (api.clone(), api.clone());
        let module = self.module;
        Task::batch([
            Task::perform(async move { a.get::<ModuleSchema>(&format!("/query/{module}/schema")).await }, Msg::SchemaLoaded),
            Task::perform(async move { b.get::<Vec<SavedQuery>>(&format!("/saved-queries?module={module}")).await }, Msg::SavedLoaded),
            self.run(api),
        ])
    }

    pub fn run(&mut self, api: &Api) -> Task<Msg> {
        self.seq += 1;
        self.loading = true;
        let (api, seq, req, module) = (api.clone(), self.seq, self.request(), self.module);
        Task::perform(async move { api.post::<_, QueryResponse>(&format!("/query/{module}"), &req, Opts::default()).await }, move |r| Msg::Loaded(seq, r))
    }

    pub fn total(&self) -> u64 {
        self.response.as_ref().and_then(|r| r.total).unwrap_or(0)
    }

    pub fn update(&mut self, msg: Msg, api: &Api) -> Task<Msg> {
        match msg {
            Msg::SchemaLoaded(Ok(s)) => {
                if self.sort.is_empty() {
                    self.sort = s.default_sort.clone();
                }
                self.schema = Some(s);
                Task::none()
            }
            Msg::SchemaLoaded(Err(f)) => {
                self.failure = Some(f);
                Task::none()
            }
            Msg::SearchInput(t) => {
                self.search = t;
                self.seq += 1;
                let seq = self.seq;
                Task::perform(
                    async move {
                        crate::services::browser::sleep(DEBOUNCE_MS).await;
                        seq
                    },
                    Msg::SearchDebounced,
                )
            }
            // a newer keystroke makes this one outdated
            Msg::SearchDebounced(seq) if seq == self.seq => {
                self.page = 1;
                self.run(api)
            }
            Msg::SearchDebounced(_) => Task::none(),
            Msg::SearchNow => {
                self.page = 1;
                self.run(api)
            }
            Msg::Sort(field) => {
                self.sort = match self.sort.first() {
                    Some(k) if k.field == field => vec![SortKey { field, descending: !k.descending }],
                    _ => vec![SortKey { field, descending: false }],
                };
                self.page = 1;
                self.run(api)
            }
            Msg::Page(p) => {
                self.page = p.max(1);
                self.run(api)
            }
            Msg::ToggleFilters => {
                self.filters_open = !self.filters_open;
                Task::none()
            }
            Msg::Builder(e) => {
                let fields: Vec<FieldSchema> = self.fields().to_vec();
                self.builder.apply(e, &fields);
                Task::none()
            }
            Msg::ApplyFilters => match self.builder.to_filter(self.fields()) {
                Ok(f) => {
                    self.filter = f;
                    self.filter_error = None;
                    self.filters_open = false;
                    self.page = 1;
                    self.run(api)
                }
                Err(e) => {
                    self.filter_error = Some(e);
                    Task::none()
                }
            },
            Msg::ClearFilters => {
                self.filter = None;
                self.builder = Builder::default();
                self.filter_error = None;
                self.page = 1;
                self.run(api)
            }
            Msg::RemoveChip(i) => {
                self.builder.remove_top_level(i);
                match self.builder.to_filter(self.fields()) {
                    Ok(f) => {
                        self.filter = f;
                        self.page = 1;
                        self.run(api)
                    }
                    Err(_) => Task::none(),
                }
            }
            Msg::Loaded(seq, result) => {
                if seq != self.seq {
                    return Task::none();
                }
                self.loading = false;
                match result {
                    Ok(r) => {
                        // a page past the end (after a delete) falls back to the last page
                        let last = super::grid::last_page(r.total.unwrap_or(0), self.page_size);
                        if r.rows.is_empty() && self.page > last {
                            self.page = last;
                            self.response = Some(r);
                            return self.run(api);
                        }
                        self.failure = None;
                        self.response = Some(r);
                    }
                    Err(f) => self.failure = Some(f),
                }
                Task::none()
            }
            Msg::Reload => self.run(api),
            Msg::SavedLoaded(Ok(list)) => {
                self.saved = list;
                Task::none()
            }
            Msg::SavedLoaded(Err(_)) => Task::none(),
            Msg::SaveNameInput(t) => {
                self.save_name = t;
                Task::none()
            }
            Msg::SaveCurrent => {
                let input = SavedQueryInput {
                    name: self.save_name.clone(),
                    request: QueryRequest { page: PageRequest::Offset { page: 1, size: self.page_size }, ..self.request() },
                };
                let (api, module) = (api.clone(), self.module);
                Task::perform(async move { api.post::<_, SavedQuery>(&format!("/saved-queries?module={module}"), &input, Opts::default()).await }, Msg::Saved)
            }
            Msg::Saved(Ok(q)) => {
                self.saved.push(q);
                self.save_name.clear();
                Task::none()
            }
            Msg::Saved(Err(f)) => {
                self.failure = Some(f);
                Task::none()
            }
            Msg::RunSaved(id) => {
                if let Some(q) = self.saved.iter().find(|q| q.id == id).cloned() {
                    if let Ok(req) = saved::request_of(&q) {
                        self.search = req.search.map(|s| s.text).unwrap_or_default();
                        self.filter = req.filter;
                        self.builder = Builder::from_filter(self.filter.as_ref());
                        self.sort = if req.sort.is_empty() { self.schema.as_ref().map(|s| s.default_sort.clone()).unwrap_or_default() } else { req.sort };
                        self.page = 1;
                        return self.run(api);
                    }
                }
                Task::none()
            }
            Msg::DeleteSaved(id) => {
                let api = api.clone();
                self.saved.retain(|q| q.id != id);
                Task::perform(async move { api.delete(&format!("/saved-queries/{id}"), Opts::default()).await }, Msg::SavedDeleted)
            }
            Msg::SavedDeleted(_) => Task::none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::query::{Operator, Value};

    fn panel() -> QueryPanel {
        QueryPanel::new("prayers", 25, true)
    }

    #[test]
    fn request_reflects_search_filter_sort_and_page() {
        let mut p = panel();
        p.search = "  fajr  ".into();
        p.page = 3;
        p.sort = vec![SortKey { field: "date".into(), descending: true }];
        p.filter = Some(FilterNode::rule("completed", Operator::GreaterThanOrEqual, Value::Int(3)));
        let r = p.request();
        assert_eq!(r.search.as_ref().unwrap().text, "fajr");
        assert_eq!(r.page, PageRequest::Offset { page: 3, size: 25 });
        assert!(r.totals && r.filter.is_some() && r.sort.len() == 1);
        p.search = "   ".into();
        assert!(p.request().search.is_none(), "blank search sends nothing");
    }

    #[test]
    fn base_filter_is_combined_with_the_users_filter() {
        let mut p = panel();
        p.base_filter = Some(FilterNode::rule("date", Operator::DateAfter, Value::Text("2026-01-01".into())));
        assert!(matches!(p.request().filter, Some(FilterNode::Rule(_))));
        p.filter = Some(FilterNode::rule("fajr", Operator::Equals, Value::Bool(true)));
        match p.request().filter {
            Some(FilterNode::Group(g)) => assert_eq!(g.children.len(), 2),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn outdated_responses_are_ignored() {
        let mut p = panel();
        let api = Api::new("http://x".into());
        let _ = p.run(&api);
        let first = p.seq;
        let _ = p.run(&api);
        let resp = |n: u64| QueryResponse { rows: vec![], next_cursor: None, prev_cursor: None, total: Some(n), totals: None, took_ms: None };
        let _ = p.update(Msg::Loaded(first, Ok(resp(1))), &api);
        assert!(p.response.is_none() && p.loading, "the old answer must not replace the newer request");
        let newest = p.seq;
        let _ = p.update(Msg::Loaded(newest, Ok(resp(2))), &api);
        assert_eq!(p.total(), 2);
        assert!(!p.loading);
    }

    #[test]
    fn sorting_toggles_direction_and_returns_to_page_one() {
        let mut p = panel();
        let api = Api::new("http://x".into());
        p.page = 4;
        let _ = p.update(Msg::Sort("date".into()), &api);
        assert_eq!((p.sort[0].descending, p.page), (false, 1));
        let _ = p.update(Msg::Sort("date".into()), &api);
        assert!(p.sort[0].descending);
        let _ = p.update(Msg::Sort("fajr".into()), &api);
        assert_eq!((p.sort[0].field.as_str(), p.sort[0].descending), ("fajr", false));
    }

    #[test]
    fn only_the_latest_keystroke_triggers_a_search() {
        let mut p = panel();
        let api = Api::new("http://x".into());
        let _ = p.update(Msg::SearchInput("f".into()), &api);
        let first = p.seq;
        let _ = p.update(Msg::SearchInput("fa".into()), &api);
        p.loading = false;
        let _ = p.update(Msg::SearchDebounced(first), &api);
        assert!(!p.loading, "an older keystroke does nothing");
        let latest = p.seq;
        let _ = p.update(Msg::SearchDebounced(latest), &api);
        assert!(p.loading);
    }
}
