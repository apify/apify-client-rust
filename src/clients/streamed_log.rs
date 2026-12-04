//! Log redirection: forwarding the live log of a run to a [`LogSink`].
//!
//! [`StreamedLog`] follows the log
//! of a run in a background task, splits it into messages at the timestamps the Actor's log lines
//! start with, and hands every message to a [`LogSink`]. [`ActorClient::call`] uses it to redirect
//! the log of the run it waits for, and so does [`TaskClient::call`].
//!
//! [`ActorClient::call`]: crate::clients::actor::ActorClient::call
//! [`TaskClient::call`]: crate::clients::task::TaskClient::call

use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, Utc};
use futures_util::StreamExt;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::clients::log::{LogClient, LogOptions};
use crate::error::{ApifyClientError, ApifyClientResult};
use crate::http_client::is_error_retryable;

/// How long to wait before reopening the log stream of a run that has not logged anything yet.
/// The API serves such a log as an empty stream that ends at once. The pause doubles up to
/// [`EMPTY_LOG_STREAM_MAX_RETRY`].
const EMPTY_LOG_STREAM_RETRY: Duration = Duration::from_millis(500);
/// The longest pause between two reopenings of an empty log stream.
const EMPTY_LOG_STREAM_MAX_RETRY: Duration = Duration::from_secs(5);
/// How long to wait before reopening a log stream that broke off before its end. A stream that has
/// carried no data for several minutes is cut off even though the run goes on. The stream of a
/// finished log ends without an error.
const BROKEN_LOG_STREAM_REOPEN: Duration = Duration::from_secs(1);
/// How long [`StreamedLog::stop`] lets the lines already in flight arrive before it cuts the
/// log stream.
const STOP_GRACE: Duration = Duration::from_secs(1);
/// The length of the ISO 8601 timestamp (`2024-01-31T12:00:00.000Z`) every log message starts
/// with.
const TIMESTAMP_LEN: usize = 24;
/// The shape of that timestamp: `d` is a digit, any other byte stands for itself.
const TIMESTAMP_SHAPE: &[u8; TIMESTAMP_LEN] = b"dddd-dd-ddTdd:dd:dd.dddZ";

/// A destination of redirected log messages, such as the terminal or a logging framework.
///
/// Every message of the log arrives complete (a multi-line message, such as a stack trace, in one
/// piece). With [`LogRedirect::Default`] the prefix is added to it, while a sink of your own gets
/// the message as it is. The `Log redirection stopped due to error: ..` notice of a redirection
/// that ended early never carries a prefix. A closure taking `&str` is a sink too:
///
/// ```
/// use apify_client::clients::streamed_log::{LogRedirect, LogSink};
///
/// let to_stderr = LogRedirect::to_sink(|line: &str| eprintln!("{line}"));
/// # let _ = to_stderr;
/// ```
pub trait LogSink: Send + Sync + 'static {
    /// Receives one message of the redirected log.
    fn line(&self, message: &str);
}

impl<F> LogSink for F
where
    F: Fn(&str) + Send + Sync + 'static,
{
    fn line(&self, message: &str) {
        self(message)
    }
}

/// The default [`LogSink`]: prints every message to the standard output.
#[derive(Debug, Clone, Copy, Default)]
pub struct StdoutLogSink;

impl LogSink for StdoutLogSink {
    fn line(&self, message: &str) {
        println!("{message}");
    }
}

/// Where the log of a run goes: the `log` option of [`ActorClient::call`] and
/// [`TaskClient::call`], and the `to_log` option of [`RunClient::get_streamed_log`].
///
/// [`ActorClient::call`]: crate::clients::actor::ActorClient::call
/// [`TaskClient::call`]: crate::clients::task::TaskClient::call
/// [`RunClient::get_streamed_log`]: crate::clients::run::RunClient::get_streamed_log
#[derive(Clone, Default)]
pub enum LogRedirect {
    /// Print the log to the standard output, with every message prefixed with
    /// `"{actor name} runId:{run id} -> "`. Costs two extra requests, for the run and its Actor.
    #[default]
    Default,
    /// Do not redirect the log.
    Disabled,
    /// Send the log to this sink, without a prefix.
    Sink(Arc<dyn LogSink>),
}

impl LogRedirect {
    /// Redirects the log to `sink`.
    pub fn to_sink(sink: impl LogSink) -> Self {
        Self::Sink(Arc::new(sink))
    }
}

