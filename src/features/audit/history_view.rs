//! Leptos History (audit trail list) page (route `GET /history`).
//! Port of `templates/history/page.html`; handler in `super` delegates here.
//! Query `q`/`actor`/`action`/`entity`/`from`/`to`/`page`/`limit`, filter
//! chips and pagination hrefs unchanged. Shell from
//! `crate::features::layout::layout_view`.

use leptos::prelude::*;

use crate::features::layout::{
    layout_view,
    {CrumbView, NavItemView},
};

const CSS: &str = r#"
.pagination-disabled{opacity:.5;pointer-events:none}
"#;

#[derive(Clone)]
pub struct HistoryEventView {
    pub id: String,
    pub occurred_display: String,
    pub actor_name: String,
    pub actor_initial: String,
    pub action_class: String,
    pub action_label: String,
    pub entity_label: String,
    pub identity: String,
    pub source_label: String,
}

#[derive(Clone)]
pub struct FilterOptionView {
    pub value: String,
    pub label: String,
}

#[component]
fn HistoryPage(
    events: Vec<HistoryEventView>,
    total: i64,
    page: i64,
    total_pages: i64,
    shown: i64,
    has_filter: bool,
    active_filters: Vec<String>,
    q: String,
    actor: String,
    action_options: Vec<FilterOptionView>,
    entity_options: Vec<FilterOptionView>,
    selected_action: String,
    selected_entity: String,
    from: String,
    to: String,
    prev_href: String,
    next_href: String,
    prev_disabled: bool,
    next_disabled: bool,
) -> impl IntoView {
    view! {
        <div class="brand-page history-page">
            <header class="brand-page-header">
                <div>
                    <p class="brand-eyebrow">"Audit Trail"</p>
                    <h1>"History"</h1>
                    <p>"Riwayat perubahan penting pada data bisnis."</p>
                </div>
                <span class="history-header-count">{format!("{total} event")}</span>
            </header>
            <section class="brand-card history-filter-card">
                <div class="brand-section-heading">
                    <div>
                        <h2>"Filter History"</h2>
                        <p>"Persempit hasil menggunakan pencarian dan filter."</p>
                    </div>
                </div>
                <form class="history-filter-wrap" method="get" action="/history">
                    <div class="history-field-search">
                        <label class="brand-field">
                            <span>"Cari"</span>
                            <div class="history-input-with-icon">
                                <input name="q" type="search" value=q.clone() placeholder="Nomor PO, cabang, atau aktor" />
                            </div>
                        </label>
                    </div>
                    <div class="history-filter-grid">
                        <label class="brand-field">
                            <span>"Aktor"</span>
                            <input name="actor" type="search" value=actor.clone() placeholder="Nama aktor" />
                        </label>
                        <label class="brand-field">
                            <span>"Aksi"</span>
                            <select name="action">
                                {action_options.into_iter().map(|opt| {
                                    let selected = if opt.value == selected_action { Some("selected") } else { None };
                                    view! { <option value=opt.value.clone() selected=selected>{opt.label.clone()}</option> }
                                }).collect_view()}
                            </select>
                        </label>
                        <label class="brand-field">
                            <span>"Jenis Data"</span>
                            <select name="entity">
                                {entity_options.into_iter().map(|opt| {
                                    let selected = if opt.value == selected_entity { Some("selected") } else { None };
                                    view! { <option value=opt.value.clone() selected=selected>{opt.label.clone()}</option> }
                                }).collect_view()}
                            </select>
                        </label>
                        <label class="brand-field">
                            <span>"Dari tanggal"</span>
                            <input name="from" type="date" value=from.clone() />
                        </label>
                        <label class="brand-field">
                            <span>"Sampai tanggal"</span>
                            <input name="to" type="date" value=to.clone() />
                        </label>
                    </div>
                    <div class="history-filter-actions">
                        <button class="brand-primary-button" type="submit">"Terapkan"</button>
                        <a class="brand-secondary-button" href="/history">"Reset"</a>
                    </div>
                </form>
            </section>
            <section class="brand-card history-list-card">
                <div class="brand-section-heading">
                    <div>
                        <h2>"Aktivitas"</h2>
                        <p>{format!("Menampilkan {shown} dari {total} event")}</p>
                    </div>
                    <span class="history-result-count">{total}</span>
                </div>
                {if has_filter {
                    view! {
                        <div class="history-active-filters">
                            {active_filters.into_iter().map(|label| view! { <span class="history-chip">{label}</span> }).collect_view()}
                            <a class="history-chip history-chip-clear" href="/history">"Hapus semua"</a>
                        </div>
                    }.into_any()
                } else {
                    view! { <span></span> }.into_any()
                }}
                {if events.is_empty() {
                    view! {
                        <div class="brand-empty-state history-empty-state">
                            <div>
                                <span class="empty-icon-tile"></span>
                                <h3>"Tidak ada aktivitas"</h3>
                                <p>"Belum ada catatan audit, atau tidak ada yang cocok dengan filter yang dipilih. Coba ubah kata kunci atau reset filter."</p>
                            </div>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="brand-table-wrap">
                            <table class="brand-table audit-history-table">
                                <thead>
                                    <tr>
                                        <th scope="col">"Waktu"</th>
                                        <th scope="col">"Aktor"</th>
                                        <th scope="col">"Aksi"</th>
                                        <th scope="col">"Jenis Data"</th>
                                        <th scope="col">"Identitas"</th>
                                        <th scope="col">"Source"</th>
                                        <th scope="col"><span class="sr-only">"Detail"</span></th>
                                    </tr>
                                </thead>
                                <tbody>
                                    {events.into_iter().map(|e| {
                                        let detail_href = format!("/history/{}", e.id);
                                        view! {
                                            <tr>
                                                <td class="audit-date-cell">{e.occurred_display.clone()}</td>
                                                <td>
                                                    <div class="audit-actor-cell">
                                                        <span class="audit-actor-avatar">{e.actor_initial.clone()}</span>
                                                        <span>{e.actor_name.clone()}</span>
                                                    </div>
                                                </td>
                                                <td><span class=format!("brand-status audit-action {}", e.action_class)>{e.action_label.clone()}</span></td>
                                                <td>{e.entity_label.clone()}</td>
                                                <td class="audit-identity-cell">{e.identity.clone()}</td>
                                                <td>{e.source_label.clone()}</td>
                                                <td>
                                                    <div class="table-actions">
                                                        <a aria-label="Lihat detail event" class="po-open-link audit-detail-trigger" href=detail_href>"Detail"</a>
                                                    </div>
                                                </td>
                                            </tr>
                                        }
                                    }).collect_view()}
                                </tbody>
                            </table>
                        </div>
                    }.into_any()
                }}
                {if total_pages > 1 {
                    view! {
                        <div class="brand-pagination history-pagination">
                            <div>{format!("Halaman {page} dari {total_pages}")}</div>
                            <div>
                                <a href=prev_href.clone() class=if prev_disabled { "brand-secondary-button pagination-disabled" } else { "brand-secondary-button" } aria-disabled=prev_disabled.to_string()>"Sebelumnya"</a>
                                <a href=next_href.clone() class=if next_disabled { "brand-secondary-button pagination-disabled" } else { "brand-secondary-button" } aria-disabled=next_disabled.to_string()>"Selanjutnya"</a>
                            </div>
                        </div>
                    }.into_any()
                } else {
                    view! { <span></span> }.into_any()
                }}
            </section>
        </div>
    }
}

