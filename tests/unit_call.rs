//! Offline unit tests for `call`, the retry of non-idempotent starts, the polling timeouts, the
//! `WaitForResources` limits and the log redirection.
//!
//! These use scripted [`HttpBackend`]s and require no network access or `APIFY_TOKEN`.

mod common;

use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use apify_client::clients::actor::WaitForResources;
use apify_client::http_client::{
    HttpBackend, HttpMethod, HttpRequest, HttpResponse, StreamingHttpResponse,
};
use apify_client::timeouts::NO_TIMEOUT;
use apify_client::{
    ActorBuildOptions, ActorCallOptions, ActorStartOptions, ApifyClient, ApifyClientError,
    LogRedirect, StreamedLogOptions, TaskCallOptions, TaskStartOptions, Timeout,
};
use async_trait::async_trait;
use chrono::Utc;
use common::mock_backend::{client_with, MockBackend, MockOutcome};
use futures_util::{Stream, StreamExt};
use serde_json::{json, Value};

const RUN_READY: &str = r#"{"data":{"id":"r1","actId":"a1","status":"READY"}}"#;
const RUN_DONE: &str = r#"{"data":{"id":"r1","actId":"a1","status":"SUCCEEDED"}}"#;

fn ok(body: &str) -> MockOutcome {
    MockOutcome::Status(200, body.as_bytes().to_vec())
}

fn call_options(wait_secs: Option<i64>) -> ActorCallOptions {
    ActorCallOptions {
        wait_secs,
        log: LogRedirect::Disabled,
        ..Default::default()
    }
}

fn task_call_options(wait_secs: Option<i64>) -> TaskCallOptions {
    TaskCallOptions {
        wait_secs,
        log: LogRedirect::Disabled,
        ..Default::default()
    }
}

/// The chunks of one log stream, ending with an error if the last one is, and whether the stream
/// then stalls instead of ending.
type ScriptedStream = (Vec<Result<Vec<u8>, ApifyClientError>>, bool);

type Route = dyn Fn(&HttpRequest, usize) -> Result<HttpResponse, ApifyClientError> + Send + Sync;

/// A backend that answers by request, and records every request.
struct RouteBackend {
    requests: Mutex<Vec<HttpRequest>>,
    route: Box<Route>,
    /// Makes every log stream deliver its first line and then fail, and raises the flag.
    failing_log_stream: Option<Arc<AtomicBool>>,
    /// The chunks of the next log streams, in order. Once they are used up, the route answers.
    scripted_log_streams: Mutex<Vec<ScriptedStream>>,
}

impl std::fmt::Debug for RouteBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RouteBackend")
    }
}

impl RouteBackend {
    fn new(
        route: impl Fn(&HttpRequest, usize) -> Result<HttpResponse, ApifyClientError>
            + Send
            + Sync
            + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            route: Box::new(route),
            failing_log_stream: None,
            scripted_log_streams: Mutex::new(Vec::new()),
        })
    }

    fn with_scripted_log_streams(
        streams: Vec<ScriptedStream>,
        route: impl Fn(&HttpRequest, usize) -> Result<HttpResponse, ApifyClientError>
            + Send
            + Sync
            + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            route: Box::new(route),
            failing_log_stream: None,
            scripted_log_streams: Mutex::new(streams),
        })
    }

    fn with_failing_log_stream(
        stream_failed: Arc<AtomicBool>,
        route: impl Fn(&HttpRequest, usize) -> Result<HttpResponse, ApifyClientError>
            + Send
            + Sync
            + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            requests: Mutex::new(Vec::new()),
            route: Box::new(route),
            failing_log_stream: Some(stream_failed),
            scripted_log_streams: Mutex::new(Vec::new()),
        })
    }

    fn requests(&self) -> Vec<HttpRequest> {
        self.requests.lock().unwrap().clone()
    }

    fn count(&self, method: HttpMethod, url_part: &str) -> usize {
        self.requests()
            .iter()
            .filter(|r| r.method == method && r.url.contains(url_part))
            .count()
    }
}

