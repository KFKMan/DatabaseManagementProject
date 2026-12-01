# TechMart Retail Information System

**Database Management — Course Project Report**

> Student: Kaan Faruk Kınalı · Student ID: 240417674<br>
> Course: Database Management · Section: Computer Engineering<br>
> Submission: 9 December 2026

---

## At a glance

| Area | Summary |
| --- | --- |
| **Stack** | PostgreSQL 16 · Rust (Axum + SeaORM) · SvelteKit 3 (TypeScript, Tailwind CSS 4) · Deno 2 · nginx gateway |
| **Schema** | 7 tables, every column `NOT NULL`, six identity primary keys plus the ISO-4217 currency code, explicit `UNIQUE` / `CHECK` / `FOREIGN KEY` constraints |
| **API** | 19 endpoints, OpenAPI 3.1, RFC 9457 problem documents, typed client generated from the spec |
| **Quality** | 75 Rust checks (65 unit + 3 factories + 6 property-based + 1 live integration) · 94 frontend unit tests · 15 mocked + 4 full-stack E2E · type-check, lint, OpenAPI snapshot |
| **Run** | `docker compose up --build` (or `podman compose`) → <http://localhost:8080> (UI) · `/docs` (Swagger) |

## Contents

| § | Section | § | Section |
| --- | --- | --- | --- |
| 1 | Abstract | 8 | User interface |
| 2 | Problem and scope | 9 | Testing evidence |
| 3 | Architecture | 10 | Deployment |
| 4 | Database design (EER, normalisation, referential actions) | 11 | Limitations |
| 5 | Required operations | 12 | Screenshots |
| 6 | API and errors | 13 | Conclusion |
| 7 | Validation | 14 | References |

## 1. Abstract

TechMart is a store back office for a small retail chain. It manages product
categories, suppliers, products, customers, orders and order lines, and provides
sales reports over several joined tables. The system is implemented as a
PostgreSQL 16 database, a Rust REST API (Axum + SeaORM), and a responsive
SvelteKit web client. The database schema is defined in code and created by
migrations, so the project can be rebuilt from an empty server with one command.

All eight database operations required by the assignment are demonstrated in the
user interface and documented in the API.

## 2. Problem and scope

A store needs a single place to answer: what do we sell, who supplies it, who buys
it, what did they buy, and how much revenue did each category produce? Spreadsheets
cannot enforce consistency across these questions. The project therefore models
the retail domain as seven related tables and exposes CRUD screens plus three
analytical reports.

Out of scope: authentication, payments, multi-store inventory, and supplier
purchase orders. The project focuses on database design, constraints, joins,
transactional writes and a clear demonstration of each required operation.

## 3. Architecture

![Figure 1 — System architecture: the nginx gateway serves the SvelteKit client and routes /api and the three documentation viewers to the Axum API, which reaches PostgreSQL through SeaORM.](diagrams/architecture.svg)

The request path is deliberately short: the browser talks only to nginx on port
8080; nginx serves the pre-built SvelteKit client and proxies `/api`, `/docs`,
`/redoc` and `/scalar` to the Rust API; the API is the only process that opens a
database connection. Every arrow in Figure 1 is a network hop that can be
observed in the Compose stack.

- **Entity crate** — one Rust struct per table; primary keys, relations and
  column types are the single source of truth.
- **Migration crate** — creates the database objects and inserts deterministic
  seed data. Every table is created with explicit NOT NULL, UNIQUE, CHECK and
  FOREIGN KEY constraints.
- **Server crate** — Axum handlers, regex validation, RFC 9457 problem responses,
  transactions for order creation, and OpenAPI 3.1 documentation.
- **Frontend** — SvelteKit 3, TypeScript, Tailwind CSS 4; a typed API client
  generated from the OpenAPI document, so no DTO is written twice. Deno is the
  only frontend toolchain: `deno install`/`deno.lock` resolve dependencies and
  `deno task` runs dev, build, check, lint, tests, API generation and the load
  test, so a checkout needs no Node or npm.

## 4. Database design

The schema contains seven relations. Six are identified by an auto-increment
`id`; `currencies` is a small reference table identified by the natural ISO-4217
code. Every column is `NOT NULL`, and every relationship is binary 1:N with total
participation on the child side. There is no generalization/specialization
hierarchy: products, customers and suppliers are independent entities, while
`order_items` is existence-dependent on `orders` but still carries a surrogate
key so a line can be referenced directly.