impl fmt::Debug for LogRedirect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Default => f.write_str("Default"),
            Self::Disabled => f.write_str("Disabled"),
            Self::Sink(_) => f.write_str("Sink(..)"),
        }
    }
}

/// Options of [`RunClient::get_streamed_log`](crate::clients::run::RunClient::get_streamed_log).
#[derive(Debug, Clone, Default)]
pub struct StreamedLogOptions {
    /// Where to redirect the log. [`LogRedirect::Disabled`] makes `get_streamed_log` return
    /// `None`.
    pub to_log: LogRedirect,
    /// Redirect only the messages stamped at this time or later. By default, the whole log is
    /// redirected. Redirecting only the recent messages can be useful for long-running Actors,
    /// such as Server Actors. To continue a redirection that was interrupted, pass
    /// [`StreamedLog::last_redirected_at`] plus one millisecond.
    pub since: Option<DateTime<Utc>>,
}

/// What the redirection task is asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    /// Keep redirecting.
    Run,
    /// Finish the lines in flight, then read the rest of the log and end.
    Stop,
    /// The grace period of a stop is over: cut the log stream.
    Abort,
}

struct Running {
    control: watch::Sender<Control>,
    task: JoinHandle<Option<ApifyClientError>>,
}

/// The redirection of one run's log to a [`LogSink`], created by
/// [`RunClient::get_streamed_log`](crate::clients::run::RunClient::get_streamed_log).
///
/// [`start`](Self::start) spawns a task that follows the log, and [`stop`](Self::stop) ends it.
/// Dropping a started `StreamedLog` cancels the task without reading the rest of the log.
///
/// When the log stream is cut off while the run is still going, for example after the run has
/// logged nothing for several minutes, the stream is reopened and the redirection resumes after
/// the last redirected message. The API cannot continue a stream from a given point, so the
/// reopen downloads the whole log again. The lines of a message that arrive only after the break
/// (for example the rest of a stack trace) are not redirected.
///
/// A line that continues a message in a later chunk is emitted as a message of its own.
pub struct StreamedLog {
    log: LogClient,
    sink: Arc<dyn LogSink>,
    prefix: String,
    since: Option<DateTime<Utc>>,
    last_redirected_at: Arc<Mutex<Option<DateTime<Utc>>>>,
    running: Option<Running>,
}

impl fmt::Debug for StreamedLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamedLog")
            .field("prefix", &self.prefix)
            .field("started", &self.running.is_some())
            .finish()
    }
}

impl StreamedLog {
    pub(crate) fn new(
        log: LogClient,
        sink: Arc<dyn LogSink>,
        prefix: String,
        since: Option<DateTime<Utc>>,
    ) -> Self {
        Self {
            log,
            sink,
            prefix,
            since,
            last_redirected_at: Arc::default(),
            running: None,
        }
    }

