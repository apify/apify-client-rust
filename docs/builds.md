# Actor builds

Obtained via `client.builds()` (collection) and `client.build(id)` (single). Nested build
collections are available via `actor.builds()`.

## `BuildCollectionClient`

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `list(options)` | `ListOptions` | `PaginationList<Build>` | Lists builds. |
| `iterate(options)` | `ListOptions` | `ListIterator<Build>` | Lazily iterates all builds across pages (auto-pagination). |

## `BuildClient`

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `get()` | — | `Option<Build>` | Fetches the build. |
| `abort()` | — | `Build` | Aborts the build. |
| `delete()` | — | `()` | Deletes the build. |
| `wait_for_finish(wait_secs)` | `Option<i64>` | `Build` | Polls until the build is terminal. `None` waits indefinitely, without a client-side timeout on the polls; `Some(n)` bounds the wait and gives each poll the `Medium` tier plus the hold it asks the API for. A timeout set with `with_timeout` replaces both. A build ID that keeps 404ing past a 3-second grace period (reset by any successful fetch) returns the `404` as an error instead of polling forever. |
| `get_openapi_definition()` | — | `serde_json::Value` | Fetches the OpenAPI definition generated for the build (raw JSON, endpoint `.../openapi.json`). A `404` is an error. No token is needed for a build of a public Actor, or one whose owner set the general resource access to `Anyone with ID can read`; otherwise the token must have access to the build. |
| `log()` | — | `LogClient` | Access the build's log. |

The returned `Build` model's fields (`id`, `status`, `build_number`, …) are documented in
[actors.md → `Build` fields](actors.md#build-fields).
