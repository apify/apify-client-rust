//! Data models for Apify API resources.
//!
//! Each resource is modelled with its most commonly used fields. No model sets
//! `deny_unknown_fields`, so a new API field never breaks deserialization. Most resource models
//! also keep unknown fields in an `extra` map.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Convenience alias for the catch-all map of unmodelled JSON fields.
pub type Extra = HashMap<String, Value>;

/// Deserializes an optional URL field the OpenAPI specification declares as `format: uri`, into
/// the WHATWG URL serialization of the value the API sent, so every Apify client returns the same
/// string for the same field.
///
/// Normalization adds a trailing slash to an empty path, lowercases and punycodes the host, drops
/// a default port, and percent-encodes unsafe characters. A value that is not a valid absolute URL
/// fails the deserialization of the whole response.
fn deserialize_normalized_url<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Option<String> = Option::deserialize(deserializer)?;
    value.map(normalize_url).transpose()
}

/// Like [`deserialize_normalized_url`], for a map whose values are URLs.
fn deserialize_normalized_url_map<'de, D>(
    deserializer: D,
) -> Result<Option<HashMap<String, String>>, D::Error>
where
    D: Deserializer<'de>,
{
    let value: Option<HashMap<String, String>> = Option::deserialize(deserializer)?;
    value
        .map(|links| {
            links
                .into_iter()
                .map(|(name, raw)| Ok((name, normalize_url(raw)?)))
                .collect()
        })
        .transpose()
}

fn normalize_url<E: serde::de::Error>(raw: String) -> Result<String, E> {
    url::Url::parse(&raw)
        .map(String::from)
        .map_err(|err| E::custom(format!("invalid URL `{raw}`: {err}")))
}

/// An Actor on the Apify platform.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Actor {
    /// Unique Actor ID.
    pub id: String,
    /// ID of the user who owns the Actor.
    #[serde(default)]
    pub user_id: Option<String>,
    /// Technical name of the Actor (used in API paths).
    #[serde(default)]
    pub name: Option<String>,
    /// Username of the Actor's owner.
    #[serde(default)]
    pub username: Option<String>,
    /// Human-readable title shown in the UI.
    #[serde(default)]
    pub title: Option<String>,
    /// Description of what the Actor does.
    #[serde(default)]
    pub description: Option<String>,
    /// Whether the Actor is publicly available in Apify Store.
    #[serde(default)]
    pub is_public: Option<bool>,
    /// Whether the Actor is listed in Apify Store. `None` if the Actor isn't listed yet or the listing is pending.
    #[serde(default)]
    pub is_listed: Option<bool>,
    /// When the Actor was last listed in Apify Store. Delisting the Actor doesn't clear it.
    #[serde(default)]
    pub listed_at: Option<DateTime<Utc>>,
    /// When the Actor was last delisted from Apify Store. Listing the Actor again doesn't clear it.
    #[serde(default)]
    pub delisted_at: Option<DateTime<Utc>>,
    /// When the Actor was created.
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    /// When the Actor was last modified.
    #[serde(default)]
    pub modified_at: Option<DateTime<Utc>>,
    /// URL for sending requests to the Actor's server (Standby mode), or `None` if the Standby
    /// mode isn't enabled. Use [`ActorClient::server`](crate::clients::actor::ActorClient::server)
    /// to send the requests.
    #[serde(default)]
    pub standby_url: Option<String>,
    /// The Standby mode configuration of the Actor, or `None` if it has none.
    #[serde(default)]
    pub actor_standby: Option<ActorStandby>,
    /// Maps build tag names (e.g. `latest`) to their build information. A tag the API reports
    /// without a build maps to `None`.
    #[serde(default)]
    pub tagged_builds: Option<HashMap<String, Option<TaggedBuildInfo>>>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// The Standby mode configuration of an Actor.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActorStandby {
    /// Whether standby mode is enabled for the Actor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_enabled: Option<bool>,
    /// Target number of concurrent HTTP requests a single run is configured to handle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desired_requests_per_actor_run: Option<i64>,
    /// Maximum number of concurrent HTTP requests that can be routed to a single run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_requests_per_actor_run: Option<i64>,
    /// In seconds, how long a run can stay idle without incoming requests before it's terminated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_timeout_secs: Option<i64>,
    /// Which build to run in standby mode. Either a build tag or a version number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// In MB, the amount of memory allocated to the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mbytes: Option<i64>,
    /// If `true`, prevents the standby mode configuration from being overridden elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disable_standby_fields_override: Option<bool>,
    /// Whether to pass the Actor's input to the standby run. If `false`, the standby runs start
    /// with no input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub should_pass_actor_input: Option<bool>,
    /// Whether each user gets their own standby runs (`SINGLE_TENANT`) or runs are shared across
    /// users (`MULTI_TENANT`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tenancy: Option<String>,
    /// Whether standby requests can be authenticated with an Apify Console session. When creating
    /// an Actor, omit this field or set it to `false`. When updating an Actor, only Apify
    /// administrators can change it; other users can only send the current value, or `false` if
    /// it's not set yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_console_auth_enabled: Option<bool>,
    /// Whether standby requests can be made without an API token. When creating an Actor, omit
    /// this field or set it to `false`. When updating an Actor, only Apify administrators can
    /// change it; other users can only send the current value, or `false` if it's not set yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_tokenless_enabled: Option<bool>,
}