#[async_trait]
impl HttpBackend for RouteBackend {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, ApifyClientError> {
        let index = {
            let mut requests = self.requests.lock().unwrap();
            requests.push(request.clone());
            requests.len() - 1
        };
        (self.route)(&request, index)
    }

    async fn send_streaming(
        &self,
        request: HttpRequest,
    ) -> Result<StreamingHttpResponse, ApifyClientError> {
        if request.url.contains("stream=1") {
            let scripted = {
                let mut streams = self.scripted_log_streams.lock().unwrap();
                (!streams.is_empty()).then(|| streams.remove(0))
            };
            if let Some((chunks, stalls)) = scripted {
                self.requests.lock().unwrap().push(request);
                let chunks = futures_util::stream::iter(chunks);
                let body: Pin<Box<dyn Stream<Item = _> + Send>> = if stalls {
                    Box::pin(chunks.chain(futures_util::stream::pending()))
                } else {
                    Box::pin(chunks)
                };
                return Ok(StreamingHttpResponse {
                    status: 200,
                    headers: Default::default(),
                    body,
                });
            }
        }
        let failing = self
            .failing_log_stream
            .as_ref()
            .filter(|_| request.url.contains("stream=1"));
        let Some(stream_failed) = failing else {
            let response = self.send(request).await?;
            return Ok(StreamingHttpResponse {
                status: response.status,
                headers: response.headers,
                body: Box::pin(futures_util::stream::once(async move { Ok(response.body) })),
            });
        };
        self.requests.lock().unwrap().push(request);
        stream_failed.store(true, Ordering::SeqCst);
        let chunks: Vec<Result<Vec<u8>, ApifyClientError>> = vec![
            Ok(b"2024-01-01T00:00:00.000Z first\n".to_vec()),
            Err(ApifyClientError::InvalidResponse(
                "the stream broke".to_string(),
            )),
        ];
        Ok(StreamingHttpResponse {
            status: 200,
            headers: Default::default(),
            body: Box::pin(futures_util::stream::iter(chunks)),
        })
    }
}

fn response(status: u16, body: &str) -> Result<HttpResponse, ApifyClientError> {
    Ok(HttpResponse {
        status,
        headers: Default::default(),
        body: body.as_bytes().to_vec(),
    })
}

fn client_on(backend: Arc<RouteBackend>, max_retries: u32) -> ApifyClient {
    ApifyClient::builder()
        .token("test-token")
        .max_retries(max_retries)
        .min_delay_between_retries(Duration::from_millis(1))
        .timeout_medium(Duration::from_secs(1))
        .http_backend(backend)
        .build()
}

/// A start the API holds for longer than the `Medium` tier must not be aborted and retried by
/// `call`: that would POST a second run. The start has no timeout, so the POST happens once.
#[tokio::test]
async fn call_does_not_abort_and_retry_a_slow_start() {
    let backend = RouteBackend::new(|request, _| {
        if request.method == HttpMethod::Post {
            // The API holds the start for longer than the tier the client would give it.
            if request.timeout < Duration::from_millis(1500) {
                return Err(ApifyClientError::Timeout);
            }
            return response(201, RUN_READY);
        }
        response(200, RUN_DONE)
    });
    let client = client_on(backend.clone(), 3);

    let run = client
        .actor("a")
        .call::<Value>(None, call_options(None))
        .await
        .unwrap();
    assert_eq!(run.status.as_deref(), Some("SUCCEEDED"));
    assert_eq!(backend.count(HttpMethod::Post, "/runs"), 1);

    let run = client
        .task("t")
        .call::<Value>(None, task_call_options(None))
        .await
        .unwrap();
    assert_eq!(run.status.as_deref(), Some("SUCCEEDED"));
    assert_eq!(backend.count(HttpMethod::Post, "/runs"), 2);
}

