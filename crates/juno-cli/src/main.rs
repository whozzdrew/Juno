use juno_core::credentials::{InMemorySecretStore, SecretStore};
use juno_core::{CoreConfig, JunoCore};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

fn default_app_data_dir() -> PathBuf {
    if let Ok(explicit) = std::env::var("JUNO_DATA_DIR")
        && !explicit.trim().is_empty()
    {
        return PathBuf::from(explicit);
    }
    if let Ok(home) = std::env::var("HOME") {
        #[cfg(target_os = "macos")]
        {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("com.juno.desktop");
        }
        #[cfg(not(target_os = "macos"))]
        {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("com.juno.desktop");
        }
    }
    PathBuf::from(".juno-data")
}

fn print_usage() {
    eprintln!(
        "juno {} — local-first CLI for Juno SQLite workspace\n\
         \n\
         Usage:\n\
           juno [--data-dir <PATH>] <COMMAND>\n\
         \n\
         Commands:\n\
           status        Print live SQLite operational overview as JSON\n\
           agents        List configured agents as JSON\n\
           tasks         List secretary tasks as JSON\n\
           audit-verify  Verify SHA-256 hash-chained audit log integrity\n\
           export        Export sanitized user data snapshot (zero secrets) as JSON\n",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let mut data_dir: Option<PathBuf> = None;
    let mut command: Option<String> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_usage();
                return ExitCode::SUCCESS;
            }
            "--data-dir" => {
                let Some(val) = args.next() else {
                    eprintln!("error: --data-dir requires a path");
                    return ExitCode::FAILURE;
                };
                data_dir = Some(PathBuf::from(val));
            }
            other if command.is_none() => {
                command = Some(other.to_owned());
            }
            other => {
                eprintln!("error: unexpected argument '{other}'");
                print_usage();
                return ExitCode::FAILURE;
            }
        }
    }

    let Some(cmd) = command else {
        print_usage();
        return ExitCode::FAILURE;
    };

    let dir = data_dir.unwrap_or_else(default_app_data_dir);
    let secrets: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
    let core = match JunoCore::boot(CoreConfig::new(dir), secrets) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("error: failed to open Juno workspace: {err}");
            return ExitCode::FAILURE;
        }
    };

    let output = match cmd.as_str() {
        "status" => core
            .shell_overview()
            .and_then(|v| serde_json::to_string_pretty(&v).map_err(Into::into)),
        "agents" => core
            .agents
            .list(false)
            .and_then(|v| serde_json::to_string_pretty(&v).map_err(Into::into)),
        "tasks" => core
            .productivity
            .list_tasks()
            .and_then(|v| serde_json::to_string_pretty(&v).map_err(Into::into)),
        "audit-verify" => core
            .audit
            .verify_chain()
            .and_then(|v| serde_json::to_string_pretty(&v).map_err(Into::into)),
        "export" => core.export_all_user_data_json(),
        other => {
            eprintln!("error: unknown command '{other}'");
            print_usage();
            return ExitCode::FAILURE;
        }
    };

    match output {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