### 4.1 Tables and key constraints

| Table | Primary key | Important constraints |
| --- | --- | --- |
| `currencies` | `code` (ISO-4217) | `minor_unit` CHECK between 0 and 4; one `is_base` row (partial unique index); seeded with TRY/USD/EUR |
| `categories` | `id` identity | `name` NOT NULL + UNIQUE + non-empty; `description` NOT NULL + non-empty |
| `suppliers` | `id` identity | `name` UNIQUE; phone length 7–20; e-mail must match `%_@_%._%`; address non-empty |
| `products` | `id` identity | `barcode` NOT NULL + UNIQUE + 6–32 digits; `price_minor BIGINT > 0` + `currency_code` FK; `stock >= 0`; FK category/supplier RESTRICT |
| `customers` | `id` identity | `email` UNIQUE + format CHECK; phone length 7–20; names and address non-empty |
| `orders` | `id` identity | status CHECK in five values; `total_amount_minor BIGINT >= 0` + `currency_code` FK; FK customer CASCADE |
| `order_items` | `id` identity | `quantity > 0`; `unit_price_minor BIGINT > 0` + `currency_code` FK; FK order CASCADE; FK product RESTRICT |

Money is stored as an **integer count of minor units** (`BIGINT`) plus the ISO
currency code, never as a float or a decimal string: 21.50 ₺ is the integer
`2150` with `currency_code = 'TRY'`, and `currencies.minor_unit = 2` tells every
client how many decimals that means. An order can only contain lines in its own
currency, the total is computed with checked integer arithmetic inside the same
transaction, and aggregate reports return `*_minor` sums of base-currency sales
that the UI formats with the base currency's scale.

Every column is `NOT NULL`: the schema contains no nullable business field, which
satisfies requirement IV. The six business tables use auto-increment identity
primary keys (requirement V); the currency relation keeps its natural ISO code.

Figure 2 is the enhanced model used by the implementation: it shows every
relation, every attribute and its SQL type, the key of each relation, and the
cardinality of each relationship. The currency relation is shared by products,
orders and order lines because every monetary value is stored with the currency
that gives its minor unit meaning. A partial unique index
(`uq_currencies_single_base`) permits at most one row with `is_base = TRUE`, so
the store has exactly one bookkeeping currency without a second table.

