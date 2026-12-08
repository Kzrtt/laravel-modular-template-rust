use async_trait::async_trait;
use laravel::str::Uuid;
use lmt_core::contracts::OrderReadModel;
use lmt_core::dtos::OrderSummary;
use lmt_core::tenancy::Tenanted;

use crate::models::Order;

/// Implementação do contrato de leitura: outros módulos recebem um DTO, nunca o `Order`.
pub struct OrmOrderReadModel;

#[async_trait]
impl OrderReadModel for OrmOrderReadModel {
    async fn summary_by_id(&self, order_id: Uuid) -> laravel::Result<Option<OrderSummary>> {
        let order = Order::scoped().filter(Order::ord_id.eq(order_id)).first().await?;
        Ok(order.map(|order| OrderSummary {
            id: order.ord_id,
            r#ref: order.ord_ref,
            status: order.ord_status.as_str().to_owned(),
            amount: order.ord_amount,
        }))
    }
}