/// Information about the build a tag of an Actor points to.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaggedBuildInfo {
    /// ID of the build the tag points to.
    #[serde(default)]
    pub build_id: Option<String>,
    /// Number of the build the tag points to, e.g. `0.0.2`.
    #[serde(default)]
    pub build_number: Option<String>,
    /// When the build finished.
    #[serde(default)]
    pub finished_at: Option<DateTime<Utc>>,
}

/// A single execution of an Actor (an Actor run).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActorRun {
    /// Unique run ID.
    pub id: String,
    /// ID of the Actor that produced this run.
    #[serde(default)]
    pub act_id: Option<String>,
    /// ID of the task that started this run, if any.
    #[serde(default)]
    pub actor_task_id: Option<String>,
    /// ID of the user who owns the run.
    #[serde(default)]
    pub user_id: Option<String>,
    /// Current run status, e.g. `READY`, `RUNNING`, `SUCCEEDED`, `FAILED`, `ABORTED`, `TIMED-OUT`.
    #[serde(default)]
    pub status: Option<String>,
    /// Optional human-readable status message.
    #[serde(default)]
    pub status_message: Option<String>,
    /// When the run started.
    #[serde(default)]
    pub started_at: Option<DateTime<Utc>>,
    /// When the run finished (absent while still running).
    #[serde(default)]
    pub finished_at: Option<DateTime<Utc>>,
    /// ID of the build used for the run.
    #[serde(default)]
    pub build_id: Option<String>,
    /// Default dataset ID associated with the run.
    #[serde(default)]
    pub default_dataset_id: Option<String>,
    /// Default key-value store ID associated with the run.
    #[serde(default)]
    pub default_key_value_store_id: Option<String>,
    /// Default request queue ID associated with the run.
    #[serde(default)]
    pub default_request_queue_id: Option<String>,
    /// URL of the run's container, if running. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub container_url: Option<String>,
    /// URL of the run in Apify Console. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub console_url: Option<String>,
    /// Output links of the run, generated from the output schema of the Actor build (present only
    /// if the build defines one). Each link is normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url_map")]
    pub output: Option<HashMap<String, String>>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Terminal run/build statuses, used by wait-for-finish helpers.
pub(crate) const TERMINAL_STATUSES: &[&str] =
    &["SUCCEEDED", "FAILED", "ABORTED", "TIMED-OUT", "TIMED_OUT"];

impl ActorRun {
    /// Returns `true` if the run has reached a terminal state.
    pub fn is_terminal(&self) -> bool {
        self.status
            .as_deref()
            .map(|s| TERMINAL_STATUSES.contains(&s))
            .unwrap_or(false)
    }
}

/// A build of an Actor.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    /// Unique build ID.
    pub id: String,
    /// ID of the Actor that was built.
    #[serde(default)]
    pub act_id: Option<String>,
    /// Current build status.
    #[serde(default)]
    pub status: Option<String>,
    /// When the build started.
    #[serde(default)]
    pub started_at: Option<DateTime<Utc>>,
    /// When the build finished.
    #[serde(default)]
    pub finished_at: Option<DateTime<Utc>>,
    /// Build number, e.g. `0.1.2`.
    #[serde(default)]
    pub build_number: Option<String>,
    /// Digest of the built Docker image manifest, without the `sha256:` prefix. Compare the
    /// digests of two builds to find out whether their image contents differ. `None` if the
    /// digest is not available (e.g. the build has not finished, or is older than when the API
    /// started recording it).
    #[serde(default)]
    pub image_digest: Option<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

