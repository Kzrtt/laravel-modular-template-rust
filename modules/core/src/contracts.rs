//! Contratos: a comunicação SÍNCRONA entre módulos. O módulo que precisa declara aqui o que quer;
//! outro módulo implementa e registra no container (`singleton_as`). Ninguém conhece ninguém.

use async_trait::async_trait;
use laravel::numeric::Decimal;
use laravel::str::Uuid;

use crate::dtos::{OrderSummary, PaymentResult};

/// Cobrança de um pedido. Implementado pelo módulo `payments`.
///
/// Recusa DE NEGÓCIO volta como `Ok(PaymentResult::declined(..))`. Falha de TRANSPORTE (timeout,
/// 5xx) volta como `Err(..)` e quem chama deixa subir, para a fila reprocessar.
#[async_trait]
pub trait PaymentGateway: Send + Sync {
    async fn charge(&self, reference: Uuid, amount: Decimal) -> laravel::Result<PaymentResult>;
}

/// Leitura de pedidos por outros módulos: devolve um DTO, nunca o model.
#[async_trait]
pub trait OrderReadModel: Send + Sync {
    async fn summary_by_id(&self, order_id: Uuid) -> laravel::Result<Option<OrderSummary>>;
}

/// O gateway de pagamento não respondeu (erro de transporte: a fila deve reprocessar).
#[derive(Debug, thiserror::Error)]
#[error("Gateway de pagamento indisponível: {0}")]
pub struct PaymentGatewayUnavailable(pub String);
