// Port of src/features/pdf (render token, paper profiles, filename,
// schemas, Chromium renderer, generate service, document templates).
pub mod audit;
pub mod document;
pub mod filename;
pub mod formatter;
pub mod generate;
pub mod mapper;
pub mod pages;
pub mod pagination;
pub mod preview_view;
pub mod paper_profiles;
pub mod pdf_renderer;
pub mod render_token;
pub mod schemas;

/// Merged in features::router(): download API + render/preview pages.
pub fn router() -> axum::Router<crate::state::AppState> {
    generate::router().merge(pages::page_router())
}