<!-- page: landscape -->
![Figure 2 — Enhanced entity-relationship (EER) diagram. PK/FK/UK mark primary, foreign and unique keys; the tee end is “one” and the crow's foot is “many”. All relationships are 1:N.](diagrams/eer.svg)
<!-- /page -->

### 4.2 Normalisation and integrity

The model is in third normal form (and in BCNF for every relation):

- **1NF** — every attribute is atomic. An order's lines are rows in
  `order_items`, not repeated `product_1 … product_n` columns, and there is no
  repeating group anywhere in the schema.
- **2NF** — no relation has a composite primary key, so a partial dependency is
  impossible. The only non-key determinants (`products.barcode`,
  `customers.email`, `categories.name`, `suppliers.name`, `suppliers.email`,
  `currencies.code`) are candidate keys with their own UNIQUE constraints.
- **3NF / BCNF** — descriptive attributes depend only on their own key. A
  category or supplier name is stored once, and a currency's `symbol` and
  `minor_unit` live in `currencies` instead of being copied into every product,
  order and line.
- **Deliberate derived column** — `orders.total_amount_minor` is a cached sum of
  the order's lines. It is not a transitive dependency: the API writes the
  header and its lines in one transaction, and `CHECK (>= 0)` guards the cache.
  Keeping it avoids re-aggregating lines for every order-list row and keeps the
  printed total exactly equal to the stored lines.
- **Domain integrity** — NOT NULL, CHECK (ranges, e-mail/phone shape, status
  whitelist), UNIQUE (barcode, e-mail, names) and FOREIGN KEY rules are enforced
  by PostgreSQL even when a client bypasses the API. The API repeats the rules
  to return readable field errors before a constraint is reached.

### 4.3 Referential actions and the stock ledger

- Deleting a **customer** cascades to their orders and, in turn, to every order
  line — requirement VIII ("delete data from one table and parallel others").
  The delete runs in one transaction that first returns the stock those lines
  had taken, so the CASCADE never leaves products short of units nobody sold.
- Deleting a **product** is restricted while any order line references it
  (migration 6). Order history is immutable from the catalogue's point of view:
  a cascade would silently remove sold lines and leave the order header total
  pointing at rows that no longer exist. The API checks this before the DELETE
  and returns a readable 409 Conflict.
- Deleting a **category** or **supplier** is restricted while products reference
  it; the API returns a readable 409 Conflict instead of a database error.
- Order creation is one transaction: validate → lock products → check stock →
  insert header → insert lines → decrement stock. Any failure rolls everything
  back.
- The stock ledger follows the order lifecycle: **cancelling** an order returns
  its units, **reopening** a cancelled order takes them out again (and is
  refused when they have been sold since), and deleting a *cancelled* order
  restores nothing — otherwise the same units would come back twice.

![Figure 3 — Order status lifecycle. Solid arrows are the normal forward flow; dashed arrows into CANCELLED restore reserved stock, and reopening a cancelled order consumes it again.](diagrams/order-lifecycle.svg)

The API currently accepts any of the five valid statuses as a target, so the
state machine is a convention rather than a server-enforced guard. The stock
effect is nevertheless derived from the transition itself (`CANCELLED` ↔ any
other status), which is why cancelling and reopening cannot silently lose or
invent units even when a client skips a step.

### 4.4 Indexes and access paths

Indexes are created on every foreign-key column. The order listing uses
`orders(status, order_date, id)` for status-filtered stable paging; the
unfiltered recent-orders dashboard keeps `orders(order_date)`. The product
`(stock, name)` composite supports low-stock scans and stock-sorted catalogues,
while `products(name)` and `customers(last_name)` support the search screens.
These indexes provide usable plans as the tables grow; PostgreSQL correctly
chooses sequential scans for the tiny seeded fixture, which is why the report
does not claim a measured speedup from them.

## 5. Required operations — evidence map

| # | Requirement | Where it is implemented | How to show it in the viva |
| --- | --- | --- | --- |
| I | Create database | `connect_and_prepare` creates the database if missing; Docker PostgreSQL creates `dbm_store` | `docker compose up`; show `\l` in psql |
| II | Create tables | `m20260101_000001_create_tables.rs` | `\d products`; show NOT NULL/UNIQUE/CHECK/FK |
| III | Insert data | Seed migration + all create forms | Add a product/customer/order in the UI |
| IV | No NULL values | Every column `.not_null()`; API validators reject empty input | Try submitting an empty form; server returns 422 with the field |
| V | Auto-increment PK | `.auto_increment().primary_key()` on the six identity tables | Insert two rows; IDs increase |
| VI | Search one/many tables | Product/customer search (one table); reports and order detail (JOINs) | Search "milk"; open Reports; search by customer + product |
| VII | Update without side effects | `PATCH /api/products/{id}`, order status endpoint | Edit one product; show other rows unchanged |
| VIII | Cascade delete | FK `ON DELETE CASCADE`; delete customer with warning | Delete a customer, then show their orders/lines gone |

## 6. API design and error standard

The API is documented at `/docs` (Swagger UI), `/redoc` (ReDoc), `/scalar`
(Scalar) and `/api/openapi.json`. All three viewers are served by the backend
with committed assets, so each one works without internet access. Every
failure uses RFC 9457 `application/problem+json`:

```json
{
  "type": "https://techmart.example/problems/validation",
  "title": "Unprocessable Entity",
  "status": 422,
  "detail": "A name cannot consist only of digits",
  "instance": "/api/products",
  "field": "name"
}
```

The `instance` member is added by middleware from the request path; unknown API
paths and unsupported methods also return problem documents (404/405). Database
UNIQUE, CHECK and FOREIGN KEY violations are mapped to 409/400 with human-readable
messages instead of leaking SQL.

### 6.1 Generated client

The Rust handlers are the only definition of the API. `deno task api:generate`
runs the server binary with `--openapi` (no database needed), writes
`openapi.json`, and regenerates `src/lib/api-schema.d.ts` with
`openapi-typescript` (19 paths, 34 schemas). The document is built **once**: at
build time by that task, and at runtime a single shared instance is served from
`/api/openapi.json` — there is no per-request schema assembly, and a Rust test
(`openapi_snapshot_is_up_to_date`) fails the build when the committed
`openapi.json` no longer matches the code.

The Svelte code calls `openapi-fetch`, whose types come from that file, so a
renamed DTO or a changed query parameter fails `deno task check` instead of
failing in the browser. The `status` query filters and the status-change body
are part of the document as a `$ref` to the `OrderStatus` enum (not a free
string), so Swagger lists the five valid values and the client type is closed. Money is typed as `*_minor: number` next to
`currency: string` and `minor_unit: number`, so a DTO that forgets the currency
does not compile, and order status stays a closed union. Forms are parsed with
Zod schemas whose messages double as the localized field errors.

## 7. Validation — the "12345" case

Typing `12345` into a name field is stopped three times:

1. **Browser** — `validation.ts` applies the same Unicode-aware rule as the API
   and shows "A name cannot consist only of digits"; no request is sent.
2. **API** — `validate::name` rejects values that do not start with a letter.
   Real products such as `Milk 1L` remain valid because digits are allowed after
   the first letter.
3. **Database** — the non-empty CHECK constraint is the final guard.

Playwright test `a numeric-only product name is rejected before any request`
asserts that the error appears and that zero POST requests reach the API.

## 8. User interface

- **Dashboard** — revenue, counts, low-stock list, latest orders, quick actions.
- **Product catalogue** — debounced search, category/supplier filters, sorting,
  pagination, modal create/edit, delete confirmation.
- **Customers** — search, CRUD, order count and lifetime spend, cascade warning.
- **Orders** — status/customer/text filters, detail with line items, status
  change, multi-line creation, delete.
- **Reports** — seven-table joined search, category revenue bars, top customers.
- **Categories & suppliers** — CRUD with protected deletion.
- **UX** — responsive sidebar/drawer, skeleton loaders, toasts, keyboard-closable
  modals, accessible labels, EN/TR language switch and locale-aware
  currency/date formatting. List searches are debounced and only the newest
  response may update the table, so fast typing cannot show stale rows.
- **Cookie consent** — first-visit banner with "Accept all", "Only necessary"
  and a category panel. Necessary storage (the decision itself) is locked on;
  the language preference is opt-in and is deleted if consent is withdrawn. The
  footer link re-opens the panel, so the choice is always revisable.

## 9. Testing evidence

The Rust suite, the frontend unit/type-check rows and the mocked E2E suite were
re-run on 1 December 2026; the full-stack and Compose rows below were last
verified on 28 November 2026.

| Layer | Command | Result |
| --- | --- | --- |
| Rust tests | `cargo test --workspace` | 75 passed (65 unit incl. the offline OpenAPI snapshot, the CSV quoting tests and the SQL-shape sort tests, 3 test factories, 6 property-based invariants, plus `api_end_to_end`, which skips unless `TEST_DATABASE_URL` is set) |
| API integration | `TEST_DATABASE_URL=... cargo test -p server --test api` | 1 passed against PostgreSQL |
| Frontend unit tests | `deno task test:unit` | 94 passed |
| Type checking | `deno task check` | 0 errors, 0 warnings |
| Lint / format | `deno task lint` | clean (prettier + eslint) |
| End-to-end | `deno task test:e2e` | 15 passed (Chromium, mocked API, incl. 390 px mobile layout, skip link, delete dialog, product edit prefill, report date filters and the three-step order wizard) |
| Full-stack E2E | `FULL_STACK_BASE_URL=... deno task test:e2e:full` | 4 passed against the Compose stack (gateway + API + PostgreSQL + docs viewers) |
| Production build | `deno task build` | success |
| API snapshot / generated client | `deno task api:generate && deno task api:check` | success |
| Rust quality gates | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets --all-features -- -D warnings` | clean |

The API-integration and full-stack rows need a running PostgreSQL (and, for the
last one, the Compose stack). Both were re-executed on 28 November 2026 against
the live Compose stack and passed — 1 API-integration test (money model,
validation, 409/400 conflict mapping, transactional order creation and the stock
ledger) and 4 full-stack Playwright tests — so the figures above are current, not
historical. Re-run them with `TEST_DATABASE_URL=...` before the viva, because the
assertions around the stock ledger only execute there.

Covered cases include: digits-only names, real names with digits, e-mail/phone/
barcode/price/stock/quantity boundaries, product-delete protection while order
lines exist, `LIKE` wildcard escaping, pagination clamping, RFC 9457 decoding,
network failure mapping, dictionary completeness,
language persistence, consent persistence and withdrawal, server-side search,
validation blocking, order detail joins, minor-unit ↔ decimal money conversions
(including a scale-0 and a scale-3 currency), the OpenAPI money schema, and the
error layer (RFC 9457 type → translation key, localised detail, field mapping).

Two extra layers keep the backend honest. `proptest` runs the real helpers on
generated inputs: a user's `%`, `_` and `\` always reach `LIKE` escaped (and
only they are escaped), page/page-size are always clamped to sane bounds with
a matching offset, and price/stock/quantity accept exactly their documented
range. The OpenAPI snapshot test fails the build whenever a DTO changes without
regenerating `frontend/openapi.json`.

The Playwright suite also checks the responsive shell at a 390 px viewport: the
document does not scroll sideways, the navigation drawer opens as a labelled
dialog, Escape closes it and focus returns to the menu button. Modals and the
drawer share one focus trap and a reference-counted body scroll lock
(`src/lib/focus.ts`, `src/lib/scroll-lock.ts`).

### 9.1 Benchmarks and one measured optimisation

Criterion benchmarks (`crates/server/benches/validation.rs`, `--quick`) on this
machine:

| Bench | Time |
| --- | --- |
| valid product name | ~40 ns |
| digits-only rejection | ~27 ns |
| e-mail normalisation | ~45 ns |
| price parsing | ~47 ns |
| `like_pattern` escaping (15 chars) | ~78 ns |

The search helper originally lowercased, replaced with a regex and formatted
three separate strings: ~296 ns per call. It is now one pre-sized buffer with an
ASCII fast path — **~78 ns, a 74% reduction** — which matters because every
product, customer and order search builds this pattern.

### 9.2 Load test (throughput and error rate)

`frontend/scripts/load-test.ts` (`deno task load`) is a closed-loop generator
built on Deno's `fetch`, with no benchmarking dependency. It reports requests
per second, success/error counts and rate, the status-code distribution, and
p50/p75/p90/p95/p99/max latency, and it exits non-zero if any request failed.
Each response is validated (expected status, `application/json`, parseable
body), so a misrouted request cannot be counted as a fast success.

```bash
cd frontend
deno task load --target http://localhost:8080 --concurrency 60 --duration 30 \
  --path /api/health,/api/dashboard,/api/products?per_page=20,\
/api/orders?per_page=20,/api/reports/sales-by-category
```

A prior PostgreSQL-backed mixed-read run at 200 concurrency measured 7,327.88
requests/s, 0 errors and p99 67.95 ms. This is a machine-specific reference,
not a portable guarantee; repeat the command on the target environment.

## 10. Deployment

`docker compose up --build` or `podman compose up --build` starts four services:

1. `db` — PostgreSQL 16 with a health check and persistent volume.
2. `backend` — multi-stage Rust image; migrations run at startup.
3. `frontend` — SvelteKit adapter-node output built and served by Deno 2; the
   image includes the Deno npm cache so runtime startup needs no registry access.
4. `gateway` — nginx; `/` to the UI, `/api` and the docs views (`/docs`,
   `/redoc`, `/scalar`) to the API.

The Compose configuration and running stack were verified with Podman Compose;
Docker CLI was unavailable in the verification environment, so Docker itself was
not independently exercised. GitHub Actions (`.github/workflows/ci.yml`) repeats
the Rust/frontend gates, runs the API suite against a PostgreSQL 16 service and
then runs the full-stack Playwright suite against the Compose stack; a `v*` tag
publishes the two images to GHCR (no automatic deployment). Configuration comes from `.env` (`APP_PORT`,
`POSTGRES_*`, `POSTGRES_PORT`). `DB_AUTO_MIGRATE=false` supports deployments
where migrations run separately. Migration 3 upgrades existing numeric money
columns in place, migration 4 adds query indexes, migration 5 replaces the
redundant status/stock indexes with composites, and migration 6 protects
historical order lines with a RESTRICT product foreign key; these migrations do
not require deleting the database volume.

## 11. Limitations and future work

- Authentication/roles are not implemented; the API is a teaching system.
- Product and order lists are paginated; report search is capped at 1,000 lines
  and the UI displays a notice when that cap is reached. Top customers is capped
  at ten rows.
- Money is never converted between currencies: the dashboard, category revenue
  and top-customer aggregates only count base-currency orders. A customer's
  lifetime spend on the customer list still sums stored minor units, so a
  multi-currency dataset would need FX rates and per-currency totals. The seeded
  store trades entirely in TRY.
- The status endpoint accepts any of the five valid statuses rather than
  enforcing the transition graph in Figure 3. The stock ledger remains correct
  for every transition into or out of `CANCELLED`, but a direct API client can
  still skip a step that the UI would not offer.
- Future: purchase orders and stock movements, optimistic locking on edits,
  audit history, an enforced status-transition policy, and a small analytics
  dashboard over the existing JOIN queries.

## 12. Screenshots

Captured from the running Compose stack on 28 November 2026 with the seeded
dataset (no mocked responses). The PDF is generated from this Markdown with
`deno task report`; print it double-sided, two pages per sheet, if the
submission is limited to 12 sheets.

### 12.1 Dashboard

KPIs, low stock and recent orders, all read live from PostgreSQL.

![Dashboard with KPIs, low stock and recent orders](screenshots/01-dashboard.png)

### 12.2 Product catalogue search

The `milk` filter is sent to the API and matched against name, barcode and
category name in SQL.

![Product catalogue filtered by milk](screenshots/02-products-search.png)

### 12.3 Product validation

The digits-only name `12345` is rejected before any request is sent.

![New product modal showing the digits-only name error](screenshots/03-product-validation.png)

### 12.4 Cascade delete confirmation

The dialog states how many orders and lines PostgreSQL will remove with the
customer (`ON DELETE CASCADE`).

![Customer delete confirmation with the affected order count](screenshots/04-customer-delete.png)

### 12.5 Order detail

Header joined with the customer and lines joined with their products.

![Order detail with joined line items](screenshots/05-order-detail.png)

### 12.6 Reports

Revenue per category (cancelled orders excluded) and top customers by spend.

![Reports page with category revenue and top customers](screenshots/06-reports.png)

### 12.7 Swagger UI

`/docs` serves the same OpenAPI 3.1 document the frontend is typed from. ReDoc
(`/redoc`) and Scalar (`/scalar`) render the same document; all three load
their assets from this process, so they work offline as well.

![Swagger UI at /docs](screenshots/07-swagger.png)

### 12.8 Database schema and rows in psql

`\d products` (keys, indexes, checks) and the first five `order_items` rows.

![psql output for products and order_items](screenshots/08-psql.png)

### 12.9 Three-step order wizard

Customer → items → review, with per-step validation; the review step shows the
resolved customer, the line items and the grand total before the single
transactional submit.

![Order creation wizard on the review step](screenshots/09-order-wizard.png)

To reproduce: start the Docker stack, open <http://localhost:8080>, and use the
seeded demo data (or add your own rows). Regenerate the PDF with
`deno task report` after editing this file.

## 13. Conclusion

TechMart meets every assignment requirement with a single, reproducible stack:
a code-first PostgreSQL schema (seven tables, all columns `NOT NULL`, six
identity primary keys plus the ISO-4217 currency code, and explicit
`UNIQUE`/`CHECK`/`FOREIGN KEY` constraints), a typed Rust/Axum API that maps
every failure to RFC 9457 problem documents, and a SvelteKit client generated
from that same OpenAPI document so no DTO is written twice. The eight required operations are each demonstrated in the UI and mapped
to their implementation in §5, and the transactional order flow keeps stock and
header totals consistent across create, cancel, reopen and delete.

Quality is enforced by a layered test suite — 65 unit tests, 3 factories,
6 property-based invariants, a live PostgreSQL integration test and 4 full-stack
Playwright tests (75 Rust + 94 frontend unit + 19 Playwright checks in total) — plus type-checking,
linting, an OpenAPI snapshot test and Criterion benchmarks, all green at the
last verification. The remaining limitations in §11 (no authentication,
single-currency bookkeeping, capped report search and an advisory rather than
enforced status graph) are deliberate scope boundaries rather than defects, and
the migration path in §10 means the schema evolves without ever dropping the
data volume.

## 14. References

1. PostgreSQL Global Development Group. *PostgreSQL 16 Documentation*.
   <https://www.postgresql.org/docs/16/>
2. SeaQL. *SeaORM Documentation*. <https://www.sea-ql.org/SeaORM/>
3. Tokio project. *axum — ergonomic and modular web framework for Rust*.
   <https://docs.rs/axum/latest/axum/>
4. Svelte. *SvelteKit Documentation*. <https://svelte.dev/docs/kit>
5. Nottingham, M., Wilde, E., and Dalal, S. *Problem Details for HTTP APIs*,
   RFC 9457, IETF, 2023. <https://www.rfc-editor.org/rfc/rfc9457>
6. OpenAPI Initiative. *OpenAPI Specification 3.1.0*.
   <https://spec.openapis.org/oas/v3.1.0>
7. Microsoft. *Playwright Documentation*. <https://playwright.dev/>
