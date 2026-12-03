# Storages: datasets, key-value stores, request queues

## Storage metadata models (`Dataset`, `KeyValueStore`, `RequestQueue`)

`get` and `get_or_create` on each storage collection/client return a metadata model from
`apify_client::models` (`Dataset`, `KeyValueStore`, `RequestQueue`). All three share a common
core; the `.id` field is what the examples read to build a per-storage client
(`client.dataset(&dataset.id)`, `client.key_value_store(&store.id)`,
`client.request_queue(&queue.id)`):

| Field | Type | On | Description |
|---|---|---|---|
| `id` | `String` | all three | Unique storage ID (always present); pass to `client.dataset(..)` / `client.key_value_store(..)` / `client.request_queue(..)`. |
| `name` | `Option<String>` | all three | Technical name, if the storage is named. |
| `user_id` | `Option<String>` | all three | ID of the owner. |
| `created_at` | `Option<DateTime<Utc>>` | all three | When the storage was created. |
| `modified_at` | `Option<DateTime<Utc>>` | all three | When the storage was last modified. |
| `item_count` | `Option<i64>` | `Dataset` only | Total number of items in the dataset. |
| `console_url` | `Option<String>` | all three | URL of the storage in Apify Console. |
| `items_public_url` | `Option<String>` | `Dataset` only | Public URL of the dataset items. |
| `keys_public_url` | `Option<String>` | `KeyValueStore` only | Public URL of the store's key listing. |
| `records_public_url` | `Option<String>` | `KeyValueStore` only | Public URL prefix of the store's records. |
| `total_request_count` | `Option<i64>` | `RequestQueue` only | Total number of requests ever added. |
| `extra` | `Extra` | all three | Any other fields returned by the API. |

```rust,no_run
# use apify_client::ApifyClient;
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
let dataset = client.datasets().get_or_create(None).await?;
// Use the metadata `id` to obtain a client for the storage itself.
let dataset_client = client.dataset(&dataset.id);
# let _ = dataset_client;
# Ok(())
# }
```

## Datasets — `client.datasets()` / `client.dataset(id)`

`DatasetCollectionClient`: `list(options: StorageListOptions)`,
`iterate(options: StorageListOptions)` (lazy `ListIterator<Dataset>` auto-pagination),
`get_or_create(name: Option<&str>)`.
`StorageListOptions`: `offset`, `limit`, `desc`, `unnamed`, `ownership`.

`get_or_create` takes `Option<&str>`: pass `Some("my-name")` to get-or-create a **named**
storage (reused across runs), or `None` for an unnamed one. The same signature applies to the
key-value-store and request-queue collections.

```rust,no_run
# use apify_client::ApifyClient;
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
// Named: returns the existing dataset if one with this name exists, else creates it.
let dataset = client.datasets().get_or_create(Some("my-results")).await?;
// Unnamed:
let scratch = client.datasets().get_or_create(None).await?;
# let _ = (dataset, scratch);
# Ok(())
# }
```