#[tokio::test]
async fn call_starts_without_a_timeout_and_polls_as_wait_secs_asks() {
    let backend = MockBackend::new(vec![ok(RUN_READY), ok(RUN_DONE)]);
    let client = client_with(backend.clone(), 0);
    client
        .actor("a")
        .call::<Value>(None, call_options(None))
        .await
        .unwrap();
    assert_eq!(backend.timeouts(), vec![NO_TIMEOUT, NO_TIMEOUT]);

    // A bounded wait gives each poll the `Medium` tier plus the hold it asks the API for, so a
    // stalled connection cannot outlast the budget.
    let backend = MockBackend::new(vec![ok(RUN_READY), ok(RUN_DONE)]);
    let client = client_with(backend.clone(), 0);
    client
        .actor("a")
        .call_raw(b"{}", call_options(Some(10)))
        .await
        .unwrap();
    let timeouts = backend.timeouts();
    assert_eq!(timeouts[0], NO_TIMEOUT);
    assert!(
        timeouts[1] > Duration::from_secs(30) && timeouts[1] <= Duration::from_secs(40),
        "{timeouts:?}"
    );
}

/// A timeout set on the client applies to the start and to every poll.
#[tokio::test]
async fn call_applies_the_timeout_of_the_client_to_the_start_and_the_polls() {
    let backend = MockBackend::new(vec![
        ok(RUN_READY),
        ok(RUN_DONE),
        ok(RUN_READY),
        ok(RUN_DONE),
    ]);
    let client = client_with(backend.clone(), 0);
    let seven = Timeout::Custom(Duration::from_secs(7));
    client
        .actor("a")
        .with_timeout(seven)
        .call::<Value>(None, call_options(None))
        .await
        .unwrap();
    client
        .task("t")
        .with_timeout(seven)
        .call::<Value>(None, task_call_options(Some(5)))
        .await
        .unwrap();
    assert_eq!(backend.timeouts(), vec![Duration::from_secs(7); 4]);
}

/// A start or a build that timed out may have reached the API, so it is not retried.
#[tokio::test]
async fn a_start_or_build_that_times_out_is_not_retried() {
    let backend = MockBackend::new(vec![MockOutcome::Timeout]);
    let client = client_with(backend.clone(), 3);
    let wait = ActorStartOptions {
        wait_for_finish: Some(2),
        ..Default::default()
    };

    let result = client.actor("a").start::<Value>(None, wait.clone()).await;
    assert!(matches!(result, Err(ApifyClientError::Timeout)));
    assert_eq!(backend.call_count(), 1);

    let result = client.actor("a").start_raw(b"{}", wait).await;
    assert!(matches!(result, Err(ApifyClientError::Timeout)));
    assert_eq!(backend.call_count(), 2);

    let result = client
        .actor("a")
        .build(
            "0.1",
            ActorBuildOptions {
                wait_for_finish: Some(2),
                ..Default::default()
            },
        )
        .await;
    assert!(matches!(result, Err(ApifyClientError::Timeout)));
    assert_eq!(backend.call_count(), 3);

    let result = client
        .task("t")
        .start::<Value>(None, TaskStartOptions::default())
        .await;
    assert!(matches!(result, Err(ApifyClientError::Timeout)));
    assert_eq!(backend.call_count(), 4);

    // Other errors are still retried.
    let backend = MockBackend::new(vec![MockOutcome::NetworkError]);
    let client = client_with(backend.clone(), 2);
    assert!(client
        .actor("a")
        .start::<Value>(None, Default::default())
        .await
        .is_err());
    assert_eq!(backend.call_count(), 3);
}

