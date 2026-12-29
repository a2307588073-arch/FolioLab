#[path = "../../src/models.rs"]
mod models;

#[path = "../../src/database.rs"]
mod database;

#[path = "../../src/collab"]
mod collab {
    pub(crate) mod community_proto;
    pub(crate) mod protocol;
    mod store;
    mod files;
    pub(crate) mod server;
    pub(crate) mod cloud_server;
}

use std::net::SocketAddr;
use std::path::PathBuf;

fn print_help() {
    println!(
        "FolioLab Cloud Group Server v{}\n\n\
         USAGE:\n  \
           foliolab-server [OPTIONS]\n\n\
         OPTIONS:\n  \
           --bind <IP:PORT>       Listen address (default: 0.0.0.0:19876, env: FOLIOLAB_BIND)\n  \
           --data <DIR>           Persistent data directory (default: ./foliolab-data, env: FOLIOLAB_DATA_DIR)\n  \
           --server-key <SECRET>  Optional passphrase required to create new rooms (env: FOLIOLAB_SERVER_KEY)\n  \
           -h, --help             Show this help message",
        env!("CARGO_PKG_VERSION")
    );
}

#[tokio::main]
async fn main() {
    let mut bind_str = std::env::var("FOLIOLAB_BIND").unwrap_or_else(|_| "0.0.0.0:19876".into());
    let mut data_dir = PathBuf::from(
        std::env::var("FOLIOLAB_DATA_DIR").unwrap_or_else(|_| "./foliolab-data".into()),
    );
    let mut server_key = std::env::var("FOLIOLAB_SERVER_KEY")
        .ok()
        .filter(|s| !s.trim().is_empty());

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "--bind" => {
                if let Some(v) = args.next() {
                    bind_str = v;
                } else {
                    eprintln!("Missing value for --bind");
                    std::process::exit(2);
                }
            }
            "--data" => {
                if let Some(v) = args.next() {
                    data_dir = PathBuf::from(v);
                } else {
                    eprintln!("Missing value for --data");
                    std::process::exit(2);
                }
            }
            "--server-key" => {
                if let Some(v) = args.next() {
                    server_key = Some(v);
                } else {
                    eprintln!("Missing value for --server-key");
                    std::process::exit(2);
                }
            }
            other => {
                eprintln!("Unknown argument: {other}\nUse --help for usage.");
                std::process::exit(2);
            }
        }
    }

    let bind: SocketAddr = match bind_str.parse() {
        Ok(addr) => addr,
        Err(err) => {
            eprintln!("Invalid --bind address '{bind_str}': {err}");
            std::process::exit(2);
        }
    };

    if let Err(err) = collab::cloud_server::serve_cloud(bind, data_dir, server_key).await {
        eprintln!("Server error: {err}");
        std::process::exit(1);
    }
}
