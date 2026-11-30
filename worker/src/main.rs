use tokio::sync::watch;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")))
        .init();
    let mut settings = match configs::Settings::from_env() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Configuration error: {e}");
            std::process::exit(2);
        }
    };
    settings.embedded_worker = false;
    let app = match backend::App::open(settings).await {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Could not start: {e}");
            std::process::exit(1);
        }
    };
    let (tx, rx) = watch::channel(false);
    let task = tokio::spawn(worker::run_until(app, rx, worker::Intervals::default()));
    tracing::info!("worker is running (Ctrl+C to stop)");
    let _ = tokio::signal::ctrl_c().await;
    let _ = tx.send(true);
    let _ = task.await;
}
