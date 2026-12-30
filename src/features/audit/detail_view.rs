//! Leptos Audit Event detail page (route `GET /history/{id}`).
//! Port of `templates/audit/detail.html`; handler in `super` delegates here.
//! Before/after field table and metadata rows unchanged.

use leptos::prelude::*;

use crate::features::layout::{
    layout_view,
    {CrumbView, NavItemView},
};

#[derive(Clone)]
pub struct FieldChangeView {
    pub label: String,
    pub before: String,
    pub after: String,
}

#[derive(Clone)]
pub struct MetadataRowView {
    pub label: String,
    pub value: String,
}

#[derive(Clone)]
pub struct AuditDetailView {
    pub id: String,
    pub identity: String,
    pub occurred_display: String,
    pub actor_name: String,
    pub actor_role: String,
    pub entity_label: String,
    pub entity_id: String,
    pub source_label: String,
    pub request_id: Option<String>,
    pub batch_id: Option<String>,
    pub action_label: String,
    pub before_after: Vec<FieldChangeView>,
    pub metadata_rows: Vec<MetadataRowView>,
    pub has_metadata: bool,
}

#[component]
fn AuditDetailPage(event: AuditDetailView) -> impl IntoView {
    let has_before_after = !event.before_after.is_empty();
    view! {
        <dialog aria-labelledby="audit-detail-title" class="audit-detail-dialog" open>
            <div class="audit-detail-content">
                <div class="audit-detail-header">
                    <div>
                        <p class="brand-eyebrow">"Detail Audit Event"</p>
                        <h2 id="audit-detail-title">{event.action_label.clone()}</h2>
                        <p class="audit-detail-subtitle">{event.identity.clone()}</p>
                    </div>
                    <a aria-label="Tutup detail" class="audit-detail-close" href="/history">"✕"</a>
                </div>
                <dl class="audit-detail-meta">
                    <div><dt>"Event ID"</dt><dd>{event.id.clone()}</dd></div>
                    <div><dt>"Waktu"</dt><dd>{event.occurred_display.clone()}</dd></div>
                    <div><dt>"Aktor"</dt><dd>{event.actor_name.clone()}</dd></div>
                    <div><dt>"Role"</dt><dd>{event.actor_role.clone()}</dd></div>
                    <div><dt>"Jenis Data"</dt><dd>{event.entity_label.clone()}</dd></div>
                    <div><dt>"Entity ID"</dt><dd>{event.entity_id.clone()}</dd></div>
                    <div><dt>"Source"</dt><dd>{event.source_label.clone()}</dd></div>
                    {event.request_id.clone().map(|v| view! { <div><dt>"Request ID"</dt><dd>{v}</dd></div> })}
                    {event.batch_id.clone().map(|v| view! { <div><dt>"Batch ID"</dt><dd>{v}</dd></div> })}
                </dl>
                {if has_before_after {
                    view! {
                        <section class="audit-detail-section">
                            <h3>"Perubahan Field"</h3>
                            <div class="audit-changed-fields">
                                {event.before_after.into_iter().map(|f| view! {
                                    <div class="audit-detail-field">
                                        <div class="audit-detail-field-name">{f.label.clone()}</div>
                                        <div class="audit-detail-field-values">
                                            <div>
                                                <span>"Sebelum"</span>
                                                <div class="audit-value audit-before">{f.before.clone()}</div>
                                            </div>
                                            <div>
                                                <span>"Sesudah"</span>
                                                <div class="audit-value audit-after">{f.after.clone()}</div>
                                            </div>
                                        </div>
                                    </div>
                                }).collect_view()}
                            </div>
                        </section>
                    }.into_any()
                } else {
                    view! { <span></span> }.into_any()
                }}
                {if event.has_metadata {
                    view! {
                        <section class="audit-detail-section">
                            <h3>"Metadata"</h3>
                            <dl class="audit-metadata-grid">
                                {event.metadata_rows.into_iter().map(|m| view! {
                                    <div>
                                        <dt>{m.label.clone()}</dt>
                                        <dd>{m.value.clone()}</dd>
                                    </div>
                                }).collect_view()}
                            </dl>
                        </section>
                    }.into_any()
                } else {
                    view! { <span></span> }.into_any()
                }}
            </div>
        </dialog>
        <p><a href="/history">"Kembali ke History"</a></p>
    }
}

/// Full HTML document for `GET /history/{id}`.
pub fn render_audit_detail_page(
    event: AuditDetailView,
    user_name: String,
    nav_items: Vec<NavItemView>,
    breadcrumbs: Vec<CrumbView>,
) -> String {
    let body = AuditDetailPage(AuditDetailPageProps { event }).to_html();
    layout_view::render_workspace_page(
        "Detail Audit Event - Sistem Surat Jalan",
        "",
        user_name,
        nav_items,
        breadcrumbs,
        body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_audit_detail_page_shows_meta_before_after_and_no_template_syntax() {
        let html = render_audit_detail_page(
            AuditDetailView {
                id: "ev-1".to_string(),
                identity: "PO/001".to_string(),
                occurred_display: "01/01/2026 10.00.00".to_string(),
                actor_name: "budi".to_string(),
                actor_role: "ADMIN".to_string(),
                entity_label: "Purchase Order".to_string(),
                entity_id: "po-1".to_string(),
                source_label: "Import PO".to_string(),
                request_id: Some("req-1".to_string()),
                batch_id: None,
                action_label: "Dibuat".to_string(),
                before_after: vec![FieldChangeView {
                    label: "Nomor PO".to_string(),
                    before: "—".to_string(),
                    after: "PO/001".to_string(),
                }],
                metadata_rows: vec![MetadataRowView {
                    label: "Status".to_string(),
                    value: "Aktif".to_string(),
                }],
                has_metadata: true,
            },
            "budi".to_string(),
            vec![],
            vec![],
        );
        assert!(html.contains("Detail Audit Event"), "missing eyebrow: {html}");
        assert!(html.contains("PO/001"), "missing identity: {html}");
        assert!(html.contains("Perubahan Field"), "missing field section: {html}");
        assert!(html.contains("Nomor PO"), "missing field label: {html}");
        assert!(html.contains("req-1"), "missing request id: {html}");
        assert!(html.contains("Metadata"), "missing metadata section: {html}");
        assert!(html.contains("Kembali ke History"), "missing back link: {html}");
        assert!(!html.contains("{{"), "raw template syntax remains: {html}");
        assert!(!html.contains("{%"), "raw template syntax remains: {html}");
    }
}
