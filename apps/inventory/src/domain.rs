const MIGRATIONS: &[&str] = &[
    events::MIGRATION_SQL,
    "CREATE TABLE stock (
        sku TEXT, place TEXT, units BIGINT NOT NULL CHECK (units >= 0),
        PRIMARY KEY (sku, place)
    );
    CREATE TABLE holds (
        id TEXT PRIMARY KEY, sku TEXT NOT NULL, place TEXT NOT NULL,
        qty BIGINT NOT NULL CHECK (qty > 0), expires BIGINT NOT NULL,
        closed INTEGER NOT NULL DEFAULT 0 CHECK (closed IN (0,1)),
        FOREIGN KEY (sku, place) REFERENCES stock
    );
    CREATE INDEX active_holds ON holds (sku, place, expires) WHERE closed = 0;",
];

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
    let now = Utc::now().timestamp();
    let rows = sqlx::query_as::<_, (String, String, i64, i64)>(
        "SELECT s.sku, s.place, s.units, COALESCE(SUM(h.qty), 0)::bigint
         FROM stock s LEFT JOIN holds h
           ON h.sku=s.sku AND h.place=s.place AND h.closed=0 AND h.expires>$1
         WHERE $2='' OR s.sku=$2 GROUP BY s.sku, s.place ORDER BY s.sku, s.place",
    )
    .bind(now)
    .bind(input.sku.unwrap_or_default())
    .fetch_all(db)
    .await?;
    let stock = rows.into_iter().map(|(sku, location, units, reserved)| {
        json!({"sku":sku,"location":location,"available":units-reserved,"reserved":reserved})
    }).collect::<Vec<_>>();
    Ok(json!({"stock":stock,"asOf":now,"mode":"simulation"}))
}

async fn inventory_reserve(db: &Db, input: Hold) -> Result<Value> {
    let Hold {
        id,
        sku,
        location,
        quantity,
    } = input;
    ensure!(
        (1..=999).contains(&quantity) && !id.trim().is_empty() && id.len() <= 96,
        "Invalid quantity or request id"
    );
    let mut tx = db.begin().await?;
    // Each reservation for this location locks the same row. Read the holds
    // in a subsequent statement so a waiting writer sees the previous commit.
    let units: i64 =
        sqlx::query_scalar("SELECT units FROM stock WHERE sku=$1 AND place=$2 FOR UPDATE")
            .bind(&sku)
            .bind(&location)
            .fetch_optional(&mut *tx)
            .await?
            .context("Unknown location or SKU")?;
    let now = Utc::now().timestamp();
    if let Some((item, place, qty, expires, closed)) =
        sqlx::query_as::<_, (String, String, i64, i64, bool)>(
            "SELECT sku, place, qty, expires, closed=1 FROM holds WHERE id=$1",
        )
        .bind(&id)
        .fetch_optional(&mut *tx)
        .await?
    {
        ensure!(
            item == sku && place == location && qty == quantity,
            "Request id already used"
        );
        tx.commit().await?;
        return Ok(json!({"id":id,"reserved":!closed && expires>now,"expires":expires}));
    }
    let held: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(qty),0)::bigint FROM holds
         WHERE sku=$1 AND place=$2 AND closed=0 AND expires>$3",
    )
    .bind(&sku)
    .bind(&location)
    .bind(now)
    .fetch_one(&mut *tx)
    .await?;
    ensure!(units - held >= quantity, "Not enough units available");
    let expires = now + 600;
    let inserted = sqlx::query(
        "INSERT INTO holds(id,sku,place,qty,expires) VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
    )
    .bind(&id)
    .bind(&sku)
    .bind(&location)
    .bind(quantity)
    .bind(expires)
    .execute(&mut *tx)
    .await?;
    ensure!(inserted.rows_affected() == 1, "Request id already used");
    let event = events::emit(
        &mut tx,
        SERVICE_NAME,
        "inventory.reserved",
        None,
        json!({"sku":sku,"location":location}),
    )
    .await?;
    tx.commit().await?;
    events::wake();
    tracing::info!(id=%event.id,"demo reservation");
    Ok(json!({"id":id,"reserved":true,"expires":expires}))
}

async fn inventory_release(db: &Db, input: Reference) -> Result<Value> {
    let count = sqlx::query("UPDATE holds SET closed=1 WHERE id=$1 AND closed=0")
        .bind(input.id)
        .execute(db)
        .await?
        .rows_affected();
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
    if !sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT FROM stock)")
        .fetch_one(db)
        .await?
    {
        #[derive(Deserialize)]
        struct Entry {
            sku: String,
            salzburg: i64,
            wien: i64,
        }
        let seed: Vec<Entry> = serde_json::from_str(include_str!("locations.json"))?;
        let mut tx = db.begin().await?;
        for row in seed {
            sqlx::query(
                "INSERT INTO stock VALUES($1,'Salzburg',$2),($1,'Wien',$3) ON CONFLICT DO NOTHING",
            )
            .bind(row.sku)
            .bind(row.salzburg)
            .bind(row.wien)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
    }
    Ok(false)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn concurrent_reservations_release_retry_and_timeout() -> Result<()> {
        let db = db::test_db(MIGRATIONS).await?;
        start(&db).await?;
        let request = |id: String| Hold {
            id,
            sku: "COM0001-B".into(),
            location: "Wien".into(),
            quantity: 1,
        };
        sqlx::query("UPDATE stock SET units=100 WHERE sku='COM0001-B' AND place='Wien'")
            .execute(&db)
            .await?;
        let mut attempts = tokio::task::JoinSet::new();
        for n in 0..200 {
            let client = db.clone();
            attempts.spawn(async move { inventory_reserve(&client, request(n.to_string())).await });
        }
        let mut winners = vec![];
        while let Some(attempt) = attempts.join_next().await {
            match attempt? {
                Ok(v) => winners.push(v["id"].as_str().unwrap().to_string()),
                Err(err) => assert_eq!(err.to_string(), "Not enough units available"),
            }
        }
        assert_eq!(winners.len(), 100);
        let winner = &winners[0];
        let reserve = |id: &str| inventory_reserve(&db, request(id.to_string()));
        assert_eq!(reserve(winner).await?["reserved"], true);
        let counts: (i64, i64) =
            sqlx::query_as("SELECT (SELECT count(*) FROM holds), (SELECT count(*) FROM outbox)")
                .fetch_one(&db)
                .await?;
        assert_eq!(counts, (100, 100));
        for expected in [1, 0] {
            assert_eq!(
                inventory_release(&db, Reference { id: winner.into() }).await?["released"],
                expected
            );
        }
        assert_eq!(reserve(winner).await?["reserved"], false);
        reserve("new").await?;
        sqlx::query("UPDATE holds SET expires=0")
            .execute(&db)
            .await?;
        assert_eq!(reserve("again").await?["reserved"], true);
        Ok(())
    }
}
