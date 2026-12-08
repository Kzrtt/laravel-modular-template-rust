//! `notifications` — [EXEMPLO REMOVÍVEL] reage a `OrderPaid` sem que `orders` saiba que existe.

#![forbid(unsafe_code)]

use laravel::container::Registrar;
use laravel::event::{Event, listener};
use laravel::foundation::ServiceProvider;
use lmt_core::events::OrderPaid;

/// Listener em fila: a notificação nunca atrasa nem derruba o pagamento.
#[listener(queued, queue = "notifications", tries = 3)]
pub async fn send_order_paid_notification(event: Event<OrderPaid>) -> laravel::Result<()> {
    tracing::info!(
        order_id = %event.order_id,
        entity_id = %event.entity_id,
        r#ref = ?event.r#ref,
        amount = %event.amount,
        "Pedido pago — notificação (exemplo) disparada."
    );
    Ok(())
}

pub struct NotificationsServiceProvider;

impl ServiceProvider for NotificationsServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));
    }
}