`DatasetClient`:

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `get()` | — | `Option<Dataset>` | Dataset metadata. |
| `update(fields)` | `&impl Serialize` | `Dataset` | Updates metadata. |
| `delete()` | — | `()` | Deletes the dataset. |
| `list_items::<T>(options)` | `DatasetListItemsOptions` | `PaginationList<T>` | Reads items (pagination via response headers). |
| `iterate_items::<T>(options)` | `DatasetListItemsOptions` | `ListIterator<T>` | Lazily iterates all items across pages (auto-pagination). |
| `push_items(items)` | `&impl Serialize` | `()` | Appends items (object or array). |
| `get_statistics()` | — | `Value` | Field statistics. A `404` is an error. |
| `download_items(format, options)` | `DownloadItemsFormat`, `DatasetDownloadOptions` | `Vec<u8>` | Export items as JSON/JSONL/CSV/XLSX/XML/RSS/HTML. |
| `download_items_stream(format, options)` | `DownloadItemsFormat`, `DatasetDownloadOptions` | `Result<impl Stream<Item = Result<Vec<u8>>>>` (async — `.await` it) | Like `download_items`, but streams the export instead of buffering it, for constant-memory processing of a large export. |
| `create_items_public_url(options, expires)` | `DatasetListItemsOptions`, `Option<i64>` | `String` | Shareable (HMAC-signed for private) items URL, served as `json`. The signature grants read access to all items until it expires. The list options are plain query parameters that it does not cover, so they only set the default shape of the response: anyone holding the URL can change or remove them. `expires` is the validity of the signed URL in seconds and must be positive and at most `common::MAX_EXPIRES_IN_SECS` (4611686018427387, about 146 million years): `0`, a negative or a larger value fails with `InvalidArgument`. Leave it out for a URL that does not expire. |
| `create_items_public_url_with_format(options, expires, format)` | `DatasetListItemsOptions`, `Option<i64>`, `Option<DownloadItemsFormat>` | `String` | Like `create_items_public_url`, but lets the URL serve another export format (CSV, XLSX, ...). `None` defaults to `json`. `expires` follows the same rule as in `create_items_public_url`. |

`DatasetListItemsOptions` (all optional):

- `offset` / `limit` / `desc` — pagination window and reverse (newest-first) ordering.
- `fields` — comma-separated allow-list of top-level fields to keep in each item.
- `output_fields` — positionally renames the fields selected by `fields` in the output; requires
  `fields`, and the two lists must have equal length (the i-th `output_fields` name becomes the
  output name of the i-th `fields` entry).
- `omit` — comma-separated fields to drop from each item.
- `skip_empty` — omit items that are empty after field filtering.
- `skip_hidden` — omit hidden fields (those whose names start with `#`).
- `clean` — shorthand for `skip_hidden` + `skip_empty` (only non-empty, non-hidden items).
- `unwind` — comma-separated fields whose array values are expanded into separate items.
- `flatten` — comma-separated fields whose nested objects are flattened into dotted keys.
- `view` — name of a dataset view to apply.
- `simplified` — return the simplified form of the items.
- `skip_failed_pages` — skip pages that failed to be scraped (crawler datasets).

`DatasetDownloadOptions` adds format-specific export controls (all optional):

- `attachment` — set the `Content-Disposition: attachment` header so browsers download the file.
- `bom` — prepend a UTF-8 byte-order mark (useful for CSV opened in Excel).
- `delimiter` — CSV field delimiter (default `,`).
- `skip_header_row` — omit the CSV header row.
- `xml_root` / `xml_row` — element names for the XML root and per-item rows.
- `feed_title` / `feed_description` — title and description for RSS output.

`DownloadItemsFormat` (re-exported at the crate root) selects the export format for
`download_items`. Variants: `Json`, `Jsonl`, `Csv`, `Xlsx`, `Xml`, `Rss`, `Html`. The method
returns the raw exported bytes (`Vec<u8>`) — for example, CSV text or the binary XLSX workbook —
which you can write to a file or forward to another service:

```rust,no_run
# use apify_client::{ApifyClient, DownloadItemsFormat};
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
let dataset = client.datasets().get_or_create(None).await?;
let csv: Vec<u8> = client
    .dataset(&dataset.id)
    .download_items(DownloadItemsFormat::Csv, Default::default())
    .await?;
println!("exported {} bytes of CSV", csv.len());
# Ok(())
# }
```

