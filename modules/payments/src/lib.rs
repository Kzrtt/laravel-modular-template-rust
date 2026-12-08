//! `payments` — [EXEMPLO REMOVÍVEL] implementa o contrato `PaymentGateway` do core.

#![forbid(unsafe_code)]

use std::sync::Arc;

use async_trait::async_trait;
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::numeric::Decimal;
use laravel::str::Uuid;
use lmt_core::contracts::{PaymentGateway, PaymentGatewayUnavailable};
use lmt_core::dtos::PaymentResult;

/// Gateway falso, determinístico, para demonstrar os três caminhos do fluxo:
/// `999.99` → recusa de negócio; `666.66` → erro de transporte (retry); o resto → aprovado.
pub struct FakePaymentGateway;

impl FakePaymentGateway {
    pub fn decline_amount() -> Decimal {
        "999.99".parse().expect("decimal")
    }

    pub fn unavailable_amount() -> Decimal {
        "666.66".parse().expect("decimal")
    }
}

#[async_trait]
impl PaymentGateway for FakePaymentGateway {
    async fn charge(&self, reference: Uuid, amount: Decimal) -> laravel::Result<PaymentResult> {
        if amount == Self::unavailable_amount() {
            return Err(PaymentGatewayUnavailable("simulado para demonstrar o retry".into()).into());
        }
        if amount == Self::decline_amount() {
            return Ok(PaymentResult::declined("insufficient_funds"));
        }
        Ok(PaymentResult::approved(format!("txn_{}", reference.simple())))
    }
}

pub struct PaymentsServiceProvider;

impl ServiceProvider for PaymentsServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.singleton_as(async |_| Ok(Arc::new(FakePaymentGateway) as Arc<dyn PaymentGateway>));
    }
}
