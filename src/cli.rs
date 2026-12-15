use clap::{Parser, Subcommand};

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
}
