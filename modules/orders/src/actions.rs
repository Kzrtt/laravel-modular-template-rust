use async_trait::async_trait;
use laravel::model::create;
use laravel::numeric::Decimal;
use laravel::str::Uuid;
use lmt_core::actions::Action;
use lmt_core::tenancy::{TenantContext, Tenanted};

use crate::jobs::ProcessOrderPayment;
use crate::models::{Order, OrderStatus};

/// A entrada de um pedido — a mesma para REST, MCP e CLI.
#[laravel::input]
#[validate(anyone)]
pub struct PlaceOrderInput {
    #[validate(max_length(100))]
    pub r#ref: Option<String>,
    #[validate(required, min_length(3), max_length(255))]
    pub customer_name: String,
    #[validate(email)]
    pub customer_email: Option<String>,
    #[validate(required, min_value(0.01))]
    pub amount: Decimal,
}

pub struct PlaceOrder;

#[async_trait]
impl Action for PlaceOrder {
    type Input = PlaceOrderInput;
    type Output = Order;

    fn sanitize(&self, mut input: PlaceOrderInput) -> PlaceOrderInput {
        input.customer_name = input.customer_name.trim().to_owned();
        input
    }

    async fn authorize(&self, _input: &PlaceOrderInput) -> laravel::Result<()> {
        // Escrita exige tenant: sem ele a coluna NOT NULL barraria de qualquer forma, mas aqui o
        // erro é um 403 claro em vez de um 500.
        if !TenantContext::has() {
            laravel::abort!(403, "Contexto de tenant ausente.");
        }
        Ok(())
    }

    async fn handle(&self, input: PlaceOrderInput) -> laravel::Result<Order> {
        // Idempotência: mesma ref dentro do tenant = mesmo pedido.
        if let Some(r#ref) = &input.r#ref
            && let Some(existing) = Order::scoped()
                .filter(Order::ord_ref.eq(r#ref.as_str()))
                .first()
                .await?
        {
            return Ok(existing);
        }

        let order = create!(Order {
            ord_ref: input.r#ref,
            ord_customer_name: input.customer_name,
            ord_customer_email: input.customer_email,
            ord_amount: input.amount,
            ord_status: OrderStatus::ProcessingPayment,
        })
        .await?;

        // O tenant viaja EXPLICITAMENTE com o job (regra de ouro nº 4).
        ProcessOrderPayment {
            order_id: order.ord_id,
            entity_id: order.entity_ent_id,
        }
        .dispatch()
        .await?;

        Ok(order)
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct GetOrderInput {
    #[validate(required, uuid)]
    pub id: String,
}

pub struct GetOrder;

#[async_trait]
impl Action for GetOrder {
    type Input = GetOrderInput;
    type Output = Order;

    async fn handle(&self, input: GetOrderInput) -> laravel::Result<Order> {
        let Ok(id) = input.id.parse::<Uuid>() else {
            laravel::abort!(404)
        };
        // `scoped()`: o pedido de outro tenant simplesmente não existe aqui (404).
        Order::scoped().filter(Order::ord_id.eq(id)).first_or_fail().await
    }
}
