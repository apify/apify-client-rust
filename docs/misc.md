# Store, users and logs

## Apify Store — `client.store()`

`StoreCollectionClient`:

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `list(options)` | `StoreListOptions` | `PaginationList<ActorStoreListItem>` | One page of Store Actors, in Store order. |
| `iterate(options)` | `StoreListOptions` | `StoreActorIterator` | Lazy, page-fetching iterator over the Store listing. |
| `search(options)` | `StoreSearchOptions` | `StoreSearchResult` | The Actors that match a query best, as a single page. |

The API serves the Store in two ways, and the client has a method for each. `list` and `iterate`
browse the whole Store. `search` finds Actors by a text query.

`StoreListOptions`: `offset`, `limit`, `category`, `username`, `pricing_model`,
`include_unrunnable_actors`, `response_format`, `include_input_schema`.
`limit` means a single page's size for `list`, but a cap on the *total* number of
items yielded for `iterate` (see below). A page has at most 1000 items, or 10 with
`include_input_schema`. The API has no option to change the order of a listing, which is the
Store order: sort the results on the client if you need a different one. `category` takes one or
more category IDs separated by commas, such as `AI_AND_ML`; an Actor must match all of them, and an
unknown category makes the API answer with a `400` error.

`StoreSearchOptions`: a required, non-empty `search`, and `limit`, `category`, `username`,
`pricing_model`, `include_unrunnable_actors`, `response_format`, `include_input_schema`. There is no
`offset`. An empty `search` fails with `ApifyClientError::InvalidArgument`, because the API answers
it with the Store listing.

The API ranks the results of a search by relevance and returns them as a single page of at most
100 Actors, so a larger `limit` is reduced to 100. It ignores `offset`, and it reports the number
of Actors it returned as `total`, not the number of Actors that match. A search therefore can't be
paged through, and `search` has no iterator. `StoreSearchResult` has `items` and `limit`, the
limit the API applied. When `items.len()` equals it, more Actors may match than were returned:
narrow the search with a more specific query or with the filters.

```rust,no_run
# use apify_client::{ApifyClient, StoreSearchOptions};
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
let result = client
    .store()
    .search(StoreSearchOptions {
        search: "instagram posts".to_string(),
        limit: Some(10),
        ..Default::default()
    })
    .await?;
for actor in result.items {
    println!("{}: {:?}", actor.id, actor.title.or(actor.name));
}
# Ok(())
# }
```

