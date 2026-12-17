mod kit;

use std::{path::PathBuf, sync::Arc};

use anyhow::Result;
use anyhow::{Context, ensure};
use axum::{Router, routing::get};
use chrono::Utc;
use http::request::Parts;
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    handler::server::{
        common::Extension,
        skill_catalog::SkillCatalog,
        wrapper::{Json, Parameters},
    },
    model::*,
    schemars::{self, JsonSchema},
    service::RequestContext,
    tool, tool_handler, tool_router,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::json;

use crate::kit::{
    audit::{self, AccessKind},
    auth::Auth,
    db::{self, Db},
    events,
    mcp::{self, SessionMode},
    skills,
    spa::{self, SpaAuthConfig},
};

const SERVICE_NAME: &str = "commerce-pim";

mod shopify;
include!("domain.rs");

#[derive(Clone)]
struct Service {
    db: Db,

    data_dir: PathBuf,
    skills: Option<Arc<SkillCatalog>>,
}

#[derive(Serialize, JsonSchema)]
struct BackupResult {
    path: String,
    size_bytes: u64,
}

#[tool_handler]
impl ServerHandler for Service {
    fn get_info(&self) -> ServerConfig {
        let caps = if self.skills.is_some() {
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_skills_with_directory_read()
                .build()
        } else {
            ServerCapabilities::builder().enable_tools().build()
        };
        ServerConfig::new(caps)
            .with_server_info(Implementation::new(SERVICE_NAME, env!("CARGO_PKG_VERSION")))
            .with_instructions("Find products by SKU, title or ID. Check product readiness and category placement, edit drafts and publish approved changes to Shopify.")
    }

    async fn list_skills(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, ErrorData> {
        Ok(self
            .skills
            .as_ref()
            .map_or_else(ListSkillsResult::default, |s| s.list_skills()))
    }

    async fn get_skill(
        &self,
        request: GetSkillRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetSkillResult, ErrorData> {
        self.skills
            .as_ref()
            .ok_or_else(|| ErrorData::resource_not_found(request.uri.clone(), None))?
            .get_skill(&request.uri)
    }

    async fn read_resource_directory(
        &self,
        request: ReadResourceDirectoryRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceDirectoryResult, ErrorData> {
        self.skills
            .as_ref()
            .ok_or_else(|| ErrorData::resource_not_found(request.uri.clone(), None))?
            .read_resource_directory(&request.uri)
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        let items = self
            .skills
            .as_ref()
            .map_or_else(Vec::new, |s| s.resources());
        Ok(ListResourcesResult::with_all_items(items))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        self.skills
            .as_ref()
            .and_then(|s| s.read_resource(&request.uri))
            .map(Into::into)
            .ok_or_else(|| ErrorData::resource_not_found(request.uri, None))
    }
}

#[tool_router]
impl Service {
    #[tool(
        description = "Find products by SKU, title or ID. Check readiness, internal and online categories, and the latest Shopify sync.",
        annotations(read_only_hint = true)
    )]
    async fn pim_catalog(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<Filter>,
    ) -> Result<Json<Value>, ErrorData> {
        let (_, call) = audit::begin(SERVICE_NAME, "pim_catalog", AccessKind::Read, &parts)?;
        call.require_role(&["viewer", "editor", "admin"])?;
        call.with_args(&input)
            .run(async {
                pim_catalog(&self.db, input)
                    .await
                    .map(Json)
                    .map_err(|error| mcp::refused(error.to_string()))
            })
            .await
    }

    #[tool(
        description = "Edit draft room image, name or assigned categories. Use an empty room to remove it. Does not publish.",
        annotations(read_only_hint = false)
    )]
    async fn pim_edit(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<Edit>,
    ) -> Result<Json<Value>, ErrorData> {
        let (_, call) = audit::begin(SERVICE_NAME, "pim_edit", AccessKind::Write, &parts)?;
        call.require_role(&["editor", "admin"])?;
        call.with_args(&input)
            .run(async {
                pim_edit(&self.db, input)
                    .await
                    .map(Json)
                    .map_err(|error| mcp::refused(error.to_string()))
            })
            .await
    }

    #[tool(
        description = "Publish a complete product to Shopify or withdraw it. Queues a sync. Submit the desired state again to retry.",
        annotations(read_only_hint = false)
    )]
    async fn pim_release(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<Release>,
    ) -> Result<Json<Value>, ErrorData> {
        let (_, call) = audit::begin(SERVICE_NAME, "pim_release", AccessKind::Admin, &parts)?;
        call.require_role(&["admin"])?;
        call.with_args(&input)
            .run(async {
                pim_release(&self.db, input)
                    .await
                    .map(Json)
                    .map_err(|error| mcp::refused(error.to_string()))
            })
            .await
    }

    #[tool(
        description = "Publish a category label or parent change. Recursively refresh affected product tags.",
        annotations(read_only_hint = false)
    )]
    async fn pim_category(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(input): Parameters<Move>,
    ) -> Result<Json<Value>, ErrorData> {
        let (_, call) = audit::begin(SERVICE_NAME, "pim_category", AccessKind::Admin, &parts)?;
        call.require_role(&["admin"])?;
        call.with_args(&input)
            .run(async {
                pim_category(&self.db, input)
                    .await
                    .map(Json)
                    .map_err(|error| mcp::refused(error.to_string()))
            })
            .await
    }
    #[tool(
        description = "Create a consistent online Turso backup snapshot using VACUUM INTO.",
        annotations(read_only_hint = false)
    )]
    async fn backup_snapshot(
        &self,
        Extension(parts): Extension<Parts>,
    ) -> Result<Json<BackupResult>, ErrorData> {
        let (_caller, call) =
            audit::begin(SERVICE_NAME, "backup_snapshot", AccessKind::Admin, &parts)?;
        call.require_role(&["admin"])?;
        call.run(async {
            let ts = Utc::now().format("%Y%m%dT%H%M%SZ");
            let dest = self.data_dir.join("backups").join(format!("snap-{ts}.db"));
            let size_bytes = self.db.backup_to(&dest).await.map_err(mcp::internal)?;
            Ok(Json(BackupResult {
                path: dest.display().to_string(),
                size_bytes,
            }))
        })
        .await
    }
}

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.into())
}

