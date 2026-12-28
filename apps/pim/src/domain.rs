mod sync;
use std::collections::BTreeSet;
use std::time::Duration;
use tokio::sync::Notify;

const MIGRATIONS: &[&str] = &[
    events::MIGRATION_SQL,
    "
CREATE TABLE products (
    id TEXT PRIMARY KEY, draft TEXT NOT NULL, approved TEXT,
    pending INTEGER NOT NULL DEFAULT 0, result TEXT, error TEXT,
    retry BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX queued_products ON products(id) WHERE pending=1;
CREATE TABLE navigation (
    id INTEGER PRIMARY KEY CHECK(id=1), tree TEXT NOT NULL, pending INTEGER NOT NULL DEFAULT 0,
    sync_until BIGINT NOT NULL DEFAULT 0
);",
];
static SYNC: Notify = Notify::const_new();

#[derive(Deserialize, Serialize)]
struct Category {
    id: String,
    label: String,
    parent: Option<String>,
}
#[derive(Deserialize, Serialize)]
struct Variant {
    sku: String,
    option: String,
    image: String,
}
#[derive(Deserialize, Serialize)]
struct Product {
    id: String,
    title: String,
    style: String,
    department: String,
    categories: Vec<String>,
    dimension: String,
    material: String,
    room: String,
    variants: Vec<Variant>,
    online: bool,
}
#[derive(Deserialize)]
struct Catalog {
    tree: Vec<Category>,
    products: Vec<Product>,
}
#[derive(Deserialize, Serialize, JsonSchema)]
struct Filter {
    query: Option<String>,
}
#[derive(Deserialize, Serialize, JsonSchema)]
struct Edit {
    id: String,
    title: Option<String>,
    room: Option<String>,
    categories: Option<Vec<String>>,
}
#[derive(Deserialize, Serialize, JsonSchema)]
struct Release {
    id: String,
    online: bool,
}
#[derive(Deserialize, Serialize, JsonSchema)]
struct Move {
    id: String,
    label: Option<String>,
    parent: Option<String>,
}
fn path(tree: &[Category], id: &str) -> Result<BTreeSet<String>> {
    let mut keys = BTreeSet::new();
    let mut next = Some(id);
    while let Some(key) = next {
        ensure!(keys.insert(key.to_owned()), "Category cycle");
        next = tree
            .iter()
            .find(|c| c.id == key)
            .context("Unknown category")?
            .parent
            .as_deref();
    }
    Ok(keys)
}
impl Product {
    fn tags(&self, tree: &[Category]) -> Result<BTreeSet<String>> {
        let mut tags = BTreeSet::new();
        for key in &self.categories {
            tags.extend(path(tree, key)?);
        }
        Ok(tags)
    }
    fn ready(&self, tree: &[Category]) -> Result<()> {
        ensure!(!self.room.is_empty(), "Missing room image");
        ensure!(
            !self.title.trim().is_empty()
                && !self.variants.is_empty()
                && self
                    .variants
                    .iter()
                    .all(|v| !v.image.is_empty() && !v.sku.is_empty()),
            "Incomplete product or variant image"
        );
        ensure!(self.tags(tree)?.len() > 1, "Missing online assignment");
        Ok(())
    }
}
async fn tree(db: &Db) -> Result<Vec<Category>> {
    let json: String = sqlx::query_scalar("SELECT tree FROM navigation")
        .fetch_one(db)
        .await?;
    Ok(serde_json::from_str(&json)?)
}

async fn draft(db: &Db, id: &str) -> Result<(Product, String)> {
    let json: String = sqlx::query_scalar("SELECT draft FROM products WHERE id=$1")
        .bind(id)
        .fetch_optional(db)
        .await?
        .context("Product not found")?;
    Ok((serde_json::from_str(&json)?, json))
}

async fn pim_catalog(db: &Db, input: Filter) -> Result<Value> {
    let nav = tree(db).await?;
    let rows = sqlx::query_as::<_, (String, bool, String, String, bool)>(
        "SELECT draft, pending=1, COALESCE(result,'null'), COALESCE(error,''),
                draft IS DISTINCT FROM approved
         FROM products WHERE strpos(lower(draft),lower($1)) > 0 ORDER BY id",
    )
    .bind(input.query.unwrap_or_default())
    .fetch_all(db)
    .await?;
    let mut items = Vec::with_capacity(rows.len());
    for (text, pending, shopify, error, unreleased) in rows {
        let p: Product = serde_json::from_str(&text)?;
        let result: Value = serde_json::from_str(&shopify)?;
        items.push(json!({
            "product":p, "tags":p.tags(&nav)?, "issue":p.ready(&nav).err().map(|e|e.to_string()),
            "pending":pending, "shopify":result, "error":error, "unreleased":unreleased
        }));
    }
    Ok(json!({"tree":nav,"items":items}))
}
async fn pim_edit(db: &Db, input: Edit) -> Result<Value> {
    let (mut p, original) = draft(db, &input.id).await?;
    if let Some(title) = input.title {
        ensure!(
            !title.trim().is_empty() && title.len() < 150,
            "Invalid title"
        );
        p.title = title;
    }
    if let Some(room) = input.room {
        ensure!(
            room.is_empty() || (1..=18).any(|n| room == format!("R{n:02}")),
            "Use R01 to R18"
        );
        p.room = room
    }
    if let Some(ids) = input.categories {
        p.categories = ids;
    }
    let nav = tree(db).await?;
    p.tags(&nav)?;
    if std::env::var("SHOPIFY_API_KEY").is_ok() && !p.room.is_empty() {
        ensure!(
            mcp::http_client()?
                .head(format!(
                    "https://commerce.headcodecms.com/catalog/{}.jpg",
                    p.room
                ))
                .send()
                .await?
                .status()
                .is_success(),
            "Missing room image"
        );
    }
    let saved = sqlx::query("UPDATE products SET draft=$1 WHERE id=$2 AND draft=$3")
        .bind(serde_json::to_string(&p)?)
        .bind(input.id)
        .bind(original)
        .execute(db)
        .await?;
    ensure!(
        saved.rows_affected() == 1,
        "Product changed. Reload before editing."
    );
    Ok(json!({"draft":p,"issue":p.ready(&nav).err().map(|e|e.to_string())}))
}

async fn pim_release(db: &Db, input: Release) -> Result<Value> {
    let (mut p, original) = draft(db, &input.id).await?;
    if input.online {
        p.ready(&tree(db).await?)?;
    }
    p.online = input.online;
    let saved = sqlx::query(
        "UPDATE products SET draft=$1,approved=$1,pending=1,error=NULL,retry=0
         WHERE id=$2 AND draft=$3",
    )
    .bind(serde_json::to_string(&p)?)
    .bind(input.id)
    .bind(original)
    .execute(db)
    .await?;
    ensure!(
        saved.rows_affected() == 1,
        "Product changed. Review it again before release."
    );
    SYNC.notify_one();
    Ok(json!({"queued":p.id,"online":p.online}))
}

async fn pim_category(db: &Db, input: Move) -> Result<Value> {
    let mut tx = db.begin().await?;
    let previous: String = sqlx::query_scalar("SELECT tree FROM navigation FOR UPDATE")
        .fetch_one(&mut *tx)
        .await?;
    let mut nav: Vec<Category> = serde_json::from_str(&previous)?;
    let node = nav
        .iter_mut()
        .find(|n| n.id == input.id)
        .context("Unknown category")?;
    if let Some(label) = input.label {
        ensure!(
            !label.trim().is_empty() && label.len() < 90,
            "Invalid label"
        );
        node.label = label
    }
    if let Some(parent) = input.parent {
        ensure!(node.parent.is_some(), "Cannot move root");
        node.parent = Some(parent);
    }
    path(&nav, &input.id)?;
    sqlx::query("UPDATE navigation SET tree=$1,pending=1")
        .bind(serde_json::to_string(&nav)?)
        .execute(&mut *tx)
        .await?;
    let products = sqlx::query_scalar::<_, String>(
        "SELECT approved FROM products WHERE approved IS NOT NULL ORDER BY id",
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut ids = vec![];
    for approved in products {
        let p: Product = serde_json::from_str(&approved)?;
        if p.online && p.tags(&nav)?.contains(&input.id) {
            ids.push(p.id)
        }
    }
    sqlx::query("UPDATE products SET pending=1,retry=0 WHERE id=ANY($1)")
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    notify(&mut tx, "navigation.changed").await?;
    tx.commit().await?;
    events::wake();
    SYNC.notify_one();
    Ok(json!({"queued":ids}))
}

async fn notify(c: &mut sqlx::PgConnection, topic: &str) -> Result<()> {
    let event = events::emit(c, &env("MSTACK_URL", "local"), topic, None, json!({})).await?;
    tracing::info!(id=%event.id,topic,"cache event");
    Ok(())
}

// One Shopify sync per store. The lease survives a process restart and expires
// after the network timeout. All HTTP work happens outside transactions.
#[derive(sqlx::FromRow)]
struct Job {
    tree: String,
    approved: Option<String>,
    sync_until: i64,
}

async fn claim(db: &Db) -> Result<Option<Job>> {
    Ok(sqlx::query_as(
        "WITH next AS (
           SELECT approved FROM products WHERE pending=1 AND retry<=EXTRACT(EPOCH FROM now())
           ORDER BY id LIMIT 1
         )
         UPDATE navigation SET sync_until=EXTRACT(EPOCH FROM now())::bigint+330
         WHERE sync_until<=EXTRACT(EPOCH FROM now()) AND (pending=1 OR EXISTS(SELECT FROM next))
         RETURNING tree, CASE WHEN pending=0 THEN (SELECT approved FROM next) END AS approved, sync_until"
    ).fetch_optional(db).await?)
}

async fn step(db: &Db) -> Result<bool> {
    let Some(job) = claim(db).await? else {
        return Ok(false);
    };
    let nav: Vec<Category> = serde_json::from_str(&job.tree)?;
    let product: Option<Product> = job
        .approved
        .as_deref()
        .map(serde_json::from_str)
        .transpose()?;
    let sync = async {
        let api = shopify::Admin::new().await?;
        if let Some(p) = &product {
            sync::product(&api, p, &nav).await
        } else {
            sync::collections(&api, &nav).await?;
            Ok(Value::Null)
        }
    };
    let result = tokio::time::timeout(Duration::from_secs(300), sync).await?;
    finish(db, job, product, result).await?;
    Ok(true)
}

async fn finish(db: &Db, job: Job, product: Option<Product>, result: Result<Value>) -> Result<()> {
    let mut tx = db.begin().await?;
    // A newer release or hierarchy change must remain queued.
    let current = sqlx::query_scalar::<_, bool>(
        "UPDATE navigation SET sync_until=0,
           pending=CASE WHEN tree=$1 AND $2 THEN 0 ELSE pending END
         WHERE sync_until=$3 RETURNING tree=$1",
    )
    .bind(&job.tree)
    .bind(product.is_none() && result.is_ok())
    .bind(job.sync_until)
    .fetch_optional(&mut *tx)
    .await?;
    if current == Some(true)
        && let Some(p) = product
    {
        match &result {
            Ok(value) => {
                let saved = sqlx::query(
                    "UPDATE products SET pending=0,result=$1,error=NULL
                     WHERE id=$2 AND approved=$3",
                )
                .bind(value.to_string())
                .bind(&p.id)
                .bind(job.approved)
                .execute(&mut *tx)
                .await?;
                if saved.rows_affected() == 1 {
                    notify(&mut tx, "product.changed").await?;
                }
            }
            Err(error) => {
                sqlx::query("UPDATE products SET error=$1,retry=$2 WHERE id=$3 AND approved=$4")
                    .bind(error.to_string())
                    .bind(Utc::now().timestamp() + 120)
                    .bind(&p.id)
                    .bind(job.approved)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    tx.commit().await?;
    events::wake();
    result.map(|_| ())
}

fn routes(db: Db) -> Router {
    Router::new().route(
        "/navigation",
        get(move || async move {
            tree(&db)
                .await
                .map(axum::Json)
                .map_err(|_| http::StatusCode::INTERNAL_SERVER_ERROR)
        }),
    )
}

async fn init(db: &Db) -> Result<()> {
    let catalog: Catalog = serde_json::from_str(include_str!("catalog.json"))?;
    let mut tx = db.begin().await?;
    let created =
        sqlx::query("INSERT INTO navigation(id,tree) VALUES(1,$1) ON CONFLICT DO NOTHING")
            .bind(serde_json::to_string(&catalog.tree)?)
            .execute(&mut *tx)
            .await?;
    if created.rows_affected() == 1 {
        for p in catalog.products {
            sqlx::query("INSERT INTO products(id,draft) VALUES($1,$2)")
                .bind(&p.id)
                .bind(serde_json::to_string(&p)?)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

async fn start(db: &Db) -> Result<bool> {
    init(db).await?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["launch-catalog"] {
        let catalog: Catalog = serde_json::from_str(include_str!("catalog.json"))?;
        sqlx::query("UPDATE navigation SET pending=1")
            .execute(db)
            .await?;
        for p in catalog.products {
            let (current, _) = draft(db, &p.id).await?;
            if current.online {
                continue;
            }
            ensure!(
                serde_json::to_value(&current)? == serde_json::to_value(&p)?,
                "Seed changed, use pim_release"
            );
            pim_release(
                db,
                Release {
                    id: p.id,
                    online: true,
                },
            )
            .await?;
        }
        return Ok(true);
    }
    if let [op, id] = args.as_slice() {
        ensure!(op == "release" || op == "withdraw", "Unknown command");
        pim_release(
            db,
            Release {
                id: id.clone(),
                online: op == "release",
            },
        )
        .await?;
        step(db).await?;
        println!(
            "{}",
            pim_catalog(
                db,
                Filter {
                    query: Some(id.clone())
                }
            )
            .await?["items"]
        );
        return Ok(true);
    }
    if std::env::var("SHOPIFY_API_KEY").is_ok() {
        let db = db.clone();
        tokio::spawn(async move {
            loop {
                match step(&db).await {
                    Ok(true) => continue,
                    Ok(false) => (),
                    Err(error) => tracing::warn!(%error,"Shopify sync"),
                }
                tokio::select! {
                    _=SYNC.notified()=>{},
                    _=tokio::time::sleep(Duration::from_secs(30))=>{},
                }
            }
        });
    }
    Ok(false)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn role_readiness_and_hierarchy() -> Result<()> {
        let db = db::test_db(MIGRATIONS).await?;
        init(&db).await?;
        let service = Service {
            db: db.clone(),
            skills: None,
        };
        let (mut parts, _) = http::Request::new(()).into_parts();
        parts.extensions.insert(kit::auth::Caller {
            iss: "test".into(),
            sub: "viewer".into(),
            role: Some("viewer".into()),
            client_id: None,
        });
        let request = || Release {
            id: "COM0031".into(),
            online: true,
        };
        assert!(
            service
                .pim_catalog(
                    AuditParts(parts.clone()),
                    Parameters(Filter {
                        query: Some("COM0031".into())
                    })
                )
                .await
                .is_ok()
        );
        assert!(
            service
                .pim_release(AuditParts(parts), Parameters(request()))
                .await
                .is_err()
        );
        let edit = |room: &str| Edit {
            id: "COM0031".into(),
            title: None,
            categories: None,
            room: Some(room.into()),
        };
        pim_edit(&db, edit("")).await?;
        assert!(pim_release(&db, request()).await.is_err());
        pim_edit(&db, edit("R07")).await?;
        pim_release(&db, request()).await?;
        let (sven, _) = draft(&db, "COM0037").await?;
        assert_eq!(sven.tags(&tree(&db).await?)?.len(), 6);
        let change = |parent: &str| Move {
            id: "pimcat120".into(),
            label: Some("Dining".into()),
            parent: Some(parent.into()),
        };
        assert!(pim_category(&db, change("pimcat122")).await.is_err());
        assert_eq!(
            pim_category(&db, change("pimcat200")).await?["queued"],
            json!(["COM0031"])
        );
        let tags = draft(&db, "COM0031").await?.0.tags(&tree(&db).await?)?;
        assert!(!tags.contains("pimcat100") && tags.contains("pimcat200"));
        let (a, b) = tokio::try_join!(claim(&db), claim(&db))?;
        assert_ne!(a.is_some(), b.is_some());
        let nav_job = a.or(b).unwrap();
        assert!(nav_job.approved.is_none());
        finish(&db, nav_job, None, Ok(Value::Null)).await?;
        let old = claim(&db).await?.unwrap();
        let old_product = serde_json::from_str(old.approved.as_deref().unwrap())?;
        pim_release(
            &db,
            Release {
                online: false,
                ..request()
            },
        )
        .await?;
        finish(&db, old, Some(old_product), Ok(json!({"published":true}))).await?;
        let retry = claim(&db).await?.unwrap();
        let updated: Product = serde_json::from_str(retry.approved.as_deref().unwrap())?;
        assert!(!updated.online);
        finish(&db, retry, Some(updated), Ok(json!({"published":false}))).await?;
        assert!(claim(&db).await?.is_none());
        Ok(())
    }
}
#[cfg(test)]
#[tokio::test]
async fn missed_navigation_hook_is_retried() -> Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let n = Arc::new(AtomicUsize::new(0));
    let seen = n.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/hook", listener.local_addr()?);
    let receiver = Router::new().route(
        "/hook",
        axum::routing::post(move |h: http::HeaderMap, b: String| {
            let seen = seen.clone();
            async move {
                let value = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).unwrap_or_default();
                if !events::verify(
                    "test",
                    value("x-mstack-timestamp"),
                    &b,
                    value("x-mstack-signature"),
                ) {
                    return http::StatusCode::UNAUTHORIZED;
                }
                if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                    http::StatusCode::SERVICE_UNAVAILABLE
                } else {
                    http::StatusCode::NO_CONTENT
                }
            }
        }),
    );
    tokio::spawn(async move {
        let _ = axum::serve(listener, receiver).await;
    });
    let db = db::test_db(MIGRATIONS).await?;
    notify(&mut *db.acquire().await?, "navigation.changed").await?;
    events::spawn_worker(db.clone(), mcp::http_client()?, url, "test".into());
    for _ in 0..100 {
        // Advance the failed delivery's retry deadline without a 30-second sleep.
        if sqlx::query("UPDATE outbox SET retry_at=NULL WHERE attempts=1 AND last_error IS NOT NULL AND retry_at IS NOT NULL")
            .execute(&db).await?.rows_affected()==1 {
            events::wake();
        }
        if sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT FROM outbox WHERE delivered_at IS NOT NULL)",
        )
        .fetch_one(&db)
        .await?
        {
            assert_eq!(n.load(Ordering::SeqCst), 2);
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    anyhow::bail!("missing retry")
}
