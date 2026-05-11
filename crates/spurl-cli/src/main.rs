use axum::Router;
use clap::{Parser, Subcommand};
use color_eyre::eyre;
use std::{fs, path::PathBuf, process::Command};
use tower_http::services::ServeDir;

#[derive(Parser)]
#[command(name = "spurl")]
#[command(about = "Spurl CLI tool for building and serving Spurl applications")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Build {
        #[arg(long, conflicts_with = "desktop")]
        web: bool,
        #[arg(long, conflicts_with = "web")]
        desktop: bool,
    },
    Run {
        #[arg(long, conflicts_with = "desktop")]
        web: bool,
        #[arg(long, conflicts_with = "web")]
        desktop: bool,
        #[arg(long, conflicts_with = "desktop")]
        port: Option<u16>,
        #[arg(long, conflicts_with = "desktop")]
        addr: Option<String>,
        #[arg(long, conflicts_with = "desktop")]
        open: bool,
    },
    Serve {
        #[arg(long, default_value = "6942")]
        port: u16,
        #[arg(long, default_value = "127.0.0.1")]
        addr: String,
        #[arg(long)]
        open: bool,
    },
}

#[tokio::main]
async fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    let cli = Cli::parse();

    match cli.command {
        Commands::Build { web, desktop: _ } => {
            if web {
                build_web()?;
            } else {
                build_desktop()?;
            }
        }
        Commands::Run {
            web,
            desktop: _,
            port,
            addr,
            open,
        } => {
            if web {
                let port = port.unwrap_or(6942);
                let addr = addr.unwrap_or_else(|| "127.0.0.1".to_string());
                build_web()?;
                serve(&addr, port, open).await?;
            } else {
                run_desktop()?;
            }
        }
        Commands::Serve { port, addr, open } => {
            build_web()?;
            serve(&addr, port, open).await?;
        }
    }

    Ok(())
}

fn build_desktop() -> color_eyre::Result<()> {
    println!("Building for desktop...");
    let status = Command::new("cargo").arg("build").status()?;
    if !status.success() {
        eyre::bail!("Cargo build failed");
    }
    Ok(())
}

fn run_desktop() -> color_eyre::Result<()> {
    println!("Running desktop app...");
    let status = Command::new("cargo").arg("run").status()?;
    if !status.success() {
        eyre::bail!("Cargo run failed");
    }
    Ok(())
}

fn build_web() -> color_eyre::Result<()> {
    println!("Building for web...");

    let status = Command::new("cargo")
        .args(["build", "--target", "wasm32-unknown-unknown"])
        .status()?;

    if !status.success() {
        eyre::bail!(
            "Cargo build for wasm32-unknown-unknown failed. Do you have the target installed? (rustup target add wasm32-unknown-unknown)"
        );
    }

    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1"])
        .output()?;
    let metadata = String::from_utf8(output.stdout)?;
    let target_dir_str = metadata
        .split("\"target_directory\":\"")
        .nth(1)
        .and_then(|s| s.split("\"").next())
        .ok_or_else(|| eyre::eyre!("Could not find target directory"))?;
    let target_dir_str = target_dir_str.replace("\\\\", "\\");

    let target_dir = PathBuf::from(target_dir_str).join("wasm32-unknown-unknown/debug");
    let mut wasm_file = None;

    if target_dir.exists() {
        for entry in fs::read_dir(&target_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("wasm") {
                wasm_file = Some(path);
                break;
            }
        }
    }

    let wasm_file = wasm_file.ok_or_else(|| eyre::eyre!("Could not find compiled .wasm file"))?;
    println!("Found wasm file: {:?}", wasm_file);

    let out_dir = PathBuf::from("dist");
    fs::create_dir_all(&out_dir)?;

    let wasm_file_stem = wasm_file.file_stem().unwrap().to_str().unwrap();
    let wasm_name = wasm_file_stem.replace("-", "_");

    let mut bindgen = wasm_bindgen_cli_support::Bindgen::new();
    bindgen
        .input_path(&wasm_file)
        .web(true)
        .map_err(|e| eyre::eyre!(e.to_string()))?
        .out_name(&wasm_name)
        .generate(&out_dir)
        .map_err(|e| eyre::eyre!(e.to_string()))?;

    let html_template = include_str!("index.html");
    let html = html_template
        .replace("{{WASM_NAME}}", &wasm_name);

    fs::write(out_dir.join("index.html"), html)?;
    fs::write(out_dir.join(".gitignore"), "*")?;
    println!("Web build complete! Artifacts in ./dist");

    Ok(())
}

async fn serve(addr: &str, port: u16, open: bool) -> color_eyre::Result<()> {
    let socket_addr = format!("{}:{}", addr, port).parse::<std::net::SocketAddr>()?;
    let app = Router::new().fallback_service(ServeDir::new("dist"));

    let listener = tokio::net::TcpListener::bind(socket_addr).await?;
    let url = format!("http://{}:{}", addr, port);
    println!("Serving web app at {}", url);

    if open {
        if let Err(e) = open::that(&url) {
            eprintln!("Failed to open browser: {}", e);
        }
    }

    axum::serve(listener, app).await?;
    Ok(())
}