For a large export, `download_items_stream` avoids holding the whole thing in memory. Like
`LogClient::stream` (see [Logs](misc.md#logs--clientlogbuild_or_run_id)), consuming it requires
the `futures_util::StreamExt` trait in scope:

```rust,no_run
# use apify_client::{ApifyClient, DownloadItemsFormat};
use futures_util::StreamExt;

# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
let dataset = client.datasets().get_or_create(None).await?;
let mut stream = client
    .dataset(&dataset.id)
    .download_items_stream(DownloadItemsFormat::Jsonl, Default::default())
    .await?;
let mut total_bytes = 0;
while let Some(chunk) = stream.next().await {
    total_bytes += chunk?.len();
}
println!("streamed {total_bytes} bytes of JSONL");
# Ok(())
# }
```

## Key-value stores — `client.key_value_stores()` / `client.key_value_store(id)`

`KeyValueStoreCollectionClient`: `list(options: StorageListOptions)`,
`iterate(options: StorageListOptions)` (lazy `ListIterator<KeyValueStore>` auto-pagination),
`get_or_create(name: Option<&str>)`.

`KeyValueStoreClient`:

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `get()` | — | `Option<KeyValueStore>` | Store metadata. |
| `update(fields)` | `&impl Serialize` | `KeyValueStore` | Updates metadata. |
| `delete()` | — | `()` | Deletes the store. |
| `list_keys(options)` | `ListKeysOptions` | `KeyValueStoreKeysPage` | Lists one page of keys (key-based pagination). |
| `iterate_keys(options)` | `ListKeysOptions` | `KeyValueStoreKeysIterator` | Lazily iterates all keys across pages (cursor-based auto-pagination). |
| `record_exists(key)` | `&str` | `bool` | Whether a record exists (HEAD). |
| `get_record(key)` | `&str` | `Option<KeyValueStoreRecord>` | Reads a record's raw value. |
| `set_record_raw(key, bytes, content_type)` | `&str`, `Vec<u8>`, `&str` | `()` | Stores a raw record. |
| `set_record_raw_with_content_encoding(key, bytes, content_type, content_encoding)` | `&str`, `Vec<u8>`, `&str`, `&str` | `()` | Like `set_record_raw`, for a value that is already compressed (`gzip`, `br`, `zstd`, `deflate`): sends `content_encoding` as the `Content-Encoding` header instead of compressing the bytes again. |
| `set_record_json(key, value)` | `&str`, `&impl Serialize` | `()` | Stores a JSON record. |
| `set_record_raw_with_options(key, bytes, content_type, options)` / `set_record_json_with_options(key, value, options)` | as above plus `SetRecordOptions { content_encoding, do_not_retry_timeouts }` | `()` | Like the methods above; `do_not_retry_timeouts` gives up on the first transport timeout instead of retrying it. `content_encoding` is for raw bytes only. |
| `delete_record(key)` | `&str` | `()` | Deletes a record. |
| `get_record_with_options(key, options)` | `&str`, `GetRecordOptions { attachment, signature }` | `Option<KeyValueStoreRecord>` | Reads a record with explicit attachment/signature options. |
| `get_record_public_url(key)` | `&str` | `String` | Shareable (HMAC-signed for private) record URL. |
| `create_keys_public_url(expires)` | `Option<i64>` | `String` | Shareable keys-list URL. The signature grants access to the list of all keys until it expires. `expires` is the validity of the signed URL in seconds and must be positive and at most `common::MAX_EXPIRES_IN_SECS` (4611686018427387, about 146 million years): `0`, a negative or a larger value fails with `InvalidArgument`. Leave it out for a URL that does not expire. |

`ListKeysOptions`: `limit`, `exclusive_start_key`, `prefix`, `collection`, `signature`. Like
`StoreListOptions.limit`, the meaning of `limit` depends on the method: for `list_keys` it is a
single page's size (max keys returned by one call, capped at 1000 by the API); for `iterate_keys`
it is a cap on the *total* number of keys yielded across all pages (unset iterates the whole
store).
`KeyValueStoreRecord` exposes `value: Vec<u8>`, `content_type`, plus `as_text()` and
`json::<T>()` helpers.

`iterate_keys(options)` returns a `KeyValueStoreKeysIterator` — the auto-paginating counterpart to
`list_keys` (which returns a single page). Key-value stores use cursor-based pagination, so the
iterator threads the `nextExclusiveStartKey` cursor through for you. Its `next()` is `async` and
fallible, returning `ApifyClientResult<Option<KeyValueStoreKey>>` and yielding `Ok(None)` once the
store is exhausted. `options.limit` caps the total number of keys yielded (unset iterates the whole
store); each individual request is bounded to the endpoint's maximum page size (1000), so a larger
cap still paginates. `prefix`/`collection`/`signature` filter every page:

```rust,no_run
# use apify_client::{ApifyClient, ListKeysOptions};
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
// Obtain a store id from a metadata model (e.g. get_or_create), then iterate its keys.
let store = client.key_value_stores().get_or_create(None).await?;
let mut keys = client.key_value_store(&store.id).iterate_keys(ListKeysOptions::default());
while let Some(key) = keys.next().await? {
    // `size` is optional; default to 0 bytes when the API does not report it.
    println!("{} ({} bytes)", key.key, key.size.unwrap_or(0));
}
# Ok(())
# }
```

`KeyValueStoreKey` (from `apify_client::models`) is the element type yielded by the iterator and
listed in `KeyValueStoreKeysPage::items`. Its fields:

| Field | Type | Description |
|---|---|---|
| `key` | `String` | The record key (always present). |
| `size` | `Option<i64>` | Size of the record value in bytes, if reported by the API. |
| `record_public_url` | `Option<String>` | Public link to access this record directly. |
| `extra` | `Extra` | Any other fields returned by the API. |

## Request queues — `client.request_queues()` / `client.request_queue(id)`

`RequestQueueCollectionClient`: `list(options: StorageListOptions)`,
`iterate(options: StorageListOptions)` (lazy `ListIterator<RequestQueue>` auto-pagination),
`get_or_create(name: Option<&str>)`.

`RequestQueueClient` (chainable `with_client_key(key)` for lock coordination):

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `get()` | — | `Option<RequestQueue>` | Queue metadata. |
| `update(fields)` | `&impl Serialize` | `RequestQueue` | Updates metadata. |
| `delete()` | — | `()` | Deletes the queue. |
| `list_head(limit)` | `Option<i64>` | `RequestQueueHead` | Requests at the head. |
| `add_request(request, forefront)` | `&RequestQueueRequest`, `bool` | `RequestQueueOperationInfo` | Adds a request. |
| `get_request(id)` | `&str` | `Option<RequestQueueRequest>` | Reads a request. |
| `update_request(request, forefront)` | `&RequestQueueRequest`, `bool` | `RequestQueueOperationInfo` | Updates a request. |
| `delete_request(id)` | `&str` | `()` | Deletes a request. |
| `list_and_lock_head(lock_secs, limit)` | `i64`, `Option<i64>` | `LockedRequestQueueHead` | Locks head requests. |
| `batch_add_requests(requests, options)` | `&[RequestQueueRequest]`, `BatchAddRequestsOptions` | `BatchRequestsOperationResult` | Batch add, with automatic chunking, bounded parallelism, and retries for rate-limited requests. |
| `batch_delete_requests(requests)` | `&[impl Serialize]` | `BatchRequestsOperationResult` | Batch delete (max 25 requests per call; larger inputs are rejected client-side). |
| `list_requests(options)` | `ListRequestsOptions { limit, cursor, filter }` (and the deprecated `exclusive_start_id`) | `RequestQueueRequestsPage` | List requests (cursor/filter pagination). |
| `paginate_requests(page_limit)` | `Option<i64>` | `RequestQueueRequestsIterator` | Lazy request iterator. |
| `prolong_request_lock(id, lock_secs, forefront)` | `&str`, `i64`, `bool` | `RequestLockInfo` | Extend a lock. |
| `delete_request_lock(id, forefront)` | `&str`, `bool` | `()` | Release a lock. |
| `unlock_requests()` | — | `UnlockRequestsResult` | Release all this client's locks. |

`paginate_requests(page_limit)` returns a `RequestQueueRequestsIterator`, a lazy iterator that
fetches pages on demand, like the Store iterator in
[Store, users and logs](misc.md#apify-store--clientstore). It is named after the `paginateRequests`
method of the JavaScript client.
Its `next()` is `async` and fallible, returning
`ApifyClientResult<Option<RequestQueueRequest>>`, fetching the next page on demand and yielding
`Ok(None)` once the queue is exhausted. `page_limit` bounds the requests fetched per page (`None`
uses the server default). Drive it with `.await?`:

```rust,no_run
use apify_client::models::RequestQueueRequest;
# use apify_client::ApifyClient;
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
let queue = client.request_queues().get_or_create(None).await?;
let queue_client = client.request_queue(&queue.id);

// Add a request first so the iteration below has something to yield.
queue_client
    .add_request(
        &RequestQueueRequest {
            id: None,
            url: "https://example.com/".to_string(),
            unique_key: Some("example".to_string()),
            method: Some("GET".to_string()),
            user_data: None,
            extra: Default::default(),
        },
        false,
    )
    .await?;

let mut iter = queue_client.paginate_requests(None);
while let Some(request) = iter.next().await? {
    println!("{:?}: {}", request.id, request.url);
}
# Ok(())
# }
```

The `forefront` boolean (on `add_request`, `update_request`,
`prolong_request_lock`, `delete_request_lock`) and the `BatchAddRequestsOptions::forefront` field
(on `batch_add_requests`) control queue ordering: `true` puts the request(s) at the **front** of
the queue so they are handled before the existing backlog; `false` (the usual choice) appends
them at the **back**.

### `batch_add_requests`

`batch_add_requests(requests, options)` is the efficient way to add many requests at once —
significantly cheaper than calling `add_request` in a loop:

- The input is automatically split into chunks that respect both the API's per-call request-count
  limit (25) and its request-body byte-size limit (~9 MiB), so there is no need to chunk manually.
- Chunks are sent with up to `options.max_parallel` requests in flight at once (default 5).
- Any request an API call reports as `unprocessed` (typically due to rate limiting) is retried
  automatically with exponential backoff, up to `options.max_unprocessed_requests_retries` times
  (default 3). A request still unprocessed after every retry is reported in
  `BatchRequestsOperationResult::unprocessed_requests` rather than failing the call.
- Every request should set `RequestQueueRequest::unique_key` (or rely on the API's `url`
  fallback) so a retried request can be correlated back to the original input.

```rust,no_run
use apify_client::models::RequestQueueRequest;
use apify_client::BatchAddRequestsOptions;
# use apify_client::ApifyClient;
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
let queue = client.request_queues().get_or_create(None).await?;
let queue_client = client.request_queue(&queue.id);

let requests: Vec<RequestQueueRequest> = (0..3)
    .map(|i| RequestQueueRequest {
        id: None,
        url: format!("https://example.com/{i}"),
        unique_key: Some(format!("page-{i}")),
        method: Some("GET".to_string()),
        user_data: None,
        extra: Default::default(),
    })
    .collect();

let result = queue_client
    .batch_add_requests(&requests, BatchAddRequestsOptions::default())
    .await?;
println!(
    "added {} request(s), {} unprocessed",
    result.processed_requests.len(),
    result.unprocessed_requests.len()
);
# Ok(())
# }
```

`batch_delete_requests` does **not** auto-chunk: it accepts at
most 25 requests per call, identified by `id` and/or `unique_key` (not the full
`RequestQueueRequest` shape), and returns `ApifyClientError::InvalidArgument` for a larger input.

### `RequestQueueRequest` and request-queue return types

`RequestQueueRequest` (from `apify_client::models`) is the value passed to `add_request` /
`update_request` and returned by `get_request` / inside `RequestQueueHead`. Its fields:

| Field | Type | Description |
|---|---|---|
| `id` | `Option<String>` | Request ID assigned by the API; leave `None` when adding a new request. |
| `url` | `String` | The URL to process (required). |
| `unique_key` | `Option<String>` | Dedup key (defaults to `url` server-side when omitted). |
| `method` | `Option<String>` | HTTP method (defaults to `GET`). |
| `user_data` | `Option<serde_json::Value>` | Arbitrary user data attached to the request. |
| `extra` | `Extra` | Any other fields returned by the API; use `Default::default()` when constructing. |

Construct one and add it to a queue:

```rust,no_run
use apify_client::models::RequestQueueRequest;
# use apify_client::ApifyClient;
# async fn run(client: ApifyClient) -> Result<(), Box<dyn std::error::Error>> {
let queue = client.request_queues().get_or_create(None).await?;
let queue_client = client.request_queue(&queue.id);

let request = RequestQueueRequest {
    id: None,
    url: "https://example.com/".to_string(),
    unique_key: Some("example".to_string()),
    method: Some("GET".to_string()),
    user_data: None,
    extra: Default::default(),
};
let info = queue_client.add_request(&request, false).await?;
println!("added request {}", info.request_id);

let head = queue_client.list_head(Some(10)).await?;
println!("{} request(s) at the head", head.items.len());
# Ok(())
# }
```

Relevant return-type fields:

- `RequestQueueOperationInfo`: `request_id: String`, `was_already_present: bool`,
  `was_already_handled: bool`.
- `RequestQueueHead`: `limit: i64`, `had_multiple_clients: bool`,
  `items: Vec<RequestQueueRequest>`, `extra: Extra` (any other fields returned by the API).
- `LockedRequestQueueHead` (from `list_and_lock_head`): same fields as `RequestQueueHead` plus
  `lock_secs: i64`, `queue_has_locked_requests: Option<bool>`, `client_key: Option<String>`.
- `RequestQueueRequestsPage` (from `list_requests`): `limit: i64`, `items: Vec<RequestQueueRequest>`,
  `cursor` / `next_cursor` / `exclusive_start_id` (all `Option<String>`) for pagination.
- `BatchRequestsOperationResult` (from `batch_add_requests` / `batch_delete_requests`):
  `processed_requests: Vec<ProcessedRequest>`, `unprocessed_requests: Vec<UnprocessedRequest>`.
- `RequestLockInfo` (from `prolong_request_lock`): `lock_expires_at: DateTime<Utc>`.
- `UnlockRequestsResult` (from `unlock_requests`): `unlocked_count: i64`.
- `KeyValueStoreKeysPage`: `limit: i64`, `is_truncated: bool`, `exclusive_start_key`,
  `next_exclusive_start_key` (both `Option<String>`), `items: Vec<KeyValueStoreKey>`.

## Common list container — `PaginationList<T>`

Offset/limit-paginated list methods (`list_items`, the various collection `list` methods, …)
return `PaginationList<T>`. Re-exported at the crate root (`apify_client::PaginationList`). Fields:

| Field | Type | Description |
|---|---|---|
| `total` | `i64` | Total items available across all pages. |
| `offset` | `i64` | Items skipped at the start. |
| `limit` | `i64` | Max items the API would return for this request. |
| `count` | `i64` | Entries on this page. On a page from `list_items`, the number of dataset rows the API scanned for it, or the number of items returned when that is larger: filters (`clean`, `skip_empty`, `skip_hidden`) can leave it above `items.len()`. |
| `desc` | `bool` | Whether the items are in descending order. |
| `items` | `Vec<T>` | The items of this page. |

The storage clients are also reachable from a run via `run.dataset()`,
`run.key_value_store()` and `run.request_queue()`.
