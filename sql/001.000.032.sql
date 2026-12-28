DO $$
DECLARE
    schema_name text;
    table_name text;
BEGIN
    FOR schema_name IN SELECT nspname FROM pg_catalog.pg_namespace WHERE nspname LIKE 'rufs_customer_%' LOOP
        EXECUTE 'SET LOCAL search_path = ' || schema_name;
        ALTER TABLE config ALTER COLUMN value TYPE varchar(10240);
    END LOOP;
END $$;
