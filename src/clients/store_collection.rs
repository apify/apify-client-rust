//! Client for browsing and searching the Apify Store (`/v2/store`).

use crate::clients::base::{list_resource, ResourceContext};
use crate::clients::pagination::{list_iterator, ListIterator};
use crate::common::{PaginationList, QueryParams};
use crate::error::{ApifyClientError, ApifyClientResult};
use crate::http_client::HttpClient;
use crate::models::ActorStoreListItem;
use crate::timeouts::Timeout;

/// A lazy, page-fetching iterator over Apify Store Actors.
///
/// Returned by [`StoreCollectionClient::iterate`]. This is an alias for the shared
/// [`ListIterator`]; call its `next()` to yield one Actor at a time, fetching further pages
/// from the API transparently until the listing is exhausted.
pub type StoreActorIterator = ListIterator<ActorStoreListItem>;

/// Options for listing the Apify Store with [`StoreCollectionClient::list`] and
/// [`StoreCollectionClient::iterate`]. The Actors come in Store order, which the API has no option
/// to change. To find Actors by a text query, use [`StoreCollectionClient::search`].
#[derive(Debug, Default, Clone)]
pub struct StoreListOptions {
    /// Number of items to skip.
    pub offset: Option<i64>,
    /// Item limit. The default and the maximum are 1000. With `include_input_schema`, they are
    /// 10. Its meaning depends on the method: for [`StoreCollectionClient::list`] it is a single
    /// page's size (the maximum items that one call returns); for
    /// [`StoreCollectionClient::iterate`] it is a cap on the *total* number of items yielded across
    /// all pages. See each method's docs.
    pub limit: Option<i64>,
    /// Filter by category. Accepts one or more category IDs separated by commas, case-insensitive
    /// (for example `AI_AND_ML`). An Actor must match all of the listed categories. An unknown
    /// category makes the API answer with a `400` error.
    pub category: Option<String>,
    /// Filter by owner username.
    pub username: Option<String>,
    /// Filter by pricing model: `FREE`, `PRICE_PER_DATASET_ITEM` or `PAY_PER_EVENT`.
    pub pricing_model: Option<String>,
    /// By default, results exclude Actors that are not safe to run automatically, such as Actors
    /// from developers who have not passed KYC or full-permission Actors without a large user
    /// base. Set to `true` to bypass this safety filtering and include all Actors.
    pub include_unrunnable_actors: Option<bool>,
    /// Response format requested from the API (`full` or `agent`, the API default is `full`).
    pub response_format: Option<String>,
    /// If `true`, each Actor in the results includes an `inputSchema` field with a compact version
    /// of the input schema of its default build (property types and required properties only).
    /// With this option, the API defaults `limit` to `10` and does not accept a larger one.
    pub include_input_schema: Option<bool>,
}

/// Options of [`StoreCollectionClient::search`]. There is no `offset`, as the API ignores it for a
/// search, and no `sort_by`, as the API ignores that too.
#[derive(Debug, Default, Clone)]
pub struct StoreSearchOptions {
    /// Text to search for. It can't be an empty string, since the API answers an empty search with
    /// the Store listing.
    pub search: String,
    /// Maximum number of Actors to return. The API returns at most 100 Actors for a search, which
    /// is also the default, and reduces a larger value to 100. With `include_input_schema`, the
    /// default and the maximum are 10.
    pub limit: Option<i64>,
    /// Filter by category, see [`StoreListOptions::category`].
    pub category: Option<String>,
    /// Filter by owner username.
    pub username: Option<String>,
    /// Filter by pricing model: `FREE`, `PRICE_PER_DATASET_ITEM` or `PAY_PER_EVENT`.
    pub pricing_model: Option<String>,
    /// Include the Actors that are not safe to run automatically, see
    /// [`StoreListOptions::include_unrunnable_actors`].
    pub include_unrunnable_actors: Option<bool>,
    /// Response format requested from the API (`full` or `agent`, the API default is `full`).
    pub response_format: Option<String>,
    /// If `true`, each Actor in the results includes a compact `inputSchema` field, see
    /// [`StoreListOptions::include_input_schema`].
    pub include_input_schema: Option<bool>,
}

/// The single page of results that [`StoreCollectionClient::search`] returns.
#[derive(Debug, Clone)]
pub struct StoreSearchResult {
    /// The Actors matching the query, best match first.
    pub items: Vec<ActorStoreListItem>,
    /// The maximum number of Actors the API allowed in this result: the requested `limit`, or the
    /// API's maximum when no limit or a larger one was requested. With `items.len()` equal to it,
    /// more Actors may match the query than were returned.
    pub limit: i64,
}

