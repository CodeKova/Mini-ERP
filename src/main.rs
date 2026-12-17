use clap::Parser;
use erp_mini::auth::session::{now_unix_ts, reset_admin};
use erp_mini::auth::tokens::{
    create_api_token_by_username, list_api_tokens_by_username, revoke_api_token,
};
use erp_mini::cli::{Cli, Commands, TokenCommands};
use erp_mini::config::Config;
use erp_mini::db::backup_repo::{ejecutar_backup_321, BackupCoordinator, BackupOpciones};
use erp_mini::db::dashboard_repo::evaluar_transiciones_estado;
use erp_mini::db::Database;
use erp_mini::domain::backups::OrigenBackup;
use erp_mini::domain::dashboard::civil_from_days;
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
            let state = AppState::new(db.clone(), config.clone(), templates);
            spawn_daily_scheduler(db, config, state.backup_coordinator.clone());
            let app = build_router(state);
            tracing::info!("Servidor erp-mini escuchando en http://{addr}");
            let listener = tokio::net::TcpListener::bind(addr).await?;
            axum::serve(listener, app).await?;
        }
        Commands::ResetAdmin { username, password } => {
            reset_admin(&db, &username, &password)?;
            tracing::info!("Usuario ADMIN '{username}' actualizado y sesiones previas revocadas.");
        }
        Commands::Backup { dir, external_dir } => {
            let mut opciones = BackupOpciones::from_config(&config);
            if let Some(d) = dir {
                opciones.backup_dir = d;
            }
            if let Some(ext) = external_dir {
                opciones.external_dir = Some(ext);
            }
            let coord = BackupCoordinator::new();
            let res = ejecutar_backup_321(&db, &coord, &opciones, OrigenBackup::Cli, None).await?;
            tracing::info!(
                "Backup CLI completado ({}) en {:?} ({} bytes, {} ventas)",
                res.estado,
                res.ruta_local,
                res.tamano_bytes,
                res.ventas_count
            );
        }
        Commands::Token { action } => match action {
            TokenCommands::Create {
                username,
                nombre,
                ttl_dias,
            } => {
                let (info, raw_token) =
                    create_api_token_by_username(&db, &username, &nombre, ttl_dias).await?;
                println!(
                    "Token creado: id={} usuario={} nombre={} prefix={} expira_ts={:?}",
                    info.id, info.username, info.nombre, info.token_prefix, info.expira_ts
                );
                println!("SECRET (se muestra una única vez): {raw_token}");
            }
            TokenCommands::List { username } => {
                let tokens = list_api_tokens_by_username(&db, username.as_deref()).await?;
                let now = now_unix_ts();
                for t in tokens {
                    println!(
                        "id={} usuario={} nombre={} prefix={} estado={} creado_ts={} expira_ts={:?} revocada_ts={:?}",
                        t.id,
                        t.username,
                        t.nombre,
                        t.token_prefix,
                        t.estado(now),
                        t.creado_ts,
                        t.expira_ts,
                        t.revocada_ts
                    );
                }
            }
            TokenCommands::Revoke { id } => {
                let revoked = revoke_api_token(&db, id).await?;
                if revoked {
                    println!("Token id={id} revocado.");
                } else {
                    println!("Token id={id} no encontrado o ya estaba revocado.");
                }
            }
        },
    }

    Ok(())
}

fn spawn_daily_scheduler(db: Database, config: Config, coordinator: BackupCoordinator) {
    tokio::spawn(async move {
        let mut last_run_day: Option<(i64, u32, u32)> = None;
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            let now_ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let days = now_ts.div_euclid(86_400);
            let secs = now_ts.rem_euclid(86_400);
            let hour = (secs / 3600) as u8;
            let today = civil_from_days(days);

            if hour == config.backup_schedule_hour && last_run_day != Some(today) {
                last_run_day = Some(today);
                if let Err(e) = evaluar_transiciones_estado(&db, Some(now_ts)).await {
                    tracing::error!("Error en evaluación diaria de estados: {e}");
                }
                let opciones = BackupOpciones::from_config(&config);
                match ejecutar_backup_321(&db, &coordinator, &opciones, OrigenBackup::Scheduler, None)
                    .await
                {
                    Ok(res) => tracing::info!(
                        "Backup programado finalizado ({}): {:?}",
                        res.estado,
                        res.ruta_local
                    ),
                    Err(e) => tracing::error!("Error en backup programado: {e}"),
                }
            }
        }
    });
}