impl Build {
    /// Returns `true` if the build has reached a terminal state.
    pub fn is_terminal(&self) -> bool {
        self.status
            .as_deref()
            .map(|s| TERMINAL_STATUSES.contains(&s))
            .unwrap_or(false)
    }
}

/// An Actor task (a saved, reusable Actor configuration).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    /// Unique task ID.
    pub id: String,
    /// ID of the Actor this task runs.
    #[serde(default)]
    pub act_id: Option<String>,
    /// ID of the user who owns the task.
    #[serde(default)]
    pub user_id: Option<String>,
    /// Technical name of the task.
    #[serde(default)]
    pub name: Option<String>,
    /// Human-readable title.
    #[serde(default)]
    pub title: Option<String>,
    /// Human-readable description shown on the task's public landing page. Required (up to 400
    /// characters), alongside `title` (3 to 63 characters), to [`publish`](crate::clients::task::TaskClient::publish)
    /// the task.
    #[serde(default)]
    pub description: Option<String>,
    /// When the task was created.
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    /// When the task was last modified.
    #[serde(default)]
    pub modified_at: Option<DateTime<Utc>>,
    /// Whether the task is published on its public landing page. Derived from
    /// `public_config.published_at`; set it via [`TaskClient::update`](crate::clients::task::TaskClient::update)
    /// (or the [`publish`](crate::clients::task::TaskClient::publish)/
    /// [`unpublish`](crate::clients::task::TaskClient::unpublish) wrappers) to change it.
    #[serde(default)]
    pub is_public: Option<bool>,
    /// The task's public landing page display configuration, or `None` if never configured.
    #[serde(default)]
    pub public_config: Option<TaskPublicConfig>,
    /// URL of the task's Actor Standby endpoint, or `None` if it has none. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub standby_url: Option<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Public-facing display configuration of a task's public landing page.
///
/// The task is published when `published_at` is set and unpublished when it is `None`.
/// `published_at` is server-controlled (read-only) - use
/// [`TaskClient::publish`](crate::clients::task::TaskClient::publish) /
/// [`TaskClient::unpublish`](crate::clients::task::TaskClient::unpublish) to change the
/// publication state.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskPublicConfig {
    /// When the task was published, or `None` if it isn't published. Read-only.
    #[serde(default)]
    pub published_at: Option<DateTime<Utc>>,
    /// Name shown by search engines. Defaults to the task title when unset.
    #[serde(default)]
    pub seo_title: Option<String>,
    /// Description shown by search engines. Defaults to the task description when unset.
    #[serde(default)]
    pub seo_description: Option<String>,
    /// Names of the task input fields displayed on the public task page.
    #[serde(default)]
    pub input_schema_fields: Option<Vec<String>>,
    /// Name of the Actor dataset schema entry whose results are displayed. `None` uses the
    /// Actor's default dataset.
    #[serde(default)]
    pub dataset_name: Option<String>,
    /// Key of the dataset view (from the Actor's dataset schema) used to display results.
    /// Required to publish the task.
    #[serde(default)]
    pub dataset_view: Option<String>,
}

