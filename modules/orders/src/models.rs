use laravel::model::{Changes, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::numeric::Decimal;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use lmt_core::tenancy::Tenanted;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    ProcessingPayment,
    Paid,
    PaymentFailed,
}

impl OrderStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ProcessingPayment => "processing_payment",
            Self::Paid => "paid",
            Self::PaymentFailed => "payment_failed",
        }
    }
}

#[model(table = "orders", hooks)]
pub struct Order {
    #[key]
    pub ord_id: Uuid,
    pub entity_ent_id: Uuid,
    pub ord_ref: Option<String>,
    pub ord_customer_name: String,
    pub ord_customer_email: Option<String>,
    pub ord_amount: Decimal,
    pub ord_status: OrderStatus,
    pub ord_failure_reason: Option<String>,
    /// Coluna interna: nunca sai na resposta HTTP nem no diff da auditoria.
    #[serde(skip)]
    pub ord_internal_notes: Option<String>,
    pub ord_paid_at: Option<Timestamp>,
    #[column("ord_created_at")]
    pub created_at: Option<Timestamp>,
    #[column("ord_updated_at")]
    pub updated_at: Option<Timestamp>,
}

impl Tenanted for Order {
    const TENANT: laravel::model::Column<Self, Uuid> = Order::entity_ent_id;
}

impl Hooks for Order {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        Self::fill_tenant(draft)
    }

    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        self.guard_tenant()
    }

    async fn deleting(&self) -> laravel::Result<()> {
        self.guard_tenant()
    }
}

#[factory(Order)]
pub struct OrderFactory;

impl OrderFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Order> {
        create!(Order {
            ord_customer_name: fake.name(),
            ord_customer_email: fake.unique().email(),
            ord_amount: Decimal::from(100),
            ord_status: OrderStatus::ProcessingPayment,
        })
    }
}