#[tokio::main]
async fn main() -> Result<()> {
    mcp::init_tracing("commerce_pim=info,warn");

    let data_dir = PathBuf::from(env("MSTACK_DATA_DIR", "./data"));
    let db = Db::open(&data_dir.join("app.db").to_string_lossy()).await?;
    db.migrate(MIGRATIONS).await?;
    if start(&db).await? {
        return Ok(());
    }

    let skills_dir = env("MSTACK_SKILLS_DIR", "./skills");
    let catalog = skills::load(&skills_dir)?;
    if let Some(ref c) = catalog {
        tracing::info!(count = c.skills().len(), dir = %skills_dir, "loaded MCP skills");
    }

    let base_url = env("MSTACK_URL", "http://localhost:3080");
    let issuers: Vec<String> = env("AUTH_ISSUERS", "http://localhost:3081/api/auth")
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let host = env("HOST", "0.0.0.0");
    let port = env("PORT", "3080");

    let http = mcp::http_client()?;
    if let (Ok(url), Ok(secret)) = (
        std::env::var("MSTACK_EVENT_URL"),
        std::env::var("MSTACK_EVENT_SECRET"),
    ) && !url.is_empty()
    {
        events::spawn_worker(db.clone(), http.clone(), url, secret);
    }

    if let Some(backup_cfg) = db::BackupConfig::from_env(data_dir.join("backups"), "app") {
        db.spawn_backup_worker(backup_cfg);
    }

    let mode = match env("MSTACK_SESSION_MODE", "stateless").as_str() {
        "stateful" => SessionMode::Stateful,
        _ => SessionMode::Stateless,
    };

    let auth = Auth::new(SERVICE_NAME, &base_url, issuers.clone(), http.clone());
    let svc_db = db.clone();

    let svc_dir = data_dir.clone();
    let mcp_routes = mcp::mcp_router(&base_url, auth, mode, move || {
        Ok(Service {
            db: svc_db.clone(),

            data_dir: svc_dir.clone(),
            skills: catalog.clone(),
        })
    })?;

    let hostname = std::fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "local".into());

    let mut app = Router::new()
        .route(
            "/health",
            get(move || {
                let hostname = hostname.clone();
                async move { axum::Json(json!({ "ok": true, "host": hostname })) }
            }),
        )
        .merge(routes(db.clone()))
        .merge(mcp_routes);

    let web_dir = PathBuf::from(env("MSTACK_WEB_DIR", "./web/dist"));
    if let Some(first_issuer) = issuers.first() {
        let web_client_id = std::env::var("MSTACK_WEB_CLIENT_ID").ok();
        let spa_auth = SpaAuthConfig::from_issuer_entry(
            SERVICE_NAME,
            &base_url,
            first_issuer,
            web_client_id,
            http,
        );
        app = app.merge(spa::auth_router(spa_auth));
    }
    let theme_css = std::env::var("MSTACK_THEME_CSS")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    app = app.merge(spa::theme_router(theme_css));
    if let Some(spa_routes) = spa::router_if_present(&web_dir) {
        tracing::info!(dir = %web_dir.display(), "serving embedded Vite SPA");
        app = app.merge(spa_routes);
    }

    mcp::serve(&host, &port, app).await
}
