use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("entities", |table| {
            table.uuid("ent_id").primary();
            table.string("ent_name");
            table.string("ent_email").nullable();
            table.timestamp("ent_created_at").nullable();
            table.timestamp("ent_updated_at").nullable();
            table.timestamp("ent_deleted_at").nullable();
        })
        .await
}