/// Full HTML document for `GET /history`.
pub fn render_history_page(
    events: Vec<HistoryEventView>,
    total: i64,
    page: i64,
    total_pages: i64,
    shown: i64,
    has_filter: bool,
    active_filters: Vec<String>,
    q: String,
    actor: String,
    action_options: Vec<FilterOptionView>,
    entity_options: Vec<FilterOptionView>,
    selected_action: String,
    selected_entity: String,
    from: String,
    to: String,
    prev_href: String,
    next_href: String,
    prev_disabled: bool,
    next_disabled: bool,
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
) -> String {
    let body = HistoryPage(HistoryPageProps {
        events,
        total,
        page,
        total_pages,
        shown,
        has_filter,
        active_filters,
        q,
        actor,
        action_options,
        entity_options,
        selected_action,
        selected_entity,
        from,
        to,
        prev_href,
        next_href,
        prev_disabled,
        next_disabled,
    })
    .to_html();
    layout_view::render_workspace_page(
        "History - Sistem Surat Jalan",
        CSS,
        user_name,
        nav_items,
        breadcrumbs,
        body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Vec<FilterOptionView> {
        vec![
            FilterOptionView { value: String::new(), label: "Semua Aksi".to_string() },
            FilterOptionView { value: "CREATE".to_string(), label: "Dibuat".to_string() },
        ]
    }

    #[test]
    fn render_history_page_empty_shows_filter_form_and_empty_state() {
        let html = render_history_page(
            vec![
                HistoryEventView {
                    id: "ev-1".to_string(),
                    occurred_display: "1 Jan 2026 10.00".to_string(),
                    actor_name: "budi".to_string(),
                    actor_initial: "B".to_string(),
                    action_class: "audit-action-create".to_string(),
                    action_label: "Dibuat".to_string(),
                    entity_label: "Purchase Order".to_string(),
                    identity: "PO/001".to_string(),
                    source_label: "Import PO".to_string(),
                },
            ],
            21,
            2,
            2,
            1,
            true,
            vec!["Cari: PO/001".to_string()],
            "PO/001".to_string(),
            String::new(),
            options(),
            options(),
            "CREATE".to_string(),
            String::new(),
            String::new(),
            String::new(),
            "/history?q=PO%2F001&page=1&limit=25".to_string(),
            "/history?q=PO%2F001&page=3&limit=25".to_string(),
            false,
            true,
            "budi".to_string(),
            vec![],
            vec![],
        );
        assert!(html.contains(r#"name="action""#), "missing action filter: {html}");
        assert!(html.contains(r#"name="entity""#), "missing entity filter: {html}");
        assert!(html.contains(r#"name="actor""#), "missing actor field: {html}");
        assert!(html.contains("Cari: PO/001"), "missing active filter chip: {html}");
        assert!(html.contains("/history/ev-1"), "missing detail link: {html}");
        assert!(html.contains("Menampilkan 1 dari 21 event"), "missing shown text: {html}");
        assert!(html.contains("Halaman 2 dari 2"), "missing pagination text: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }
}
