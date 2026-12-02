# TechMart — Retail Information System

A complete database-management course project: a store back office for products,
categories, suppliers, customers and orders, built with **Rust + Axum + SeaORM**
and **SvelteKit 3 + TypeScript + Tailwind CSS 4**.

The project demonstrates every operation required by the assignment — creating
the database and tables from code, inserting data, NOT NULL / CHECK / UNIQUE /
FOREIGN KEY constraints, auto-increment primary keys, single- and multi-table
searches, isolated updates and cascading deletes — through a modern web UI and a
documented REST API.

![Stack](https://img.shields.io/badge/Rust-Axum%20%2B%20SeaORM-orange)
![Stack](https://img.shields.io/badge/SvelteKit-3%20%2B%20TypeScript-ff3e00)
![Stack](https://img.shields.io/badge/Database-SQLite%20%2B%20PostgreSQL-336791)
![Tests](https://img.shields.io/badge/tests-106%20Rust%20%C2%B7%20188%20frontend-brightgreen)

---

## Standalone release (no runtime dependencies)

Tagged releases (`v*`) publish one executable per platform. Each archive
contains the **Rust API, the embedded SvelteKit UI and the bundled SQLite
engine**; there is no Node.js, Deno, npm, PostgreSQL or system SQLite install:

| Platform | Release asset |
| --- | --- |
| Linux x86_64 (static musl) | `techmart-vX.Y.Z-linux-x86_64.tar.gz` |
| macOS Intel | `techmart-vX.Y.Z-macos-x86_64.tar.gz` |
| macOS Apple silicon | `techmart-vX.Y.Z-macos-aarch64.tar.gz` |
| Windows x86_64 | `techmart-vX.Y.Z-windows-x86_64.zip` |

Extract the archive and run `dbm-server` (`dbm-server.exe` on Windows), then
open <http://localhost:8080>. The first start creates `data/techmart.db`,
applies the migrations and seeds the demo catalogue. The archives are built by
`.github/workflows/release.yml`; each one ships with a `.sha256` checksum and a
`RUN.txt` that only describes the platform it belongs to.

A standalone download is a local application: it binds `127.0.0.1` by default,
so it is not reachable from the network and Windows does not ask about the
firewall. Set `HOST=0.0.0.0` to share it on the LAN (the container image does
this itself). Useful flags and variables: `--open` opens the browser at
startup, `--version` prints the build version (also reported by
`GET /api/health`), and `LOG_FILE=techmart.log` appends the logs to a file so
they survive a closed console window.

Deno is a build-time tool only: it compiles the SvelteKit app into static
HTML/JS/CSS, and `rust-embed` links those files into the Rust executable. The
Deno or Node runtime itself is not shipped; the browser runs the SPA while Axum
serves it. The same code still supports PostgreSQL: set `DATABASE_URL` to a
`postgres://...` URL (the Compose stack does this automatically).

Build the standalone executable locally (build-time Rust + Deno only; the
result is still a single file):

```bash
deno task standalone                    # host platform
# or a cross target with a static Linux binary:
deno task standalone --target x86_64-unknown-linux-musl
```

The GitHub workflow is tag-driven. After the release commit is on `main`:

```bash
git tag v1.1.0
git push origin v1.1.0       # builds all four archives and publishes the release
```

GitHub Actions is a convenience, not a requirement. When the workflow cannot
run (exhausted Actions minutes, no network), the Linux and Windows archives are
built on a normal Linux machine and published by hand:

```bash
scripts/build-release-local.sh v1.1.0            # writes dist/*.tar.gz, *.zip, *.sha256
scripts/build-release-local.sh v1.1.0 --publish  # and creates the GitHub Release
```

Before packaging, the script runs the same gate as the workflow: `cargo fmt
--check`, `cargo clippy -D warnings`, `cargo test --workspace`, then
`deno task check`, `lint` and `test:unit` in the front-end. Pass `--no-verify`
to skip it.

The script downloads the musl cross toolchain into the git-ignored
`.toolchains/` directory once, so no root access or system package is needed.
It builds `x86_64-unknown-linux-musl` (static, no glibc version dependency) and
`x86_64-pc-windows-gnu` with mingw-w64; the `.exe` links only DLLs that ship
with Windows. macOS archives still need a Mac, because the Apple SDK cannot be
cross-built.

## Demo and submission guide

TechMart is a back-office application for a store's products, categories,
suppliers, customers and orders. The database schema is defined in Rust;
migrations create the tables with NOT NULL, UNIQUE, CHECK and FOREIGN KEY
constraints and insert the demo data. The interface runs in English and Turkish;
switch languages with the button in the top-right corner.

```bash
cp .env.example .env
docker compose up --build     # or: ./start.sh   (Windows: .\start.ps1)
```

| Address | What is there |
| --- | --- |
| <http://localhost:8080> | Application behind the nginx gateway |
| <http://localhost:8080/docs> | Swagger UI — `/redoc` and `/scalar` show the same document |
| `localhost:15432` | PostgreSQL (`dbm` / `dbm_secret`, database `dbm_store`) |

**Suggested viva sequence (the assignment's eight operations)**

| # | Requirement | 30-second demonstration |
| --- | --- | --- |
| I | Create the database | `docker compose up`; list databases in psql |
| II | Create the tables | inspect the products table in psql — constraints and indexes are visible |
| III | Insert data | Products → **New product** |
| IV | No NULL values | Submit an empty form → 422 and a field-specific error |
| V | Auto-increment key | Add two products and show that the ids increase |
| VI | Single- and multi-table search | `milk` in Products; customer + product + date range in Reports |
| VII | Update | Edit one product and show that the other rows are unchanged |
| VIII | Cascade delete | Delete a customer → confirmation warning, then its orders and lines disappear |

The full report — conceptual ER diagram, enhanced EER diagram, referential
integrity graph, requirement map, test evidence, screenshots and the complete
data dictionary — is in [`docs/REPORT.md`](docs/REPORT.md). The PDF is built from that single Markdown
source:

```bash
deno task report            # → REPORT.pdf (committed deliverable)
deno task report --html     # also writes docs/report/report.html for debugging
deno task report:diagrams   # regenerate the SVG diagrams from their .dot sources
```

The builder sets the document in Times New Roman (12 pt, 1.5 line spacing),
starts every chapter on a new page, numbers figures and tables per chapter
(`Figure 4.1`, `Table 9.2`) and generates the Contents page with the real page
numbers, plus lists of figures and tables. A line `Table — caption` directly
above a Markdown table becomes that
table's numbered caption; image alt text becomes the figure caption. The font
must be installed on the build machine (user fonts are enough, e.g.
`~/.local/share/fonts`); without it Chromium substitutes the metrically
identical Liberation Serif.

The first run needs Playwright's Chromium (`cd frontend && deno task test:e2e:install`).
`report:diagrams` needs Graphviz `dot`; the generated SVGs are committed, so it
is only necessary after editing a `.dot` file. The debug HTML is a generated
artefact and is ignored; `REPORT.pdf` is kept as a course deliverable.

---

## Quick start (Docker or Podman)

The same Compose file works with Docker Compose and Podman Compose. For Podman,
use `podman compose` (the host must have a Compose provider installed).

```bash
cp .env.example .env          # macOS/Linux shell
# Copy-Item .env.example .env # Windows PowerShell
docker compose up --build     # Docker
# podman compose up --build   # Podman
```

| URL | What |
| --- | --- |
| <http://localhost:8080> | Web application (through the nginx gateway) |
| <http://localhost:8080/docs> | Swagger UI / OpenAPI 3.1 |
| <http://localhost:8080/redoc> | ReDoc reference (same document) |
| <http://localhost:8080/scalar> | Scalar reference with try-it-out |
| <http://localhost:8080/api/openapi.json> | Raw OpenAPI document |
| `localhost:15432` | PostgreSQL (`dbm` / `dbm_secret`, database `dbm_store`) |

All three documentation views are served by the backend itself: the ReDoc and
Scalar bundles are committed and served from `/api/docs/*.js`, so they work
without a CDN or internet connection. `docs/REPORT.md` links the Swagger view
because that is the one used in the viva.

The backend runs the code-first migrations on startup (`DB_AUTO_MIGRATE=true`),
so the schema, constraints and demo data appear automatically on the first run.
The named volume keeps the data between restarts. Migration 3 upgrades existing
`NUMERIC` money columns to `BIGINT` minor units in place and adds the currencies
table; migration 4 adds query indexes, migration 5 replaces redundant
status/stock indexes with composites matching stable list ordering, and
migration 6 changes `order_items.product_id` to `ON DELETE RESTRICT` so a
catalogue delete cannot erase historical order lines. These are in-place and
keep existing data. `docker compose down -v` (or
`podman compose down -v`) permanently deletes the database volume and is only
for a deliberate reset.

## One-command start

The repository ships two thin launchers that pick Docker Compose or Podman
Compose automatically, create `.env` on the first run, wait until the gateway
answers, and print the URLs:

```bash
./start.sh            # Linux, macOS, Git Bash / WSL
./start.ps1           # Windows PowerShell 5.1+ (or PowerShell 7)
```

| Command | Effect |
| --- | --- |
| `./start.sh` / `.\start.ps1` | Build what changed and start the stack in the background |
| `up --no-build` | Start without rebuilding images |
| `down` | Stop the containers, keep the database volume |
| `logs` | Follow the logs |
| `status` | Show container state |
| `reset` | Stop and delete the database volume (asks for `yes`) |

If PowerShell blocks the script, run
`powershell -ExecutionPolicy Bypass -File .\start.ps1`. Both launchers only
wrap `docker compose` / `podman compose`, so nothing happens that you could not
do by hand.

## Platform support (Windows, macOS, Linux)

There are two supported shapes:

1. **Standalone release** — a native executable per OS (Linux x86_64, macOS
   Intel/Apple silicon, Windows x86_64) containing the SvelteKit UI and SQLite.
   It needs no container engine, Node, Deno, PostgreSQL or system SQLite.
2. **Compose** — Linux containers with nginx, the SvelteKit adapter-node server,
   the Rust API and PostgreSQL. The host only needs Docker/Podman.

| Host | Standalone release | Compose |
| --- | --- | --- |
| Linux | `techmart-...-linux-x86_64.tar.gz`; static musl build, smoke-tested on a clean directory | Built and smoke-tested with Podman 5 (nginx → Deno frontend → Rust API → PostgreSQL) |
| Windows 10/11 | `techmart-...-windows-x86_64.zip`; links only DLLs that ship with Windows, no VC++ redistributable | Docker Desktop with the WSL 2 backend, or Podman Desktop |
| macOS (Intel/Apple silicon) | `techmart-...-macos-x86_64.tar.gz` or `-macos-aarch64.tar.gz`; ad-hoc signed, unsigned by Apple | Docker Desktop, Colima or `podman machine` |

The standalone archives are built by the `v*` release workflow, not by the
Compose images. No Bash, `make` or shell script is required on Windows for the
container path either:

```powershell
# Windows PowerShell
Copy-Item .env.example .env
docker compose up --build
```

```bash
# macOS and Linux
cp .env.example .env
docker compose up --build
```

`deno task` is used for every frontend command and runs through Deno's own
task shell, which implements `cd`, `&&` and `>` identically on Windows, macOS
and Linux. `.gitattributes` keeps text files at LF, so a Windows checkout with
`core.autocrlf=true` cannot turn `deploy/nginx.conf` into a CRLF file that the
nginx container would fail to parse.

Local development (outside containers) needs Rust 1.94+ and Deno 2.9+ only.
SQLite is compiled into the server, so the standalone path needs neither
PostgreSQL nor a system SQLite library. The Docker path additionally needs a
container engine (PostgreSQL runs in its own container); `psql` is only needed
when inspecting that container. Ports `8080` and, for Docker, `15432` (or
`APP_PORT`/`POSTGRES_PORT`) must be free.

> Verification note: this checkout was exercised on Linux with Podman 5.8. The
> Windows and macOS rows describe the supported configuration, not a test run on
> those operating systems; Docker CLI was also unavailable during verification.

## Local development

Prerequisites: Rust 1.94+ (SeaORM 2 MSRV) and Deno 2.9+. SQLite support is
built into the server; PostgreSQL 16 is optional and only needed if you want to
use the Compose deployment or run the PostgreSQL contract suite. The frontend
uses **Deno for everything** — dependency install, lockfile, tasks and script
running — so Node and npm are not needed (npm's `package.json` stays only as the
dependency manifest that Deno reads).

```bash
# 1. API — http://localhost:8080 (SQLite default)
cd backend
cargo run --bin dbm-server

# 2. UI — http://localhost:5173 (proxies /api, /docs, /redoc, /scalar to :8080)
cd frontend
deno install                  # resolves package.json + deno.lock into node_modules
deno task dev
```

No PostgreSQL service is required for the default path: the server creates
`data/techmart.db` and seeds it on first start. To use a local PostgreSQL
instead, copy `backend/.env.example` to `backend/.env` and set its
`DATABASE_URL`; the Docker Compose path below is unchanged.

The lockfile is `deno.lock`; `package-lock.json` and `.npmrc` are gone, so there
is exactly one resolver and one lock per dependency set. Production containers
also run the adapter-node output using Deno 2 (`--cached-only`), so the app
runtime does not fall back to Node or fetch npm packages when starting.

Useful environment variables:

| Variable | Default | Meaning |
| --- | --- | --- |
| `DATABASE_URL` | `sqlite://data/techmart.db?mode=rwc` | SQLite file path, or a `postgres://` connection string |
| `DB_AUTO_MIGRATE` | `true` | Apply migrations on startup; `false` skips them |
| `PORT` | `8080` | API and embedded UI port |
| `HOST` | `127.0.0.1` | Bind address; `0.0.0.0` exposes the API on the LAN (the container image sets this) |
| `LOG_FILE` | — | Also append logs to this file (created if missing) |
| `API_PROXY` | `http://localhost:8080` | Backend target of the Vite dev server |
| `ORIGIN` | — | Public origin of the front-end (SvelteKit adapter-node output served by Deno) |

## What the application does

**Pages**

1. **Dashboard** — KPI cards, revenue without cancelled orders, low-stock list,
   five most recent orders with customer names.
2. **Product catalogue** — server-side search by name/barcode/category, filters,
   sorting, pagination, create/edit/delete, validation hints.
3. **Customers** — search, create/edit/delete, order count and lifetime spend;
   deleting a customer shows the cascade warning first.
4. **Orders** — filter by status/customer/text, detail modal with joined line
   items, status transitions (cancelling returns the reserved stock, reopening
   takes it again), a three-step create wizard (customer → items → review) that
   submits every line in one transaction, delete (stock is returned unless the
   order was already cancelled).
5. **Reports** — seven-table JOIN search (customer × product × status) with a date
   range, revenue per category, top customers by spend, CSV export and a
   print/PDF view. The result set is capped at 1,000 lines, and the UI says so
   when the cap is reached instead of silently presenting a partial total.
6. **Categories & suppliers** — server-side search, sorting and pagination, CRUD
   with delete protection when products still reference the row.
7. **Currencies** — the ISO-4217 reference table with the base currency
   highlighted, each row's decimal scale and a sample amount. The product form
   prices in any listed currency, and the order wizard filters products to one
   currency per order.

Edit modals open instantly from the cached list row, then refresh that one record
from its `GET /api/{resource}/{id}` endpoint so stale table data never overwrites
a change; products do the same for their currency's scale through
`GET /api/currencies/{code}` and can be repriced in any currency the table
lists. The order wizard resolves customers through `GET /api/customers/for-order`,
a lightweight endpoint that returns only the picker fields, and keeps every
line in one currency because the API rejects a mixed-currency order.

The whole UI is bilingual (English/Turkish) and offers a light/dark/auto colour
scheme that follows the operating system by default.

**Engineering highlights**

- **Code-first schema.** `crates/entity` defines the seven tables; the migration
  crate creates them with explicit NOT NULL, UNIQUE, CHECK and FK constraints
  (`ON DELETE CASCADE` for `customers → orders → order_items`, `RESTRICT` for
  product, category and supplier references). Order lines are historical
  records: the API refuses to delete a product that appears on an order with a
  readable 409, so the stored header total always matches its lines.
- **No hand-written SQL.** Every query is a typed SeaORM builder expression; the
  seven-table report proves JOINs without a single SQL string. Indexes on every
  foreign-key column keep the joins fast.
- **Validation in three layers.** Browser checks mirror the server rules, the API
  re-validates with compiled regexes, and the database repeats the rules as CHECK
  constraints. Typing `12345` into a name field is rejected by all three.
- **RFC 9457 errors.** Every failure is `application/problem+json` with `type`,
  `title`, `status`, `detail`, `instance` and an optional `field`; the Svelte UI
  highlights the matching form input.
- **Exact money, no floats.** Every amount is a `BIGINT` count of **minor units**
  (kuruş) plus a `currency_code` foreign key; a `currencies` table stores the ISO
  code, symbol and `minor_unit` (how many decimals the cent has, 2 for TRY). The
  API returns `*_minor` integers with the matching `currency` + `minor_unit`, so
  the browser divides by `10 ** minor_unit` only for display — arithmetic and
  storage stay integral (order totals use checked integer math in one SQL
  transaction). A product can be priced in any listed currency; one order is
  always single-currency, and the dashboard, report and customer totals are
  base-currency only so they can share one scale. Adding a currency is a new
  row, not a code change.
- **Type safety.** The API client mirrors the Rust DTOs, order status is a closed
  union, `i18n.t()` rejects a missing or extra `{placeholder}`, and
  `svelte-check` reports zero errors.
- **Generated API client, generated once.** `deno task api:generate` boots the
  server binary with `--openapi`, writes `openapi.json` and regenerates
  `src/lib/api-schema.d.ts` with `openapi-typescript` (22 paths / 36 operations, 35 schemas). At
  runtime the document is built exactly once and shared, and a Rust test
  (`openapi_snapshot_is_up_to_date`) fails when the committed `openapi.json` goes
  stale. The client is `openapi-fetch`, so every path, query parameter and
  response body is checked against the Rust handlers — renaming a DTO breaks
  `deno task check` instead of the UI at runtime. `status` filters and the
  status-change body are generated as the `OrderStatus` enum, so Swagger shows
  the five valid values and the client cannot send a typo.
- **Zod on the client.** Forms parse through Zod schemas that mirror the server
  rules, so a resolved form value is a typed, validated object instead of a bag
  of strings, and errors arrive keyed by field.
- **Hardened server.** CORS allow-list from `CORS_ORIGINS`, a 10 s request
  timeout, a 256 KiB body limit, graceful shutdown, `/api/ready` (database ping)
  next to `/api/health`, and parallel dashboard queries.
- **Load test.** `deno task load` reports throughput, error rate, status codes
  and p50/p75/p90/p95/p99 latency against a running API (see
  [Benchmarking](#benchmarking)).
- **Bilingual UI.** English and Turkish dictionaries with a locale-aware money,
  number and date formatter. The choice is stored in `localStorage` only after
  the visitor allows the functional cookie.
- **Cookie consent.** A first-visit banner with “Accept all”, “Only necessary”
  and a category panel; necessary storage is locked on, the language preference
  is opt-in, and withdrawing consent deletes the stored language. The footer
  link re-opens the panel at any time.
- **OpenAPI 3.1.** Generated from the Axum handlers with `utoipa`; three
  interactive viewers — Swagger UI (`/docs`), ReDoc (`/redoc`) and Scalar
  (`/scalar`) — all served offline from committed, version-pinned bundles.
- **Containers.** Multi-stage Rust API image, SvelteKit frontend built and
  served by Deno 2 (adapter-node output on Deno's Node-compatibility layer),
  nginx gateway, PostgreSQL 16 health checks; Compose is supported by Docker
  Compose and Podman Compose.
- **Measured hotspots.** Criterion benchmarks cover the validation helpers and
  the `LIKE` pattern builder; the latter was rewritten to a single pre-sized
  pass with an ASCII fast path (296 ns → 78 ns, ~74% faster).

## Accessibility

The UI targets WCAG 2.2 AA for the parts a keyboard or screen-reader user
touches every day:

- a **skip link** to `#main`, a single `<main>` landmark, and `aria-current` on
  the active navigation item;
- **modals and the mobile drawer** share one focus trap, move focus inside on
  open, return it to the trigger on close, close on `Escape` and lock page
  scroll with a reference count (`src/lib/focus.ts`, `src/lib/scroll-lock.ts`);
- **tables** keep header semantics, sit in labelled `region`s and expose
  `aria-busy` while a request is in flight;
- **forms** label every field, set `aria-invalid` plus `aria-describedby` on
  errors and announce them with `role="alert"`;
- **status is never colour-only**: the API pill and order badges pair the dot
  with text, and decorative dots are `aria-hidden`;
- small text uses slate-500 or darker (slate-400 was ~2.8:1 on white), and
  `prefers-reduced-motion` turns off transitions and animations.

The Playwright suite asserts the 390 px layout does not overflow and that the
drawer closes with `Escape` while returning focus to the menu button.

## Project layout

```
backend/
  crates/entity/      SeaORM entities (one file per table)
  crates/migration/   CREATE TABLE + constraints + seed data
  crates/server/      Axum REST API, validation, RFC 9457 errors, OpenAPI
  crates/server/assets/web/  frontend build staged into the release binary
  crates/server/benches/  Criterion micro-benchmarks
  Dockerfile
frontend/
  src/lib/            typed API client, Zod validation, i18n, money formatters, components
  src/routes/         dashboard, products, customers, orders, reports, catalog
  scripts/load-test.ts  throughput / error-rate / latency harness
  e2e/                Playwright tests against the production build
  Dockerfile
deploy/nginx.conf     gateway: / → front-end; /api, /docs, /redoc, /scalar → API
docker-compose.yml    db + backend + frontend + gateway
docs/REPORT.md        report source (requirement map, EER, screenshots)
docs/diagrams/        Graphviz .dot sources and committed SVG diagrams
docs/report/          Markdown → HTML → Chromium PDF build (Deno + Playwright)
scripts/              standalone build, release packaging, coverage and mutation-test runners
start.sh / start.ps1  one-command launchers (Docker or Podman, .env bootstrap)
.github/workflows/    CI (fmt, clippy, tests, E2E, Compose, standalone) and tag releases
```

## Tests and checks

```bash
# Backend — validation, RFC 9457, money schema, OpenAPI snapshot and the
# SQLite end-to-end API suite (the integration test uses in-memory SQLite by
# default; set TEST_DATABASE_URL=postgres://... to run it against PostgreSQL).
cd backend && cargo test --workspace

# Frontend — all Deno tasks
cd frontend && deno task test:unit    # unit tests: formatting, money, validation, i18n, consent, errors, API client (188)
cd frontend && deno task check        # svelte-check: 0 errors, 0 warnings
cd frontend && deno task lint         # prettier --check + eslint: clean
cd frontend && deno task build        # production build

# End-to-end — production build + mocked API (15 tests, incl. a 390 px mobile layout)
cd frontend && deno task test:e2e:install   # once: downloads Chromium
cd frontend && deno task test:e2e

# Full-stack — real gateway/standalone binary, API and database (4 tests, needs a running stack)
cd frontend && FULL_STACK_BASE_URL=http://localhost:8080 deno task test:e2e:full

# Micro-benchmarks — validation helpers and LIKE escaping
cd backend && cargo bench -p server --bench validation -- --quick

# API contract — regenerate the typed client after changing a DTO
cd frontend && deno task api:generate   # writes openapi.json + api-schema.d.ts
cd frontend && deno task api:check      # fails if the committed snapshot is stale

# Coverage — 90 % gates, lcov output and optional HTML
cd frontend && deno task test:coverage  # v8 coverage for src/lib, 90 % in vite.config.ts
scripts/coverage.sh                     # Rust workspace: 90 % lines/functions/regions
scripts/coverage.sh --html              # also writes coverage/html

# Mutation testing — fails when the score drops below the gate
scripts/mutation-test.sh                # server code, 80 % gate (bootstrap/migrations excluded)
scripts/mutation-test.sh -F 'validate'  # only mutants matching a regex
```

The current verified local gates are 106 Rust tests — 92 unit tests in the
server crate (the offline OpenAPI snapshot, SQLite bootstrap/migration tests,
the embedded-UI routing tests, exact sort-column/direction checks, the
SQL-shape tests that require a primary-key tie-breaker on every list sort, and
the rest of the module suites) plus 1 entity test for the order-status wire
names, 3 API end-to-end tests that drive the real
router against in-memory SQLite by default (the order/money transaction path;
CRUD, reports, CSV and bulk operations; and the 404/409/422, stock-ledger,
exact-stock reopen, line-cap and partial-bulk failure paths), 3 test-factory
checks, 7 property-based invariants (LIKE escaping, pagination clamping
including `i64` extremes, price/stock/quantity ranges) —
plus 188 frontend unit tests, 17 mocked-API Playwright tests
(dashboard, language switch, consent, search, report date filters, validation,
product/category/supplier/customer edit detail refreshes, mobile drawer, skip
link, delete dialog, order detail and the three-step order wizard), 4 full-stack
Playwright tests against the Compose stack and the standalone SQLite binary
(dashboard, live search, the three documentation viewers, product
create/read/delete) and `svelte-check` (0
errors/warnings). The API end-to-end test now runs by default on SQLite; set
`TEST_DATABASE_URL=postgres://...` to point it at PostgreSQL instead. Criterion results are listed only when run against the current
checkout and are not part of those counts.

Measured coverage on this checkout: **93.81 % lines / 92.52 % regions /
91.19 % functions** for the Rust workspace (`cargo-llvm-cov`, with tests,
benches, migrations and the `main.rs` process bootstrap excluded) and **99.67 %
statements / 98.04 % branches / 100 % functions / 100 % lines** for the
frontend logic layer (`@vitest/coverage-v8`). The Svelte components and route
pages are exercised by Playwright rather than unit tests, so they are not part
of the unit-coverage denominator. The unit suite has three Vitest projects:
Node for pure logic, `happy-dom` for focus/scroll-lock/theme/media-query code,
and browser mode only for Svelte components that need a real browser. DOM tests
use a private in-memory storage instead of Deno's process-wide `localStorage`,
which keeps consent, language, theme and table-preference files isolated.

Mutation testing uses `cargo-mutants` with the configuration in
`backend/.cargo/mutants.toml`. The run mutates the entity and server crates;
migrations and the `main.rs` process bootstrap are excluded for the same reason
they are outside the coverage denominator. The script scores only caught, missed
and timed-out mutants (unviable mutants are reported separately) and exits
non-zero below the gate. A full run is intentionally a local, on-demand job
because it rebuilds and re-tests every mutant. On the current checkout the
initial full run caught 207 of 244 viable mutants (84.8 %); targeted reruns
after closing the test gaps caught 243 of 244 (99.6 %). The only survivor is
the `!exists` guard around PostgreSQL's `CREATE DATABASE`, which needs a live
server and is covered by the Compose smoke path rather than the offline suite.

A PostgreSQL-backed release API benchmark was previously measured on this
machine at 50 concurrent clients: 7,314.65 requests/s, 0 errors, p99 18.1 ms.
At 200 clients it measured 7,327.88 requests/s, 0 errors, p99 67.95 ms. These
are machine/database-specific reference measurements, not performance
promises.

## Continuous integration

`.github/workflows/ci.yml` runs on every push to `main`, every pull request and
on demand:

| Job | What it proves |
| --- | --- |
| Backend | `cargo fmt --check`, Clippy with `-D warnings`, workspace tests and the OpenAPI snapshot |
| Backend API | the same contract suite against a real `postgres:16` service (`TEST_DATABASE_URL`) |
| Frontend | `deno install --frozen`, Prettier + ESLint, `svelte-check`, generated-client diff, unit tests and the production build |
| End-to-end | Chromium installed with system libraries, then the Playwright suite |
| Standalone | builds the SQLite + embedded-UI binary, smoke-tests `/`, a client-side route, the seeded API and the database file, then packages the archive and verifies its SHA-256 checksum |
| Compose | `docker compose up -d --build` on a clean checkout, gateway health, UI and OpenAPI served, a load-test smoke run, then the full-stack Playwright suite against the running stack |

`.github/workflows/release.yml` only runs for a `v*` tag. A `verify` job runs
the backend fmt/clippy/test gates and the frontend type-check/lint/unit gates
before any platform build starts. It then builds four self-contained archives
in parallel:

| Runner | Target | Archive |
| --- | --- | --- |
| `ubuntu-latest` | `x86_64-unknown-linux-musl` | static Linux `tar.gz` |
| `macos-15-intel` | `x86_64-apple-darwin` | Intel macOS `tar.gz` |
| `macos-15` | `aarch64-apple-darwin` | Apple-silicon macOS `tar.gz` |
| `windows-latest` | `x86_64-pc-windows-msvc` | Windows `zip` with static CRT |

Each archive contains the executable, `LICENSE` and `RUN.txt`, and is published
together with a separate `.sha256` checksum. The workflow creates the GitHub
Release only after all four builds succeed; it does not deploy anything to a
server.

> The workflow definitions were parsed as YAML and the same commands were
exercised locally (including the standalone archive and full-stack suite), but
> the GitHub-hosted matrix itself has not been run from this checkout yet.

## Troubleshooting

| Symptom | What to do |
| --- | --- |
| `port is already allocated` | Change `APP_PORT` / `POSTGRES_PORT` in `.env`, then run `./start.sh down` and `./start.sh` again. |
| The gateway answers 502 or 503 | Run `./start.sh logs backend`; the API waits for PostgreSQL and applies migrations on startup. |
| Migrations fail after an old checkout | Run `./start.sh reset` to recreate the database volume (this deletes local data). |
| `deno task test:e2e` cannot find Chromium | Run `deno task test:e2e:install` once, then retry. |
| `deno task api:check` reports a stale snapshot | Run `deno task api:generate` and commit `openapi.json` together with `api-schema.d.ts`. |
| psql cannot connect on 15432 | Check `POSTGRES_PORT` in `.env`; the Compose port mapping and `DATABASE_URL` must agree. |

## License

MIT — see [`LICENSE`](LICENSE).

## Benchmarking

`deno task load` is a dependency-free closed-loop load generator that reports
what the assignment asks for: requests per second, error rate, status-code
distribution and latency percentiles. Every response is verified (status, JSON
content type, parseable body), so an HTML error page cannot inflate the number,
and the process exits non-zero when anything failed.

```bash
cd frontend

# Smoke test
cargo run --bin dbm-server        # in another shell (SQLite default; PostgreSQL optional)
deno task load --target http://localhost:8080 --path /api/health

# Realistic mixed read load, 60 virtual users for 30 s
deno task load --target http://localhost:8080 --concurrency 60 --duration 30 \
  --path /api/health,/api/dashboard,/api/products?per_page=20,\
/api/orders?per_page=20,/api/reports/sales-by-category

# Machine-readable
deno task load --json --concurrency 32 --duration 15
```

Output looks like:

```
  requests     96,405
  throughput   32,135 req/s
  success      96,405 (100%)
  errors       0 (0%)
  latency ms   min 0.1 · mean 0.25 · p50 0.25 · p75 0.3
               p90 0.33 · p95 0.36 · p99 0.56 · max 17.23
  statuses     200: 96,405
```

The example above illustrates output format, not a benchmark result. A prior
real PostgreSQL run of the mixed read endpoints at 200 concurrency reported
7,327.88 requests/s, 0 errors and p99 67.95 ms; repeat on your own machine using
the commands above. Requests in this workload are read-only.

## Database overview

```
currencies 1 ──< product
     └────────< order
category 1 ──< product >── 1 supplier
                 │
                 │ 1
                 ▼
customer 1 ──< order 1 ──< order_item
```

- `product.barcode`, `customer.email`, and the name columns are UNIQUE.
- `currencies` (`code` PK, `name`, `symbol`, `minor_unit` 0–4, `is_base`) is the
  reference table extension: it holds TRY/USD/EUR out of the box and tells the
  client how many decimals an amount has.
- Money columns are `BIGINT` **minor units** (`price_minor`, `unit_price_minor`,
  `total_amount_minor`) with `CHECK (> 0 / >= 0)` and a `currency_code` foreign
  key, so 21.50 ₺ is stored as `2150` and never as a rounded float.
- Stock and quantity have `CHECK (>= 0 / > 0)`; order status is CHECKed against
  the five lifecycle values.
- Primary keys are `GENERATED BY DEFAULT AS IDENTITY` (auto-increment).

See [`docs/REPORT.md`](docs/REPORT.md) for the requirement-by-requirement mapping,
the EER diagram, and the report with captured screenshots. Run `deno task report`
to produce the PDF from that source.
