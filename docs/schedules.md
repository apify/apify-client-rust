# Schedules

Obtained via `client.schedules()` (collection) and `client.schedule(id)` (single).

## `ScheduleCollectionClient`

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `list(options)` | `ListOptions` | `PaginationList<Schedule>` | Lists schedules. |
| `iterate(options)` | `ListOptions` | `ListIterator<Schedule>` | Lazily iterates all schedules across pages (auto-pagination). |
| `create(schedule)` | `&impl Serialize` | `Schedule` | Creates a schedule. |

## `ScheduleClient`

| Method | Arguments | Returns | Description |
|---|---|---|---|
| `get()` | — | `Option<Schedule>` | Fetches the schedule. |
| `update(fields)` | `&impl Serialize` | `Schedule` | Updates the schedule. |
| `delete()` | — | `()` | Deletes the schedule. |
| `get_log()` | — | `Vec<ScheduleLogEntry>` | Fetches the schedule's invocation log, up to 1000 invocations. A `404` is an error. |

## The `Schedule` model

`Schedule` lives in `apify_client::models` (`use apify_client::models::Schedule;`). Returned by
`get`, `create`, `update` and (as `PaginationList<Schedule>`) by `list`. Unknown fields returned
by the API are preserved in `extra`.

| Field | Type | Description |
|---|---|---|
| `id` | `String` | Unique schedule ID (always present); used to build a `client.schedule(&schedule.id)` client. |
| `user_id` | `Option<String>` | ID of the user who owns the schedule. |
| `name` | `Option<String>` | Technical name of the schedule. |
| `cron_expression` | `Option<String>` | The cron expression that determines when the schedule fires. |
| `is_enabled` | `Option<bool>` | Whether the schedule is currently enabled. |
| `extra` | `Extra` | Any other fields returned by the API. |

## The `ScheduleLogEntry` model

`ScheduleLogEntry` lives in `apify_client::models` (`use apify_client::models::ScheduleLogEntry;`).
Returned by `ScheduleClient::get_log`. Unknown fields returned by the API are preserved in
`extra`.

| Field | Type | Description |
|---|---|---|
| `message` | `String` | Message of the log entry, for example `Schedule invoked`. |
| `level` | `String` | Log level of the entry, for example `INFO`. |
| `created_at` | `DateTime<Utc>` | When the entry was created. |
| `extra` | `Extra` | Any other fields returned by the API. |
