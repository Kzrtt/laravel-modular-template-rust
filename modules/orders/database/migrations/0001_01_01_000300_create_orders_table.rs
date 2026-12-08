use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.uuid("ord_id").primary();
            table.uuid("entity_ent_id");
            table.string("ord_ref").nullable();
            table.string("ord_customer_name");
            table.string("ord_customer_email").nullable();
            table.decimal("ord_amount", 12, 2);
            table.string("ord_status");
            table.string("ord_failure_reason").nullable();
            table.text("ord_internal_notes").nullable();
            table.timestamp("ord_paid_at").nullable();
            table.timestamp("ord_created_at").nullable();
            table.timestamp("ord_updated_at").nullable();
            table.foreign("entity_ent_id").references("entities", "ent_id");
            table.unique(["entity_ent_id", "ord_ref"]);
        })
        .await
}
