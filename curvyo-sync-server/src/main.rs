//! `curvyo-sync-server`: reads its configuration from flags and environment, runs the relay and
//! shuts down on SIGTERM or SIGINT within 10 s (criteria 35 to 37); `curvyo-sync-server
//! healthcheck` asks the running server's `/healthz` and exits 0 when it is ready; `curvyo-sync-server
//! admin` is the operator's command over the admin socket.

#![forbid(unsafe_code)]

use std::time::Duration;

use anyhow::Context;
use curvyo_sync_server::{Config, Log, Server, USAGE, healthcheck};

/// The shutdown's own budget, inside criterion 37's 10 s from the signal.
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(8);

fn main() -> anyhow::Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let names: Vec<String> = std::env::vars_os()
        .filter_map(|(name, _)| name.into_string().ok())
        .collect();
    if let Err(e) = curvyo_sync_server::check_trust_root_variables(names.iter().map(String::as_str))
    {
        // A misspelt trust root stops the start like an unknown file key.
        eprintln!("curvyo-sync-server: {e}\n{}", curvyo_sync_server::USAGE);
        std::process::exit(2);
    }
    #[cfg(unix)]
    if args.first().is_some_and(|first| first == "admin") {
        // The operator's command line: blocking, one request, no runtime.
        let code = curvyo_sync_server::admin(
            &args[1..],
            |key| std::env::var(key).ok(),
            &mut std::io::stdout(),
            &mut std::io::stderr(),
        );
        std::process::exit(code);
    }
    if args.as_slice() == ["--help"] {
        print!("{}", curvyo_sync_server::help());
        return Ok(());
    }
    let check = args.first().is_some_and(|first| first == "healthcheck");
    if check {
        args.remove(0);
    }
    let config = match Config::from_args_and_env(args, |key| std::env::var(key).ok()) {
        Ok(config) => config,
        Err(e) => {
            eprintln!("curvyo-sync-server: {e}\n{USAGE}");
            std::process::exit(2);
        }
    };
    if check {
        // One question: a single-threaded runtime is enough.
        let ready = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("starting the async runtime")?
            .block_on(healthcheck(config.listen));
        std::process::exit(i32::from(!ready));
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("starting the async runtime")?
        .block_on(run(config))
}

async fn run(config: Config) -> anyhow::Result<()> {
    let log = Log::stdout().at(config.log_level);
    let stop = stop_signal()?;
    let server = Server::start(&config, log.clone()).await?;
    tokio::select! {
        () = stop => {}
        () = server.failed() => {}
    }
    let Ok(result) = tokio::time::timeout(SHUTDOWN_LIMIT, server.shutdown()).await else {
        log.error("shutdown-timeout", "shutdown took too long; exiting");
        return Ok(());
    };
    Ok(result?)
}

/// A future completing on SIGTERM or SIGINT; the handlers are installed before it returns.
#[cfg(unix)]
fn stop_signal() -> anyhow::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).context("installing the SIGTERM handler")?;
    let mut int = signal(SignalKind::interrupt()).context("installing the SIGINT handler")?;
    Ok(async move {
        tokio::select! {
            _ = term.recv() => {}
            _ = int.recv() => {}
        }
    })
}

/// A future completing on Ctrl-C.
#[cfg(not(unix))]
#[allow(clippy::unnecessary_wraps)]
fn stop_signal() -> anyhow::Result<impl Future<Output = ()>> {
    Ok(async {
        let _ = tokio::signal::ctrl_c().await;
    })
}
