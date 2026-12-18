//! Integration tests for the Actor resource (collection + CRUD).
//!
//! These create a private Actor on the test account, build it, and clean it up.

mod common;

use serde_json::json;

/// Simple GET: listing the account's Actors.
#[tokio::test(flavor = "multi_thread")]
async fn list_actors() {
    let client = require_client!();
    let page = client
        .actors()
        .list(Default::default())
        .await
        .expect("listing actors should succeed");
    assert!(page.total >= 0);
}

fn actor_name(prefix: &str) -> String {
    common::unique_actor_name(prefix)
}

/// Minimal Actor definition with one inline source-files version.
fn actor_definition(name: &str) -> serde_json::Value {
    json!({
        "name": name,
        "isPublic": false,
        "versions": [{
            "versionNumber": "0.0",
            "sourceType": "SOURCE_FILES",
            "buildTag": "latest",
            "sourceFiles": [
                {
                    "name": "Dockerfile",
                    "format": "TEXT",
                    "content": "FROM apify/actor-node:20\nCOPY . ./\nCMD node main.js"
                },
                {
                    "name": "main.js",
                    "format": "TEXT",
                    "content": "console.log('hello from rust client test');"
                }
            ]
        }]
    })
}

/// Simple GET: fetch a single Actor by ID.
#[tokio::test(flavor = "multi_thread")]
async fn get_actor() {
    let client = require_client!();
    let name = actor_name("actor-get");
    let actor = client
        .actors()
        .create(&actor_definition(&name))
        .await
        .expect("create actor");

    let cleanup_client = client.clone();
    let id = actor.id.clone();
    let _guard = common::Cleanup::new(move || async move {
        let _ = cleanup_client.actor(&id).delete().await;
    });

    let fetched = client
        .actor(&actor.id)
        .get()
        .await
        .expect("get actor by id")
        .expect("actor should exist");
    assert_eq!(fetched.id, actor.id);
    // A new private Actor has never been listed.
    assert_eq!(fetched.is_listed, None);
    assert!(fetched.listed_at.is_none() && fetched.delisted_at.is_none());
}

/// Simple GET: a public Store Actor reports its listing state.
#[tokio::test(flavor = "multi_thread")]
async fn get_public_actor_listing_state() {
    let client = require_client!();
    let actor = client
        .actor("apify/hello-world")
        .get()
        .await
        .expect("get public actor")
        .expect("public actor should exist");
    assert_eq!(actor.is_listed, Some(true));
    assert!(actor.listed_at.is_some());
}

/// Iteration: the Actor collection iterator yields a just-created Actor across pages.
#[tokio::test(flavor = "multi_thread")]
async fn iterate_actors() {
    let client = require_client!();
    let name = actor_name("actor-iter");
    let actor = client
        .actors()
        .create(&actor_definition(&name))
        .await
        .expect("create actor");

    let cleanup_client = client.clone();
    let id = actor.id.clone();
    let _guard = common::Cleanup::new(move || async move {
        let _ = cleanup_client.actor(&id).delete().await;
    });

    // Restrict to the caller's own Actors, newest-first, with a small page size.
    let target = actor.id.clone();
    assert!(
        common::iter_contains_eventually(
            || {
                client
                    .actors()
                    .iterate(apify_client::ActorListOptions {
                        my: Some(true),
                        desc: Some(true),
                        ..Default::default()
                    })
                    .with_chunk_size(5)
            },
            move |a| a.id == target,
        )
        .await,
        "actor iteration should yield the created actor"
    );
}

/// Iteration: the Actor version iterator yields the Actor's initial version.
#[tokio::test(flavor = "multi_thread")]
async fn iterate_actor_versions() {
    let client = require_client!();
    let name = actor_name("ver-iter");
    let actor = client
        .actors()
        .create(&actor_definition(&name))
        .await
        .expect("create actor");

    let cleanup_client = client.clone();
    let id = actor.id.clone();
    let _guard = common::Cleanup::new(move || async move {
        let _ = cleanup_client.actor(&id).delete().await;
    });

    assert!(
        common::iter_contains_eventually(
            || client.actor(&actor.id).versions().iterate(),
            |v| v.version_number == "0.0",
        )
        .await,
        "version iteration should yield the initial 0.0 version"
    );
}

