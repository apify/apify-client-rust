//! Integration tests for the Apify Store resource.

mod common;

use apify_client::clients::store_collection::{StoreListOptions, StoreSearchOptions};

/// Simple GET: listing Store Actors.
#[tokio::test(flavor = "multi_thread")]
async fn list_store() {
    let client = require_client!();
    let page = client
        .store()
        .list(StoreListOptions {
            limit: Some(5),
            ..Default::default()
        })
        .await
        .expect("listing the store should succeed");
    assert!(page.items.len() <= 5);
}

/// Convenience: lazy iteration across Store pages.
#[tokio::test(flavor = "multi_thread")]
async fn iterate_store() {
    let client = require_client!();
    // Page size of 5 (via `with_chunk_size`) so pulling 12 items forces multiple page fetches;
    // `limit` is a total-item cap and is left unset so iteration is not bounded to one page.
    let mut iter = client
        .store()
        .iterate(StoreListOptions::default())
        .with_chunk_size(5);

    // Pull a handful of items; the iterator should fetch pages transparently.
    let mut seen = 0;
    while let Some(_actor) = iter.next().await.expect("iterate store") {
        seen += 1;
        if seen >= 12 {
            break;
        }
    }
    assert!(seen > 0, "store iteration should yield at least one actor");
}

/// Simple GET: `include_input_schema` is accepted by the Store endpoint and adds the compact input
/// schema to the listed Actors (the API then caps `limit` at 10).
#[tokio::test(flavor = "multi_thread")]
async fn list_store_with_input_schema() {
    let client = require_client!();
    let page = client
        .store()
        .list(StoreListOptions {
            limit: Some(3),
            include_input_schema: Some(true),
            ..Default::default()
        })
        .await
        .expect("listing the store with input schemas should succeed");
    assert!(!page.items.is_empty(), "the Store lists Actors");
    assert!(page.items.len() <= 3);
}

/// Simple GET: a search returns the best matching Actors as a single page of at most `limit`.
#[tokio::test(flavor = "multi_thread")]
async fn search_store() {
    let client = require_client!();
    let result = client
        .store()
        .search(StoreSearchOptions {
            search: "web scraper".to_string(),
            limit: Some(5),
            ..Default::default()
        })
        .await
        .expect("searching the store should succeed");
    assert!(!result.items.is_empty(), "the search finds Actors");
    assert!(result.items.len() <= 5);
    assert_eq!(result.limit, 5, "the API reports the limit it applied");
}

/// A search takes the same filters as a listing, and the API reduces a `limit` above 100.
#[tokio::test(flavor = "multi_thread")]
async fn search_store_with_a_filter_and_a_large_limit() {
    let client = require_client!();
    let result = client
        .store()
        .search(StoreSearchOptions {
            search: "scraper".to_string(),
            username: Some("apify".to_string()),
            limit: Some(1000),
            ..Default::default()
        })
        .await
        .expect("searching the store with a filter should succeed");
    assert!(
        result.items.len() <= 100,
        "a search returns at most 100 Actors"
    );
    assert_eq!(result.limit, 100, "the API reduces the limit to 100");
}

/// An empty query is not a search: the client rejects it before any request.
#[tokio::test(flavor = "multi_thread")]
async fn search_store_rejects_an_empty_query() {
    let client = require_client!();
    let result = client.store().search(StoreSearchOptions::default()).await;
    assert!(result.is_err(), "an empty search is rejected");
}
