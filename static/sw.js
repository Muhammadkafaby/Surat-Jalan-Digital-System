/* Service worker offline support for Sistem Surat Jalan.
 * - Navigasi halaman: network-first -> cache halaman -> fallback offline page.
 * - Aset statis (/static, manifest): network-first -> cache.
 * - GET lain (API): network-first -> cache.
 * - Semua route utama di-warm setelah login agar dapat diakses offline.
 * - POST/PUT/DELETE tidak di-cache; logout membersihkan cache halaman.
 */
const VERSION = 'v1';
const SHELL_CACHE = 'sjl-shell-' + VERSION;
const PAGE_CACHE = 'sjl-pages-' + VERSION;
const ASSET_CACHE = 'sjl-assets-' + VERSION;

const PRECACHE_URLS = [
  '/login',
  '/manifest.webmanifest',
  '/static/globals.css',
  '/static/delivery-note-template.css',
  '/static/brand/logo-pp-transparent.png',
  '/static/brand/logo-cv-pramudya-putra.png',
  '/static/brand/app-icon-192.png',
  '/static/brand/app-icon-512.png'
];

const OFFLINE_HTML = `<!DOCTYPE html>
<html lang="id">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width, initial-scale=1"/>
<meta name="theme-color" content="#b90f15"/>
<title>Offline - Sistem Surat Jalan</title>
<style>
  :root { --brand:#b90f15; --brand-dark:#9f0c11; --ink:#18181b; --muted:#767a82; --bg:#f4f5f6; --border:#e1e3e6; }
  * { box-sizing: border-box; }
  html, body { margin: 0; min-height: 100%; }
  body { display: flex; min-height: 100vh; align-items: center; justify-content: center; padding: 24px; background: var(--bg); color: var(--ink); font-family: Inter, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; }
  .card { width: min(100%, 560px); border: 1px solid var(--border); border-radius: 24px; background: #fff; box-shadow: 0 18px 46px rgb(24 24 27 / 8%); padding: 36px 28px; text-align: center; }
  .icon { display: grid; width: 64px; height: 64px; margin: 0 auto 18px; place-items: center; border: 1px solid #f0c5c7; border-radius: 18px; background: #fff5f5; color: var(--brand); }
  .brand { margin: 0 0 6px; color: var(--brand); font-size: .72rem; font-weight: 800; letter-spacing: .16em; text-transform: uppercase; }
  h1 { margin: 0; font-size: 1.6rem; letter-spacing: -.02em; }
  p { margin: 12px auto 0; max-width: 430px; color: var(--muted); font-size: .9rem; line-height: 1.6; }
  .actions { display: flex; flex-wrap: wrap; justify-content: center; gap: 10px; margin-top: 24px; }
  button { cursor: pointer; border: 0; border-radius: 12px; background: linear-gradient(135deg, #e31b23, var(--brand-dark)); color: #fff; font: inherit; font-size: .88rem; font-weight: 750; padding: 11px 18px; }
  .links { display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; margin-top: 22px; padding-top: 18px; border-top: 1px solid var(--border); }
  .links a { border: 1px solid var(--border); border-radius: 999px; background: #fff; color: var(--ink); font-size: .8rem; font-weight: 650; padding: 8px 14px; text-decoration: none; }
  .links a:hover { border-color: var(--brand); color: var(--brand); }
</style>
</head>
<body>
  <main class="card" role="alert">
    <div class="icon" aria-hidden="true">
      <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"/><line x1="2" x2="22" y1="2" y2="22"/></svg>
    </div>
    <p class="brand">Sistem Surat Jalan</p>
    <h1>Anda sedang offline</h1>
    <p>Halaman ini belum tersimpan di perangkat. Halaman yang pernah Anda buka tetap bisa diakses lewat daftar di bawah ini.</p>
    <div class="actions">
      <button type="button" onclick="location.reload()">Coba lagi</button>
    </div>
    <nav class="links" aria-label="Halaman tersimpan">
      <a href="/dashboard">Dashboard</a>
      <a href="/po">Data PO</a>
      <a href="/surat-jalan">Surat Jalan</a>
      <a href="/history">History</a>
      <a href="/recycle-bin">Recycle Bin</a>
      <a href="/upload">Upload</a>
      <a href="/settings">Pengaturan</a>
    </nav>
  </main>
</body>
</html>`;

