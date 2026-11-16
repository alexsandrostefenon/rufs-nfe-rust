DO $$
DECLARE
    schema_name text;
    table_name text;
BEGIN
    FOR schema_name IN SELECT nspname FROM pg_catalog.pg_namespace WHERE nspname LIKE 'rufs_customer_%' LOOP
        EXECUTE 'SET LOCAL search_path = ' || schema_name;

        --DROP TABLE IF EXISTS ofx_import;

        CREATE TABLE IF NOT EXISTS ofx_import (
            bank_id varchar(9) NOT NULL,
            account_id varchar(36) NOT NULL,
            fit_id varchar(255) NOT NULL,
            transaction_type varchar(20) NOT NULL,
            date_posted timestamp NOT NULL,
            amount numeric(9,2) NOT NULL,
            memo varchar(255),
            is_mapped boolean NOT NULL DEFAULT FALSE,
            PRIMARY KEY(bank_id, account_id, fit_id)
        );

    END LOOP;
END $$;