/// Iteration: the environment-variable iterator yields a variable we just created.
#[tokio::test(flavor = "multi_thread")]
async fn iterate_actor_env_vars() {
    use apify_client::models::ActorEnvVar;

    let client = require_client!();
    let name = actor_name("envit");
    let actor = client
        .actors()
        .create(&actor_definition(&name))
        .await
        .expect("create actor");

    let cleanup_client = client.clone();
    let id = actor.id.clone();
    let _guard = common::Cleanup::new(move || async move {
        let _ = cleanup_client.actor(&id).delete().await;
    });

    let version_client = client.actor(&actor.id).version("0.0");
    version_client
        .env_vars()
        .create(&ActorEnvVar {
            name: "ITER_VAR".to_string(),
            value: Some("v".to_string()),
            is_secret: Some(false),
            extra: Default::default(),
        })
        .await
        .expect("create env var");

    assert!(
        common::iter_contains_eventually(
            || version_client.env_vars().iterate(),
            |e| e.name == "ITER_VAR",
        )
        .await,
        "env-var iteration should yield the created variable"
    );
}

/// Complex flow: create an Actor with a single version, get it, update it, list builds,
/// and delete it.
#[tokio::test(flavor = "multi_thread")]
async fn actor_crud_flow() {
    let client = require_client!();
    let name = actor_name("actor");

    let actor = client
        .actors()
        .create(&actor_definition(&name))
        .await
        .expect("create actor");
    assert_eq!(actor.name.as_deref(), Some(name.as_str()));

    let cleanup_client = client.clone();
    let cleanup_id = actor.id.clone();
    let _guard = common::Cleanup::new(move || async move {
        let _ = cleanup_client.actor(&cleanup_id).delete().await;
    });

    let actor_client = client.actor(&actor.id);

    // Get.
    let fetched = actor_client.get().await.expect("get actor");
    assert!(fetched.is_some(), "created actor should be retrievable");

    // Update (set title).
    let updated = actor_client
        .update(&json!({ "title": "Rust client test actor" }))
        .await
        .expect("update actor");
    assert_eq!(updated.title.as_deref(), Some("Rust client test actor"));

    // List builds (should succeed even if empty).
    let builds = actor_client
        .builds()
        .list(Default::default())
        .await
        .expect("list actor builds");
    assert!(builds.total >= 0);

    // List versions.
    let versions = actor_client.versions().list().await.expect("list versions");
    assert!(versions.items.iter().any(|v| v.version_number == "0.0"));

    // Delete.
    actor_client.delete().await.expect("delete actor");
    assert!(actor_client
        .get()
        .await
        .expect("get after delete")
        .is_none());
}