`StoreActorIterator` is a type alias for `ListIterator<ActorStoreListItem>` (the shared iterator
returned by every collection's `iterate`), re-exported at the crate root alongside `ListIterator`
itself. Its `next()` is `async` and fallible — it returns
`ApifyClientResult<Option<ActorStoreListItem>>` (i.e. `Result<Option<ActorStoreListItem>, ApifyClientError>`),
fetching the next page on demand and yielding `Ok(None)` once the listing is exhausted. Drive it
with `.await?`:

```rust,no_run
# use apify_client::{ApifyClient, StoreListOptions};
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
let mut iter = client.store().iterate(StoreListOptions::default());
while let Some(actor) = iter.next().await? {
    // `title` is the human-readable name; fall back to the technical `name`.
    println!("{}: {:?}", actor.id, actor.title.or(actor.name));
}
# Ok(())
# }
```

`options.limit` caps the total number of Actors the iterator yields (unset iterates the whole
Store). The per-request page size is separate: call `.with_chunk_size(n)` on the returned
`StoreActorIterator` to fetch `n` Actors per API call (when unset, the API's default page size is
used). If you set a large `limit` cap, also set `with_chunk_size` so the first request does not ask
for the entire cap at once — for example, `client.store().iterate(opts).with_chunk_size(50)`:

```rust,no_run
# use apify_client::{ApifyClient, StoreListOptions};
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
let mut iter = client.store().iterate(StoreListOptions::default()).with_chunk_size(50);
while let Some(actor) = iter.next().await? {
    println!("{}", actor.id);
}
# Ok(())
# }
```

`ActorStoreListItem` (from `apify_client::models`) is the element type yielded by `list`, `search`
and the iterator. Its fields:

| Field | Type | Description |
|---|---|---|
| `id` | `String` | Unique Actor ID (always present). |
| `name` | `Option<String>` | Technical name of the Actor. |
| `username` | `Option<String>` | Username of the Actor's owner. |
| `title` | `Option<String>` | Human-readable title. |
| `url` | `Option<String>` | URL of the Actor's page. |
| `user_picture_url` | `Option<String>` | URL of the owner's picture. |
| `extra` | `Extra` | Any other fields returned by the API. |

`url` and `user_picture_url` are normalized to their WHATWG URL serialization. `name`, `username` and `title` are optional, so a display routine typically prefers `title`
and falls back to `name` (e.g. `actor.title.or(actor.name)`).

## Users — `client.me()` / `client.user(id)`

`UserClient`:

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `get()` | — | `Option<User>` | Account details (private for `me`, public otherwise). |
| `monthly_usage()` | — | `Value` | The user's monthly usage for the current billing cycle. |
| `monthly_usage_for_date(date)` | `Option<&str>` | `Value` | Monthly usage for the billing cycle containing the `YYYY-MM-DD` `date`; `None` == current month. |
| `limits()` | — | `Value` | The user's account and usage limits. |
| `update_limits(limits)` | `&impl Serialize` | `()` | Updates the user's limits. |

`monthly_usage*`, `limits` and `update_limits` work for `client.me()` and for `client.user(id)`
alike. For a user other than the current one, the API only allows your own account and the
organization your API token belongs to. They return a `404` as an error.

`get()` returns a `User` (from `apify_client::models`). Its fields — including the `user.id` and
`user.username` the [`get_account`](../examples/get_account.rs) example reads:

| Field | Type | Description |
|---|---|---|
| `id` | `Option<String>` | Unique user ID. Present in the private account details, absent from the public profile and the reduced proxy data. |
| `username` | `Option<String>` | Username. Absent from the reduced proxy data. |
| `profile` | `Option<UserProfile>` | The public profile: `name`, `picture_url` and `website_url` (both normalized to their WHATWG URL serialization) and the other fields in `extra`. |
| `extra` | `Extra` | Any other fields returned by the API (more fields are present for `me` than for a public `user(id)`). |

A request authenticated with a proxy password (`PROXY_PASSWORD` or `ACTOR_RUN_PROXY_PASSWORD`) gets only
the reduced data Apify Proxy reads: `plan.availableProxyGroups`, `effectivePlatformFeatures`, and
`isPaying`, all in `extra`. In that case, `id` and `username` are `None`.

```rust,no_run
# use apify_client::ApifyClient;
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
if let Some(user) = client.me().get().await? {
    println!("account id {:?}, username {:?}", user.id, user.username);
}
# Ok(())
# }
```

`monthly_usage()` is shorthand for `monthly_usage_for_date(None)` (current cycle). The client
unwraps the API's `{ data: ... }` envelope, so the returned `serde_json::Value` has the shape
`{ usageCycle: { startAt, endAt }, monthlyServiceUsage, dailyServiceUsages, ... }`. Billing
cycles are not calendar-month aligned — pass any day within a cycle to fetch that cycle.

The return value is an untyped `serde_json::Value`; access its fields with the non-panicking
`Value::get` (the same idiom as `examples/get_account.rs`) so a missing field yields `None`
instead of panicking:

```rust,no_run
use apify_client::ApifyClient;

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = ApifyClient::new(std::env::var("APIFY_TOKEN")?);

// Current cycle.
let usage = client.me().monthly_usage().await?;

// The cycle containing a specific day (YYYY-MM-DD). Derive it from "now" rather than
// hard-coding a date so the lookup always lands on a real cycle.
let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
let dated = client.me().monthly_usage_for_date(Some(&day)).await?;
if let Some(cycle) = dated.get("usageCycle") {
    let start = cycle.get("startAt").and_then(|v| v.as_str()).unwrap_or("?");
    let end = cycle.get("endAt").and_then(|v| v.as_str()).unwrap_or("?");
    println!("cycle {start} .. {end}");
}
# Ok(())
# }
```

## Logs — `client.log(build_or_run_id)`

Also reachable via `run.log()` and `build.log()`.

`LogClient`:

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `get()` | — | `Option<String>` | The entire log as text. |
| `get_with_options(options)` | `LogOptions` | `Option<String>` | As `get()`, with options (e.g. `raw`). |
| `get_bytes()` | — | `Option<Vec<u8>>` | The entire log as raw bytes (e.g. if it is not valid UTF-8). |
| `get_bytes_with_options(options)` | `LogOptions` | `Option<Vec<u8>>` | As `get_bytes()`, with options (e.g. `raw`). |
| `stream()` | — | `Result<Option<impl Stream<Item = Result<Vec<u8>>>>>` (async — `.await` it) | Streams log chunks live (log redirection); `None` if the log does not exist. |
| `stream_with_options(options)` | `LogOptions` | `Result<Option<impl Stream<Item = Result<Vec<u8>>>>>` (async — `.await` it) | As `stream()`, with options (e.g. `raw`). |

`get*` and `stream*` return `None` for a missing log only on a client that names its log by id
(`client.log(id)`). A client chained from a run or build (`run.log()`, `build.log()`) has no id of
its own, so it returns the `404` as an error: the response cannot tell a missing run from a missing
log. `run.get_streamed_log(..)` returns `None` for a missing run, because the run is the resource
that client names.

`LogOptions` has two fields, `raw` and `download`, both `Option<bool>`. When `raw` is `Some(true)`,
the API returns the raw log content without server-side processing (e.g. without the per-line
timestamps it adds by default); leaving it `None` uses the default processed format. `download`
asks a web browser to download the log as a file rather than open it in a tab. Fetch a run's raw
log as text:

```rust,no_run
use apify_client::{ApifyClient, LogOptions};

# async fn run(client: ApifyClient, run_id: &str) -> Result<(), Box<dyn std::error::Error>> {
let raw_log = client
    .run(run_id)
    .log()
    .get_with_options(LogOptions { raw: Some(true), ..Default::default() })
    .await?;
if let Some(text) = raw_log {
    print!("{text}");
}
# Ok(())
# }
```

The streaming variant takes the same options — `client.run(run_id).log().stream_with_options(LogOptions { raw: Some(true), ..Default::default() }).await?`
yields the raw log chunks (this is what log redirection uses). A gap of more than 6 minutes
between chunks (the run legitimately logging nothing for that long) ends the stream with an
`ApifyClientError::Timeout`; this is an inactivity timeout, not a cap on the stream's total
duration, so an actively (if slowly) logging run is never cut off. Set the window with the
`Timeout::Long` tier (`ApifyClientBuilder::timeout_long`) or the log client's `with_timeout`, where
`Timeout::NoTimeout` disables it.

Consuming `stream()` requires the `futures_util::StreamExt` trait (from the `futures-util`
crate) in scope to call `.next()` on the returned stream. Add it to your `Cargo.toml`:

```toml
[dependencies]
futures-util = "0.3"
```

Then redirect a run's log to stdout as it is produced:

```rust,no_run
use apify_client::ApifyClient;
use futures_util::StreamExt;

# async fn run(client: ApifyClient, run_id: &str) -> Result<(), Box<dyn std::error::Error>> {
let mut stream = client
    .run(run_id)
    .log()
    .stream()
    .await?
    .ok_or("the run does not exist")?;
while let Some(chunk) = stream.next().await {
    let chunk = chunk?;
    print!("{}", String::from_utf8_lossy(&chunk));
}
# Ok(())
# }
```

[`RunClient::get_streamed_log`](runs.md#log-redirection) does the line splitting and prefixing for
you.
