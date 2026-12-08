use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::Throttle;

use crate::http::middleware::resolve_tenant;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers
                .add(lmt_core::CoreServiceProvider)
                .add(lmt_tenancy::TenancyServiceProvider)
                .add(lmt_orders::OrdersServiceProvider)
                .add(lmt_payments::PaymentsServiceProvider)
                .add(lmt_notifications::NotificationsServiceProvider);
        })
        .with_migrations(migrations())
        .with_routing(|routing, _| {
            routing.health("/up").routes(|route| {
                route
                    .prefix("/v1")
                    .middleware((resolve_tenant, Throttle::per_minute(60)))
                    .group(|route| {
                        lmt_orders::http::routes(route);
                    });
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
