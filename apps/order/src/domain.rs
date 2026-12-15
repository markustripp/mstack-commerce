use axum::{body::Bytes, extract::State, routing::post};
use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, KeyInit, Mac};
use http::{HeaderMap, StatusCode};
use shopify::Admin;
const MIGRATIONS:&[&str]=&[events::MIGRATION_SQL,"
CREATE TABLE deliveries(id TEXT PRIMARY KEY,received TEXT NOT NULL);
CREATE TABLE sales(order_id TEXT PRIMARY KEY,version TEXT NOT NULL,day TEXT NOT NULL,paid INTEGER NOT NULL,cancelled INTEGER NOT NULL,checked TEXT NOT NULL);
CREATE TABLE lines(order_id TEXT NOT NULL,line_id TEXT NOT NULL,sku TEXT NOT NULL,qty INTEGER NOT NULL,refunded INTEGER NOT NULL,PRIMARY KEY(order_id,line_id));"];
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
    let id = order["id"].as_str().context("Missing order")?;
    let version = order["updatedAt"].as_str().context("Missing timestamp")?;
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
    let c = db.connect()?;
    db::transaction(&c, anyhow::Error::from, || async {
        if let Some(key) = delivery
            && c.execute(
                "INSERT OR IGNORE INTO deliveries VALUES(?1,?2)",
                (key, now.as_str()),
            )
            .await?
                == 0
        {
            return Ok(());
        }
        if c.query(
            "SELECT 1 FROM sales WHERE order_id=?1 AND version>?2",
            (id, version),
        )
        .await?
        .next()
        .await?
        .is_some()
        {
            return Ok(());
        }
        c.execute(
            "INSERT OR REPLACE INTO sales VALUES(?1,?2,?3,?4,?5,?6)",
            (
                id,
                version,
                day.as_str(),
                paid as i64,
                cancelled as i64,
                now.as_str(),
            ),
        )
        .await?;
        c.execute("DELETE FROM lines WHERE order_id=?1", [id])
            .await?;
        for l in items(&order["lineItems"])? {
            let line = l["id"].as_str().context("Missing line ID")?;
            let sku = l["sku"].as_str().unwrap_or("unknown");
            let qty = l["quantity"].as_i64().context("Missing quantity")?;
            c.execute(
                "INSERT INTO lines VALUES(?1,?2,?3,?4,?5)",
                (
                    id,
                    line,
                    sku,
                    qty,
                    refunds.get(line).copied().unwrap_or_default(),
                ),
            )
            .await?;
        }
        let event = events::emit(
            &c,
            "commerce-order",
            "sales.updated",
            None,
            json!({"day":day}),
        )
        .await?;
        tracing::info!(id=%event.id,"sales updated");
        Ok(())
    })
    .await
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
        if db
            .connect()?
            .query("SELECT 1 FROM deliveries WHERE id=?1", [key])
            .await?
            .next()
            .await?
            .is_some()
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
    let c = db.connect()?;
    let mut rows=c.query("SELECT sku,SUM(qty),SUM(qty*paid),SUM(qty*cancelled),SUM(refunded),MAX(checked) FROM lines JOIN sales USING(order_id) WHERE day=?1 OR ?1='' GROUP BY sku ORDER BY sku",[day.as_str()]).await?;
    let mut totals = vec![];
    while let Some(r) = rows.next().await? {
        totals.push(json!({"sku":r.get::<String>(0)?,"ordered":r.get::<i64>(1)?,"paid":r.get::<i64>(2)?,"cancelled":r.get::<i64>(3)?,"refunded":r.get::<i64>(4)?,"checked":r.get::<String>(5)?}));
    }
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
        let db = Db::open(":memory:").await?;
        db.migrate(MIGRATIONS).await?;
        let mut order = json!({"id":"gid://shopify/Order/1","createdAt":"2026-07-12T23:15:00Z","updatedAt":"2026-07-12T23:15:00Z","displayFinancialStatus":"PAID","lineItems":{"nodes":[{"id":"a","quantity":2,"sku":"COM0031-A"}]},"refunds":[]});
        save(&db, &order, Some("a")).await?;
        save(&db, &order, Some("a")).await?;
        let old = order.clone();
        order["refunds"] =
            json!([{"refundLineItems":{"nodes":[{"lineItem":{"id":"a"},"quantity":1}]}}]);
        order["cancelledAt"] = json!("2026-07-13T00:15:00Z");
        order["updatedAt"] = order["cancelledAt"].clone();
        save(&db, &order, None).await?;
        save(&db, &old, Some("late")).await?;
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