/// Client for browsing and searching the Apify Store.
///
/// The API serves the Store in two ways, and this client has one method for each:
/// - [`list`](Self::list) and [`iterate`](Self::iterate) browse the whole Store in Store order,
///   page by page.
/// - [`search`](Self::search) returns the Actors that match a query best, as a single page.
#[derive(Debug, Clone)]
pub struct StoreCollectionClient {
    ctx: ResourceContext,
}

crate::clients::base::impl_with_timeout!(StoreCollectionClient);

impl StoreCollectionClient {
    pub(crate) fn new(http: HttpClient, base_url: &str) -> Self {
        Self {
            ctx: ResourceContext::collection(http, base_url, "store"),
        }
    }

    /// Lists Actors from the Apify Store, ordered by their position in the Store.
    ///
    /// To find Actors by a text query, use [`search`](Self::search) instead.
    ///
    /// Awaiting once returns a single page; use [`StoreCollectionClient::iterate`] to lazily
    /// iterate across pages.
    pub async fn list(
        &self,
        options: StoreListOptions,
    ) -> ApifyClientResult<PaginationList<ActorStoreListItem>> {
        let mut params = QueryParams::new();
        params
            .add_int("offset", options.offset)
            .add_int("limit", options.limit)
            .add_str("category", options.category)
            .add_str("username", options.username)
            .add_str("pricingModel", options.pricing_model)
            .add_bool("includeUnrunnableActors", options.include_unrunnable_actors)
            .add_str("responseFormat", options.response_format)
            .add_bool("includeInputSchema", options.include_input_schema);
        list_resource(&self.ctx, None, &params, Timeout::Medium).await
    }

    /// Lazily iterates all Store Actors matching `options`, fetching pages on demand.
    ///
    /// Returns a [`StoreActorIterator`] whose `next()` method yields one Actor at a time,
    /// transparently fetching subsequent pages.
    ///
    /// `options.limit` caps the *total* number of items yielded across all pages, unlike
    /// [`list`](Self::list) where `limit` is a single page's size. Set the per-page fetch size
    /// with [`with_chunk_size`](crate::ListIterator::with_chunk_size); see
    /// [`ListIterator`] for details.
    pub fn iterate(&self, options: StoreListOptions) -> StoreActorIterator {
        list_iterator!(self, options, list)
    }

    /// Searches the Apify Store and returns the Actors that match the query best, ordered by
    /// relevance.
    ///
    /// The API answers a search with a single page of at most 100 Actors. There is no next page
    /// and no way to skip results, and the API does not report how many Actors match the query in
    /// total. A result holding as many Actors as [`StoreSearchResult::limit`] can therefore be cut
    /// off: narrow it down with a more specific query or with the `category`, `username`, and
    /// `pricing_model` options. To go through the whole Store, use [`list`](Self::list) or
    /// [`iterate`](Self::iterate).
    ///
    /// Fails with [`ApifyClientError::InvalidArgument`] when `options.search` is empty.
    ///
    /// # Example
    /// ```no_run
    /// use apify_client::clients::store_collection::StoreSearchOptions;
    /// use apify_client::ApifyClient;
    ///
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = ApifyClient::new("my-api-token");
    /// let result = client
    ///     .store()
    ///     .search(StoreSearchOptions {
    ///         search: "instagram posts".to_string(),
    ///         limit: Some(10),
    ///         ..Default::default()
    ///     })
    ///     .await?;
    /// for actor in result.items {
    ///     println!("{:?}", actor.name);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn search(
        &self,
        options: StoreSearchOptions,
    ) -> ApifyClientResult<StoreSearchResult> {
        if options.search.is_empty() {
            return Err(ApifyClientError::InvalidArgument(
                "`search` must not be empty: the API answers an empty search with the Store listing; use `list` to browse the Store".to_string(),
            ));
        }
        let mut params = QueryParams::new();
        params
            .add_str("search", Some(options.search))
            .add_int("limit", options.limit)
            .add_str("category", options.category)
            .add_str("username", options.username)
            .add_str("pricingModel", options.pricing_model)
            .add_bool("includeUnrunnableActors", options.include_unrunnable_actors)
            .add_str("responseFormat", options.response_format)
            .add_bool("includeInputSchema", options.include_input_schema);
        let page: PaginationList<ActorStoreListItem> =
            list_resource(&self.ctx, None, &params, Timeout::Medium).await?;
        // The response has the shape of a listing page, but a search fills its `total` and `count`
        // with the number of Actors returned and its `offset` with zero, whatever the query
        // matches. They are left out, as they would read as the number of matches.
        Ok(StoreSearchResult {
            items: page.items,
            limit: page.limit,
        })
    }
}