/// A dataset storage.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dataset {
    /// Unique dataset ID.
    pub id: String,
    /// Technical name of the dataset, if named.
    #[serde(default)]
    pub name: Option<String>,
    /// ID of the owner.
    #[serde(default)]
    pub user_id: Option<String>,
    /// When the dataset was created.
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    /// When the dataset was last modified.
    #[serde(default)]
    pub modified_at: Option<DateTime<Utc>>,
    /// Total number of items in the dataset.
    #[serde(default)]
    pub item_count: Option<i64>,
    /// URL of the dataset in Apify Console. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub console_url: Option<String>,
    /// Public URL of the dataset items. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub items_public_url: Option<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A key-value store storage.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyValueStore {
    /// Unique store ID.
    pub id: String,
    /// Technical name of the store, if named.
    #[serde(default)]
    pub name: Option<String>,
    /// ID of the owner.
    #[serde(default)]
    pub user_id: Option<String>,
    /// When the store was created.
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    /// When the store was last modified.
    #[serde(default)]
    pub modified_at: Option<DateTime<Utc>>,
    /// URL of the store in Apify Console. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub console_url: Option<String>,
    /// Public URL of the store's key listing. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub keys_public_url: Option<String>,
    /// Public URL prefix of the store's records. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub records_public_url: Option<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Metadata about a single key in a key-value store.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyValueStoreKey {
    /// The record key.
    pub key: String,
    /// Size of the record value in bytes.
    #[serde(default)]
    pub size: Option<i64>,
    /// Public link to access this record directly. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub record_public_url: Option<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Result of listing keys in a key-value store (key-based pagination).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyValueStoreKeysPage {
    /// Maximum number of keys returned for this request.
    #[serde(default)]
    pub limit: i64,
    /// Whether there are more keys to fetch.
    #[serde(default)]
    pub is_truncated: bool,
    /// The key the listing started after.
    #[serde(default)]
    pub exclusive_start_key: Option<String>,
    /// The value to use as `exclusive_start_key` for the next page.
    #[serde(default)]
    pub next_exclusive_start_key: Option<String>,
    /// The keys of this page.
    #[serde(default)]
    pub items: Vec<KeyValueStoreKey>,
}

/// A record (key + value + content type) in a key-value store.
#[derive(Debug, Clone)]
pub struct KeyValueStoreRecord {
    /// The record key.
    pub key: String,
    /// The raw value bytes.
    pub value: Vec<u8>,
    /// The MIME content type of the value, if reported by the API.
    pub content_type: Option<String>,
}

impl KeyValueStoreRecord {
    /// Interprets the value as UTF-8 text.
    pub fn as_text(&self) -> Result<String, std::string::FromUtf8Error> {
        String::from_utf8(self.value.clone())
    }

    /// Deserializes the value as JSON into `T`.
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, serde_json::Error> {
        serde_json::from_slice(&self.value)
    }
}

/// A request queue storage.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestQueue {
    /// Unique queue ID.
    pub id: String,
    /// Technical name of the queue, if named.
    #[serde(default)]
    pub name: Option<String>,
    /// ID of the owner.
    #[serde(default)]
    pub user_id: Option<String>,
    /// When the queue was created.
    #[serde(default)]
    pub created_at: Option<DateTime<Utc>>,
    /// When the queue was last modified.
    #[serde(default)]
    pub modified_at: Option<DateTime<Utc>>,
    /// Total number of requests ever added.
    #[serde(default)]
    pub total_request_count: Option<i64>,
    /// URL of the queue in Apify Console. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub console_url: Option<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A single request stored in a request queue.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestQueueRequest {
    /// Unique request ID (assigned by the API; omit when adding a new request).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The URL to be processed.
    pub url: String,
    /// Unique key used for deduplication (defaults to `url`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique_key: Option<String>,
    /// HTTP method, defaults to `GET`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    /// Arbitrary user data attached to the request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_data: Option<Value>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Result of adding (or updating) a request in a queue.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestQueueOperationInfo {
    /// ID of the request that was added or updated.
    pub request_id: String,
    /// Whether the request was already present in the queue.
    #[serde(default)]
    pub was_already_present: bool,
    /// Whether the request had already been handled.
    #[serde(default)]
    pub was_already_handled: bool,
}

/// The head of a request queue (requests waiting to be processed).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestQueueHead {
    /// Maximum number of requests returned.
    #[serde(default)]
    pub limit: i64,
    /// Whether more than one client has accessed the queue.
    #[serde(default)]
    pub had_multiple_clients: bool,
    /// The requests at the head of the queue.
    #[serde(default)]
    pub items: Vec<RequestQueueRequest>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// The head of a request queue with a server-side lock applied (`POST .../head/lock`).