/// Actor versions: create -> get -> list -> update -> delete on a fresh Actor.
#[tokio::test(flavor = "multi_thread")]
async fn actor_version_crud_flow() {
    use apify_client::models::ActorVersion;

    let client = require_client!();
    let name = actor_name("ver");

    // Create the Actor with its initial 0.0 version.
    let actor = client
        .actors()
        .create(&actor_definition(&name))
        .await
        .expect("create actor");

    let cleanup_client = client.clone();
    let cleanup_id = actor.id.clone();
    let _guard = common::Cleanup::new(move || async move {
        let _ = cleanup_client.actor(&cleanup_id).delete().await;
    });

    let actor_client = client.actor(&actor.id);

    // Create a new version (0.1) via the collection.
    let new_version = json!({
        "versionNumber": "0.1",
        "sourceType": "SOURCE_FILES",
        "buildTag": "beta",
        "sourceFiles": [
            {
                "name": "Dockerfile",
                "format": "TEXT",
                "content": "FROM apify/actor-node:20\nCOPY . ./\nCMD node main.js"
            },
            {
                "name": "main.js",
                "format": "TEXT",
                "content": "console.log('v0.1');"
            }
        ]
    });
    let created = actor_client
        .versions()
        .create(&new_version)
        .await
        .expect("create version");
    assert_eq!(created.version_number, "0.1");

    // Simple GET: fetch the version by its number.
    let version_client = actor_client.version("0.1");
    let fetched = version_client
        .get()
        .await
        .expect("get version")
        .expect("version 0.1 should exist");
    assert_eq!(fetched.version_number, "0.1");

    // List should include both 0.0 and 0.1.
    let versions = actor_client.versions().list().await.expect("list versions");
    assert!(versions.items.iter().any(|v| v.version_number == "0.1"));

    // Update the version (change its build tag).
    let updated = version_client
        .update(&ActorVersion {
            version_number: "0.1".to_string(),
            source_type: Some("SOURCE_FILES".to_string()),
            actor_path: None,
            extra: serde_json::from_value(json!({
                "buildTag": "latest",
                "sourceFiles": [
                    {
                        "name": "Dockerfile",
                        "format": "TEXT",
                        "content": "FROM apify/actor-node:20\nCOPY . ./\nCMD node main.js"
                    },
                    { "name": "main.js", "format": "TEXT", "content": "console.log('v0.1');" }
                ]
            }))
            .expect("build version extra"),
        })
        .await
        .expect("update version");
    assert_eq!(updated.version_number, "0.1");

    // Delete the version.
    version_client.delete().await.expect("delete version");
    assert!(
        actor_client
            .version("0.1")
            .get()
            .await
            .expect("get after delete")
            .is_none(),
        "version 0.1 should be gone after delete"
    );
}

/// Actor version `actorPath`: set on create, kept by updates of other fields, removed by an upload
/// without it or by `null`.
#[tokio::test(flavor = "multi_thread")]
async fn actor_version_actor_path_flow() {
    let client = require_client!();
    let name = actor_name("ver-path");
    let actor = client
        .actors()
        .create(&actor_definition(&name))
        .await
        .expect("create actor");

    let cleanup_client = client.clone();
    let cleanup_id = actor.id.clone();
    let _guard = common::Cleanup::new(move || async move {
        let _ = cleanup_client.actor(&cleanup_id).delete().await;
    });

    let actor_path = "actors/typescript-actor";
    let source_files = json!([
        {
            "name": "actors/typescript-actor/Dockerfile",
            "format": "TEXT",
            "content": "FROM apify/actor-node:20\nCOPY . ./\nCMD node main.js"
        },
        {
            "name": "actors/typescript-actor/main.js",
            "format": "TEXT",
            "content": "console.log('monorepo');"
        }
    ]);
    let actor_client = client.actor(&actor.id);

    // Create a version with an `actorPath`.
    let created = actor_client
        .versions()
        .create(&json!({
            "versionNumber": "0.1",
            "sourceType": "SOURCE_FILES",
            "buildTag": "beta",
            "sourceFiles": source_files,
            "actorPath": actor_path,
        }))
        .await
        .expect("create version with actorPath");
    assert_eq!(created.actor_path.as_deref(), Some(actor_path));

    let version_client = actor_client.version("0.1");
    let fetched = version_client
        .get()
        .await
        .expect("get version")
        .expect("version 0.1 should exist");
    assert_eq!(fetched.actor_path.as_deref(), Some(actor_path));

    // An update of other fields keeps the path.
    let updated = version_client
        .update(&json!({ "buildTag": "latest" }))
        .await
        .expect("update build tag");
    assert_eq!(updated.actor_path.as_deref(), Some(actor_path));

    // An upload without the path removes it.
    let updated = version_client
        .update(&json!({ "sourceType": "SOURCE_FILES", "sourceFiles": source_files }))
        .await
        .expect("upload without actorPath");
    assert_eq!(updated.actor_path, None);

    // Sending it again with an upload sets it, and `null` removes it.
    let updated = version_client
        .update(&json!({
            "sourceType": "SOURCE_FILES",
            "sourceFiles": source_files,
            "actorPath": actor_path,
        }))
        .await
        .expect("upload with actorPath");
    assert_eq!(updated.actor_path.as_deref(), Some(actor_path));
    let updated = version_client
        .update(&json!({ "actorPath": null }))
        .await
        .expect("remove actorPath");
    assert_eq!(updated.actor_path, None);
}

