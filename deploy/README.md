# Deploy sjl.pramudyaputra.my.id (Rust port)

Server: Ubuntu/Debian, root or sudo. App dir `/opt/surat-jalan`, user `suratjalan`.

## 1. Build binary

```bash
# On the server (needs ~2 GB RAM; else cross-compile elsewhere)
sudo apt-get install -y build-essential pkg-config libssl-dev chromium
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
. "$HOME/.cargo/env"
cd /opt/surat-jalan && cargo build --release --locked
sudo install -m755 target/release/surat_jalan /opt/surat-jalan/surat_jalan
```

Alternative with Docker: `docker compose build`.

## 2. Database

```bash
sudo apt-get install -y postgresql
sudo -u postgres createuser surat_jalan -P   # set password
sudo -u postgres createdb surat_jalan -O surat_jalan
```

Apply schema:
- Existing Next.js DB: schema is identical (migrations/ are byte-identical to
  the Prisma migrations). Skip migrate; do not re-run it.
- Fresh DB: run the Rust binary's embedded migrations (validates DATABASE_URL,
  POSTGRES_PORT, APP_ORIGIN from .env, so write .env first — see §3):
  ```bash
  cd /opt/surat-jalan
  set -a; . ./.env; set +a
  ./surat_jalan migrate          # prints "migrate selesai."
  ./surat_jalan provision-admin  # needs ADMIN_USERNAME/ADMIN_PASSWORD (min 12 chars) in .env
  ```
  The app does NOT auto-migrate at boot; without this step every query fails.
  (Legacy path for a TS checkout only, no longer needed: `npx prisma migrate deploy`.)
the Next.js app). Fresh DB:

```bash
# from the original repo checkout (has prisma CLI)
npx prisma migrate deploy
```

## 3. Environment

`/opt/surat-jalan/.env` (mode 600, owner suratjalan):

```
POSTGRES_DB=surat_jalan
POSTGRES_USER=surat_jalan
POSTGRES_PASSWORD=<strong>
POSTGRES_PORT=5432
DATABASE_URL=postgresql://surat_jalan:<strong>@localhost:5432/surat_jalan?schema=public
PDF_RENDER_SECRET=<openssl rand -hex 32>
APP_ORIGIN=https://sjl.pramudyaputra.my.id
CHROME_PATH=/usr/bin/chromium
NODE_ENV=production
ADMIN_USERNAME=admin
ADMIN_PASSWORD=<min 12 chars>
```

## 4. Service

```bash
sudo useradd --system --home /opt/surat-jalan --shell /usr/sbin/nologin suratjalan
sudo chown -R suratjalan:suratjalan /opt/surat-jalan
sudo cp deploy/surat-jalan.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now surat-jalan
curl -fsS localhost:3000/api/health
```

## 5. nginx + TLS

```bash
sudo apt-get install -y nginx certbot python3-certbot-nginx
sudo cp deploy/nginx-sjl.conf /etc/nginx/sites-available/sjl.conf
sudo ln -sf /etc/nginx/sites-available/sjl.conf /etc/nginx/sites-enabled/
sudo nginx -t && sudo systemctl reload nginx
sudo certbot --nginx -d sjl.pramudyaputra.my.id
```

DNS: A record `sjl` -> server IP (already resolves to 43.134.48.34).

## Compose (fresh DB equivalent)
```bash
cp .env.example .env   # set POSTGRES_* passwords, PDF_RENDER_SECRET, APP_ORIGIN
docker compose build
docker compose up -d db
docker compose run --rm app surat_jalan migrate          # embedded sqlx migrations (binary on PATH: /usr/local/bin/surat_jalan)
docker compose run --rm app surat_jalan provision-admin   # ADMIN_USERNAME/ADMIN_PASSWORD from .env
docker compose up -d app
curl -fsS localhost:3000/api/health
```
Note: the app container CMD is the server; the one-off `run` commands above
override it with the binary's `migrate` / `provision-admin` subcommands
(verified in src/main.rs). Existing Next.js DB volume: skip migrate/provision
steps. `.dockerignore` must not exclude migrations/templates/static/src
(currently only `target`).

## 6. Update

```bash
cd /opt/surat-jalan && git pull && cargo build --release --locked
sudo systemctl restart surat-jalan
```
