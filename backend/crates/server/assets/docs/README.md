# Vendored documentation UI bundles

The API serves three viewers for the same OpenAPI document:

| Path      | Viewer     | Bundle                                | Version |
| --------- | ---------- | ------------------------------------- | ------- |
| `/docs`   | Swagger UI | embedded by `utoipa-swagger-ui`        | 10.0.2  |
| `/redoc`  | ReDoc      | `redoc.standalone.js`                 | 2.5.0   |
| `/scalar` | Scalar     | `scalar.standalone.js`                | 1.78.1  |

ReDoc and Scalar are committed instead of loaded from a CDN so the demo works
on a machine without internet access (the same reason the Deno and Cargo
dependencies are locked). They are served by the backend at `/api/docs/*-<version>.js`
with a one-year immutable cache header and gzip compression.

## Refreshing a bundle

```bash
cd backend/crates/server/assets/docs

# ReDoc — MIT, https://github.com/Redocly/redoc
curl -fsSL https://cdn.redoc.ly/redoc/v2.5.0/bundles/redoc.standalone.js \
  -o redoc.standalone.js

# Scalar — MIT, https://github.com/scalar/scalar
curl -fsSL https://cdn.jsdelivr.net/npm/@scalar/api-reference@1.78.1/dist/browser/standalone.js \
  -o scalar.standalone.js
```

When either bundle changes, update the version in this table, the asset filename constants and routes in `crates/server/src/docs.rs`, and the corresponding script URL in `redoc.html` or `scalar.html`.
