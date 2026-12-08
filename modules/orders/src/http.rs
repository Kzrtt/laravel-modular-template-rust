//! Adaptador HTTP: fino. Recebe a entrada, chama a Action, formata a resposta.
//!
//! As rotas são montadas pelo app hospedeiro (que decide a borda: autenticação/tenant e throttle);
//! o módulo só declara quais são.

use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use lmt_core::actions::Run;
use serde::Serialize;

use crate::actions::{GetOrder, GetOrderInput, PlaceOrder, PlaceOrderInput};
use crate::models::{Order, OrderStatus};

pub fn routes(route: &mut Router) {
    route.post("/orders", store);
    route.get("/orders/{id}", show);
}

/// `POST /v1/orders` → 202: o pedido nasce em `processing_payment` e a cobrança vai para a fila.
pub async fn store(Valid(input): Valid<PlaceOrderInput>) -> laravel::Result<(StatusCode, Json<OrderResource>)> {
    let order = PlaceOrder.run(input).await?;
    Ok((StatusCode::ACCEPTED, Json(order.into())))
}

pub async fn show(Params(id): Params<String>) -> laravel::Result<Json<OrderResource>> {
    let order = GetOrder.run(GetOrderInput { id }).await?;
    Ok(Json(order.into()))
}

/// O contrato público do pedido: só o que o cliente pode ver.
#[derive(Serialize)]
pub struct OrderResource {
    pub id: Uuid,
    pub r#ref: Option<String>,
    pub status: &'static str,
    pub customer_name: String,
    pub amount: Decimal,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_reason: Option<String>,
    pub paid_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
}

impl From<Order> for OrderResource {
    fn from(order: Order) -> Self {
        Self {
            id: order.ord_id,
            r#ref: order.ord_ref,
            status: order.ord_status.as_str(),
            customer_name: order.ord_customer_name,
            amount: order.ord_amount,
            failure_reason: (order.ord_status == OrderStatus::PaymentFailed)
                .then_some(order.ord_failure_reason)
                .flatten(),
            paid_at: order.ord_paid_at,
            created_at: order.created_at,
        }
    }
}