    /// The timestamp of the last redirected message, or `None` if nothing has been redirected
    /// yet. Pass it plus one millisecond as [`StreamedLogOptions::since`] to continue the
    /// redirection after a restart.
    pub fn last_redirected_at(&self) -> Option<DateTime<Utc>> {
        *self
            .last_redirected_at
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Reports a failure of the redirection to the sink of the log, without the prefix, so the log
    /// does not just stop without a trace.
    pub(crate) fn warn(&self, error: &ApifyClientError) {
        self.sink
            .line(&format!("Log redirection stopped due to error: {error}"));
    }

    /// Starts redirecting the log, in a task spawned on the current Tokio runtime. Fails with
    /// [`ApifyClientError::InvalidArgument`] when the redirection is already started.
    pub fn start(&mut self) -> ApifyClientResult<()> {
        if self.running.is_some() {
            return Err(ApifyClientError::InvalidArgument(
                "the log redirection is already started".to_string(),
            ));
        }
        let (control, receiver) = watch::channel(Control::Run);
        let task = tokio::spawn(redirect(
            self.log.clone(),
            self.sink.clone(),
            self.prefix.clone(),
            MessageSplitter::new(self.since, self.last_redirected_at.clone()),
            receiver,
        ));
        self.running = Some(Running { control, task });
        Ok(())
    }

    /// Stops redirecting the log. Waits up to one second for the lines in flight, then cuts the
    /// log stream. If the stream has delivered nothing yet, or broke off and was not replayed up to
    /// the last redirected message, reads the whole log in one request instead. Fails with
    /// [`ApifyClientError::InvalidArgument`] when the redirection is not started, and with the
    /// error that ended the redirection early, if there was one.
    pub async fn stop(&mut self) -> ApifyClientResult<()> {
        let Some(Running { control, mut task }) = self.running.take() else {
            return Err(ApifyClientError::InvalidArgument(
                "the log redirection is not started".to_string(),
            ));
        };
        control.send_replace(Control::Stop);
        let outcome = match tokio::time::timeout(STOP_GRACE, &mut task).await {
            Ok(outcome) => outcome,
            Err(_) => {
                control.send_replace(Control::Abort);
                task.await
            }
        };
        match outcome {
            Ok(None) | Err(_) => Ok(()),
            Ok(Some(error)) => Err(error),
        }
    }
}

impl Drop for StreamedLog {
    fn drop(&mut self) {
        if let Some(running) = &self.running {
            running.task.abort();
        }
    }
}

fn is_stopping(control: &watch::Receiver<Control>) -> bool {
    *control.borrow() != Control::Run
}

/// Resolves once the grace period of a stop is over (or the [`StreamedLog`] is gone).
async fn aborted(mut control: watch::Receiver<Control>) {
    let _ = control.wait_for(|c| *c == Control::Abort).await;
}

/// Resolves once a stop is requested (or the [`StreamedLog`] is gone).
async fn stopped(mut control: watch::Receiver<Control>) {
    let _ = control.wait_for(|c| *c != Control::Run).await;
}

/// The redirection task. Returns the error that ended it early.
///
/// The API serves the log of a run that has not logged anything yet as an empty stream that ends
/// at once, so the stream is reopened until the first bytes arrive. A stream that broke off after
/// it had delivered data is reopened too. A stream that ends without an error after delivering
/// data carried the whole log of a finished run.
async fn redirect(
    log: LogClient,
    sink: Arc<dyn LogSink>,
    prefix: String,
    mut messages: MessageSplitter,
    control: watch::Receiver<Control>,
) -> Option<ApifyClientError> {
    let emit = |message: &str| sink.line(&format!("{prefix}{message}"));
    let raw = LogOptions {
        raw: Some(true),
        download: None,
    };
    let mut retry = EMPTY_LOG_STREAM_RETRY;
    let mut received_any = false;
    loop {
        if is_stopping(&control) {
            // A stream opened this late would be cut after its first chunk, so if no stream has
            // delivered anything yet, read the whole log in one request instead. The same goes
            // for a stream that broke off and has not been replayed up to the last redirected
            // message: the rest of the log is still unread.
            let replay_pending = messages.replay_pending();
            if !received_any || replay_pending {
                if replay_pending {
                    messages.prepare_reopen();
                }
                match log.get_bytes_with_options(raw.clone()).await {
                    Ok(content) => messages.feed(&content.unwrap_or_default(), &emit),
                    Err(error) => return Some(error),
                }
            }
            break;
        }
        let opened = tokio::select! {
            opened = log.stream_with_options(raw.clone()) => opened,
            () = aborted(control.clone()) => continue,
        };
        let stream = match opened {
            Ok(Some(stream)) => stream,
            Ok(None) => return None,
            Err(_) if is_stopping(&control) => continue,
            Err(error) => return Some(error),
        };
        if is_stopping(&control) {
            continue;
        }
        futures_util::pin_mut!(stream);
        let mut broke_off = false;
        loop {
            let item = tokio::select! {
                item = stream.next() => item,
                () = aborted(control.clone()) => break,
            };
            match item {
                Some(Ok(chunk)) => {
                    received_any |= !chunk.is_empty();
                    messages.feed(&chunk, &emit);
                    if is_stopping(&control) {
                        break;
                    }
                }
                Some(Err(_)) if is_stopping(&control) => break,
                Some(Err(error)) => {
                    if received_any && is_error_retryable(&error) && messages.replay_caught_up() {
                        messages.prepare_reopen();
                        broke_off = true;
                        break;
                    }
                    // Either the error is final, or the reopened stream broke off again before it
                    // reached the last redirected message, so reopening would not get further.
                    messages.finish(&emit);
                    return Some(error);
                }
                None => break,
            }
        }
        if received_any && !broke_off {
            if is_stopping(&control) && messages.replay_pending() {
                // The stop cut a replaying stream short, so read the rest of the log.
                continue;
            }
            break;
        }
        let pause = if received_any {
            BROKEN_LOG_STREAM_REOPEN
        } else {
            let pause = retry;
            retry = (retry * 2).min(EMPTY_LOG_STREAM_MAX_RETRY);
            pause
        };
        tokio::select! {
            () = tokio::time::sleep(pause) => {}
            () = stopped(control.clone()) => {}
        }
    }
    // Whatever is left may be incomplete, or the last line of the log without a line break.
    messages.finish(&emit);
    None
}

/// Splits the bytes of a raw log into messages. A message starts with a line that begins with an
/// ISO 8601 timestamp and runs up to the next such line, so a stack trace stays in one piece.
struct MessageSplitter {
    /// The incomplete last line of the bytes fed so far, led by the line break before it.
    remainder: Vec<u8>,
    /// Messages stamped before this are dropped.
    since: Option<DateTime<Utc>>,
    /// Whether the message in progress at the end of the previous batch was relevant, so the
    /// lines that continue it are too.
    relevant: bool,
    /// The timestamp of the last redirected message, shared with the [`StreamedLog`].
    shared_last_redirected_at: Arc<Mutex<Option<DateTime<Utc>>>>,
    last_redirected_at: Option<DateTime<Utc>>,
    /// How many redirected messages carry `last_redirected_at`. Several can share a millisecond.
    redirected_at_last_timestamp: usize,
    /// A reopened stream replays the messages before `replayed_until`, and the first
    /// `replay_skip_count` messages stamped exactly at it.
    replayed_until: Option<DateTime<Utc>>,
    replay_skip_count: usize,
    /// Set when a stream broke off, until a message the stream before it did not carry arrives.
    awaiting_replay: bool,
}

impl MessageSplitter {
    fn new(
        since: Option<DateTime<Utc>>,
        shared_last_redirected_at: Arc<Mutex<Option<DateTime<Utc>>>>,
    ) -> Self {
        Self {
            remainder: Vec::new(),
            since,
            relevant: since.is_none(),
            shared_last_redirected_at,
            last_redirected_at: None,
            redirected_at_last_timestamp: 0,
            replayed_until: None,
            replay_skip_count: 0,
            awaiting_replay: false,
        }
    }

