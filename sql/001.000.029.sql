DO $$
DECLARE
    schema_name text;
BEGIN
    FOR schema_name IN SELECT nspname FROM pg_catalog.pg_namespace WHERE nspname LIKE 'rufs_customer_%' LOOP
        EXECUTE 'SET LOCAL search_path = ' || schema_name;

        UPDATE rufs_user set menu['Tabelas'] = menu['Tabelas'] || '{"Acerto Bancário/Caixa": "account_balance/search?sort.difference.table_visible=true"}'::jsonb where name != 'admin';
        UPDATE rufs_user set menu['Movimento'] = menu['Movimento'] || '{"Financeiro": "request_payment/search?filter_range_min.due_date=2026-01-01T00:00:00&sort.account_other.order_index=2&sort.request.order_index=3&sort.type.order_index=4&sort.number.order_index=5&sort.balance.order_index=6&sort.value.order_index=7&sort.id.order_index=8&sort.id.sort_type=desc&sort.account.order_index=9&sort.due_date.order_index=10&sort.due_date.sort_type=desc&sort.payday.order_index=11&sort.payday.sort_type=desc"}'::jsonb where name != 'admin';
    END LOOP;
END $$;
