# Smoke matrix — CONTRACT.md vs code routes vs live https://sjl.pramudyaputra.my.id
Date: 2026-12-31. Method: unauthenticated curl per route (auth-gated = 302/303→/login expected), code grep `.route(`, TS ref /tmp/sjl/src/app.

## Routes in code (34 method+path)
GET / | GET /login | POST /login | POST /logout | GET /dashboard | GET /settings | POST /settings
GET /upload | POST /api/imports | GET /api/health | GET /po | GET /po/{id} | GET /po/{id}/edit | POST /po/{id}/edit | POST /po/delete
GET /surat-jalan | GET /surat-jalan/{id} | GET /surat-jalan/{id}/edit | POST /surat-jalan/{id}/edit | POST /surat-jalan/{id}/confirm-printed
GET /surat-jalan/{id}/preview | GET /render/surat-jalan/{token} | GET /api/delivery-notes/{id}/pdf
GET /history | GET /history/{id} | GET /api/history/{id} | GET /recycle-bin
POST /recycle-bin/purchase-order/{id}/restore | POST /recycle-bin/delivery-note/{id}/restore
POST /recycle-bin/purchase-order/{id}/permanent | POST /recycle-bin/delivery-note/{id}/permanent
GET /sw.js | GET /manifest.webmanifest | static /static/* (tower-http)

## Live unauth results
- SMOKE_OK: GET / (303→/login), GET /login (200 Leptos HTML, no `{{`/`{%` leak), GET /dashboard|/po|/po/x|/po/x/edit|/surat-jalan|/surat-jalan/x|/surat-jalan/x/edit (303→/login), GET /settings|/upload|/history|/history/x|/surat-jalan/x/preview|/recycle-bin (302→/login), POST /logout (303→/login), GET /api/health (200 {status:ok}), GET /sw.js (200), GET /manifest.webmanifest (200), GET /static/globals.css (200), GET /api/delivery-notes/x/pdf (401 Anda tidak memiliki izin.), POST /surat-jalan/x/confirm-printed form (401 Sesi Anda telah berakhir.), POST /po/delete form (303→/po?error=Sesi admin tidak valid...), POST recycle restore (303→/recycle-bin?error=Sesi admin tidak valid...), POST /login empty (422 missing username), POST /api/imports empty (400)
- Expected 404: GET /render/surat-jalan/x (bad token), GET /nonexistent-xyz (404 empty body — no custom 404 page/fallback), GET /static/nope.css (404)
- GET /api/history/x unauth → 200 `null` BY DESIGN (audit_detail_json mirrors TS getAuditEventDetailAction: null on auth failure; data only if admin)

## FAILURES
- none: no 500s, no template-syntax leaks (`{{`,`{%`) on probed pages, no missing routes vs TS ref (all TS pages/APIs mapped: health, imports, pdf, upload, dashboard, surat-jalan+preview+edit, settings, history, po+edit, recycle-bin, root, login, render).

## GAPS / stubs (ponytail-marked, non-blocking)
- Unknown URL → bare empty 404 (no fallback/error page route in main.rs/features router; error.html template exists but unused as fallback)
- src/features/recycle_bin/mod.rs:3,319-320 direct SQL pending features::soft_delete cutover (restore bodies inline, functional)
- src/features/settings/mod.rs:129 bcrypt assignment note; :258 stale "template missing until integrator registers" comment (template exists in templates/settings/)
- src/features/imports/mod.rs:2 stale pdf E0583 comment (pdf landed: generate.rs/pages.rs/document.rs present)
- imports ponytails: NFKC approximated (normalize.rs:2, validation.rs:63), calamine silent formula cells (parser.rs:2), Serializable isolation approximated (service.rs:3), no redactSensitiveData pass (service.rs:194), first-error-only validation (validation.rs:3)
- audit/mod.rs:153 fixed-shape search ≤4 terms (TS ANDs all)
- pdf/ (untouched per contract): formatter.rs:202 no ICU date approx, pagination.rs:24 char-count astral approx, pdf_renderer.rs:5 CLI @page note
- Authenticated 200-paths not probed (no credentials): page renders behind login unverified live; unit tests in-tree (105 passed baseline per CONTRACT context)
