use axum::{body::Bytes, extract::State, routing::post};
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, KeyInit, Mac};
use http::{HeaderMap, StatusCode};
use shopify::Admin;
const MIGRATIONS: &[&str] = &[
    events::MIGRATION_SQL,
    "CREATE TABLE deliveries(id TEXT PRIMARY KEY, received TEXT NOT NULL);
     CREATE TABLE sales(
        order_id TEXT PRIMARY KEY, version TEXT NOT NULL, day TEXT NOT NULL,
        paid INTEGER NOT NULL, cancelled INTEGER NOT NULL, checked TEXT NOT NULL
     );
     CREATE INDEX sales_day ON sales(day);
     CREATE TABLE lines(
        order_id TEXT REFERENCES sales, line_id TEXT, sku TEXT NOT NULL,
        qty BIGINT NOT NULL, refunded BIGINT NOT NULL, PRIMARY KEY(order_id,line_id)
     );",
    "ALTER TABLE sales ADD COLUMN snapshot_hash BYTEA;",
];

#[derive(Deserialize, Serialize, JsonSchema)]
struct Filter {
    date: Option<String>,
}
#[derive(Deserialize, Serialize, JsonSchema)]
struct Window {
    days: Option<u32>,
}
// A webhook is a signal only. Never persist its customer data. Read the
// authoritative order so retries and late refunds converge on the same state.
const FIELDS: &str = "id createdAt updatedAt cancelledAt displayFinancialStatus lineItems(first:100){pageInfo{hasNextPage} nodes{id sku quantity}} refunds{refundLineItems(first:100){pageInfo{hasNextPage} nodes{quantity lineItem{id}}}}";
fn items(value: &Value) -> Result<&Vec<Value>> {
    ensure!(
        value["pageInfo"]["hasNextPage"] != true,
        "Order exceeds demo limit"
    );
    value["nodes"].as_array().context("Missing order lines")
}
async fn save(db: &Db, order: &Value, delivery: Option<&str>) -> Result<()> {
    use sha2::Digest;

    let id = order["id"].as_str().context("Missing order")?;
    let version = order["updatedAt"].as_str().context("Missing timestamp")?;
    chrono::DateTime::parse_from_rfc3339(version)?;
    let day =
        chrono::DateTime::parse_from_rfc3339(order["createdAt"].as_str().context("Missing date")?)?
            .with_timezone(&chrono_tz::Europe::Vienna)
            .date_naive()
            .to_string();
    let paid = matches!(
        order["displayFinancialStatus"].as_str(),
        Some("PAID" | "PARTIALLY_REFUNDED" | "REFUNDED")
    );
    let cancelled = !order["cancelledAt"].is_null();
    let mut refunds = std::collections::HashMap::<&str, i64>::new();
    for refund in order["refunds"].as_array().context("Missing refunds")? {
        for l in items(&refund["refundLineItems"])? {
            *refunds
                .entry(l["lineItem"]["id"].as_str().context("Missing line")?)
                .or_default() += l["quantity"].as_i64().context("Missing quantity")?;
        }
    }
    let now = Utc::now().to_rfc3339();
    let mut tx = db.begin().await?;
    if let Some(key) = delivery
        && sqlx::query("INSERT INTO deliveries VALUES($1,$2) ON CONFLICT DO NOTHING")
            .bind(key)
            .bind(&now)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            == 0
    {
        tx.commit().await?;
        return Ok(());
    }

    // The upsert serializes replacement of the lines for this order, including
    // races between a webhook and the scheduled reconciliation. Two changes
    // can share a timestamp. Ignore an identical snapshot, not the second change.
    let hash = sha2::Sha256::digest(serde_json::to_vec(order)?);
    let saved = sqlx::query(
        "INSERT INTO sales(order_id, version, day, paid, cancelled, checked, snapshot_hash)
         VALUES($1,$2,$3,$4,$5,$6,$7)
         ON CONFLICT (order_id) DO UPDATE SET
            version=EXCLUDED.version, day=EXCLUDED.day, paid=EXCLUDED.paid,
            cancelled=EXCLUDED.cancelled, checked=EXCLUDED.checked, snapshot_hash=EXCLUDED.snapshot_hash
         WHERE sales.version::timestamptz <= EXCLUDED.version::timestamptz
           AND sales.snapshot_hash IS DISTINCT FROM EXCLUDED.snapshot_hash",
    )
    .bind(id)
    .bind(version)
    .bind(&day)
    .bind(i32::from(paid))
    .bind(i32::from(cancelled))
    .bind(now)
    .bind(hash.as_slice())
    .execute(&mut *tx)
    .await?;
    if saved.rows_affected() == 0 {
        tx.commit().await?;
        return Ok(());
    }
    sqlx::query("DELETE FROM lines WHERE order_id=$1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    for l in items(&order["lineItems"])? {
        let line = l["id"].as_str().context("Missing line ID")?;
        let sku = l["sku"].as_str().unwrap_or("unknown");
        let qty = l["quantity"].as_i64().context("Missing quantity")?;
        sqlx::query("INSERT INTO lines VALUES($1,$2,$3,$4,$5)")
            .bind(id)
            .bind(line)
            .bind(sku)
            .bind(qty)
            .bind(refunds.get(line).copied().unwrap_or_default())
            .execute(&mut *tx)
            .await?;
    }
    let event = events::emit(
        &mut tx,
        SERVICE_NAME,
        "sales.updated",
        None,
        json!({"day":day}),
    )
    .await?;
    tx.commit().await?;
    events::wake();
    tracing::info!(id=%event.id,"sales updated");
    Ok(())
}
fn valid(secret: &str, body: &[u8], signature: &str) -> bool {
    if secret.is_empty() {
        return false;
    }
    let (Ok(raw), Ok(mut mac)) = (
        STANDARD.decode(signature),
        Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()),
    ) else {
        return false;
    };
    mac.update(body);
    mac.verify_slice(&raw).is_ok()
}
async fn webhook(State(db): State<Db>, headers: HeaderMap, body: Bytes) -> StatusCode {
    let get = |key: &str| {
        headers
            .get(key)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    };
    if get("x-shopify-shop-domain") != shopify::STORE
        || !valid(
            &env("SHOPIFY_API_SECRET", ""),
            &body,
            get("x-shopify-hmac-sha256"),
        )
    {
        return StatusCode::UNAUTHORIZED;
    }
    let key = get("x-shopify-webhook-id");
    if key.is_empty() || key.len() > 128 {
        return StatusCode::BAD_REQUEST;
    }
    let field = match get("x-shopify-topic") {
        "orders/create" | "orders/updated" | "orders/paid" | "orders/cancelled" => "id",
        "refunds/create" => "order_id",
        _ => return StatusCode::BAD_REQUEST,
    };
    let Some(id) = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| v[field].as_u64())
    else {
        return StatusCode::BAD_REQUEST;
    };
    let result: Result<()> = async {
        if sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT FROM deliveries WHERE id=$1)")
            .bind(key)
            .fetch_one(&db)
            .await?
        {
            return Ok(());
        }
        let data = Admin::new()
            .await?
            .query(
                &format!("query($id:ID!){{order(id:$id){{{FIELDS}}}}}"),
                json!({"id":format!("gid://shopify/Order/{id}")}),
            )
            .await?;
        save(&db, &data["order"], Some(key)).await
    }
    .await;
    if let Err(e) = result {
        tracing::warn!(error=%e,"webhook retry");
        StatusCode::SERVICE_UNAVAILABLE
    } else {
        StatusCode::OK
    }
}
async fn order_report(db: &Db, input: Filter) -> Result<Value> {
    let day = input.date.unwrap_or_default();
    if !day.is_empty() {
        chrono::NaiveDate::parse_from_str(&day, "%Y-%m-%d")?;
    }
    let rows = sqlx::query_as::<_, (String, i64, i64, i64, i64, String)>(
        "SELECT sku, SUM(qty)::bigint, SUM(qty*paid)::bigint, SUM(qty*cancelled)::bigint,
                SUM(refunded)::bigint, MAX(checked)
         FROM lines JOIN sales USING(order_id)
         WHERE day=$1 OR $1='' GROUP BY sku ORDER BY sku",
    )
    .bind(&day)
    .fetch_all(db)
    .await?;
    let totals=rows.into_iter().map(|(sku, ordered, paid, cancelled, refunded, checked)| {
        json!({"sku":sku,"ordered":ordered,"paid":paid,"cancelled":cancelled,"refunded":refunded,"checked":checked})
    }).collect::<Vec<_>>();
    Ok(json!({"date":day,"zone":"Europe/Vienna","totals":totals}))
}
async fn order_reconcile(db: &Db, input: Window) -> Result<Value> {
    let days = input.days.unwrap_or(7).clamp(1, 60);
    let from = (Utc::now() - chrono::Duration::days(days.into())).to_rfc3339();
    let api = Admin::new().await?;
    let mut cursor = Value::Null;
    let mut count = 0;
    loop {
        let data=api.query("query($q:String!,$after:String){orders(first:30,sortKey:UPDATED_AT,query:$q,after:$after){nodes{id} pageInfo{endCursor hasNextPage}}}",json!({"q":format!("updated_at:>='{from}'"),"after":cursor})).await?;
        let batch = &data["orders"];
        for row in batch["nodes"].as_array().context("Missing orders")? {
            let data = api
                .query(
                    &format!("query($id:ID!){{order(id:$id){{{FIELDS}}}}}"),
                    json!({"id":row["id"]}),
                )
                .await?;
            save(db, &data["order"], None).await?;
            count += 1;
        }
        if batch["pageInfo"]["hasNextPage"] != true {
            break;
        }
        cursor = batch["pageInfo"]["endCursor"].clone();
    }
    Ok(json!({"checked":count,"since":from}))
}
fn routes(db: Db) -> Router {
    Router::new()
        .route("/webhooks/shopify", post(webhook))
        .with_state(db)
}
async fn start(db: &Db) -> Result<bool> {
    if std::env::args().nth(1).as_deref() == Some("report") {
        println!("{}", order_report(db, Filter { date: None }).await?);
        return Ok(true);
    }
    let db = db.clone();
    if std::env::var("SHOPIFY_API_KEY").is_ok() {
        tokio::spawn(async move {
            loop {
                if let Err(e) = order_reconcile(&db, Window { days: Some(7) }).await {
                    tracing::warn!(error=%e,"reconciliation failed")
                }
                tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
            }
        });
    }
    Ok(false)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn duplicates_cancellation_and_refunds() -> Result<()> {
        let db = db::test_db(MIGRATIONS).await?;
        let mut order = json!({"id":"gid://shopify/Order/1","createdAt":"2026-07-12T23:15:00Z","updatedAt":"2026-07-12T23:15:00Z","displayFinancialStatus":"PAID","lineItems":{"nodes":[{"id":"a","quantity":2,"sku":"COM0031-A"}]},"refunds":[]});
        tokio::try_join!(save(&db, &order, Some("a")), save(&db, &order, Some("a")))?;
        save(&db, &order, None).await?;
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM outbox")
                .fetch_one(&db)
                .await?,
            1
        );
        let old = order.clone();
        order["refunds"] =
            json!([{"refundLineItems":{"nodes":[{"lineItem":{"id":"a"},"quantity":1}]}}]);
        // A refund can arrive at the same timestamp as the original order.
        save(&db, &order, Some("refund")).await?;
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT refunded FROM lines")
                .fetch_one(&db)
                .await?,
            1
        );
        order["cancelledAt"] = json!("2026-07-13T00:15:00Z");
        order["updatedAt"] = order["cancelledAt"].clone();
        tokio::try_join!(save(&db, &order, None), save(&db, &old, Some("late")))?;
        // A differently formatted UTC offset must not override a newer snapshot.
        let mut delayed = old;
        delayed["updatedAt"] = json!("2026-07-13T01:15:00+02:00");
        save(&db, &delayed, Some("delayed")).await?;
        let r = order_report(
            &db,
            Filter {
                date: Some("2026-07-13".into()),
            },
        )
        .await?;
        let line = &r["totals"][0];
        assert_eq!(line["ordered"], 2);
        assert_eq!(line["refunded"], 1);
        assert_eq!(line["cancelled"], 2);
        Ok(())
    }
    #[test]
    fn raw_signature() -> Result<()> {
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(b"example")?;
        mac.update(b"body");
        let sig = STANDARD.encode(mac.finalize().into_bytes());
        assert!(valid("example", b"body", &sig));
        assert!(!valid("example", b"Body", &sig));
        Ok(())
    }
}
