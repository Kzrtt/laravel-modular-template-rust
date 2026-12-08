use laravel::container::Inject;
use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::str::Uuid;
use lmt_core::contracts::PaymentGateway;
use lmt_core::events::OrderPaid;
use lmt_core::tenancy::{TenantContext, Tenanted};

use crate::models::{Order, OrderStatus};

/// Cobra o pedido. Fila nomeada `orders`, 5 tentativas com backoff.
///
/// A lei: erro de TRANSPORTE (o gateway não respondeu) SOBE com `?` e a fila reprocessa; recusa
/// DE NEGÓCIO vira estado final (`payment_failed`) e o job termina com sucesso. Nunca capture o
/// erro de transporte.
#[derive(Queueable)]
pub struct ProcessOrderPayment {
    pub order_id: Uuid,
    pub entity_id: Uuid,
}

#[job(
    name = "orders.process_payment",
    queue = "orders",
    tries = 5,
    backoff = [10.seconds(), 30.seconds(), 60.seconds(), 120.seconds()],
)]
impl ProcessOrderPayment {
    async fn handle(self, gateway: Inject<dyn PaymentGateway>) -> laravel::Result<()> {
        TenantContext::run_as(self.entity_id, || charge(self.order_id, gateway)).await
    }
}

async fn charge(order_id: Uuid, gateway: Inject<dyn PaymentGateway>) -> laravel::Result<()> {
    let mut order = Order::scoped()
        .filter(Order::ord_id.eq(order_id))
        .first_or_fail()
        .await?;

    // Reentrega depois de um sucesso? Não reprocessa (idempotente).
    if order.ord_status != OrderStatus::ProcessingPayment {
        return Ok(());
    }

    let result = gateway.charge(order.ord_id, order.ord_amount.clone()).await?;

    if !result.approved {
        update!(order {
            ord_status: OrderStatus::PaymentFailed,
            ord_failure_reason: result.decline_reason
        })
        .await?;
        return Ok(());
    }

    update!(order {
        ord_status: OrderStatus::Paid,
        ord_paid_at: laravel::now()
    })
    .await?;

    // Avisa o mundo sem conhecer ninguém.
    OrderPaid {
        order_id: order.ord_id,
        entity_id: order.entity_ent_id,
        r#ref: order.ord_ref.clone(),
        amount: order.ord_amount,
    }
    .dispatch()
    .await?;

    Ok(())
}