    /// Emits every message in the complete lines of `chunk` (and the lines held back before it),
    /// and holds back the incomplete last line.
    fn feed(&mut self, chunk: &[u8], emit: &dyn Fn(&str)) {
        self.remainder.extend_from_slice(chunk);
        let Some(last_line_break) = self.remainder.iter().rposition(|&b| b == b'\n') else {
            return;
        };
        let complete: Vec<u8> = self.remainder.drain(..last_line_break).collect();
        self.emit_messages(&String::from_utf8_lossy(&complete), emit);
    }

    /// Emits the held-back last line as well, when the log is over.
    fn finish(&mut self, emit: &dyn Fn(&str)) {
        self.remainder.push(b'\n');
        self.feed(&[], emit);
    }

    /// Whether the current stream got at least as far as the stream before it.
    fn replay_caught_up(&self) -> bool {
        self.replayed_until.is_none() || self.replay_skip_count == 0
    }

    /// Whether a stream broke off and the one after it has not yet got past the last redirected
    /// message, so the log after that message has not been read.
    fn replay_pending(&self) -> bool {
        self.awaiting_replay
    }

    /// Makes the next stream redirect only the messages after the last redirected one, since the
    /// API replays the log from its start. The incomplete last line is dropped, as the replay
    /// delivers it again.
    fn prepare_reopen(&mut self) {
        self.replayed_until = self.last_redirected_at;
        self.replay_skip_count = self.redirected_at_last_timestamp;
        self.awaiting_replay = true;
        self.remainder.clear();
        self.relevant = self.replayed_until.is_none() && self.since.is_none();
    }

    fn emit_messages(&mut self, text: &str, emit: &dyn Fn(&str)) {
        let mut message = String::new();
        for line in text.split('\n') {
            if starts_with_timestamp(line) {
                self.emit_message(&message, emit);
                message.clear();
                self.relevant = self.accept(&line[..TIMESTAMP_LEN]);
            }
            if !message.is_empty() {
                message.push('\n');
            }
            message.push_str(line);
        }
        self.emit_message(&message, emit);
    }

