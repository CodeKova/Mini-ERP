use clap::Parser;
use erp_mini::auth::session::reset_admin;
use erp_mini::cli::{Cli, Commands};
use erp_mini::config::Config;
use erp_mini::db::Database;
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "erp_mini=info".into()),
        )
        .init();

    let cli = Cli::parse();
    let config = Config::from_env().map_err(std::io::Error::other)?;
    let db = Database::open(&config.db_path, config.busy_timeout_ms)?;

    match cli.command {
        Commands::Serve => {
            let templates = TemplateEngine::new()?;
            let addr = config.bind_addr;
            let app = build_router(AppState {
                db,
                config,
                templates,
            });
            tracing::info!("Servidor erp-mini escuchando en http://{addr}");
            let listener = tokio::net::TcpListener::bind(addr).await?;
            axum::serve(listener, app).await?;
        }
        Commands::ResetAdmin { username, password } => {
            reset_admin(&db, &username, &password)?;
            tracing::info!("Usuario ADMIN '{username}' actualizado y sesiones previas revocadas.");
        }
    }

    Ok(())
}