function offlineResponse() {
  return new Response(OFFLINE_HTML, {
    status: 200,
    headers: { 'Content-Type': 'text/html; charset=utf-8', 'Cache-Control': 'no-store' }
  });
}

function canCache(response, requestUrl) {
  if (!response || !response.ok || response.type !== 'basic' || response.redirected) return false;
  try {
    return new URL(response.url).pathname === new URL(requestUrl).pathname;
  } catch (err) {
    return false;
  }
}

async function clearPageCache() {
  await caches.delete(PAGE_CACHE);
}

self.addEventListener('install', function (event) {
  event.waitUntil(
    caches.open(SHELL_CACHE).then(function (cache) {
      return Promise.all(PRECACHE_URLS.map(function (url) {
        return fetch(url, { cache: 'reload' }).then(function (response) {
          if (response && response.ok) return cache.put(url, response);
        }).catch(function () {});
      }));
    }).then(function () {
      return self.skipWaiting();
    })
  );
});

self.addEventListener('activate', function (event) {
  event.waitUntil((async function () {
    const keep = [SHELL_CACHE, PAGE_CACHE, ASSET_CACHE];
    const keys = await caches.keys();
    await Promise.all(keys.filter(function (key) {
      return key.indexOf('sjl-') === 0 && keep.indexOf(key) === -1;
    }).map(function (key) {
      return caches.delete(key);
    }));
    await self.clients.claim();
  })());
});

async function handleNavigate(request) {
  const url = new URL(request.url);
  const cache = await caches.open(PAGE_CACHE);
  try {
    const response = await fetch(request);
    if (canCache(response, request.url)) {
      await cache.put(request, response.clone());
    }
    return response;
  } catch (err) {
    const exact = await cache.match(request);
    if (exact) return exact;
    const ignoreSearch = await cache.match(request, { ignoreSearch: true });
    if (ignoreSearch) return ignoreSearch;
    if (url.pathname === '/login') {
      const shell = await caches.open(SHELL_CACHE);
      const login = await shell.match('/login', { ignoreSearch: true });
      if (login) return login;
    }
    return offlineResponse();
  }
}

async function networkFirst(request, cacheName, isHtmlNavigate) {
  const cache = await caches.open(cacheName);
  try {
    const response = await fetch(request);
    if (canCache(response, request.url)) {
      await cache.put(request, response.clone());
    }
    return response;
  } catch (err) {
    const cached = await cache.match(request, { ignoreSearch: true });
    if (cached) return cached;
    if (isHtmlNavigate) return offlineResponse();
    const headers = { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' };
    return new Response(JSON.stringify({ error: 'offline' }), { status: 503, headers: headers });
  }
}

async function warmRoutes(routes) {
  if (typeof self.navigator !== 'undefined' && self.navigator.onLine === false) return;
  const cache = await caches.open(PAGE_CACHE);
  for (const route of routes) {
    if (typeof route !== 'string' || route.charAt(0) !== '/') continue;
    try {
      const response = await fetch(route, { credentials: 'same-origin', cache: 'no-store' });
      if (canCache(response, new URL(route, self.location.origin).href)) {
        await cache.put(new Request(route), response.clone());
      }
    } catch (err) {}
  }
}

self.addEventListener('message', function (event) {
  const data = event.data || {};
  if (data.type === 'CLEAR_PAGES') {
    event.waitUntil(clearPageCache());
  } else if (data.type === 'WARM_ROUTES' && Array.isArray(data.routes)) {
    event.waitUntil(warmRoutes(data.routes));
  }
});

self.addEventListener('fetch', function (event) {
  const request = event.request;
  const url = new URL(request.url);
  if (url.origin !== self.location.origin) return;
  if (request.method !== 'GET') {
    if (request.method === 'POST' && url.pathname === '/logout') {
      event.waitUntil(clearPageCache());
    }
    return;
  }
  if (url.pathname === '/sw.js') return;

  if (request.mode === 'navigate') {
    event.respondWith(handleNavigate(request));
    return;
  }
  if (url.pathname.indexOf('/static/') === 0 || url.pathname === '/manifest.webmanifest') {
    event.respondWith(networkFirst(request, ASSET_CACHE, false));
    return;
  }
  event.respondWith(networkFirst(request, PAGE_CACHE, false));
});