    fn emit_message(&self, message: &str, emit: &dyn Fn(&str)) {
        let message = message.trim();
        if self.relevant && !message.is_empty() {
            emit(message);
        }
    }

    /// Whether the message stamped `timestamp` is to be redirected, and if it is, remembers it as
    /// the last redirected one.
    fn accept(&mut self, timestamp: &str) -> bool {
        let Ok(time) = DateTime::parse_from_rfc3339(timestamp) else {
            return true;
        };
        let time = time.with_timezone(&Utc);
        if self.is_replayed(time) {
            return false;
        }
        self.awaiting_replay = false;
        if self.since.is_some_and(|since| time < since) {
            return false;
        }
        if self.last_redirected_at == Some(time) {
            self.redirected_at_last_timestamp += 1;
        } else {
            self.last_redirected_at = Some(time);
            self.redirected_at_last_timestamp = 1;
            *self
                .shared_last_redirected_at
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(time);
        }
        true
    }

    /// Whether a message of a reopened stream was already redirected before the stream broke off.
    fn is_replayed(&mut self, time: DateTime<Utc>) -> bool {
        let Some(until) = self.replayed_until else {
            return false;
        };
        if time < until {
            return true;
        }
        if time == until && self.replay_skip_count > 0 {
            self.replay_skip_count -= 1;
            return true;
        }
        self.replayed_until = None;
        false
    }
}

/// Whether `line` begins with an ISO 8601 timestamp, such as `2024-01-31T12:00:00.000Z`.
fn starts_with_timestamp(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.len() >= TIMESTAMP_LEN
        && bytes
            .iter()
            .zip(TIMESTAMP_SHAPE)
            .all(|(&byte, &shape)| match shape {
                b'd' => byte.is_ascii_digit(),
                _ => byte == shape,
            })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn splitter(since: Option<DateTime<Utc>>) -> MessageSplitter {
        MessageSplitter::new(since, Arc::default())
    }

    fn split(since: Option<DateTime<Utc>>, chunks: &[&str], finish: bool) -> Vec<String> {
        let out = RefCell::new(Vec::new());
        let emit = |m: &str| out.borrow_mut().push(m.to_string());
        let mut splitter = splitter(since);
        for chunk in chunks {
            splitter.feed(chunk.as_bytes(), &emit);
        }
        if finish {
            splitter.finish(&emit);
        }
        out.into_inner()
    }

    #[test]
    fn the_notice_of_a_failed_redirection_carries_no_prefix() {
        let lines = Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = lines.clone();
        let streamed = StreamedLog::new(
            crate::ApifyClient::new("token").log("run"),
            Arc::new(move |line: &str| sink.lock().unwrap().push(line.to_string())),
            "actor runId:run -> ".to_string(),
            None,
        );
        streamed.warn(&ApifyClientError::Http("it broke".to_string()));
        assert_eq!(
            *lines.lock().unwrap(),
            vec!["Log redirection stopped due to error: HTTP transport error: it broke"]
        );
    }

    #[test]
    fn multi_line_messages_stay_together_and_the_last_line_waits_for_its_line_break() {
        let log = "2024-01-01T00:00:00.000Z first\n  at trace\n2024-01-01T00:00:01.000Z second\n2024-01-01T00:00:02.000Z third";
        assert_eq!(
            split(None, &[log], false),
            vec![
                "2024-01-01T00:00:00.000Z first\n  at trace".to_string(),
                "2024-01-01T00:00:01.000Z second".to_string(),
            ]
        );
        assert_eq!(
            split(None, &[log], true),
            vec![
                "2024-01-01T00:00:00.000Z first\n  at trace".to_string(),
                "2024-01-01T00:00:01.000Z second".to_string(),
                "2024-01-01T00:00:02.000Z third".to_string(),
            ]
        );
    }

    #[test]
    fn a_line_split_across_chunks_is_emitted_whole() {
        let out = split(
            None,
            &[
                "2024-01-01T00:00:00.000Z hel",
                "lo\n2024-01-01T00:00:01.000Z x\n",
            ],
            true,
        );
        assert_eq!(
            out,
            vec![
                "2024-01-01T00:00:00.000Z hello".to_string(),
                "2024-01-01T00:00:01.000Z x".to_string()
            ]
        );
    }

    #[test]
    fn messages_stamped_before_since_are_dropped() {
        let limit = DateTime::parse_from_rfc3339("2024-01-01T00:00:01.000Z")
            .unwrap()
            .with_timezone(&Utc);
        let log = "2024-01-01T00:00:00.000Z old\n  old trace\n2024-01-01T00:00:01.000Z new\n";
        assert_eq!(
            split(Some(limit), &[log], true),
            vec!["2024-01-01T00:00:01.000Z new".to_string()]
        );
    }

    /// Feeds `chunks` to a splitter in turn, reopening it (as a broken stream does) before each
    /// chunk after the first, and returns what it emitted and its last redirected timestamp.
    fn split_with_reopens(chunks: &[&str]) -> (Vec<String>, Option<DateTime<Utc>>) {
        let out = RefCell::new(Vec::new());
        let emit = |m: &str| out.borrow_mut().push(m.to_string());
        let mut splitter = splitter(None);
        for (index, chunk) in chunks.iter().enumerate() {
            if index > 0 {
                assert!(splitter.replay_caught_up());
                splitter.prepare_reopen();
            }
            splitter.feed(chunk.as_bytes(), &emit);
        }
        splitter.finish(&emit);
        (out.into_inner(), splitter.last_redirected_at)
    }

    #[test]
    fn a_reopened_stream_redirects_only_the_messages_after_the_last_redirected_one() {
        let first = "2024-01-01T00:00:00.000Z a\n2024-01-01T00:00:01.000Z b\n2024-01-01T00:00:02.000Z c\n2024-01-01T00:00:03.000Z incompl";
        let replay = "2024-01-01T00:00:00.000Z a\n2024-01-01T00:00:01.000Z b\n2024-01-01T00:00:02.000Z c\n2024-01-01T00:00:03.000Z incomplete\n2024-01-01T00:00:04.000Z d\n";
        let (out, last) = split_with_reopens(&[first, replay]);
        assert_eq!(
            out,
            vec![
                "2024-01-01T00:00:00.000Z a",
                "2024-01-01T00:00:01.000Z b",
                "2024-01-01T00:00:02.000Z c",
                "2024-01-01T00:00:03.000Z incomplete",
                "2024-01-01T00:00:04.000Z d",
            ]
        );
        assert_eq!(
            last,
            Some(
                DateTime::parse_from_rfc3339("2024-01-01T00:00:04.000Z")
                    .unwrap()
                    .with_timezone(&Utc)
            )
        );
    }

    #[test]
    fn messages_sharing_a_millisecond_are_not_redirected_twice_by_a_reopen() {
        let first =
            "2024-01-01T00:00:00.000Z a\n2024-01-01T00:00:00.000Z b\n2024-01-01T00:00:01.000Z c\n";
        let replay = "2024-01-01T00:00:00.000Z a\n2024-01-01T00:00:00.000Z b\n2024-01-01T00:00:01.000Z c\n2024-01-01T00:00:01.000Z d\n";
        let (out, _) = split_with_reopens(&[first, replay]);
        assert_eq!(
            out,
            vec![
                "2024-01-01T00:00:00.000Z a",
                "2024-01-01T00:00:00.000Z b",
                "2024-01-01T00:00:01.000Z c",
                "2024-01-01T00:00:01.000Z d",
            ]
        );
    }

    #[test]
    fn a_reopened_stream_that_falls_short_of_the_last_redirected_message_cannot_be_reopened_again()
    {
        let out = RefCell::new(Vec::new());
        let emit = |m: &str| out.borrow_mut().push(m.to_string());
        let mut splitter = splitter(None);
        splitter.feed(
            b"2024-01-01T00:00:00.000Z a\n2024-01-01T00:00:01.000Z b\n",
            &emit,
        );
        splitter.finish(&emit);
        splitter.prepare_reopen();
        // The replay breaks off before it reaches `b`.
        splitter.feed(b"2024-01-01T00:00:00.000Z a\n", &emit);
        assert!(!splitter.replay_caught_up());
    }

    #[test]
    fn lines_without_a_timestamp_continue_the_previous_message() {
        let out = split(None, &["2024-01-01T00:00:00.000Z a\n", "continued\n"], true);
        assert_eq!(
            out,
            vec![
                "2024-01-01T00:00:00.000Z a".to_string(),
                "continued".to_string()
            ]
        );
    }
}
