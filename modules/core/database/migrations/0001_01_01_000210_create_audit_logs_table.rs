use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.uuid("aud_id").primary();
            table.uuid("entity_ent_id").nullable().index();
            table.string("aud_user_id").nullable();
            table.string("aud_table");
            table.string("aud_record_id");
            table.string("aud_action"); // created | updated | deleted
            table.json("aud_before").nullable();
            table.json("aud_after").nullable();
            table.timestamp("aud_created_at").use_current();
            table.index(["aud_table", "aud_record_id"]);
        })
        .await
}