/// A task start takes neither `contentType` nor `forcePermissionLevel`.
#[tokio::test]
async fn a_task_start_sends_only_the_parameters_the_endpoint_documents() {
    let backend = MockBackend::new(vec![ok(RUN_READY)]);
    let client = client_with(backend.clone(), 0);
    client
        .task("t")
        .start::<Value>(
            Some(&json!({})),
            TaskStartOptions {
                build: Some("beta".to_string()),
                memory_mbytes: Some(512),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let url = backend.last_url().unwrap();
    assert!(
        url.contains("build=beta") && url.contains("memory=512"),
        "{url}"
    );
    assert!(!url.contains("forcePermissionLevel"), "{url}");
}

#[tokio::test]
async fn get_request_sends_no_client_key() {
    let backend = MockBackend::new(vec![ok(r#"{"data":{"id":"x","url":"u"}}"#)]);
    let client = client_with(backend.clone(), 0);
    client
        .request_queue("q")
        .with_client_key("key")
        .get_request("x")
        .await
        .unwrap();
    assert!(!backend.last_url().unwrap().contains("clientKey"));
}

#[tokio::test(start_paused = true)]
async fn wait_for_resources_accepts_an_unbounded_wait_and_rejects_nan() {
    let limit = MockOutcome::Status(
        402,
        br#"{"error":{"type":"actor-memory-limit-exceeded","message":"m"}}"#.to_vec(),
    );
    for secs in [f64::INFINITY, 1e30, f64::MAX] {
        let backend = MockBackend::new(vec![limit.clone(), ok(RUN_READY)]);
        let client = client_with(backend.clone(), 0);
        client
            .actor("a")
            .start::<Value>(
                None,
                ActorStartOptions {
                    wait_for_resources: Some(WaitForResources::ForSecs(secs)),
                    ..Default::default()
                },
            )
            .await
            .unwrap_or_else(|e| panic!("{secs}: {e}"));
        assert_eq!(backend.call_count(), 2);
    }

    let backend = MockBackend::new(vec![ok(RUN_READY)]);
    let client = client_with(backend.clone(), 0);
    let result = client
        .actor("a")
        .start::<Value>(
            None,
            ActorStartOptions {
                wait_for_resources: Some(WaitForResources::ForSecs(f64::NAN)),
                ..Default::default()
            },
        )
        .await;
    assert!(matches!(result, Err(ApifyClientError::InvalidArgument(_))));
    assert_eq!(backend.call_count(), 0);
}

const LOG: &str = "2024-01-01T00:00:00.000Z first\n  trace\n2024-01-01T00:00:01.000Z second\n";

/// Serves a run, its Actor and its log. The first `empty_streams` log streams are empty, like the
/// log of a run that has not logged yet.
fn log_backend(empty_streams: usize) -> Arc<RouteBackend> {
    let streams = Arc::new(Mutex::new(0usize));
    RouteBackend::new(move |request, _| {
        let url = &request.url;
        if url.contains("/log") {
            if url.contains("stream=1") {
                let mut seen = streams.lock().unwrap();
                *seen += 1;
                return response(200, if *seen <= empty_streams { "" } else { LOG });
            }
            return response(200, LOG);
        }
        if url.contains("/actors/a1") {
            return response(200, r#"{"data":{"id":"a1","name":"my-actor"}}"#);
        }
        if request.method == HttpMethod::Post {
            return response(201, RUN_READY);
        }
        response(200, RUN_DONE)
    })
}

fn collecting_sink() -> (Arc<Mutex<Vec<String>>>, LogRedirect) {
    let messages = Arc::new(Mutex::new(Vec::new()));
    let sink = messages.clone();
    let redirect =
        LogRedirect::to_sink(move |line: &str| sink.lock().unwrap().push(line.to_string()));
    (messages, redirect)
}

#[tokio::test]
async fn a_streamed_log_redirects_the_messages_of_the_log_to_the_sink() {
    let backend = log_backend(0);
    let client = client_on(backend.clone(), 0);
    let (messages, to_log) = collecting_sink();
    let mut streamed = client
        .run("r1")
        .get_streamed_log(StreamedLogOptions {
            to_log,
            since: None,
        })
        .await
        .unwrap()
        .expect("a streamed log");
    streamed.start().unwrap();
    assert!(streamed.start().is_err(), "already started");
    tokio::time::sleep(Duration::from_millis(100)).await;
    streamed.stop().await.unwrap();
    assert!(streamed.stop().await.is_err(), "not started");

    assert_eq!(
        *messages.lock().unwrap(),
        vec![
            "2024-01-01T00:00:00.000Z first\n  trace".to_string(),
            "2024-01-01T00:00:01.000Z second".to_string()
        ]
    );
    // A custom sink needs no names, so neither the run nor its Actor is requested.
    assert_eq!(backend.count(HttpMethod::Get, "/actors/"), 0);
    assert!(backend
        .requests()
        .iter()
        .any(|r| r.url.contains("/actor-runs/r1/log?stream=1&raw=1")));
}

/// The default redirection names the messages after the Actor and the run.
#[tokio::test]
async fn the_default_redirection_prefixes_the_messages_with_the_actor_and_the_run() {
    let client = client_on(log_backend(0), 0);
    let streamed = client
        .run("r1")
        .get_streamed_log(Default::default())
        .await
        .unwrap()
        .expect("a streamed log");
    assert!(
        format!("{streamed:?}").contains("my-actor runId:r1 -> "),
        "{streamed:?}"
    );

    let disabled = client
        .run("r1")
        .get_streamed_log(StreamedLogOptions {
            to_log: LogRedirect::Disabled,
            since: None,
        })
        .await
        .unwrap();
    assert!(disabled.is_none());
}

/// The log of a run that has not logged yet is an empty stream, which is reopened until the first
/// bytes arrive.
#[tokio::test(start_paused = true)]
async fn an_empty_log_stream_is_reopened() {
    let backend = log_backend(2);
    let client = client_on(backend.clone(), 0);
    let (messages, to_log) = collecting_sink();
    let mut streamed = client
        .run("r1")
        .get_streamed_log(StreamedLogOptions {
            to_log,
            since: None,
        })
        .await
        .unwrap()
        .unwrap();
    streamed.start().unwrap();
    tokio::time::sleep(Duration::from_secs(10)).await;
    streamed.stop().await.unwrap();

    let streams = backend.count(HttpMethod::Get, "stream=1");
    assert_eq!(streams, 3);
    assert_eq!(messages.lock().unwrap().len(), 2);
}

/// Stopping before the stream delivered anything reads the whole log in one request.
#[tokio::test(start_paused = true)]
async fn stopping_before_the_first_bytes_reads_the_whole_log() {
    let backend = log_backend(usize::MAX);
    let client = client_on(backend.clone(), 0);
    let (messages, to_log) = collecting_sink();
    let mut streamed = client
        .run("r1")
        .get_streamed_log(StreamedLogOptions {
            to_log,
            since: None,
        })
        .await
        .unwrap()
        .unwrap();
    streamed.start().unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(messages.lock().unwrap().is_empty());
    streamed.stop().await.unwrap();
    assert_eq!(messages.lock().unwrap().len(), 2);
    assert!(backend
        .requests()
        .iter()
        .any(|r| r.url.contains("/log?raw=1") && !r.url.contains("stream=1")));
}

#[tokio::test]
async fn since_drops_the_messages_stamped_before_it() {
    let client = client_on(log_backend(0), 0);
    let (messages, to_log) = collecting_sink();
    let mut streamed = client
        .run("r1")
        .get_streamed_log(StreamedLogOptions {
            to_log,
            since: Some(Utc::now()),
        })
        .await
        .unwrap()
        .unwrap();
    streamed.start().unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    streamed.stop().await.unwrap();
    assert!(messages.lock().unwrap().is_empty());
}

#[tokio::test]
async fn call_redirects_the_log_of_the_run_to_the_sink() {
    let backend = log_backend(0);
    let client = client_on(backend.clone(), 0);
    let (messages, log) = collecting_sink();
    let run = client
        .actor("a1")
        .call::<Value>(
            None,
            ActorCallOptions {
                log,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(run.status.as_deref(), Some("SUCCEEDED"));
    assert_eq!(messages.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_streamed_log_of_a_missing_run_is_none() {
    let backend = MockBackend::new(vec![MockOutcome::Status(
        404,
        br#"{"error":{"type":"record-not-found","message":"m"}}"#.to_vec(),
    )]);
    let client = client_with(backend, 0);
    assert!(client
        .run("r1")
        .get_streamed_log(Default::default())
        .await
        .unwrap()
        .is_none());
}

/// A run that stays unfinished until the log stream was opened (and has failed).
fn run_finishing_after(
    stream_failed: Arc<AtomicBool>,
) -> impl Fn(&HttpRequest, usize) -> Result<HttpResponse, ApifyClientError> {
    move |request, _| {
        if request.method == HttpMethod::Post {
            return response(201, RUN_READY);
        }
        if stream_failed.load(Ordering::SeqCst) {
            response(200, RUN_DONE)
        } else {
            response(200, RUN_READY)
        }
    }
}

/// A redirection that ends on a stream error reports it from `stop()`, after it passed on the
/// messages it had. `call` does not fail because of it, and tells the sink.
#[tokio::test]
async fn a_failing_log_stream_is_reported_by_stop_and_does_not_fail_call() {
    let stream_failed = Arc::new(AtomicBool::new(false));
    let backend = RouteBackend::with_failing_log_stream(
        stream_failed.clone(),
        run_finishing_after(stream_failed.clone()),
    );
    let client = client_on(backend.clone(), 0);
    let (messages, to_log) = collecting_sink();
    let mut streamed = client
        .run("r1")
        .get_streamed_log(StreamedLogOptions {
            to_log,
            since: None,
        })
        .await
        .unwrap()
        .unwrap();
    streamed.start().unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let error = streamed.stop().await.expect_err("the stream broke");
    assert!(
        matches!(error, ApifyClientError::InvalidResponse(_)),
        "{error:?}"
    );
    assert_eq!(
        *messages.lock().unwrap(),
        vec!["2024-01-01T00:00:00.000Z first".to_string()]
    );

    stream_failed.store(false, Ordering::SeqCst);
    let streams_before = backend.count(HttpMethod::Get, "stream=1");
    let (messages, log) = collecting_sink();
    // Bounded, so that a call that never opens the log stream fails here instead of polling on.
    let run = tokio::time::timeout(
        Duration::from_secs(10),
        client.actor("a1").call::<Value>(
            None,
            ActorCallOptions {
                log,
                ..Default::default()
            },
        ),
    )
    .await
    .expect("the call finishes once the log stream has failed")
    .expect("a failing redirection does not fail the call");
    assert_eq!(run.status.as_deref(), Some("SUCCEEDED"));
    assert_eq!(
        backend.count(HttpMethod::Get, "stream=1"),
        streams_before + 1
    );
    assert_eq!(
        *messages.lock().unwrap(),
        vec![
            "2024-01-01T00:00:00.000Z first".to_string(),
            "Log redirection stopped due to error: Invalid response: the stream broke".to_string()
        ]
    );
}

/// A task call redirects the log of the run like an Actor call does.
#[tokio::test]
async fn a_task_call_redirects_the_log_of_the_run_to_the_sink() {
    let backend = log_backend(0);
    let client = client_on(backend.clone(), 0);
    let (messages, log) = collecting_sink();
    let run = client
        .task("t")
        .call::<Value>(
            None,
            TaskCallOptions {
                start: TaskStartOptions::default(),
                log,
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(run.status.as_deref(), Some("SUCCEEDED"));
    assert_eq!(
        *messages.lock().unwrap(),
        vec![
            "2024-01-01T00:00:00.000Z first\n  trace".to_string(),
            "2024-01-01T00:00:01.000Z second".to_string()
        ]
    );
}

/// The log goes to the standard output by default, which costs a request for the run and one
/// for its Actor; `LogRedirect::Disabled` makes none of them.
#[tokio::test]
async fn a_task_call_redirects_by_default_and_not_when_disabled() {
    let backend = log_backend(0);
    let client = client_on(backend.clone(), 0);
    client
        .task("t")
        .call::<Value>(None, TaskCallOptions::default())
        .await
        .unwrap();
    // The run finishes at once, so the log is read in one request or streamed.
    assert!(backend.count(HttpMethod::Get, "/log") >= 1);
    assert_eq!(backend.count(HttpMethod::Get, "/actors/a1"), 1);

    let backend = log_backend(0);
    let client = client_on(backend.clone(), 0);
    client
        .task("t")
        .call::<Value>(None, task_call_options(None))
        .await
        .unwrap();
    assert_eq!(backend.count(HttpMethod::Get, "/log"), 0);
}

/// A redirection that cannot be set up does not fail the call: the run is waited for without it.
#[tokio::test]
async fn a_task_call_still_returns_the_run_when_the_redirection_cannot_be_set_up() {
    let backend = RouteBackend::new(|request, _| {
        if request.method == HttpMethod::Post {
            return response(201, RUN_READY);
        }
        if request.url.contains("/actor-runs/r1") && !request.url.contains("/log") {
            // The default redirection fetches the run once to name its messages, and so does
            // the wait.
            return response(200, RUN_DONE);
        }
        response(500, r#"{"error":{"message":"down"}}"#)
    });
    let client = client_on(backend, 0);
    let run = client
        .task("t")
        .call::<Value>(None, TaskCallOptions::default())
        .await
        .unwrap();
    assert_eq!(run.status.as_deref(), Some("SUCCEEDED"));
}

fn timestamp(text: &str) -> chrono::DateTime<Utc> {
    chrono::DateTime::parse_from_rfc3339(text)
        .unwrap()
        .with_timezone(&Utc)
}

/// A log stream that is cut off while the run goes on is reopened. The API replays the whole log,
/// and the messages that were already redirected are not redirected again.
#[tokio::test(start_paused = true)]
async fn a_broken_log_stream_is_reopened_and_resumes_after_the_last_redirected_message() {
    let broken = vec![
        Ok(b"2024-01-01T00:00:00.000Z first\n  trace\n2024-01-01T00:00:01.000Z sec".to_vec()),
        Err(ApifyClientError::Http("connection reset".to_string())),
    ];
    // The reopened stream carries the whole log.
    let backend = RouteBackend::with_scripted_log_streams(vec![(broken, false)], |request, _| {
        if request.url.contains("stream=1") {
            return response(200, &format!("{LOG}2024-01-01T00:00:02.000Z third\n"));
        }
        response(200, RUN_DONE)
    });
    let client = client_on(backend.clone(), 0);
    let (messages, to_log) = collecting_sink();
    let mut streamed = client
        .run("r1")
        .get_streamed_log(StreamedLogOptions {
            to_log,
            since: None,
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(streamed.last_redirected_at(), None);
    streamed.start().unwrap();
    tokio::time::sleep(Duration::from_secs(10)).await;
    streamed.stop().await.unwrap();

    assert_eq!(
        *messages.lock().unwrap(),
        vec![
            "2024-01-01T00:00:00.000Z first\n  trace".to_string(),
            "2024-01-01T00:00:01.000Z second".to_string(),
            "2024-01-01T00:00:02.000Z third".to_string(),
        ]
    );
    assert_eq!(backend.count(HttpMethod::Get, "stream=1"), 2);
    assert_eq!(
        streamed.last_redirected_at(),
        Some(timestamp("2024-01-01T00:00:02.000Z"))
    );
}

/// `since` starts the redirection at a given time, so a redirection can continue after a restart.
#[tokio::test]
async fn since_redirects_the_messages_stamped_at_that_time_or_later() {
    let client = client_on(log_backend(0), 0);
    let (messages, to_log) = collecting_sink();
    let mut streamed = client
        .run("r1")
        .get_streamed_log(StreamedLogOptions {
            to_log,
            since: Some(timestamp("2024-01-01T00:00:01.000Z")),
        })
        .await
        .unwrap()
        .unwrap();
    streamed.start().unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    streamed.stop().await.unwrap();
    assert_eq!(
        *messages.lock().unwrap(),
        vec!["2024-01-01T00:00:01.000Z second".to_string()]
    );
    assert_eq!(
        streamed.last_redirected_at(),
        Some(timestamp("2024-01-01T00:00:01.000Z"))
    );
}

/// Stopping while a broken stream is waiting to be reopened reads the rest of the log in one
/// request, so the messages logged after the break are not lost.
#[tokio::test(start_paused = true)]
async fn stopping_after_a_broken_log_stream_reads_the_rest_of_the_log() {
    let broken = vec![
        Ok(b"2024-01-01T00:00:00.000Z first\n".to_vec()),
        Err(ApifyClientError::Http("connection reset".to_string())),
    ];
    let backend = RouteBackend::with_scripted_log_streams(vec![(broken, false)], |_, _| {
        response(200, &format!("{LOG}2024-01-01T00:00:02.000Z third\n"))
    });
    let client = client_on(backend.clone(), 0);
    let (messages, to_log) = collecting_sink();
    let mut streamed = client
        .run("r1")
        .get_streamed_log(StreamedLogOptions {
            to_log,
            since: None,
        })
        .await
        .unwrap()
        .unwrap();
    streamed.start().unwrap();
    // The stream breaks at once, and the reopen waits a second.
    tokio::time::sleep(Duration::from_millis(100)).await;
    streamed.stop().await.unwrap();

    assert_eq!(
        *messages.lock().unwrap(),
        vec![
            "2024-01-01T00:00:00.000Z first".to_string(),
            "2024-01-01T00:00:01.000Z second".to_string(),
            "2024-01-01T00:00:02.000Z third".to_string(),
        ]
    );
    assert_eq!(backend.count(HttpMethod::Get, "stream=1"), 1);
    assert_eq!(
        streamed.last_redirected_at(),
        Some(timestamp("2024-01-01T00:00:02.000Z"))
    );
}

/// Stopping while a reopened stream is still replaying, and has not reached the last redirected
/// message, reads the rest of the log in one request.
#[tokio::test(start_paused = true)]
async fn stopping_during_the_replay_of_a_reopened_stream_reads_the_rest_of_the_log() {
    let broken = vec![
        Ok(b"2024-01-01T00:00:00.000Z first\n".to_vec()),
        Err(ApifyClientError::Http("connection reset".to_string())),
    ];
    // The reopened stream replays the first message and then stalls.
    let stalled = vec![Ok(b"2024-01-01T00:00:00.000Z first\n".to_vec())];
    let backend =
        RouteBackend::with_scripted_log_streams(vec![(broken, false), (stalled, true)], |_, _| {
            response(200, &format!("{LOG}2024-01-01T00:00:02.000Z third\n"))
        });
    let client = client_on(backend.clone(), 0);
    let (messages, to_log) = collecting_sink();
    let mut streamed = client
        .run("r1")
        .get_streamed_log(StreamedLogOptions {
            to_log,
            since: None,
        })
        .await
        .unwrap()
        .unwrap();
    streamed.start().unwrap();
    // The first stream breaks at once, and the second one opens after the pause and stalls.
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(backend.count(HttpMethod::Get, "stream=1"), 2);
    streamed.stop().await.unwrap();

    assert_eq!(
        *messages.lock().unwrap(),
        vec![
            "2024-01-01T00:00:00.000Z first".to_string(),
            "2024-01-01T00:00:01.000Z second".to_string(),
            "2024-01-01T00:00:02.000Z third".to_string(),
        ]
    );
}