///
/// Same shape as [`RequestQueueHead`] plus the lock metadata the API returns alongside it.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockedRequestQueueHead {
    /// Maximum number of requests returned.
    #[serde(default)]
    pub limit: i64,
    /// Whether more than one client has accessed the queue.
    #[serde(default)]
    pub had_multiple_clients: bool,
    /// Number of seconds the returned requests were locked for.
    #[serde(default)]
    pub lock_secs: i64,
    /// Whether the queue has any requests locked, by this or another client.
    #[serde(default)]
    pub queue_has_locked_requests: Option<bool>,
    /// The client key the lock was acquired with.
    #[serde(default)]
    pub client_key: Option<String>,
    /// The locked requests from the head of the queue.
    #[serde(default)]
    pub items: Vec<RequestQueueRequest>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A page of requests returned by `GET /v2/request-queues/{queueId}/requests` (cursor-based
/// pagination over every request in the queue, as opposed to [`RequestQueueHead`]'s unlocked
/// peek at the head).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestQueueRequestsPage {
    /// Maximum number of requests returned for this request.
    #[serde(default)]
    pub limit: i64,
    /// ID of the last request of the previous page. Deprecated by the API in favour of `cursor`.
    #[serde(default)]
    pub exclusive_start_id: Option<String>,
    /// Cursor identifying the current page.
    #[serde(default)]
    pub cursor: Option<String>,
    /// Cursor to pass as `cursor` to fetch the next page; absent on the last page.
    #[serde(default)]
    pub next_cursor: Option<String>,
    /// The requests of this page.
    #[serde(default)]
    pub items: Vec<RequestQueueRequest>,
}

/// Result of prolonging a request's lock (`PUT .../requests/{requestId}/lock`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestLockInfo {
    /// When the (prolonged) lock expires.
    pub lock_expires_at: DateTime<Utc>,
}

/// Result of `POST /v2/request-queues/{queueId}/requests/unlock`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnlockRequestsResult {
    /// Number of requests that were unlocked.
    pub unlocked_count: i64,
}

/// A request successfully processed by a request-queue batch add or batch delete operation.
///
/// The populated fields depend on the operation: a batch **add** always sets `unique_key`,
/// `request_id`, `was_already_present` and `was_already_handled` (the API's `AddedRequest`); a
/// batch **delete** sets `id` and/or `unique_key`, whichever the request was identified by (the
/// API's `DeletedRequest`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessedRequest {
    /// The request's ID, when the operation identifies requests by ID (batch delete).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The request's unique key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique_key: Option<String>,
    /// The request's ID, as returned by a batch **add**.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    /// Whether the request was already present in the queue (batch add only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was_already_present: Option<bool>,
    /// Whether the request had already been handled (batch add only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was_already_handled: Option<bool>,
}

/// A request that a request-queue batch add operation did not process (typically due to rate
/// limiting), and which [`crate::clients::request_queue::RequestQueueClient::batch_add_requests`]
/// retries automatically.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnprocessedRequest {
    /// The request's unique key.
    pub unique_key: String,
    /// The request's URL.
    pub url: String,
    /// The request's HTTP method.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
}

/// Result of a request-queue batch add or batch delete operation.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchRequestsOperationResult {
    /// Requests that were successfully processed.
    #[serde(default)]
    pub processed_requests: Vec<ProcessedRequest>,
    /// Requests that were not processed and can be retried.
    #[serde(default)]
    pub unprocessed_requests: Vec<UnprocessedRequest>,
}

