use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Aplicação de teste: SQLite (cópias isoladas por teste), fila `sync`, cache em memória.
///
/// Para rodar a mesma suíte contra o PostgreSQL de produção:
/// `TEST_DATABASE_URL=postgres://app:secret@127.0.0.1:5432/app_test cargo test`.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    let (connection, url) = match std::env::var("TEST_DATABASE_URL") {
        Ok(url) if !url.is_empty() => ("postgres", url),
        _ => ("sqlite", "sqlite://storage/app/testing.sqlite?mode=rwc".to_owned()),
    };
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .with_envs([("DB_CONNECTION", connection.to_owned()), ("DATABASE_URL", url)])
        .refresh_database()
}
