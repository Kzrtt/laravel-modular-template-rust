//! DTOs: o que atravessa a fronteira entre módulos. Imutáveis e sem comportamento.

use laravel::numeric::Decimal;
use laravel::str::Uuid;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PaymentResult {
    pub approved: bool,
    pub transaction_id: Option<String>,
    pub decline_reason: Option<String>,
}

impl PaymentResult {
    pub fn approved(transaction_id: impl Into<String>) -> Self {
        Self {
            approved: true,
            transaction_id: Some(transaction_id.into()),
            decline_reason: None,
        }
    }

    pub fn declined(reason: impl Into<String>) -> Self {
        Self {
            approved: false,
            transaction_id: None,
            decline_reason: Some(reason.into()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OrderSummary {
    pub id: Uuid,
    pub r#ref: Option<String>,
    pub status: String,
    pub amount: Decimal,
}
