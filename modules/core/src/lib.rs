//! `core` — o shared kernel. Tudo que mais de um módulo precisa conhecer mora aqui: o contexto do
//! tenant, o contrato de Action, a auditoria, e os contratos/eventos/DTOs pelos quais os módulos de
//! domínio conversam. O `core` não depende de nenhum módulo de domínio (o Cargo.toml dele prova).

#![forbid(unsafe_code)]

pub mod actions;
pub mod audit;
pub mod contracts;
pub mod dtos;
pub mod events;
pub mod tenancy;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

laravel::db::migrations!(fn migrations = "database/migrations");

/// Registra as migrations do core (audit_logs), o comando `audit:query` e os listeners do core.
pub struct CoreServiceProvider;

impl ServiceProvider for CoreServiceProvider {
    fn config(&self, _config: &mut Config, _env: &Env) {}

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
