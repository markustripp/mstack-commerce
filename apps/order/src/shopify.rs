use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::env::var;

pub const STORE: &str = "mstack-commerce.myshopify.com";

pub struct Admin {
    http: reqwest::Client,
    token: String,
}
impl Admin {
    pub async fn new() -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()?;
        let result=http.post(format!("https://{STORE}/admin/oauth/access_token"))
            .json(&json!({"grant_type":"client_credentials","client_id":var("SHOPIFY_API_KEY")?,"client_secret":var("SHOPIFY_API_SECRET")?}))
            .send().await?.error_for_status()?.json::<Value>().await?;
        Ok(Self {
            http,
            token: result["access_token"]
                .as_str()
                .context("Shopify authorization failed")?
                .to_owned(),
        })
    }
    pub async fn query(&self, query: &str, variables: Value) -> Result<Value> {
        let r = self
            .http
            .post(format!("https://{STORE}/admin/api/2026-10/graphql.json"))
            .header("X-Shopify-Access-Token", &self.token)
            .json(&json!({"query":query,"variables":variables}))
            .send()
            .await?
            .error_for_status()?
            .json::<Value>()
            .await?;
        ensure!(
            r["errors"].is_null(),
            "Shopify: {}",
            r["errors"][0]["message"]
        );
        for payload in r["data"].as_object().context("empty response")?.values() {
            ensure!(
                payload["userErrors"][0].is_null(),
                "Shopify: {}",
                payload["userErrors"][0]["message"]
            );
        }
        Ok(r["data"].clone())
    }
}
