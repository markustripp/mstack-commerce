mod sync;
use std::collections::BTreeSet;
const MIGRATIONS:&[&str]=&[events::MIGRATION_SQL,"CREATE TABLE products(id TEXT PRIMARY KEY,draft TEXT NOT NULL,approved TEXT, pending INTEGER NOT NULL DEFAULT 0, result TEXT, error TEXT, retry INTEGER NOT NULL DEFAULT 0);
 CREATE TABLE navigation(id INTEGER PRIMARY KEY, tree TEXT NOT NULL,pending INTEGER NOT NULL DEFAULT 0);"];
// A single worker owns this database and serializes releases with Shopify writes.
static WRITER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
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
async fn tree(c: &turso::Connection) -> Result<Vec<Category>> {
    let row = c
        .query("SELECT tree FROM navigation", ())
        .await?
        .next()
        .await?
        .context("No navigation")?;
    Ok(serde_json::from_str(&row.get::<String>(0)?)?)
}
async fn draft(c: &turso::Connection, id: &str) -> Result<Product> {
    let row = c
        .query("SELECT draft FROM products WHERE id=?1", [id])
        .await?
        .next()
        .await?
        .context("Product not found")?;
    Ok(serde_json::from_str(&row.get::<String>(0)?)?)
}
async fn pim_catalog(db: &Db, input: Filter) -> Result<Value> {
    let c = db.connect()?;
    let nav = tree(&c).await?;
    let q = input.query.unwrap_or_default().to_lowercase();
    let mut rows=c.query("SELECT draft,pending,COALESCE(result,'null'),COALESCE(error,''), COALESCE(approved,'') FROM products ORDER BY id",()).await?;
    let mut items = vec![];
    while let Some(row) = rows.next().await? {
        let text = row.get::<String>(0)?;
        if !text.to_lowercase().contains(&q) {
            continue;
        }
        let p: Product = serde_json::from_str(&text)?;
        let result: Value = serde_json::from_str(&row.get::<String>(2)?)?;
        items.push(json!({"product":p,"tags":p.tags(&nav)?,"issue":p.ready(&nav).err().map(|e|e.to_string()),"pending":row.get::<i64>(1)?==1,"shopify":result,"error":row.get::<String>(3)?,"unreleased":text!=row.get::<String>(4)?}))
    }
    Ok(json!({"tree":nav,"items":items}))
}
async fn pim_edit(db: &Db, input: Edit) -> Result<Value> {
    let _guard = WRITER.lock().await;
    let c = db.connect()?;
    let mut p = draft(&c, &input.id).await?;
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
    let nav = tree(&c).await?;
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
    c.execute(
        "UPDATE products SET draft=?1 WHERE id=?2",
        (serde_json::to_string(&p)?, input.id),
    )
    .await?;
    Ok(json!({"draft":p,"issue":p.ready(&nav).err().map(|e|e.to_string())}))
}
async fn pim_release(db: &Db, input: Release) -> Result<Value> {
    let _guard = WRITER.lock().await;
    let c = db.connect()?;
    let mut p = draft(&c, &input.id).await?;
    if input.online {
        p.ready(&tree(&c).await?)?;
    }
    p.online = input.online;
    c.execute(
        "UPDATE products SET draft=?1,approved=?1,pending=1,error=NULL,retry=0 WHERE id=?2",
        (serde_json::to_string(&p)?, input.id),
    )
    .await?;
    Ok(json!({"queued":p.id,"online":p.online}))
}
async fn pim_category(db: &Db, input: Move) -> Result<Value> {
    let _guard = WRITER.lock().await;
    let c = db.connect()?;
    let mut nav = tree(&c).await?;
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
    db::transaction(&c, anyhow::Error::from, || async {
        c.execute(
            "UPDATE navigation SET tree=?1,pending=1",
            [serde_json::to_string(&nav)?],
        )
        .await?;
        let mut rows = c
            .query(
                "SELECT approved FROM products WHERE approved IS NOT NULL",
                (),
            )
            .await?;
        let mut ids = vec![];
        while let Some(r) = rows.next().await? {
            let p: Product = serde_json::from_str(&r.get::<String>(0)?)?;
            if p.online && p.tags(&nav)?.contains(&input.id) {
                ids.push(p.id)
            }
        }
        drop(rows);
        for id in &ids {
            c.execute(
                "UPDATE products SET pending=1,retry=0 WHERE id=?1",
                [id.as_str()],
            )
            .await?;
        }
        notify(&c, "navigation.changed").await?;
        Ok(json!({"queued":ids}))
    })
    .await
}
async fn notify(c: &turso::Connection, topic: &str) -> Result<()> {
    let event = events::emit(c, &env("MSTACK_URL", "local"), topic, None, json!({})).await?;
    tracing::info!(id=%event.id,topic,"cache event");
    Ok(())
}
async fn step(db: &Db) -> Result<bool> {
    let _guard = WRITER.lock().await;
    let c = db.connect()?;
    if c.query("SELECT 1 FROM navigation WHERE pending=1", ())
        .await?
        .next()
        .await?
        .is_some()
    {
        sync::collections(&shopify::Admin::new().await?, &tree(&c).await?).await?;
        c.execute("UPDATE navigation SET pending=0", ()).await?;
        return Ok(true);
    }
    let row = c
        .query(
            "SELECT approved FROM products WHERE pending=1 AND retry<=?1 ORDER BY id LIMIT 1",
            [Utc::now().timestamp()],
        )
        .await?
        .next()
        .await?;
    let Some(row) = row else { return Ok(false) };
    let p: Product = serde_json::from_str(&row.get::<String>(0)?)?;
    let result = sync::product(&shopify::Admin::new().await?, &p, &tree(&c).await?).await;
    match result {
        Ok(value) => {
            tracing::info!(id=%p.id,"catalog synced");
            db::transaction(&c, anyhow::Error::from, || async {
                c.execute(
                    "UPDATE products SET pending=0,result=?1,error=NULL WHERE id=?2",
                    (value.to_string(), p.id.as_str()),
                )
                .await?;
                notify(&c, "product.changed").await
            })
            .await?
        }
        Err(e) => {
            c.execute(
                "UPDATE products SET error=?1,retry=?2 WHERE id=?3",
                (e.to_string(), Utc::now().timestamp() + 120, p.id),
            )
            .await?;
            return Err(e);
        }
    }
    Ok(true)
}
fn routes(db: Db) -> Router {
    Router::new().route(
        "/navigation",
        get(move || async move {
            let c = db
                .connect()
                .map_err(|_| http::StatusCode::INTERNAL_SERVER_ERROR)?;
            tree(&c)
                .await
                .map(axum::Json)
                .map_err(|_| http::StatusCode::INTERNAL_SERVER_ERROR)
        }),
    )
}
async fn init(db: &Db) -> Result<()> {
    let c = db.connect()?;
    if c.query("SELECT 1 FROM navigation", ())
        .await?
        .next()
        .await?
        .is_none()
    {
        let catalog: Catalog = serde_json::from_str(include_str!("catalog.json"))?;
        db::transaction(&c, anyhow::Error::from, || async {
            c.execute(
                "INSERT INTO navigation VALUES(1,?1,0)",
                [serde_json::to_string(&catalog.tree)?],
            )
            .await?;
            for p in &catalog.products {
                c.execute(
                    "INSERT INTO products(id,draft) VALUES(?1,?2)",
                    (p.id.as_str(), serde_json::to_string(p)?),
                )
                .await?;
            }
            Ok(())
        })
        .await?;
    }
    Ok(())
}
async fn start(db: &Db) -> Result<bool> {
    init(db).await?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["launch-catalog"] {
        let c = db.connect()?;
        let catalog: Catalog = serde_json::from_str(include_str!("catalog.json"))?;
        c.execute("UPDATE navigation SET pending=1", ()).await?;
        for p in catalog.products {
            let current = draft(&c, &p.id).await?;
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
                tokio::time::sleep(std::time::Duration::from_secs(3)).await;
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
        let db = Db::open(":memory:").await?;
        db.migrate(MIGRATIONS).await?;
        init(&db).await?;
        let service = Service {
            db: db.clone(),
            data_dir: PathBuf::new(),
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
                    Extension(parts.clone()),
                    Parameters(Filter {
                        query: Some("COM0031".into())
                    })
                )
                .await
                .is_ok()
        );
        assert!(
            service
                .pim_release(Extension(parts), Parameters(request()))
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
        let c = db.connect()?;
        let sven = draft(&c, "COM0037").await?;
        assert_eq!(sven.tags(&tree(&c).await?)?.len(), 6);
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
        let tags = draft(&c, "COM0031").await?.tags(&tree(&c).await?)?;
        assert!(!tags.contains("pimcat100") && tags.contains("pimcat200"));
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
    let db = Db::open(":memory:").await?;
    db.migrate(MIGRATIONS).await?;
    let c = db.connect()?;
    notify(&c, "navigation.changed").await?;
    events::spawn_worker(db, mcp::http_client()?, url, "test".into());
    for _ in 0..60 {
        if c.query("SELECT 1 FROM outbox WHERE delivered_at IS NOT NULL", ())
            .await?
            .next()
            .await?
            .is_some()
        {
            assert_eq!(n.load(Ordering::SeqCst), 2);
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    anyhow::bail!("missing retry")
}
