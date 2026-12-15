use super::*;
use shopify::Admin;
const CHANNEL: &str = "gid://shopify/Publication/341884535113";
async fn publish(api: &Admin, id: &Value, online: bool) -> Result<()> {
    let action = if online {
        "publishablePublish"
    } else {
        "publishableUnpublish"
    };
    api.query(&format!("mutation($id:ID!,$channel:ID!){{{action}(id:$id,input:[{{publicationId:$channel}}]){{userErrors{{message}}}}}}"),json!({"id":id,"channel":CHANNEL})).await?;
    Ok(())
}
pub async fn collections(api: &Admin, tree: &[Category]) -> Result<()> {
    for node in tree {
        let handle = &node.id;
        let old=api.query("query($handle:String!){collectionByIdentifier(identifier:{handle:$handle}){id title}}",json!({"handle":handle})).await?;
        let c = &old["collectionByIdentifier"];
        let label = if node.parent.is_none() {
            "Alle Produkte"
        } else {
            &node.label
        };
        if c.is_null() {
            let result=api.query("mutation($input:CollectionInput!){collectionCreate(input:$input){collection{id} userErrors{message}}}",json!({"input":{"handle":handle,"title":label,"ruleSet":{"appliedDisjunctively":false,"rules":[{"column":"TAG","relation":"EQUALS","condition":handle}]}}})).await?;
            publish(api, &result["collectionCreate"]["collection"]["id"], true).await?;
        } else {
            if c["title"] != label {
                api.query("mutation($input:CollectionInput!){collectionUpdate(input:$input){userErrors{message}}}",json!({"input":{"id":c["id"],"title":label}})).await?;
            }
            publish(api, &c["id"], true).await?;
        }
    }
    Ok(())
}
pub async fn product(api: &Admin, p: &Product, tree: &[Category]) -> Result<Value> {
    let custom = json!({"namespace":"commerce","key":"external_id","value":p.id});
    let handle = p.id.to_lowercase();
    let result=api.query("query($key:ProductIdentifierInput!){productByIdentifier(identifier:$key){id tags media(first:12){nodes{id alt status}} variants(first:10){nodes{id sku price}}}}",json!({"key":{"customId":custom}})).await?;
    let old = &result["productByIdentifier"];
    if !p.online {
        if !old.is_null() {
            publish(api, &old["id"], false).await?;
            for attempt in 0..15 {
                if storefront(&handle).await?["data"]["product"].is_null() {
                    break;
                }
                ensure!(attempt < 14, "Withdrawal still propagating");
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        }
        return Ok(json!({"published":false,"id":old["id"]}));
    }
    let tags = p.tags(tree)?;
    let prices: Value = serde_json::from_str(include_str!("prices.json"))?;
    let mut files = vec![];
    let mut values = vec![];
    let mut variants = vec![];
    for key in p.variants.iter().map(|v| &v.image).chain([&p.room]) {
        let url = format!("https://commerce.headcodecms.com/catalog/{key}.jpg");
        let file = old["media"]["nodes"].as_array().and_then(|a| {
            a.iter()
                .find(|m| m["alt"] == *key && m["status"] != "FAILED")
        });
        files.push(match file {
            Some(m) => json!({"id":m["id"]}),
            None => {
                ensure!(
                    mcp::http_client()?
                        .head(&url)
                        .send()
                        .await?
                        .status()
                        .is_success(),
                    "Missing image {key}"
                );
                json!({"originalSource":url,"alt":key,"contentType":"IMAGE"})
            }
        });
    }
    for (i, v) in p.variants.iter().enumerate() {
        values.push(json!({"name":v.option}));
        let mut row = json!({"sku":v.sku,"optionValues":[{"optionName":"Ausführung","name":v.option}],"file":files[i]});
        if let Some(previous) = old["variants"]["nodes"]
            .as_array()
            .and_then(|a| a.iter().find(|n| n["sku"] == v.sku))
        {
            row["id"] = previous["id"].clone();
        } else {
            ensure!(prices[&v.sku].is_number(), "No initial Shopify price");
            row["price"] = prices[&v.sku].clone();
        }
        variants.push(row);
    }
    let input = json!({"title":p.title,"status":"ACTIVE","handle":handle,"vendor":"FORMRAUM","productType":p.style,
      "descriptionHtml":format!("{} · {}",p.material,p.dimension),
      "metafields":[custom,{"namespace":"commerce","key":"material","type":"single_line_text_field","value":p.material}],
      "files":files,"productOptions":[{"name":"Ausführung","values":values}],"variants":variants});
    let data=api.query("mutation($key:ProductSetIdentifiers!,$input:ProductSetInput!){productSet(identifier:$key,input:$input,synchronous:true){product{id variants(first:10){nodes{id sku price}}} userErrors {message}}}",json!({"key":{"customId":custom},"input":input})).await?;
    let item = &data["productSet"]["product"];
    let id = &item["id"];
    let desired = &item["variants"]["nodes"];
    ensure!(desired.as_array().is_some_and(|v|v.len()==p.variants.len()&&v.iter().all(|n|positive(&n["price"]))),"Incomplete prices or variants");
    let previous = old["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| {
            s.starts_with("pimcat") && s.len() == 9 && s[6..].bytes().all(|b| b.is_ascii_digit())
        })
        .collect::<Vec<_>>();
    let remove = previous
        .into_iter()
        .filter(|s| !tags.iter().any(|t| t == s))
        .collect::<Vec<_>>();
    for (op, list) in [("tagsAdd", json!(tags)), ("tagsRemove", json!(remove))] {
        if list[0].is_null() {
            continue;
        }
        api.query(&format!("mutation($id:ID!,$list:[String!]!){{{op}(id:$id,tags:$list){{userErrors{{message}}}}}}"),json!({"id":id,"list":list})).await?;
    }
    for attempt in 0..15 {
        let d = api
            .query(
                "query($id:ID!){product(id:$id){media(first:12){nodes{status}}}}",
                json!({"id":id}),
            )
            .await?;
        if d["product"]["media"]["nodes"]
            .as_array()
            .is_some_and(|n| n.len() == files.len() && n.iter().all(|m| m["status"] == "READY"))
        {
            break;
        }
        ensure!(attempt < 14, "Images pending or failed");
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    publish(api, id, true).await?;
    let result = api
        .query(
            "query($id:ID!,$pub:ID!){product(id:$id){publishedOnPublication(publicationId:$pub)}}",
            json!({"id":id,"pub":CHANNEL}),
        )
        .await?;
    ensure!(
        result["product"]["publishedOnPublication"] == true,
        "Channel publication missing"
    );
    for _ in 0..15 {
        let response = storefront(&handle).await?;
        let live = &response["data"]["product"]["variants"]["nodes"];
        if live.as_array().is_some_and(|a| {
            a.len() == variants.len()
                && a.iter().all(|v| {
                    positive(&v["price"]["amount"])
                        && v["price"]["currencyCode"] == "EUR"
                        && desired.as_array().is_some_and(|rows| {
                            rows.iter()
                                .any(|n| n["id"] == v["id"] && n["sku"] == v["sku"])
                        })
                })
        }) {
            return Ok(json!({"id":id,"published":true,"variants":live}));
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    anyhow::bail!("Storefront verification pending")
}
async fn storefront(handle: &str) -> Result<Value> {
    let query = "query($handle:String!){product(handle:$handle){variants(first:10){nodes{id sku availableForSale price{amount currencyCode}}}}}";
    let response = mcp::http_client()?
        .post(format!(
            "https://{}/api/2026-10/graphql.json",
            shopify::STORE
        ))
        .header(
            "X-Shopify-Storefront-Access-Token",
            std::env::var("STOREFRONT_KEY")?,
        )
        .json(&json!({"query":query,"variables":{"handle":handle}}))
        .send()
        .await?
        .error_for_status()?
        .json::<Value>()
        .await?;
    ensure!(
        response["errors"].is_null() && response["data"].get("product").is_some(),
        "Invalid storefront response"
    );
    Ok(response)
}
fn positive(v: &Value) -> bool {
    v.as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .is_some_and(|n| n > 0.)
}