/// Actor version environment variables: create -> get -> list -> update -> delete.
#[tokio::test(flavor = "multi_thread")]
async fn actor_env_var_crud_flow() {
    use apify_client::models::ActorEnvVar;

    let client = require_client!();
    let name = actor_name("env");

    let actor = client
        .actors()
        .create(&actor_definition(&name))
        .await
        .expect("create actor");

    let cleanup_client = client.clone();
    let cleanup_id = actor.id.clone();
    let _guard = common::Cleanup::new(move || async move {
        let _ = cleanup_client.actor(&cleanup_id).delete().await;
    });

    let version_client = client.actor(&actor.id).version("0.0");

    // Create an environment variable on version 0.0.
    let created = version_client
        .env_vars()
        .create(&ActorEnvVar {
            name: "MY_VAR".to_string(),
            value: Some("hello".to_string()),
            is_secret: Some(false),
            extra: Default::default(),
        })
        .await
        .expect("create env var");
    assert_eq!(created.name, "MY_VAR");

    // Simple GET: fetch the env var by name.
    let env_var_client = version_client.env_var("MY_VAR");
    let fetched = env_var_client
        .get()
        .await
        .expect("get env var")
        .expect("env var should exist");
    assert_eq!(fetched.name, "MY_VAR");

    // List should include it.
    let env_vars = version_client
        .env_vars()
        .list()
        .await
        .expect("list env vars");
    assert!(env_vars.items.iter().any(|e| e.name == "MY_VAR"));

    // Update its value.
    let updated = env_var_client
        .update(&ActorEnvVar {
            name: "MY_VAR".to_string(),
            value: Some("world".to_string()),
            is_secret: Some(false),
            extra: Default::default(),
        })
        .await
        .expect("update env var");
    assert_eq!(updated.name, "MY_VAR");

    // Delete it.
    env_var_client.delete().await.expect("delete env var");
    assert!(
        version_client
            .env_var("MY_VAR")
            .get()
            .await
            .expect("get after delete")
            .is_none(),
        "env var should be gone after delete"
    );
}

/// Simple GET: resolve the default build of an Actor and fetch it.
#[tokio::test(flavor = "multi_thread")]
async fn get_default_build() {
    let client = require_client!();
    let build = client
        .actor("apify/hello-world")
        .default_build(None)
        .await
        .expect("resolve the default build");
    let fetched = build
        .get()
        .await
        .expect("get the default build")
        .expect("the default build should exist");
    assert!(!fetched.id.is_empty());
}

/// Simple GET: listing the webhooks of an Actor.
#[tokio::test(flavor = "multi_thread")]
async fn list_actor_webhooks() {
    let client = require_client!();
    let name = actor_name("actor-webhooks");
    let actor = client
        .actors()
        .create(&actor_definition(&name))
        .await
        .expect("create actor");

    let cleanup_client = client.clone();
    let id = actor.id.clone();
    let _guard = common::Cleanup::new(move || async move {
        let _ = cleanup_client.actor(&id).delete().await;
    });

    let page = client
        .actor(&actor.id)
        .webhooks()
        .list(Default::default())
        .await
        .expect("listing the webhooks of an Actor should succeed");
    assert!(page.total >= 0);
}
