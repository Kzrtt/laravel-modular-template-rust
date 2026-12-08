//! Eventos: a comunicação ASSÍNCRONA entre módulos. Quem publica não conhece quem ouve.

use laravel::event::Event;
use laravel::numeric::Decimal;
use laravel::queue::Queueable;
use laravel::str::Uuid;

/// Um pedido foi pago. Publicado por `orders`; ouvido por `notifications` (e quem mais quiser).
#[derive(Clone, Debug, Event, Queueable)]
pub struct OrderPaid {
    pub order_id: Uuid,
    pub entity_id: Uuid,
    pub r#ref: Option<String>,
    pub amount: Decimal,
}
