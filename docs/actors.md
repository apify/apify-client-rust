# Actors

Obtained via `client.actors()` (collection) and `client.actor(id)` (single). The `id` may
be an Actor ID or a `username~name` (or `username/name`) reference.

## `ActorCollectionClient`

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `list(options)` | `ActorListOptions { offset, limit, desc, my, sort_by }` | `PaginationList<Actor>` | Lists your Actors. |
| `iterate(options)` | `ActorListOptions` | `ListIterator<Actor>` | Lazily iterates all Actors across pages (auto-pagination). |
| `create(actor)` | `&impl Serialize` | `Actor` | Creates an Actor from a definition. |

## `ActorClient`

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `get()` | — | `Option<Actor>` | Fetches the Actor (`None` if missing). |
| `update(fields)` | `&impl Serialize` | `Actor` | Updates the Actor. |
| `delete()` | — | `()` | Deletes the Actor. |
| `start(input, options)` | `Option<&impl Serialize>`, `ActorStartOptions` | `ActorRun` | Starts a run, returns immediately. |
| `start_raw(input, options)` | `&[u8]`, `ActorStartOptions` | `ActorRun` | Like `start`, but sends `input` as a raw request body (no JSON serialization) — for a non-JSON input such as a ZIP archive, paired with `options.content_type`. |
| `call(input, options)` | `Option<&impl Serialize>`, `ActorCallOptions` | `ActorRun` | Starts a run and waits for it to finish, redirecting its log to the standard output unless `options.log` says otherwise. A redirection that ends early on an error does not fail the call; the error goes to the log sink as a `Log redirection stopped due to error: ..` message. |
| `call_raw(input, options)` | `&[u8]`, `ActorCallOptions` | `ActorRun` | `start_raw` followed by `wait_for_finish`, like `call`. |
| `build(version, options)` | `&str`, `ActorBuildOptions` | `Build` | Builds a version of the Actor. |
| `default_build(wait_for_finish)` | `Option<i64>` | `BuildClient` | Resolves the Actor's default build, optionally waiting up to `wait_for_finish` seconds. |
| `validate_input(input)` | `&impl Serialize` | `serde_json::Value` | Validates input against the default build's schema. |
| `validate_input_for_build(input, build)` | `&impl Serialize`, `Option<&str>` | `serde_json::Value` | Validates input against a specific build's schema (`build` tag/number; `None` = default). |
| `last_run(status)` | `Option<&str>` | `RunClient` | Client for the last run, optionally filtered by status. See [Actor runs](runs.md) for the accepted `status` values. |
| `last_run_with_options(options)` | `LastRunOptions { status, origin }` | `RunClient` | Client for the last run, optionally filtered by status and/or origin. See [Actor runs](runs.md) for the accepted `status` and `origin` values (common origins: `DEVELOPMENT`, `WEB`, `API`, `SCHEDULER`). |
| `builds()` | — | `BuildCollectionClient` | The Actor's build collection. |
| `runs()` | — | `RunCollectionClient` | The Actor's run collection. |
| `version(n)` / `versions()` | `&str` / — | `ActorVersionClient` / collection | Version management. |
| `webhooks()` | — | `WebhookCollectionClient` | The Actor's webhooks. |
| `server()` | — | `ActorServerClient` | Client for the server interface of a [Server Actor](#server-actors). |
| `standby()` | — | `ActorServerClient` | Deprecated alias of `server()`, named after Actor Standby, the former name of Server Actors. |

### `ActorStartOptions`

All fields are optional. Used by `start` and `start_raw`, and as `ActorCallOptions::start` by
`call` and `call_raw` (there, `wait_for_finish` is server-side; `ActorCallOptions::wait_secs`
controls client-side polling). [Tasks](tasks.md) take `TaskStartOptions` (inside
`TaskCallOptions` for `call`), which has the same fields except `content_type` and
`force_permission_level`, because `POST /actor-tasks/{id}/runs` documents neither.

| Field | Type | Description |
|---|---|---|
| `build` | `Option<String>` | Tag or number of the build to run (e.g. `latest`, `0.1.2`). |
| `memory_mbytes` | `Option<i64>` | Memory in megabytes allocated for the run. |
| `run_timeout_secs` | `Option<i64>` | Timeout of the run itself in seconds (`0` means no timeout). The timeout of the API request is set with the client's `with_timeout`. |
| `wait_for_finish` | `Option<i64>` | Maximum seconds to wait server-side for the run to finish (max 60). |
| `max_items` | `Option<i64>` | Maximum number of dataset items to charge (pay-per-result Actors). |
| `max_total_charge_usd` | `Option<f64>` | Maximum total cost of the run in USD, across all pricing models. |
| `content_type` | `Option<String>` | Content type of the input body. Defaults to `application/json` for `start`/`call`, or `application/octet-stream` for `start_raw`/`call_raw`, when unset. |
| `restart_on_error` | `Option<bool>` | Whether to restart the run if it fails. |
| `force_permission_level` | `Option<String>` | Override the Actor's permission level for this run. |
| `webhooks` | `Option<Vec<serde_json::Value>>` | Ad-hoc webhooks to attach to this run. Encoded as base64 JSON in the `webhooks` query parameter. |
| `wait_for_resources` | `Option<WaitForResources>` | Retry the start while the account lacks the memory or a concurrent-run slot for it (`ApiError::error_type` of `actor-memory-limit-exceeded` or `concurrent-runs-limit-exceeded`). See below. |

### `ActorCallOptions`

| Field | Type | Description |
|---|---|---|
| `start` | `ActorStartOptions` | The options of the run start. |
| `wait_secs` | `Option<i64>` | The client-side polling budget, see below. |
| `log` | `LogRedirect` | Where to redirect the run's log while waiting: `LogRedirect::Default` (the default) prints it to the standard output prefixed with `"{Actor name} runId:{run id} -> "`, `LogRedirect::Disabled` turns it off, and `LogRedirect::to_sink(..)` sends it to a [`LogSink`](runs.md#log-redirection) of your own. A redirection that ends early on an error does not fail the call; a `Log redirection stopped due to error: ..` message goes to the sink. |

`call` starts the run without a client-side timeout, because a start that is aborted and retried
could create a second run. A timeout set with the client's `with_timeout` replaces that for the
start and applies to every poll as well. A start that times out is never retried, for `start`,
`start_raw` and `build` too.

`wait_secs` (and the `wait_secs` argument of `wait_for_finish` on runs/builds) controls the
client-side polling budget:

- `None` polls indefinitely until the run reaches a terminal state.
- `Some(n)` bounds the wait to roughly `n` seconds; if the run has not finished by then, the
  **last fetched (still non-terminal) run is returned** rather than an error — inspect
  `run.status` / `run.is_terminal()` on the result.
- A run/build ID that keeps 404ing (e.g. it was never valid, or the resource was deleted) is not
  polled forever: past a 3-second grace period (reset by any successful fetch), `wait_for_finish`
  returns the `404` as an error instead.

### Waiting for resources to start a run

Starting a run fails with an `ApiError` (HTTP 402) when the account has no free memory for it, or
already runs as many Actors as its plan allows (`error_type` of `actor-memory-limit-exceeded` or
`concurrent-runs-limit-exceeded`). Both clear only once other runs or builds of the account
finish, so the client does not retry them by default.

Set `ActorStartOptions::wait_for_resources` to retry the start every 10 seconds instead:

- `WaitForResources::Forever` retries until the run starts.
- `WaitForResources::ForSecs(secs)` stops retrying after that many seconds and returns the last
  error. An infinite or huge value is the same as `Forever`, and `NaN` is an `InvalidArgument`
  error.

Any other error is returned right away. A run that asks for more memory than the account's whole
memory limit is rejected with `actor-memory-limit-exceeded` too and never starts, so `Forever`
retries it forever. In `call`, time spent retrying the start does not count toward `wait_secs`.

```rust,no_run
use apify_client::{ActorCallOptions, ActorStartOptions, ApifyClient, WaitForResources};

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = ApifyClient::new("my-api-token");

// Retry the start until the account has the resources for the run.
let run = client
    .actor("username/actor-name")
    .call::<serde_json::Value>(
        None,
        ActorCallOptions {
            start: ActorStartOptions {
                wait_for_resources: Some(WaitForResources::Forever),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .await?;
# Ok(())
# }
```

> Note: `list` here takes `ActorListOptions` (fields `offset, limit, desc, my, sort_by`),
> which is distinct from the generic `ListOptions { offset, limit, desc }` used by most other
> collection `list` methods (builds, tasks, schedules, webhooks). The dataset/key-value-store/
> request-queue collections take `StorageListOptions`, runs take `ListOptions` + `RunListOptions`,
> and the Store takes `StoreListOptions`.

### `ActorBuildOptions`

All optional:

- `tag` — build tag to assign to the resulting build (e.g. `latest`).
- `use_cache` — reuse cached Docker layers from previous builds to speed the build up.
- `beta_packages` — build against the beta versions of the Apify SDK/CLI packages instead of the
  stable ones.
- `wait_for_finish` — maximum number of seconds the server waits for the build to finish before
  responding (a server-side wait, not client-side polling).

### Input validation

`validate_input` / `validate_input_for_build` check an input value against the Actor's input
schema and return the API's JSON response as `serde_json::Value`. Unlike most endpoints this one
is **not** wrapped in a `{ "data": ... }` envelope — the returned `Value` is the top-level body
`{ "valid": <bool> }`, where `valid` reports whether the input satisfies the schema. A failed
*request* (e.g. unknown `build` tag, missing auth, malformed body) is not reported via `valid`;
it surfaces as an `Err(ApifyClientError)` from the call instead.

```rust,no_run
use apify_client::ApifyClient;
use serde_json::json;

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = ApifyClient::new(std::env::var("APIFY_TOKEN")?);
let actor = client.actor("apify~hello-world");

// Validate against the default build's input schema.
let result = actor.validate_input(&json!({ "message": "hi" })).await?;
let is_valid = result.get("valid").and_then(|v| v.as_bool()).unwrap_or(false);
println!("input valid: {is_valid}");

// Validate against a specific build (by tag or version number). `None` == default build.
let result = actor
    .validate_input_for_build(&json!({ "message": "hi" }), Some("latest"))
    .await?;
println!("validated against latest build: {result}");
# Ok(())
# }
```

The `build` argument accepts a build **tag** (e.g. `"latest"`, `"beta"`) or a build **number**
(e.g. `"1.2.34"`); the referenced build must already exist for the API to resolve its schema.

## `Actor` fields

`Actor` (from `apify_client::models`) is returned by `get`, `create`, `update`, and the Actor
`list`. The commonly-used fields — including the `actor.id` read in the
[README error-handling example](../README.md#error-handling) and the `create_build_run_actor`
example:

| Field | Type | Description |
|---|---|---|
| `id` | `String` | Unique Actor ID (always present); used to build a `client.actor(&actor.id)` client. |
| `user_id` | `Option<String>` | ID of the user who owns the Actor. |
| `name` | `Option<String>` | Technical name used in API paths. |
| `username` | `Option<String>` | Username of the Actor's owner. |
| `title` | `Option<String>` | Human-readable title shown in the UI. |
| `description` | `Option<String>` | Description of what the Actor does. |
| `is_public` | `Option<bool>` | Whether the Actor is published in Apify Store. |
| `is_listed` | `Option<bool>` | Whether the Actor is listed in Apify Store. `None` if the Actor isn't listed yet or the listing is pending. |
| `listed_at` | `Option<DateTime<Utc>>` | When the Actor was last listed in Apify Store. Delisting doesn't clear it. |
| `delisted_at` | `Option<DateTime<Utc>>` | When the Actor was last delisted from Apify Store. Listing again doesn't clear it. |
| `created_at` | `Option<DateTime<Utc>>` | When the Actor was created. |
| `modified_at` | `Option<DateTime<Utc>>` | When the Actor was last modified. |
| `standby_url` | `Option<String>` | URL for sending requests to the Actor's server, or `None` if the Standby mode isn't enabled. |
| `actor_standby` | `Option<ActorStandby>` | The Standby mode configuration: `is_enabled`, `desired_requests_per_actor_run`, `max_requests_per_actor_run`, `idle_timeout_secs`, `build`, `memory_mbytes`, `disable_standby_fields_override`, `should_pass_actor_input`, `tenancy` (`SINGLE_TENANT` or `MULTI_TENANT`), `is_console_auth_enabled` and `is_tokenless_enabled`. When creating an Actor, omit the last two or set them to `false`; when updating one, only Apify administrators can change them. |
| `tagged_builds` | `Option<HashMap<String, Option<TaggedBuildInfo>>>` | Maps build tag names (e.g. `latest`) to `TaggedBuildInfo { build_id, build_number, finished_at }`. |
| `extra` | `Extra` | Any other fields returned by the API. |

```rust,no_run
# use apify_client::ApifyClient;
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
if let Some(actor) = client.actor("apify~hello-world").get().await? {
    println!("actor {} ({:?})", actor.id, actor.title.or(actor.name));
}
# Ok(())
# }
```

## `Build` fields

`Build` (from `apify_client::models`) is returned by `build`, `default_build` resolution, `get`,
`abort` and `wait_for_finish` (see also [builds](builds.md)). The fields the
`create_build_run_actor` example reads (`build.id`, `build.status`):

| Field | Type | Description |
|---|---|---|
| `id` | `String` | Unique build ID (always present); used to build a `client.build(&build.id)` client. |
| `act_id` | `Option<String>` | ID of the Actor that was built. |
| `status` | `Option<String>` | Current build status; the terminal values match the run statuses. |
| `started_at` | `Option<DateTime<Utc>>` | When the build started. |
| `finished_at` | `Option<DateTime<Utc>>` | When the build finished. |
| `build_number` | `Option<String>` | Build number, e.g. `0.1.2`. |
| `image_digest` | `Option<String>` | Digest of the built Docker image manifest (without the `sha256:` prefix); compare two builds' digests to see if their image contents differ. `None` if not yet available. |
| `extra` | `Extra` | Any other fields returned by the API. |

`Build::is_terminal()` reports whether `status` is a terminal value.

```rust,no_run
# use apify_client::ApifyClient;
# async fn run(client: ApifyClient, build_id: &str) -> Result<(), Box<dyn std::error::Error>> {
let build = client.build(build_id).wait_for_finish(Some(300)).await?;
println!("build {} status {:?}", build.id, build.status);
# Ok(())
# }
```

## Server Actors

A Server Actor (formerly Actor Standby) runs a web server. You call it over HTTP, and the
platform keeps a run ready to answer, so each call skips the run startup. `ActorClient::server()`
returns an `ActorServerClient` for it. The Actor's `standbyUrl` and `actorStandby` fields still use
the old name.

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `request(path, options)` | `&str`, `ActorServerRequestOptions` | `HttpResponse` | Sends a request to the Actor's server and buffers the response. |
| `request_stream(path, options)` | `&str`, `ActorServerRequestOptions` | `StreamingHttpResponse` | Like `request`, with the response body as a stream. It is retried like `request` until the response starts, and not once the body is being read. Its timeout bounds only the wait for the response to start, so a server that stays silent between two chunks, such as one that sends events, is not cut off. |
| `get_url()` | — | `String` | The URL of the Actor's server. |
| `get_open_api_spec()` | — | `Option<serde_json::Value>` | The Actor's web server schema, or `None` if its definition has none. |

`ActorServerRequestOptions` has these fields, all optional:

| Field | Type | Description |
|---|---|---|
| `method` | `Option<HttpMethod>` | HTTP method of the request. Default is `GET`. |
| `params` | `Vec<(String, String)>` | Query parameters of the request, in order. A key can repeat. |
| `headers` | `HashMap<String, String>` | Additional headers of the request. They reach the Actor's server as they are, `Authorization` included. |
| `body` | `Option<ActorServerBody>` | `Json(Value)` (sent with `Content-Type: application/json` unless you set a content type), `Text(String)` or `Bytes(Vec<u8>)` (both sent as they are). `ActorServerBody::json(&value)` serializes a value. |
| `parent_request_id` | `Option<String>` | The `X-Actor-Request-ID` header of the request your Server Actor is handling, sent on as the same header (replacing one in `headers`) so the called Actor charges at that request's pricing tier. Use a client created with the run's `APIFY_TOKEN`. |
| `compression` | `Option<ActorServerCompression>` | `Algorithm(RequestCompression)` or `Custom(Arc<dyn HttpCompressor>)`. The body is sent uncompressed when it's `None`, since the Actor's server may not decode a compressed body. Set it only if the server decodes the resulting `Content-Encoding`. |

```rust,no_run
use apify_client::{ActorServerBody, ActorServerRequestOptions, ApifyClient};
use apify_client::http_client::HttpMethod;
use serde_json::json;

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = ApifyClient::new("my-api-token");
let server = client.actor("username/actor-name").server();

// Send a GET request to the /search endpoint of the Actor's server.
// The method returns error responses too, so check the status first.
let search = server
    .request(
        "/search",
        ActorServerRequestOptions {
            params: vec![("q".to_string(), "apify".to_string())],
            ..Default::default()
        },
    )
    .await?;
if !search.is_success() {
    return Err(format!("Search failed with status {}", search.status).into());
}
println!("{}", search.text());

// Send a POST request with a JSON body.
let items = server
    .request(
        "/items",
        ActorServerRequestOptions {
            method: Some(HttpMethod::Post),
            body: Some(ActorServerBody::Json(json!({ "url": "https://apify.com" }))),
            ..Default::default()
        },
    )
    .await?;
println!("{}", items.status);
# Ok(())
# }
```

`HttpResponse` has the `status`, the `headers` and the `body` bytes, with `header(name)`,
`is_success()`, `text()` and `json::<T>()` to read them. The body of `request_stream` is a stream of
byte chunks, like the other streaming methods.

How the request is sent:

- The server URL is the Actor's `standby_url`. The first call of `request`, `get_url` or
  `get_open_api_spec` fetches the Actor and every client returned by the same `ActorClient` reuses
  the URL. A call on an Actor that isn't a Server Actor fails with `InvalidArgument`, and one on a
  missing Actor fails with the `404` `ApiError`.
- The path is always resolved against that URL, so it can't send the request to another host. A
  fragment (`#...`) is dropped.
- The token goes in the `X-Apify-Authorization` header, which the platform removes before it
  forwards the request, so the token doesn't reach the Actor's code. The headers you pass reach
  the Actor as they are. If the Actor reads the `Authorization` header for its own
  authentication, pass that header in `headers`.
- Redirects are not followed, and a redirect response is returned as it is, since following it would
  send the token to a host the Actor's code picked.
- The timeout defaults to the `Long` tier, to cover a cold start. Set another one with the
  client's `with_timeout`.
- The server's response is returned whatever its status. Only `429` and `503` are retried, with
  the client's retry settings, and the last response is returned once the retries run out. The
  platform sends these when it can't pass the request to a server run, but the Actor's code can
  return them too, and then a retry sends the request to the Actor again. Network errors and
  timeouts are not retried, since the Actor may have already handled the request, and they fail
  the call.

#### Calling a Server Actor from a Server Actor

A multi-tenant Server Actor shares the developer's runs among its users, so the platform tells
requests apart by an ID it sends in the `X-Actor-Request-ID` header of each request it forwards to
the Actor. The Actor uses that ID to charge the caller of the request, and to pass the caller's
pricing tier on to the Actors it calls.

When your multi-tenant Server Actor calls another one while it handles a request, pass the incoming
`X-Actor-Request-ID` header in `parent_request_id`. The client sends it as the same header, so the
called Actor charges at the pricing tier of your incoming request. Use a client created with the
run's `APIFY_TOKEN`. For details, see
[Call another multi-tenant Server Actor](https://docs.apify.com/platform/actors/monetize/server-actors#call-another-multi-tenant-server-actor).

```rust,no_run
use apify_client::{ActorServerRequestOptions, ApifyClient};

# async fn run(incoming_request_id: String) -> Result<(), Box<dyn std::error::Error>> {
let client = ApifyClient::new(std::env::var("APIFY_TOKEN")?);
let response = client
    .actor("username/other-actor")
    .server()
    .request(
        "/search",
        ActorServerRequestOptions {
            params: vec![("q".to_string(), "apify".to_string())],
            parent_request_id: Some(incoming_request_id),
            ..Default::default()
        },
    )
    .await?;
println!("{}", response.text());
# Ok(())
# }
```

`get_open_api_spec` returns the web server schema from the build that serves the server
interface: the build in the Actor's `actor_standby.build` field (a tag or a build number), or
`latest`. It fails with `InvalidArgument` if that build doesn't exist.

```rust,no_run
# use apify_client::ApifyClient;
# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = ApifyClient::new("my-api-token");
let server = client.actor("username/actor-name").server();

// Get the URL of the Actor's server.
println!("{}", server.get_url().await?);

// Get the OpenAPI specification and list the server's endpoints.
if let Some(spec) = server.get_open_api_spec().await? {
    if let Some(paths) = spec["paths"].as_object() {
        println!("{:?}", paths.keys().collect::<Vec<_>>());
    }
}
# Ok(())
# }
```

## Actor versions and environment variables

`ActorVersionClient`: `get`, `update`, `delete`, `env_var(name)`, `env_vars()`.
`ActorVersionCollectionClient`: `list()`, `iterate()`, `create(version)`.
`ActorEnvVarClient`: `get`, `update`, `delete`.
`ActorEnvVarCollectionClient`: `list()`, `iterate()`, `create(env_var)`.

A version of the `SOURCE_FILES` or `TARBALL` source type can set `actorPath`, the Actor's directory
inside the uploaded source, for a monorepo: a path relative to the upload root with `/` separators,
for example `actors/typescript-actor`. It has 1 to 255 characters, with no leading, trailing, or
repeated `/` and no `.` or `..` segments, and the API rejects it for `GIT_REPO` and `GITHUB_GIST`
versions. Without it, the upload root is the Actor's directory. `ActorVersion::actor_path` holds it
(for a `TARBALL` version, only users with write access to the Actor get it). An update that sends
`sourceType`, `sourceFiles` or `tarballUrl` without `actorPath` removes the stored path, so send it
again with every upload. An update of other fields, such as `envVars` or `buildTag`, keeps it, and
`"actorPath": null` removes it. An `ActorVersion` sent as an update body leaves `actor_path` out
when it is `None`.

Creating a version needs `versionNumber` and `sourceType` in the body, and so does every item of
the `versions` array in an Actor create or update body. The writable source types are
`SOURCE_FILES`, `GIT_REPO`, `TARBALL` and `GITHUB_GIST`; `SOURCE_CODE` can be read but not sent.
Updating a version needs no required field. `create` and `update` use the `Long` timeout tier by
default, since a version can carry its source files; set another one with `with_timeout`.
