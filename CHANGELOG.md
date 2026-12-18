# Changelog

All notable changes to the Rust Apify API client are documented here. The format is
based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project adheres
to [Semantic Versioning](https://semver.org/).

## [0.21.0] - 2026-12-18

### Changed
- `API_SPEC_VERSION` is now `v2-2026-12-17T150442Z`.
- **Breaking:** `Actor` has the new fields `is_listed`, `listed_at`, and `delisted_at`, which report
  the Apify Store listing state. `isListed`, `listedAt`, and `delistedAt` are no longer in
  `Actor::extra`.

## [0.20.0] - 2026-12-11

### Changed
- `API_SPEC_VERSION` is now `v2-2026-12-11T143942Z`.
- **Breaking:** `ScheduleClient::get_log` returns `Vec<ScheduleLogEntry>` instead of the raw JSON
  body as a `String`. The new `ScheduleLogEntry` model has `message`, `level`, and `created_at`.

## [0.19.0] - 2026-12-03

### Added
- `StoreCollectionClient::search` with `StoreSearchOptions` and `StoreSearchResult`. It sends one
  request and returns the Actors that match a query best, at most 100, with the `limit` the API
  applied. An empty `search` is an `InvalidArgument` error.
- `TaskClient::call` redirects the log of the run while it waits, like `ActorClient::call`.
  `TaskCallOptions` has the new `log` option.
- `StreamedLog::last_redirected_at` and `StreamedLogOptions::since`.

### Changed
- **Breaking:** `StoreListOptions` loses `search`, `sort_by`, and `allows_agentic_users`. Use
  `StoreCollectionClient::search` to search. The API ignores `sort_by`, so a listing comes in Store
  order and a search comes by relevance. The API dropped `allowsAgenticUsers` from the spec.
- **Breaking:** `TaskClient::call` takes `TaskCallOptions { start, wait_secs, log }` instead of
  `TaskStartOptions` and `wait_secs`. It now redirects the log to the standard output by default;
  pass `LogRedirect::Disabled` to opt out.
- **Breaking:** `StreamedLogOptions::from_start` is replaced by `since`, an
  `Option<DateTime<Utc>>`. Use `since: None` for the whole log.
- A log stream that is cut off while the run is still going is reopened, and the redirection
  resumes after the last redirected message.
- Documented that the signature of `DatasetClient::create_items_public_url`,
  `create_items_public_url_with_format`, and `KeyValueStoreClient::create_keys_public_url` grants
  access to all items or all keys until it expires, and that the list options of an items URL are
  not covered by it.
- `ActorVersionCollectionClient::create` and `ActorVersionClient::update` use the `Long` timeout
  tier by default, since a version can carry its source files.
- Synced with Apify OpenAPI spec `v2-2026-12-02T102104Z` (`API_SPEC_VERSION`). It documents that
  the build OpenAPI definition needs a token unless the Actor is public or the build owner allows
  anyone with the ID to read it, and removes agentic payments.

## [0.18.0] - 2026-11-20

### Added
- `SetRecordOptions` is re-exported at the crate root.

### Fixed
- `UserClient::get` no longer fails for a request authenticated with a proxy password. The API
  answers it with only the reduced data Apify Proxy reads, without `id` and `username`.
- `client.user(id).get()` no longer fails for the public profile of another user, which has no `id`.

### Changed
- Synced with Apify OpenAPI spec `v2-2026-11-18T151559Z` (`API_SPEC_VERSION`). It adds the reduced
  proxy variant to the responses of `GET /v2/users/me` and `GET /v2/users/{userId}`, types the
  schedule's `uiState` as nullable, and changes descriptions: single-tenant Server Actor runs
  ignore the `requestId` of a charge, a charge is sent from the run itself with the token in
  `APIFY_TOKEN`, and API tokens are shown only once.
- **Breaking:** `User::id` is `Option<String>`, because the public profile and the reduced proxy
  data have no `id`.
- Documented that only the run itself can metamorph, with its own token, on
  `RunClient::metamorph` and `metamorph_raw`.
- Documented the other description changes on `RunChargeOptions`, `RunClient::charge`, and in the
  docs.

## [0.17.0] - 2026-11-10

### Added
- `ZstdHttpCompressor` (quality 1 to 19, default 3) and `RequestCompression::Zstd`, which send
  request bodies with `Content-Encoding: zstd`. They need the new `zstd` cargo feature, which is
  on by default.
- `ActorServerRequestOptions::parent_request_id`, sent as the `X-Actor-Request-ID` header so a
  Server Actor that calls another one passes on the pricing tier of the request it handles.

### Changed
- Synced with Apify OpenAPI spec `v2-2026-11-09T143926Z` (`API_SPEC_VERSION`), which lists `zstd`
  among the `Content-Encoding` values and describes `actorPath` on Actor versions.
- **Breaking:** `ActorServerRequestOptions` has the new field `parent_request_id`, so a struct
  literal without `..Default::default()` no longer compiles.
- Shortened code comments and documentation, and removed the references to other clients.

## [0.16.0] - 2026-11-06

Ports the `apify-client-js` Server Actor support and the `count` of dataset item pages.

### Added
- `ActorClient::server`, which returns an `ActorServerClient` for a Server Actor (formerly Actor
  Standby), and its deprecated alias `ActorClient::standby`.
- `ActorServerClient::request` and `request_stream`, which send an HTTP request to the Actor's
  server with the token in `X-Apify-Authorization`, without following redirects, retrying only `429`
  and `503`, and returning error statuses as responses. Their options are
  `ActorServerRequestOptions`, `ActorServerBody` and `ActorServerCompression`.
- `ActorServerClient::get_url` and `get_open_api_spec`.
- `Actor::standby_url`, `actor_standby` (`ActorStandby`, with the `tenancy` values `SINGLE_TENANT`
  and `MULTI_TENANT`) and `tagged_builds` (`TaggedBuildInfo`).
- `ActorVersion::actor_path`, the Actor's directory inside an uploaded source.
- `common::MAX_EXPIRES_IN_SECS`, the longest `expires_in_secs` of a signed public URL.
- `HttpMethod::Patch`, `Options` and `Trace`, `HttpRequest::follow_redirects`,
  `ReqwestBackend::with_no_redirect_client`, and `HttpResponse::is_success`, `text` and `json`.

### Changed
- Synced with Apify OpenAPI spec `v2-2026-11-04T151257Z` (`API_SPEC_VERSION`).
- **Breaking:** `PaginationList::count` of `DatasetClient::list_items` is the number of rows the API
  scanned, or the number of items returned when that is larger, so filters can leave it above
  `items.len()`. The iterators step by it, capped at the page size.
- **Breaking:** `HttpRequest` has the new field `follow_redirects`, which a custom `HttpBackend`
  must honor, and `HttpMethod` has new variants.
- **Breaking:** `Actor` and `ActorVersion` have new fields, and `standbyUrl`, `actorStandby` and
  `taggedBuilds` are no longer in `Actor::extra`.
- Documented that iterating `iterate_items` without a page size loads the whole dataset in one
  response.

### Fixed
- The streaming calls (`LogClient::stream`, `DatasetClient::download_items_stream` and
  `ActorServerClient::request_stream`) retry an error status or a transport error until the
  response starts, like the other calls, instead of failing on the first one.
- `create_items_public_url`, `create_items_public_url_with_format` and `create_keys_public_url` fail
  with `InvalidArgument` for an `expires_in_secs` that is `0` or negative, before any request is
  sent. Such a value used to sign a URL that had already expired. An `expires_in_secs` above the new
  `common::MAX_EXPIRES_IN_SECS` fails with `InvalidArgument` too, instead of panicking or wrapping
  around.
- A `ListIterator` no longer ends in front of rows that match when a filter leaves a page with no
  items.

## [0.15.0] - 2026-10-29

Ports the `apify-client-js` v3 changes.

### Added
- Timeout tiers: `Timeout` (`Short`, `Medium`, `Long`, `NoTimeout`, `Custom`), the builder options
  `timeout_short`, `timeout_medium`, `timeout_long` and `timeout_max`, `with_timeout` on every
  resource client and `RequestQueueClient::with_timeout_cap`.
- `HttpCompressor` with `BrotliHttpCompressor` and `GzipHttpCompressor` (configurable quality), set
  with `ApifyClientBuilder::http_compressor`.
- `ApifyClientBuilder::default_header`.
- `ApifyClient::stats`: the `Statistics` of the calls, requests and `429` responses.
- `KeyValueStoreClient::set_record_raw_with_options`, `set_record_json_with_options` and
  `SetRecordOptions`, with `do_not_retry_timeouts`.
- `RunListOptions::deployment`, `StoreListOptions::include_input_schema` and `LogOptions::download`.
- `RunClient::iterate_dataset_items`, `RunDatasetItemsIterator`: iterate the items of a run's
  default dataset while the run is still producing them, like the reference client's
  `iterateDatasetItems`.
- Typed, normalized URL fields: `ActorRun::console_url` and `output`, `Task::standby_url`,
  `Dataset::console_url` and `items_public_url`, `KeyValueStore::console_url`, `keys_public_url` and
  `records_public_url`, `KeyValueStoreKey::record_public_url`, `RequestQueue::console_url`,
  `ActorStoreListItem::url` and `user_picture_url`, `User::profile`, `WebhookDispatch::webhook`.

- Log redirection like the reference client's `StreamedLog`: `StreamedLog` with `start` and `stop`,
  `StreamedLogOptions`, and the `LogSink` trait (`StdoutLogSink`, or any `Fn(&str)` closure) behind
  `LogRedirect`. `ActorClient::call` and `call_raw` redirect the log of the run to the standard
  output by default, with the `ActorCallOptions::log` option to change or disable it. A redirection
  that ends early on an error does not fail the call: a `Log redirection stopped due to error: ..`
  message goes to the sink.
- `ActorCallOptions` and `TaskStartOptions`.

### Changed
- Synced with Apify OpenAPI spec `v2-2026-10-29T100357Z` (`API_SPEC_VERSION`).
- **Breaking:** every method has a timeout tier (5s, 30s or 360s by default) instead of one 360s
  timeout; `timeout` is now an alias of `timeout_max`. `wait_for_finish(None)` has no timeout, and
  a `waitForFinish` request gets the server-side wait added to its tier.
- **Breaking:** `HttpRequest::timeout` may be `timeouts::NO_TIMEOUT`, which a custom `HttpBackend`
  must not abort.
- **Breaking:** any `404` resolves to `None`, not only `record-not-found`, but only for a client that
  names its resource by id. `run.dataset()`, `run.log()` and the other chained clients return it as
  an error.
- **Breaking:** `get_statistics`, `get_input`, `schedule.get_log` and `get_openapi_definition`
  return the `404` as an error and no longer wrap the result in `Option`.
- **Breaking:** `LogClient::stream` and `stream_with_options` return an `Option`: `None` for a
  missing log.
- **Breaking:** `RunClient::get_streamed_log` takes `StreamedLogOptions` and returns a
  `StreamedLog` (`None` for a missing run when redirecting by default), and
  `get_streamed_log_with_options` is removed. For the raw chunks of the log, use
  `run.log().stream_with_options(..)`.
- **Breaking:** `ActorClient::call` and `call_raw` take `ActorCallOptions` (the start options, the
  wait budget `wait_secs` and the `log` option) instead of `ActorStartOptions` and `wait_secs`.
  `TaskClient::start` and `call` take `TaskStartOptions`, which has no `content_type` and no
  `force_permission_level`, because `POST /actor-tasks/{id}/runs` does not document them.
- **Breaking:** `call` starts the run, and `TaskClient::call` too, without a client-side timeout
  unless the client has `with_timeout`, which then applies to the polls too. A start that outlives
  a tier is no longer aborted and retried into a second run. `start`, `start_raw`, `build` and
  `TaskClient::start` do not retry a transport timeout either.
- **Breaking:** the internals `QueryParams`, `common::{encode_path_segment, build_user_agent,
  to_safe_id, create_hmac_signature, sign_storage_content}`, `http_client::HttpClient` and
  `http_client::RetryConfig` (which also lost its `timeout` field) are no longer public.
- `wait_for_finish(Some(n))` gives each poll the `Medium` tier plus the hold it asks for, so a
  stalled connection cannot hang it.
- `WaitForResources::ForSecs` with an infinite or huge value waits without a limit, and `NaN`
  fails with `InvalidArgument`, instead of panicking.
- `RequestQueueClient::get_request` no longer sends `clientKey`.
- **Breaking:** `ActorStartOptions::timeout_secs` and `RunResurrectOptions::timeout_secs` are now
  `run_timeout_secs`.
- **Breaking:** `LogOptions`, `RunListOptions` and `StoreListOptions` gained a public field.
- **Breaking:** an id, record key or request id that is empty or a dot segment fails with
  `InvalidArgument`; ids are percent-encoded and every `/` of an id becomes `~`.
- **Breaking:** `dataset.push_items` rejects anything but an object or an array of objects, and does
  not retry a transport timeout.
- **Breaking:** the URL fields listed above are normalized, and no longer in `extra`.
- **Breaking:** `RequestCompression` moved to `http_compressors` (still re-exported at the crate
  root).
- `ListRequestsOptions::exclusive_start_id` is deprecated in favor of `cursor`.
- The storages and the log chained from a `last_run()` with a `status` or `origin` filter now
  belong to the filtered run.
- A zero `timeout_*` option or `with_timeout` fails the requests with `InvalidArgument`.
- `UserClient::limits`, `monthly_usage` and `update_limits` work for any user, not only `me`.
- `batch_add_requests` serializes each request once and rejects an oversized one before sending.

## [0.14.1] - 2026-10-26

### Changed
- Synced with Apify OpenAPI spec `v2-2026-10-26T112451Z` (`API_SPEC_VERSION`).

### Fixed
- Documented `RunClient::resurrect`: the terminal statuses it accepts and how
  `max_total_charge_usd` applies to a run that reached its cost limit.
- Corrected the `max_total_charge_usd` field docs: it caps the total cost of the run for all
  pricing models, not only pay-per-event Actors.

## [0.14.0] - 2026-10-21

### Added
- `RunChargeOptions::request_id`: sends the `requestId` body field of the charge endpoint (the
  `X-Actor-Request-ID` of the Server Actor request being charged), matching the reference client's
  `charge({ requestId })` and the spec's `ChargeRunRequest`.

### Changed
- **Breaking:** `RunChargeOptions` gained a public field, so struct literals that do not use
  `..Default::default()` must set `request_id`.
- **Breaking:** `ActorVersionCollectionClient::list` and `iterate` no longer take `ListOptions`.
  The endpoint has no query parameters, so the options were silently ignored; `iterate` now
  fetches the single page once.
- Synced with Apify OpenAPI spec `v2-2026-10-20T121847Z` (`API_SPEC_VERSION`).
- The `rustls` feature now requires `rustls-webpki` 0.103.16 or newer and `webpki-roots` 1.0.10
  or newer, the releases that no longer trust the compromised intermediate CA certificates. The
  default `native-tls` feature uses the operating system's trust store, so keep its CA
  certificates up to date.

### Fixed
- Documented the values accepted by the Store `pricing_model` filter (the removed
  `FLAT_PRICE_PER_MONTH` is gone) and `response_format` (`full` or `agent`).

## [0.13.0] - 2026-10-19

### Added
- `KeyValueStoreClient::set_record_raw_with_content_encoding`: stores an already-compressed
  value and sends the given `Content-Encoding` header instead of compressing the bytes again,
  matching the reference client's new `setRecord({ contentEncoding })`.
- `LogClient::get_bytes`/`get_bytes_with_options`: fetch a log as raw bytes instead of a
  (lossily-decoded) `String`, matching the reference client's new `log.get({ buffer: true })`.
- `DatasetClient::download_items_stream`: like `download_items`, but streams the export instead
  of buffering it in memory, matching the reference client's new `downloadItems({ stream: true })`.
- `HttpBackend::send_streaming`: a new trait method (with a buffering default implementation, so
  existing custom backends keep compiling) that lets a streaming request go through the
  configured backend. `ReqwestBackend` overrides it for real constant-memory streaming.

### Fixed
- `log().stream()`/`stream_with_options()` (and the new `download_items_stream`) now go through
  the client's configured `HttpBackend` — including a fully custom one, or a `ReqwestBackend`
  wrapping a caller-provided `reqwest::Client` — instead of always opening a fresh, unconfigured
  connection that silently ignored any injected backend's proxy/TLS/connection-pool setup.
- A streaming request that never receives a response now times out instead of hanging forever;
  once a response starts, silence between chunks (not the stream's total duration) is what times
  it out, so a long-but-active stream (e.g. live log redirection) is never cut off.

## [0.12.0] - 2026-10-09

### Added
- `ActorStartOptions::wait_for_resources` (type `WaitForResources`) on `ActorClient::start`/`call`
  and `TaskClient::start`/`call`: retries the start every 10 seconds while the API rejects it with
  `actor-memory-limit-exceeded` or `concurrent-runs-limit-exceeded`, matching the reference
  client's new `waitForResources` option.

### Fixed
- `ListIterator` (`iterate()`/`iterate_items()` on every collection) no longer stops at a page's
  reported `total`: it now keeps requesting pages until one scans no rows, so a listing that grows
  while it is being iterated (e.g. a dataset a still-running Actor keeps pushing to) is read to the
  end instead of being cut off at the size it had when the loop started. Matches the reference
  client's `listResourcesPaginated`/`listItems` fix.
- `DatasetClient::iterate_items` advances its offset by the `x-apify-pagination-count` response
  header (falling back to the returned item count) instead of the returned item count alone, so a
  `skip_empty`/`clean`/`skip_hidden` filter or `unwind` no longer causes rows to be re-scanned or
  skipped between pages.
- `RunClient::wait_for_finish`/`BuildClient::wait_for_finish` no longer poll a run/build ID that
  keeps answering `404` forever when `wait_secs` is `None`: past a 3-second grace period (reset by
  any successful fetch), the `404` is surfaced as an error instead. Matches the reference client's
  `DEFAULT_WAIT_WHEN_JOB_NOT_EXIST` fix for `waitForFinish()`.

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-10-08T073338Z`.
- Bumped crate version to `0.12.0`.

## [0.11.0] - 2026-10-02

### Added
- `Build::image_digest`, matching the spec's newly-documented build field (also present on the
  reference JS client's `Build`). Previously only accessible untyped via `Build::extra`.
- `ActorClient::start_raw`/`call_raw` and `RunClient::metamorph_raw`: send a raw-bytes input
  (e.g. a ZIP archive, paired with `options.content_type`) instead of a JSON-serializable value,
  matching the reference client's `ActorInput` now accepting raw bytes in addition to an object
  or array.
- `DatasetClient::create_items_public_url_with_format`, matching the reference client's new
  `format` option on `createItemsPublicUrl`: builds the shareable items URL for an export format
  other than the default `json`.
- `ApiError::is_invalid_request`/`is_unauthorized`/`is_forbidden`/`is_not_found`/`is_conflict`/
  `is_rate_limited`/`is_server_error`: status-classification predicates, the idiomatic equivalent
  of the reference client's new `InvalidRequestError`/`UnauthorizedError`/.../`ServerError`
  subclasses (Rust has no exception hierarchy to mirror them with).

### Fixed
- `ApifyClientBuilder::base_url`/`public_base_url` no longer double up the `/v2` version path
  when the given URL already ends in it (e.g. one read back from `ApifyClient::api_base_url`);
  matches the reference client's `toApiBaseUrl` fix.
- A failed `LogClient::stream`/`stream_with_options` request (e.g. a 404 on a nonexistent run)
  now surfaces the same structured `ApiError` (status/type/message) as every other endpoint,
  instead of a generic transport error — this request bypasses the buffered backend path to keep
  the connection open, so it previously lost the error body.
- Request bodies are no longer compressed when their content type already carries its own
  compression (images, audio, video, common archive formats): compressing them again burned CPU
  for a result usually no smaller, sometimes larger. Mainly relevant to a raw-bytes Actor input
  sent via the new `start_raw`/`call_raw`/`metamorph_raw`. Matches the reference client's
  `isCompressibleContentType`.

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-10-01T153946Z`.
- Bumped crate version to `0.11.0`.

## [0.10.2] - 2026-09-25

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-09-24T114302Z` (the `idempotency-key` header on the
  charge endpoint is now documented as required and expiring 3 minutes after the charge, and
  the task-publish description now states the 10-per-Actor / 100-per-account publication
  limits; the client already always sends the idempotency key, so only doc comments changed).
- Documented the task-publish limits (10 per Actor, 100 per account) on `TaskClient::publish`
  and the idempotency-key expiration window on `RunChargeOptions::idempotency_key`.
- Bumped crate version to `0.10.2`.

## [0.10.1] - 2026-09-11

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-09-10T091137Z` (spec now documents pagination
  response headers on all offset-paginated list endpoints and the `offset`/`limit`/`desc`
  query parameters on the webhook-dispatches-by-webhook endpoint; the client already
  implemented both, so no code changes were needed).
- Bumped crate version to `0.10.1`.

## [0.10.0] - 2026-09-04

### Added
- `Task::description`, matching the spec's newly-documented task `description` field (also
  present on the reference JS client's `Task`). Previously only accessible untyped via
  `Task::extra`.

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-09-02T154542Z`.
- Bumped crate version to `0.10.0`.

## [0.9.1] - 2026-08-28

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-08-27T071624Z`.
- Bumped crate version to `0.9.1`.

## [0.9.0] - 2026-08-15

### Added
- `Task::is_public` and `Task::public_config` (new `TaskPublicConfig` model: `published_at`,
  `seo_title`, `seo_description`, `input_schema_fields`, `dataset_name`, `dataset_view`),
  matching the spec's newly-documented Actor task publication fields. Previously only
  accessible untyped via `Task::extra`.

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-08-14T072928Z`.
- Bumped crate version to `0.9.0`.

## [0.8.0] - 2026-08-11

### Changed
- `RequestQueueClient::batch_add_requests` now matches the reference client's `batchAddRequests`:
  it automatically splits large inputs into chunks that respect both the API's per-call
  request-count limit (25) and its request-body byte-size limit (~9 MiB), sends chunks with up
  to `BatchAddRequestsOptions::max_parallel` requests in flight at once (default 5), and retries
  requests an API call reports as `unprocessed` (typically rate-limited) with exponential
  backoff, up to `max_unprocessed_requests_retries` times (default 3). Its second parameter is
  now `BatchAddRequestsOptions` (was a bare `forefront: bool`), and it returns the typed
  `BatchRequestsOperationResult` (was `serde_json::Value`). **Breaking.**
- `RequestQueueClient::batch_delete_requests` now returns the typed `BatchRequestsOperationResult`
  (was `serde_json::Value`), and rejects more than 25 requests per call with
  `ApifyClientError::InvalidArgument` instead of forwarding an oversized payload to the API
  (matching the reference client, which validates rather than auto-chunks deletes). **Breaking.**
- `RequestQueueClient::batch_add_requests` now also rejects an empty `requests` with
  `ApifyClientError::InvalidArgument` (was `Ok` with an empty result), matching
  `batch_delete_requests` and the reference client, which validates both as non-empty.
  **Breaking.**
- `RequestQueueClient::list_and_lock_head` now returns the typed `LockedRequestQueueHead` (was
  `serde_json::Value`). **Breaking.**
- `RequestQueueClient::list_requests` now returns the typed `RequestQueueRequestsPage` (was
  `serde_json::Value`). **Breaking.**
- `RequestQueueClient::unlock_requests` now returns the typed `UnlockRequestsResult` (was
  `serde_json::Value`). **Breaking.**
- `RequestQueueClient::prolong_request_lock` now returns the typed `RequestLockInfo` (was
  `serde_json::Value`). **Breaking.**
- Bumped crate version to `0.8.0`.

## [0.7.0] - 2026-08-10

### Added
- `TaskClient::publish()` and `TaskClient::unpublish()`, setting `isPublic` via `update` to
  publish/unpublish a task on its public landing page, matching the reference client.

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-08-05T133145Z`. The spec delta (relaxed field
  nullability, e.g. `Webhook.requestUrl`/`TaggedBuildInfo.buildNumber`, and additional
  documented `402`/`404`/`408`/`409` error responses) needs no other code change: response
  models are forward-compatible and error responses are handled generically.
- Removed the duplicated "official, but experimental, AI-generated and AI-maintained" notice
  from the crate-level rustdoc and `docs/README.md`; it now appears only once, in the
  top-level `README.md`.
- Bumped crate version to `0.7.0`.

## [0.6.1] - 2026-07-14

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-07-13T092445Z`. The spec delta (added `402`/`408`
  error responses on the resurrect and run-sync-get-dataset-items endpoints, and relaxed the
  `required` constraints on the run/build/key-value-store/webhook stats sub-objects) needs no
  code change: error responses are handled generically and response models are forward-compatible.
- Bumped crate version to `0.6.1`.

## [0.6.0] - 2026-07-10

### Added
- Lazy async pagination iterators on every collection client, via a shared generic
  `ListIterator<T>` (exported at the crate root). New `iterate()` methods on the actor, actor
  version, environment-variable, build, run, dataset, key-value-store, request-queue, schedule,
  task, webhook, and webhook-dispatch collection clients, plus `DatasetClient::iterate_items()`
  for dataset items. Each yields one item at a time, fetching pages on demand — the idiomatic
  counterpart to the reference client's async-iterable list results. The options' `limit` caps
  the total number of items yielded (matching the reference client), and `ListIterator::with_chunk_size`
  sets the per-request page size.
- `KeyValueStoreClient::iterate_keys()`, returning a cursor-based `KeyValueStoreKeysIterator`
  that auto-paginates a store's keys via `exclusiveStartKey`/`nextExclusiveStartKey` (the
  auto-paginating counterpart to `list_keys`, matching the reference client's `listKeys()`
  async-iterable).
- Re-exported `StoreActorIterator` at the crate root.

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-07-10T105921Z`. The spec delta (added `401`/`402`
  error responses and relaxed field nullability/optionality) needs no code change: error
  responses are handled generically and response models are forward-compatible.
- `StoreCollectionClient::iterate` now uses the shared `ListIterator`, and `StoreActorIterator`
  is a type alias for `ListIterator<ActorStoreListItem>`. As part of this, `store().iterate()`'s
  `options.limit` changed from a per-page size (0.5.0) to a cap on the total number of items
  yielded, for consistency with the reference client and the other `iterate()` methods; set the
  per-page size with `ListIterator::with_chunk_size` instead. The `StoreActorIterator` type alias
  itself is unchanged.
- Corrected the `src/models.rs` module doc to describe forward-compatibility accurately.
- Documented `ApifyClient::set_status_message` and `BuildClient::get_openapi_definition` in the
  `docs/` pages and README.
- Simplified the total-cap truncation in the offset and key-value-store iterators (removed a
  dead `.max(0)` clamp on an already-positive remaining count).
- Bumped crate version to `0.6.0`.

### Removed
- `KeyValueStoreClient::get_records` and `GetRecordsOptions`. The `GET /v2/key-value-stores/{storeId}/records`
  endpoint is not implemented by the reference JS client, so it is out of scope; its removal
  corrects an earlier scope violation.

### Documentation
- Documented all `ActorStartOptions` fields in `docs/actors.md` (added the previously undocumented
  `restart_on_error`, `force_permission_level`, and `webhooks`), and linked the task `start`/`call`
  rows in `docs/tasks.md` to that field table.
- Listed `JSONL` in the `download_items` format summary in `docs/storages.md` for consistency with
  the `DownloadItemsFormat` variant list.
- Noted why the request-queue iterator is named `paginate_requests` (mirrors the reference JS
  `paginateRequests`) rather than an `iterate_*` verb.
- Made the `run_store_actor` example resilient to Store ranking shifts by falling back to the
  well-known `apify/hello-world` identifier, and cleaned up `Option` output in the `get_account`
  and `iterate_store` examples and the `docs/README.md` quick-start snippet.

## [0.5.0] - 2026-07-10

### Added
- `RequestCompression` enum and `ApifyClientBuilder::request_compression` to select the
  request-body encoding: brotli (`Content-Encoding: br`, default) or gzip
  (`Content-Encoding: gzip`).

### Changed
- The `User-Agent` OS token now matches the reference client's `os.platform()` value
  (`darwin`, `win32`, `sunos`) instead of Rust-native spellings (`macos`, `windows`, `solaris`).
- Bumped crate version to `0.5.0`.

## [0.4.8] - 2026-07-09

### Added
- Request bodies of at least 1024 bytes are now brotli-compressed and sent with
  `Content-Encoding: br`.

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-07-08T143931Z`.
- Bumped crate version to `0.4.8`.

## [0.4.7] - 2026-07-07

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-07-07T132551Z`.
- Bumped crate version to `0.4.7`.

### Documentation
- Corrected the `last_run`/`LastRunOptions` rustdoc comments: `origin` is now a documented query
  parameter on the last-run endpoints in the OpenAPI spec (the comments previously said it was
  undeclared).
- Fixed the `README.md` `monthly_usage` link to point at the Users section of `docs/misc.md`
  instead of the Logs section.

## [0.4.6] - 2026-07-07

### Changed
- Rewrote earlier `CHANGELOG.md` entries to satisfy the changelog requirements: condensed
  narrative prose into short change bullets and removed cross-client references to sibling
  implementations, references to requirement-tracking issues, and out-of-scope / not-implemented
  notes.
- Bumped crate version to `0.4.6`.

## [0.4.5] - 2026-07-03

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-07-02T131926Z`.
- Bumped crate version to `0.4.5`.

### Documentation
- Added `chrono` to the extra-dependency install instructions.
- Expanded the `DatasetListItemsOptions`/`DatasetDownloadOptions` and `ActorBuildOptions` field lists into per-field descriptions, and corrected the `output_fields` description.
- Removed a stray `get_statistics` bullet from the request-queue return-types list.

## [0.4.4] - 2026-07-01

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-07-01T115402Z`.
- Bumped crate version to `0.4.4`.

## [0.4.3] - 2026-06-30

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-06-30T091455Z`.
- Bumped crate version to `0.4.3`.

### Documentation
- `examples/get_account.rs`: import `chrono::Utc` explicitly so the snippet is self-contained.
- `RunCollectionClient::list`: added a rustdoc example for the two-argument `list(ListOptions, RunListOptions)` call.

## [0.4.2] - 2026-06-29

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-06-29T142258Z` (no in-scope API surface change).

## [0.4.1] - 2026-06-29

### Changed
- Documentation now states the client is "official, but experimental" and AI-generated/AI-maintained (crate-level rustdoc `src/lib.rs`, `README.md`, `docs/README.md`, and the `Cargo.toml` `description`).
- The crates.io publish workflow (`.github/workflows/rust-publish.yml`) now authenticates with Trusted Publishing (OIDC) via `rust-lang/crates-io-auth-action@v1` instead of a stored `CARGO_REGISTRY_TOKEN` secret; the job gains `id-token: write` permission to mint the short-lived token.

## [0.4.0] - 2026-06-26

### Added
- `ActorClient::last_run_with_options` and `TaskClient::last_run_with_options`, plus `LastRunOptions { status, origin }` (re-exported at the crate root), adding an `origin` filter alongside `status` on the last-run endpoints. The existing `last_run(status)` delegates to it (additive).
- `LogClient::get_with_options` / `stream_with_options` and `RunClient::get_streamed_log_with_options`, plus `LogOptions { raw }` (re-exported), exposing the spec's optional `raw` query parameter on the log endpoints. The existing no-argument methods delegate with default options (additive).
- `examples/raw_log.rs` (covered by the `Test examples` CI step) exercising the raw-log path end-to-end.
- Tests: `log_get_sends_raw_query_param`; a raw-log assertion in the `run_actor_and_read_outputs` integration flow.

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-06-25T142310Z`.
- Bumped crate version `0.3.0` → `0.4.0` (minor; additive APIs above).
- Tightened the `build_user_agent` `isAtHome` comment in `src/common.rs` (no behaviour change).

### Documentation
- Documented the accepted `last_run` `origin` values (`DEVELOPMENT`, `WEB`, `API`, `SCHEDULER`) in `docs/runs.md` and referenced them from `docs/actors.md` / `docs/tasks.md`; corrected the `TaskClient::last_run` docstring example to `"SCHEDULER"`; showed an `origin`-filtered call in `examples/run_and_last_run_storages.rs`.

## [0.3.0] - 2026-06-25

### Fixed
- `ListRequestsOptions.filter` (for `GET /v2/request-queues/{queueId}/requests`) is now `Option<Vec<String>>` serialized comma-joined, matching the spec (an array of the enum values `locked`/`pending`). Breaking change to that field's type.
- The `User-Agent` `isAtHome` flag is now based solely on the `APIFY_IS_AT_HOME` environment variable.

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-06-24T105326Z`.
- Bumped crate version `0.2.4` → `0.3.0` (minor; breaking `filter` type change).
- `RunMetamorphOptions` and `RunChargeOptions` are now re-exported at the crate root (additive).
- Documentation: the `log_redirection` example now redirects a separate Actor's run log; added model field tables for `Task`/`Schedule`/`Webhook`/`WebhookDispatch`; aligned `monthly_usage` docs on the non-panicking `Value::get` idiom; hardened the `last_run` example against eventual consistency; documented the crate-root import surface and the `APIFY_TOKEN` convention.

## [0.2.4] - 2026-06-23

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-06-23T113219Z`.
- Bumped crate version `0.2.3` → `0.2.4`.

## [0.2.3] - 2026-06-22

### Changed
- CI: the manually triggered `Publish Rust client to crates.io` workflow (`.github/workflows/rust-publish.yml`) now also tags the released commit and creates a matching GitHub release. The tag (`vX.Y.Z`) is derived from the `Cargo.toml` `version`, validated as bare semver, and checked against existing local/remote tags; it is created before `cargo publish`, and the GitHub release step is idempotent. The `dry_run` input skips tag and release creation.

## [0.2.2] - 2026-06-22

### Added
- CI: a manually triggered (`workflow_dispatch`) `Publish Rust client to crates.io` workflow (`.github/workflows/rust-publish.yml`) that publishes the crate to crates.io. It runs the format/clippy/build gate, a `cargo publish --dry-run` check, then `cargo publish`. The registry token is read from the `CARGO_REGISTRY_TOKEN` repository secret. A `dry_run` input allows a packaging-only run.

### Changed
- Packaging: added the `homepage` field (`https://apify.com`) to `Cargo.toml`.
- Documentation: added the "experimental, AI-generated and AI-maintained" disclaimer to the crate-level rustdoc (`src/lib.rs`), `README.md` and `docs/README.md`, and reworded the `Cargo.toml` `description` accordingly; documented `ApifyClientError::as_api_error`; removed dangling reference-style Markdown link brackets in `docs/README.md` and `docs/misc.md`; added a "Releasing" subsection to the README "Versioning" section.

## [0.2.1] - 2026-06-19

### Changed
- CI: added a standalone `Test examples` step that runs the `examples/` programs end-to-end against the live API and the in-documentation snippets as doctests; `Run integration tests` now skips the `example_*` tests (via `--skip example_`).
- Documentation testing: the external `docs/` pages are now compiled as doctests via `#[doc = include_str!]` in `src/lib.rs`, so every in-documentation `rust` snippet is verified.
- Documentation: added response-model field tables for `ActorRun`, `Actor`, `Build`, the shared storage-metadata fields of `Dataset`/`KeyValueStore`/`RequestQueue`, and `User`, each with a runnable `no_run` doctest.

## [0.2.0] - 2026-06-19

### Added
- `ActorClient::validate_input_for_build` — exposes the spec's optional `build` query parameter on `POST /v2/actors/{actorId}/validate-input`. The existing `validate_input` delegates with `None`.
- `UserClient::monthly_usage_for_date` — exposes the spec's optional `date` query parameter on `GET /v2/users/me/usage/monthly`. The existing `monthly_usage` delegates with `None`.
- Integration tests: `get_monthly_usage_for_date`; a `validate_input_for_build` call added to `build_actor_flow`.

### Changed
- Bumped `API_SPEC_VERSION` to `v2-2026-06-18T095846Z`.

### Fixed
- `validate_input` / `validate_input_for_build` no longer fail to parse the bare `{ "valid": ... }` response (new internal `post_action_raw` helper skips `data`-envelope unwrapping).
- `UserClient::monthly_usage`'s `me`-only guard error now names `monthly_usage` instead of the delegated `monthly_usage_for_date`.

## [0.1.0] - 2026-06-18

Initial release of the official Rust client for the Apify API.

### Added
- Resource-oriented async client (`ApifyClient` + `ApifyClientBuilder`) mirroring the JavaScript reference client.
- Resource clients for Actors, Actor builds, Actor runs, Actor tasks, datasets, key-value stores, request queues, schedules, webhooks, webhook dispatches, the Apify Store, users, Actor versions and environment variables, and logs.
- Convenience helpers: `actor.call` / `task.call` (start + wait + run), `run.wait_for_finish` and `build.wait_for_finish`, dataset push/list items, key-value store records, request queue operations, log retrieval and streaming (log redirection), and lazy iteration of Apify Store Actors (`store().iterate()`).
- Replaceable HTTP transport via the `HttpBackend` trait with a default reqwest backend.
- Automatic Bearer authentication, the mandated `User-Agent` header, and transparent retries with exponential backoff on `429`/`5xx`/network errors.
- Public version constants `CLIENT_VERSION` and `API_SPEC_VERSION` (`v2-2026-06-16T064758Z`).
- Request-queue lock lifecycle: `list_requests`, `list_and_lock_head`, `prolong_request_lock`, `delete_request_lock`, `unlock_requests`, plus `batch_add_requests` / `batch_delete_requests`.
- Dataset `download_items` (JSON/CSV/XLSX/XML/RSS/HTML export) and `get_statistics`.
- `KeyValueStoreClient::get_records` — downloads all records from a store as a ZIP archive, with `collection`/`prefix`/`signature` filtering via `GetRecordsOptions`.
- Build `get_openapi_definition`.
- `ApifyClient::set_status_message` for setting the current run's status from inside an Actor.
- Public, shareable resource URLs with HMAC-SHA256 signing for private resources: `DatasetClient::create_items_public_url`, `KeyValueStoreClient::get_record_public_url` / `create_keys_public_url`, plus a configurable `public_base_url`.
- Format-specific dataset export options via `DatasetDownloadOptions` (`attachment`, `bom`, `delimiter`, `skip_header_row`, `xml_root`, `xml_row`).
- Full parameter coverage on list/start endpoints (`my`/`sortBy` for Actors; `webhooks`, `restartOnError`, `forcePermissionLevel` for run start; `unwind`/`flatten`/`view`/etc. for dataset items; `includeUnrunnableActors` for store; `attachment` for KVS records).
- Offline unit tests (mock `HttpBackend`) covering retry counting, 429/5xx retry vs. 4xx no-retry, network-error retry, backoff, error-envelope parsing and 404→None mapping.
- Integration test suite covering simple GETs and full CRUD flows for each resource.
- GitHub Actions workflow running formatting, clippy, build and integration tests.

### Fixed
- Percent-encode URL path segments (key-value-store record keys, request-queue request IDs) so keys containing `/`, `?`, `#`, spaces or non-ASCII no longer produce malformed URLs.
- `get_record` now sends `attachment=true`, matching the reference client's `getRecord`. `get_record_with_options` takes a `GetRecordOptions { attachment, signature }`; `attachment` defaults to `true` when unset.
- Request-queue request pagination (`paginate_requests` / `RequestQueueRequestsIterator`) now feeds the opaque `nextCursor` back as the `cursor` query parameter on subsequent pages, matching the reference client (previously pagination broke past the first page).
- `User-Agent` `{language version}` now reports the real compiler version captured at build time (via `build.rs` running `rustc --version`) instead of `Rust/unknown`.

### Changed
- Added previously-missing spec query parameters: dataset items `outputFields` (list/download) and `feedTitle`/`feedDescription` (download); key-value-store keys `collection`/`signature`; key-value-store record `signature` (via `GetRecordOptions`); request-queue requests `cursor`/`filter` (via `ListRequestsOptions`); storage collection list `unnamed`/`ownership` (via `StorageListOptions`); run collection list `startedAfter`/`startedBefore` (via `RunListOptions`).
- `get_record_with_options` signature changed to take `GetRecordOptions` (was `attachment: bool`), exposing the spec `signature` param for reading records from private stores.
- `ActorClient::default_build` now takes a `wait_for_finish: Option<i64>` argument, matching the reference client's `defaultBuild(options)`.
- Backoff doubling factor extracted to a named constant.
- `RunClient::charge` now takes `RunChargeOptions { event_name, count, idempotency_key }` and always sends an `idempotency-key` header (auto-generated when omitted), so a transport-retried charge is applied at most once.
- `RunClient::metamorph` now takes `RunMetamorphOptions { build, content_type }`.
- `RunResurrectOptions` gained `max_items`, `max_total_charge_usd`, and `restart_on_error`.
- `RunListOptions::status` is now `Vec<String>` (sent comma-separated).
- `RunClient::abort` now takes `gracefully: Option<bool>` instead of `bool` (`None` omits the query parameter).
- `RequestQueueClient::batch_add_requests` now splits inputs larger than the API's 25-per-call limit into chunks and merges the per-chunk `processedRequests`/`unprocessedRequests` results.
