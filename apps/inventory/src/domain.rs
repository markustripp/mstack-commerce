const MIGRATIONS:&[&str]=&[events::MIGRATION_SQL,"
CREATE TABLE stock(sku TEXT NOT NULL,place TEXT NOT NULL,units INTEGER NOT NULL,PRIMARY KEY(sku,place));
CREATE TABLE holds(id TEXT PRIMARY KEY,sku TEXT NOT NULL,place TEXT NOT NULL,qty INTEGER NOT NULL,expires INTEGER NOT NULL,closed INTEGER DEFAULT 0);"];
// The demo runs one writer per Turso file. Serialize the availability check
// with its reservation, including the last unit in a location.
static WRITER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
#[derive(Deserialize, Serialize, JsonSchema)]
struct Filter {
    sku: Option<String>,
}
#[derive(Deserialize, Serialize, JsonSchema)]
struct Hold {
    id: String,
    sku: String,
    location: String,
    quantity: i64,
}
#[derive(Deserialize, Serialize, JsonSchema)]
struct Reference {
    id: String,
}
async fn inventory_stock(db: &Db, input: Filter) -> Result<Value> {
    let c = db.connect()?;
    let now = Utc::now().timestamp();
    let mut rows=c.query("SELECT s.sku,s.place,s.units,COALESCE(SUM(h.qty),0) FROM stock s LEFT JOIN holds h ON h.sku=s.sku AND h.place=s.place AND h.closed=0 AND h.expires>?1 WHERE ?2='' OR s.sku=?2 GROUP BY s.sku,s.place,s.units ORDER BY s.sku,s.place",(now,input.sku.unwrap_or_default())).await?;
    let mut result = vec![];
    while let Some(r) = rows.next().await? {
        let units = r.get::<i64>(2)?;
        let reserved = r.get::<i64>(3)?;
        result.push(json!({"sku":r.get::<String>(0)?,"location":r.get::<String>(1)?,"available":units-reserved,"reserved":reserved}))
    }
    Ok(json!({"stock":result,"asOf":now,"mode":"simulation"}))
}
async fn inventory_reserve(db: &Db, input: Hold) -> Result<Value> {
    ensure!(
        (1..=999).contains(&input.quantity) && !input.id.trim().is_empty() && input.id.len() <= 96,
        "Invalid quantity or request id"
    );
    let _guard = WRITER.lock().await;
    let c = db.connect()?;
    db::transaction(&c,anyhow::Error::from,||async{
        let now=Utc::now().timestamp();
        let key=input.id.as_str();
        if let Some(row)=c.query("SELECT sku,place,qty,expires,closed FROM holds WHERE id=?1",[key]).await?.next().await?{
            ensure!(row.get::<String>(0)?==input.sku&&row.get::<String>(1)?==input.location&&row.get::<i64>(2)?==input.quantity,"Request id already used");
            let expires=row.get::<i64>(3)?;
            return Ok(json!({"id":key,"reserved":row.get::<i64>(4)?==0&&expires>now,"expires":expires}))
        }
        let sku=input.sku.as_str();let location=input.location.as_str();
        let available=c.query("SELECT units-(SELECT COALESCE(SUM(qty),0) FROM holds WHERE sku=?1 AND place=?2 AND expires>?3 AND closed=0) FROM stock WHERE sku=?1 AND place=?2",(sku,location,now)).await?.next().await?.context("Unknown location or SKU")?.get::<i64>(0)?;
        ensure!(available>=input.quantity,"Not enough units available");
        let expires=now+600;
        c.execute("INSERT INTO holds(id,sku,place,qty,expires) VALUES(?1,?2,?3,?4,?5)",(key,sku,location,input.quantity,expires)).await?;
        let event=events::emit(&c,"commerce-inventory","inventory.reserved",None,json!({"sku":sku,"location":location})).await?;
        tracing::info!(id=%event.id,"demo reservation");
        Ok(json!({"id":key,"reserved":true,"expires":expires}))
    }).await
}
async fn inventory_release(db: &Db, input: Reference) -> Result<Value> {
    let _guard = WRITER.lock().await;
    let count = db
        .connect()?
        .execute(
            "UPDATE holds SET closed=1 WHERE id=?1 AND closed=0",
            [input.id],
        )
        .await?;
    Ok(json!({"released":count}))
}
fn routes(db: Db) -> Router {
    Router::new().route(
        "/availability/{sku}",
        get(
            move |axum::extract::Path(sku): axum::extract::Path<String>| async move {
                inventory_stock(&db, Filter { sku: Some(sku) })
                    .await
                    .map(axum::Json)
                    .map_err(|_| http::StatusCode::INTERNAL_SERVER_ERROR)
            },
        ),
    )
}
async fn start(db: &Db) -> Result<bool> {
    let c = db.connect()?;
    if c.query("SELECT 1 FROM stock LIMIT 1", ())
        .await?
        .next()
        .await?
        .is_none()
    {
        #[derive(Deserialize)]
        struct Entry {
            sku: String,
            salzburg: i64,
            wien: i64,
        }
        let seed: Vec<Entry> = serde_json::from_str(include_str!("locations.json"))?;
        db::transaction(&c, anyhow::Error::from, || async {
            for row in &seed {
                c.execute(
                    "INSERT INTO stock VALUES(?1,'Salzburg',?2),(?1,'Wien',?3)",
                    (row.sku.as_str(), row.salzburg, row.wien),
                )
                .await?;
            }
            Ok(())
        })
        .await?;
    }
    Ok(false)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn last_unit_release_retry_and_timeout() -> Result<()> {
        let db = Db::open(":memory:").await?;
        db.migrate(MIGRATIONS).await?;
        start(&db).await?;
        let reserve = |id: &str| {
            inventory_reserve(
                &db,
                Hold {
                    id: id.into(),
                    sku: "COM0001-B".into(),
                    location: "Wien".into(),
                    quantity: 1,
                },
            )
        };
        let (a, b) = tokio::join!(reserve("till"), reserve("web"));
        assert_ne!(a.is_ok(), b.is_ok());
        let winner = if a.is_ok() { "till" } else { "web" };
        assert_eq!(reserve(winner).await?["reserved"], true);
        for expected in [1, 0] {
            assert_eq!(
                inventory_release(&db, Reference { id: winner.into() }).await?["released"],
                expected
            );
        }
        assert_eq!(reserve(winner).await?["reserved"], false);
        reserve("new").await?;
        db.connect()?
            .execute("UPDATE holds SET expires=0", ())
            .await?;
        assert_eq!(reserve("again").await?["reserved"], true);
        Ok(())
    }
}
