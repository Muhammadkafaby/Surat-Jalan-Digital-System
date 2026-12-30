//! Leptos dashboard page.
//!
//! Port of `templates/dashboard/index.html`; handler in `super` delegates
//! here. Route, fields, Indonesian copy unchanged. Shell (sidebar/header +
//! script) comes from `crate::features::layout::layout_view`; body mirrors
//! the old template (metrics, overall progress, recent/pending PO lists).

use leptos::prelude::*;

use crate::features::layout::{layout_view, CrumbView, NavItemView};

use super::PoListItem;

const CSS: &str = r#"
.dashboard-metrics{display:grid;gap:16px;margin-bottom:20px}
@media(min-width:768px){.dashboard-metrics{grid-template-columns:repeat(4,1fr)}}
.dashboard-progress-card{margin-bottom:20px}
.dashboard-list-grid{display:grid;gap:20px}
@media(min-width:1024px){.dashboard-list-grid{grid-template-columns:1fr 1fr}}
.dashboard-list{display:grid;gap:10px}
.dashboard-compact-empty{padding:20px;text-align:center;color:#6b7280}
"#;

#[component]
fn MetricPoIcon() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
            <path d="M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"/>
            <path d="M3.3 7 12 12l8.7-5"/>
            <path d="M12 22V12"/>
        </svg>
    }
}

#[component]
fn MetricSjIcon() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
            <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
            <path d="M14 2v6h6"/>
            <path d="M8 13h8"/>
            <path d="M8 17h5"/>
        </svg>
    }
}

#[component]
fn MetricPrintedIcon() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
            <path d="M22 11.08V12a10 10 0 1 1-5.93-9.14"/>
            <path d="m9 11 3 3L22 4"/>
        </svg>
    }
}

#[component]
fn MetricPendingIcon() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="9"/>
            <path d="M12 7v5l3 2"/>
        </svg>
    }
}

#[component]
pub fn DashboardPage(
    total_po: i64,
    total_sj: i64,
    printed_sj: i64,
    not_printed_sj: i64,
    progress_percentage: i64,
    recent_pos: Vec<PoListItem>,
    pending_pos: Vec<PoListItem>,
) -> impl IntoView {
    let has_recent = !recent_pos.is_empty();
    let has_pending = !pending_pos.is_empty();
    view! {
        <div class="brand-page dashboard-page">
            <header class="brand-page-header">
                <div>
                    <p class="brand-eyebrow">"Ruang kerja operasional"</p>
                    <h1>"Dashboard"</h1>
                    <p>"Ringkasan aktivitas Sistem Surat Jalan Digital"</p>
                </div>
                <a class="brand-primary-button" href="/po?upload=true">"Upload Excel Baru"</a>
            </header>
            <div class="dashboard-metrics">
                <article class="brand-card metric-card">
                    <div class="metric-head">
                        <span class="metric-icon"><MetricPoIcon /></span>
                        <p>"Total Purchase Order"</p>
                    </div>
                    <strong>{total_po}</strong>
                    <span>"Data PO tersimpan"</span>
                </article>
                <article class="brand-card metric-card">
                    <div class="metric-head">
                        <span class="metric-icon"><MetricSjIcon /></span>
                        <p>"Total Surat Jalan"</p>
                    </div>
                    <strong>{total_sj}</strong>
                    <span>"Dokumen keseluruhan"</span>
                </article>
                <article class="brand-card metric-card">
                    <div class="metric-head">
                        <span class="metric-icon"><MetricPrintedIcon /></span>
                        <p>"Sudah Dicetak"</p>
                    </div>
                    <strong>{printed_sj}</strong>
                    <span>{format!("{}% dari seluruh dokumen", progress_percentage)}</span>
                </article>
                <article class="brand-card metric-card">
                    <div class="metric-head">
                        <span class="metric-icon"><MetricPendingIcon /></span>
                        <p>"Belum Dicetak"</p>
                    </div>
                    <strong>{not_printed_sj}</strong>
                    <span>"Perlu ditindaklanjuti"</span>
                </article>
            </div>
            <section class="brand-card dashboard-progress-card">
                <div>
                    <div>
                        <p class="brand-eyebrow">"Status dokumen"</p>
                        <h2>"Progres Pencetakan Keseluruhan"</h2>
                        <p>{format!("{} dari {} surat jalan telah selesai dicetak.", printed_sj, total_sj)}</p>
                    </div>
                    <strong>{format!("{}%", progress_percentage)}</strong>
                </div>
                <div
                    aria-label=format!("{}% surat jalan sudah dicetak", progress_percentage)
                    aria-valuemax="100"
                    aria-valuemin="0"
                    aria-valuenow=progress_percentage.to_string()
                    class="brand-progress"
                    role="progressbar"
                >
                    <span style=format!("width: {}%", progress_percentage) />
                </div>
            </section>
            <div class="dashboard-list-grid">
                <section class="brand-card dashboard-list-card">
                    <div class="brand-section-heading">
                        <div>
                            <h2>"PO Terbaru"</h2>
                            <p>"Pembaruan Purchase Order terakhir."</p>
                        </div>
                        <a href="/po" class="brand-inline-link">"Lihat Semua"</a>
                    </div>
                    <div class="dashboard-list">
                        {if has_recent {
                            recent_pos.into_iter().map(|po| view! {
                                <article>
                                    <div class="dashboard-list-main">
                                        <div>
                                            <a href=format!("/po/{}", po.id)>{po.po_number.clone()}</a>
                                            <p>{po.company_name.clone()}</p>
                                        </div>
                                    </div>
                                    <div class="dashboard-list-meta">
                                        <strong>{format!("{}% Selesai", po.printed_percentage)}</strong>
                                        <span>{format!("{} / {} SJ", po.printed_count, po.total_count)}</span>
                                    </div>
                                </article>
                            }).collect_view().into_any()
                        } else {
                            view! {
                                <div class="dashboard-compact-empty">
                                    <span>"Belum ada data Purchase Order."</span>
                                </div>
                            }.into_any()
                        }}
                    </div>
                </section>
                <section class="brand-card dashboard-list-card">
                    <div class="brand-section-heading">
                        <div>
                            <h2>"Perlu Diselesaikan"</h2>
                            <p>"PO dengan surat jalan yang belum dicetak."</p>
                        </div>
                    </div>
                    <div class="dashboard-list">
                        {if has_pending {
                            pending_pos.into_iter().map(|po| view! {
                                <article>
                                    <div class="dashboard-list-main">
                                        <div>
                                            <a href=format!("/po/{}", po.id)>{po.po_number.clone()}</a>
                                            <p>{po.company_name.clone()}</p>
                                        </div>
                                    </div>
                                    <div class="dashboard-list-meta">
                                        <span class="brand-status brand-status-warning">{po.status.clone()}</span>
                                        <span>{format!("{} Belum Dicetak", po.not_printed_count)}</span>
                                    </div>
                                </article>
                            }).collect_view().into_any()
                        } else {
                            view! {
                                <div class="dashboard-compact-empty">
                                    <span>"Semua surat jalan telah dicetak."</span>
                                </div>
                            }.into_any()
                        }}
                    </div>
                </section>
            </div>
        </div>
    }
}

