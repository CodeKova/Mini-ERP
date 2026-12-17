use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "erp-mini", version, about = "ERP Mini — Monolito local offline-first")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Inicia el servidor HTTP local del monolito.
    Serve,
    /// Crea o resetea el usuario ADMIN local y revoca sus sesiones previas.
    ResetAdmin {
        #[arg(long, default_value = "admin")]
        username: String,
        #[arg(long)]
        password: String,
    },
    /// Ejecuta un backup 3-2-1 validado con VACUUM INTO.
    Backup {
        #[arg(long)]
        dir: Option<PathBuf>,
        #[arg(long)]
        external_dir: Option<PathBuf>,
    },
    /// Gestiona API tokens de administrador para ingesta local.
    Token {
        #[command(subcommand)]
        action: TokenCommands,
    },
}

#[derive(Debug, Subcommand)]
pub enum TokenCommands {
    /// Emite un nuevo API token para un usuario ADMIN (expone el secreto una única vez).
    Create {
        #[arg(long, default_value = "admin")]
        username: String,
        #[arg(long)]
        nombre: String,
        #[arg(long)]
        ttl_dias: Option<u64>,
    },
    /// Lista los API tokens registrados.
    List {
        #[arg(long)]
        username: Option<String>,
    },
    /// Revoca un API token por su ID.
    Revoke {
        #[arg(long)]
        id: i64,
    },
}
