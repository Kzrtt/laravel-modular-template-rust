//! `orders` — [EXEMPLO REMOVÍVEL] o fluxo de referência: Action → 202 + Job → contrato → evento.
//!
//! Depende só do `lmt_core`. Não conhece `payments` (fala pelo contrato `PaymentGateway`) nem
//! `notifications` (publica `OrderPaid` e não sabe quem ouve).

#![forbid(unsafe_code)]

pub mod actions;
pub mod http;
pub mod jobs;
pub mod models;
mod read_model;

use std::sync::Arc;

use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use lmt_core::contracts::OrderReadModel;

pub use models::{Order, OrderStatus};

laravel::db::migrations!(fn migrations = "database/migrations");

pub struct OrdersServiceProvider;

impl ServiceProvider for OrdersServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.discover(env!("CARGO_CRATE_NAME"));
        lmt_core::audit::observe::<Order>(app.events(), &["ord_internal_notes"]);
        app.singleton_as(async |_| Ok(Arc::new(read_model::OrmOrderReadModel) as Arc<dyn OrderReadModel>));
    }
}