/// Full HTML document for `GET /dashboard`.
pub fn render_dashboard_page(
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
    total_po: i64,
    total_sj: i64,
    printed_sj: i64,
    not_printed_sj: i64,
    progress_percentage: i64,
    recent_pos: Vec<PoListItem>,
    pending_pos: Vec<PoListItem>,
) -> String {
    let body = DashboardPage(DashboardPageProps {
        total_po,
        total_sj,
        printed_sj,
        not_printed_sj,
        progress_percentage,
        recent_pos,
        pending_pos,
    })
    .to_html();
    layout_view::render_workspace_page(
        "Dashboard - Sistem Surat Jalan",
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

    fn po(id: &str, number: &str) -> PoListItem {
        PoListItem {
            id: id.to_string(),
            po_number: number.to_string(),
            company_name: "PT Contoh".to_string(),
            total_count: 4,
            printed_count: 2,
            not_printed_count: 2,
            printed_percentage: "50".to_string(),
            status: "Dalam Proses".to_string(),
        }
    }

    fn render_empty() -> String {
        render_dashboard_page(
            "budi".to_string(),
            vec![NavItemView {
                name: "Dashboard".to_string(),
                href: "/dashboard".to_string(),
                active: true,
            }],
            vec![CrumbView {
                title: "Dashboard".to_string(),
                href: "/dashboard".to_string(),
                is_last: true,
            }],
            0,
            0,
            0,
            0,
            0,
            vec![],
            vec![],
        )
    }

    #[test]
    fn render_dashboard_page_empty_shows_empty_states_and_no_template_syntax() {
        let html = render_empty();
        assert!(html.contains("Total Purchase Order"), "missing metric label: {html}");
        assert!(html.contains("Belum ada data Purchase Order."), "missing recent empty-state: {html}");
        assert!(html.contains("Semua surat jalan telah dicetak."), "missing pending empty-state: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }

    #[test]
    fn render_dashboard_page_with_pos_shows_links() {
        let html = render_dashboard_page(
            "budi".to_string(),
            vec![],
            vec![],
            1,
            4,
            2,
            2,
            50,
            vec![po("po-1", "PO-001")],
            vec![po("po-2", "PO-002")],
        );
        assert!(html.contains(r#"href="/po/po-1""#), "missing recent link: {html}");
        assert!(html.contains("PO-001"), "missing po_number: {html}");
        assert!(html.contains("50% Selesai"), "missing percentage: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
    }
}