/// A schedule that triggers Actor or task runs on a cron expression.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    /// Unique schedule ID.
    pub id: String,
    /// ID of the owner.
    #[serde(default)]
    pub user_id: Option<String>,
    /// Technical name of the schedule.
    #[serde(default)]
    pub name: Option<String>,
    /// The cron expression that determines when the schedule fires.
    #[serde(default)]
    pub cron_expression: Option<String>,
    /// Whether the schedule is currently enabled.
    #[serde(default)]
    pub is_enabled: Option<bool>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// One entry of a schedule's invocation log.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleLogEntry {
    /// Message of the log entry, for example `Schedule invoked`.
    pub message: String,
    /// Log level of the entry, for example `INFO`.
    pub level: String,
    /// When the entry was created.
    pub created_at: DateTime<Utc>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A webhook that notifies an external URL on Actor events.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Webhook {
    /// Unique webhook ID.
    pub id: String,
    /// ID of the owner.
    #[serde(default)]
    pub user_id: Option<String>,
    /// The URL that receives the webhook POST request. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub request_url: Option<String>,
    /// Event types that trigger this webhook.
    #[serde(default)]
    pub event_types: Vec<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A single dispatch (invocation) of a webhook.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookDispatch {
    /// Unique dispatch ID.
    pub id: String,
    /// ID of the webhook that produced this dispatch.
    #[serde(default)]
    pub webhook_id: Option<String>,
    /// A summary of the webhook as it was when the dispatch was made, or `None` if the webhook has
    /// since been deleted.
    #[serde(default)]
    pub webhook: Option<WebhookDispatchWebhookSummary>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// The webhook of a [`WebhookDispatch`], as it was when the dispatch was made.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebhookDispatchWebhookSummary {
    /// The URL that received the webhook POST request. Normalized to its WHATWG URL
    /// serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub request_url: Option<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Account information about a user.
///
/// The API answers with one of three shapes, and every field is optional so that all of them
/// deserialize: the private account details, the public profile, or, for a request authenticated
/// with a proxy password (`PROXY_PASSWORD` or `ACTOR_RUN_PROXY_PASSWORD`), only the reduced data
/// Apify Proxy reads (`plan.availableProxyGroups`, `effectivePlatformFeatures`, and `isPaying`,
/// found in `extra`).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    /// Unique user ID. Absent from the public profile and the reduced proxy data.
    #[serde(default)]
    pub id: Option<String>,
    /// Username. Absent from the reduced proxy data.
    #[serde(default)]
    pub username: Option<String>,
    /// The user's public profile.
    #[serde(default)]
    pub profile: Option<UserProfile>,
    /// Any other fields returned by the API (public, private, or reduced depending on the call).
    #[serde(flatten)]
    pub extra: Extra,
}

/// The public profile of a [`User`].
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    /// The user's display name.
    #[serde(default)]
    pub name: Option<String>,
    /// URL of the user's picture. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub picture_url: Option<String>,
    /// URL of the user's website. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub website_url: Option<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A single Actor entry as returned by the Apify Store listing.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActorStoreListItem {
    /// Unique Actor ID.
    pub id: String,
    /// Technical name of the Actor.
    #[serde(default)]
    pub name: Option<String>,
    /// Username of the Actor's owner.
    #[serde(default)]
    pub username: Option<String>,
    /// Human-readable title.
    #[serde(default)]
    pub title: Option<String>,
    /// URL of the Actor's page. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub url: Option<String>,
    /// URL of the owner's picture. Normalized to its WHATWG URL serialization.
    #[serde(default, deserialize_with = "deserialize_normalized_url")]
    pub user_picture_url: Option<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// An Actor version.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActorVersion {
    /// The version number, e.g. `0.1`.
    pub version_number: String,
    /// The source type of the version, e.g. `SOURCE_FILES`, `GIT_REPO`, `TARBALL`, `GITHUB_GIST`.
    #[serde(default)]
    pub source_type: Option<String>,
    /// The Actor's directory inside the uploaded source, as a path relative to the upload root
    /// with `/` separators, e.g. `actors/typescript-actor`. Applies to the `SOURCE_FILES` and
    /// `TARBALL` source types. `None` when the upload root is the Actor's directory. On a
    /// `TARBALL` version, only users with write access to the Actor get it. It has 1 to 255
    /// characters, with no leading, trailing, or repeated `/` and no `.` or `..` segments.
    ///
    /// When updating a version, an update that sends `sourceType`, `sourceFiles`, or `tarballUrl`
    /// without `actorPath` removes the stored one, so send it again with every upload. An update
    /// of other fields, such as `envVars` or `buildTag`, keeps it. `None` is not sent: to remove
    /// the stored path, send `"actorPath": null` in a JSON update body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor_path: Option<String>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

/// An environment variable attached to an Actor version.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActorEnvVar {
    /// The environment variable name.
    pub name: String,
    /// The value (may be omitted for secret variables in responses).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// Whether the variable is a secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_secret: Option<bool>,
    /// Any other fields returned by the API.
    #[serde(flatten)]
    pub extra: Extra,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actor_deserializes_the_store_listing_state() {
        let actor: Actor = serde_json::from_value(serde_json::json!({
            "id": "actor",
            "isListed": true,
            "listedAt": "2026-03-02T10:15:00.000Z",
            "delistedAt": null
        }))
        .unwrap();
        assert_eq!(actor.is_listed, Some(true));
        assert_eq!(
            actor.listed_at.map(|at| at.to_rfc3339()).as_deref(),
            Some("2026-03-02T10:15:00+00:00")
        );
        assert!(actor.delisted_at.is_none());
        assert!(actor.extra.is_empty());
    }

    #[test]
    fn url_fields_are_normalized_to_the_whatwg_serialization() {
        let run: ActorRun = serde_json::from_value(serde_json::json!({
            "id": "run",
            "containerUrl": "HTTPS://Run-1.Example.COM:443"
        }))
        .unwrap();
        assert_eq!(
            run.container_url.as_deref(),
            Some("https://run-1.example.com/")
        );

        let webhook: Webhook = serde_json::from_value(serde_json::json!({
            "id": "hook",
            "requestUrl": "https://example.com/a b?q=1"
        }))
        .unwrap();
        assert_eq!(
            webhook.request_url.as_deref(),
            Some("https://example.com/a%20b?q=1")
        );
    }

    #[test]
    fn every_url_field_of_the_models_is_normalized() {
        let url = "HTTP://Example.COM:80";
        let normalized = "http://example.com/";

        let run: ActorRun = serde_json::from_value(serde_json::json!({
            "id": "r", "consoleUrl": url, "output": { "results": url }
        }))
        .unwrap();
        assert_eq!(run.console_url.as_deref(), Some(normalized));
        assert_eq!(run.output.unwrap()["results"], normalized);

        let task: Task =
            serde_json::from_value(serde_json::json!({ "id": "t", "standbyUrl": url })).unwrap();
        assert_eq!(task.standby_url.as_deref(), Some(normalized));

        let dataset: Dataset = serde_json::from_value(serde_json::json!({
            "id": "d", "consoleUrl": url, "itemsPublicUrl": url
        }))
        .unwrap();
        assert_eq!(dataset.console_url.as_deref(), Some(normalized));
        assert_eq!(dataset.items_public_url.as_deref(), Some(normalized));

        let store: KeyValueStore = serde_json::from_value(serde_json::json!({
            "id": "s", "consoleUrl": url, "keysPublicUrl": url, "recordsPublicUrl": url
        }))
        .unwrap();
        assert_eq!(store.console_url.as_deref(), Some(normalized));
        assert_eq!(store.keys_public_url.as_deref(), Some(normalized));
        assert_eq!(store.records_public_url.as_deref(), Some(normalized));

        let key: KeyValueStoreKey =
            serde_json::from_value(serde_json::json!({ "key": "k", "recordPublicUrl": url }))
                .unwrap();
        assert_eq!(key.record_public_url.as_deref(), Some(normalized));

        let queue: RequestQueue =
            serde_json::from_value(serde_json::json!({ "id": "q", "consoleUrl": url })).unwrap();
        assert_eq!(queue.console_url.as_deref(), Some(normalized));

        let actor: ActorStoreListItem = serde_json::from_value(serde_json::json!({
            "id": "a", "url": url, "userPictureUrl": url
        }))
        .unwrap();
        assert_eq!(actor.url.as_deref(), Some(normalized));
        assert_eq!(actor.user_picture_url.as_deref(), Some(normalized));

        let user: User = serde_json::from_value(serde_json::json!({
            "id": "u", "profile": { "pictureUrl": url, "websiteUrl": url, "bio": "hi" }
        }))
        .unwrap();
        let profile = user.profile.unwrap();
        assert_eq!(profile.picture_url.as_deref(), Some(normalized));
        assert_eq!(profile.website_url.as_deref(), Some(normalized));
        assert_eq!(profile.extra["bio"], "hi");

        let dispatch: WebhookDispatch = serde_json::from_value(serde_json::json!({
            "id": "w", "webhook": { "requestUrl": url }
        }))
        .unwrap();
        assert_eq!(
            dispatch.webhook.unwrap().request_url.as_deref(),
            Some(normalized)
        );
    }

    #[test]
    fn null_and_missing_url_fields_stay_none() {
        let run: ActorRun = serde_json::from_value(serde_json::json!({
            "id": "run",
            "containerUrl": null
        }))
        .unwrap();
        assert_eq!(run.container_url, None);

        let webhook: Webhook = serde_json::from_value(serde_json::json!({ "id": "hook" })).unwrap();
        assert_eq!(webhook.request_url, None);
    }

    #[test]
    fn an_invalid_url_fails_the_deserialization() {
        let result: Result<Webhook, _> = serde_json::from_value(serde_json::json!({
            "id": "hook",
            "requestUrl": "not a url"
        }));
        assert!(result.is_err());
    }
}
