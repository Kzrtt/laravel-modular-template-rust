#![allow(dead_code)]

use laravel::str::Uuid;
use lmt_core::tenancy::TenantContext;
use lmt_orders::Order;
use lmt_tenancy::Entity;

pub async fn tenant() -> laravel::Result<Entity> {
    Entity::factory().create().await
}

/// Um pedido criado DENTRO do tenant (o hook `creating` preenche `entity_ent_id`).
pub async fn order_for(entity_id: Uuid) -> laravel::Result<Order> {
    TenantContext::run_as(entity_id, || Order::factory().create()).await
}
