CREATE OR REPLACE FUNCTION public.request_payment_before() RETURNS TRIGGER AS $request_payment_before$
DECLARE
    rec_balance RECORD;
    rec_payment RECORD;
    rec_ofx RECORD;
    date_new timestamp;
    date_balance_prev timestamp;
    --search_path text;
BEGIN
    --SELECT current_setting('search_path') INTO search_path;
    --RAISE LOG '[request_payment_before] search_path : %', search_path;

    PERFORM set_config('search_path', TG_TABLE_SCHEMA, true);

    IF EXISTS (SELECT 1 FROM request WHERE id = NEW.request AND type in (1)) THEN
        NEW.balance_factor = 1;
    END IF;

    IF NEW.payday IS NULL THEN
        FOR rec_ofx IN SELECT * FROM ofx_import WHERE request_payment IS NULL AND date_ref = NEW.due_date AND (abs(amount - NEW.balance_factor * NEW.value) < 0.02)
        LOOP
            NEW.payday = rec_ofx.date_posted;
    
            IF NEW.number IS NULL THEN
                NEW.number = fit_id;
            END IF;

            UPDATE ofx_import SET request_payment = NEW.ID WHERE bank_id = rec_ofx.bank_id AND account_id = rec_ofx.account_id AND fit_id = rec_ofx.fit_id;
        END LOOP;
    END IF;

    date_new = COALESCE(NEW.payday,NEW.due_date);
    date_balance_prev = '2000-01-01';

    FOR rec_balance IN SELECT date,balance FROM account_balance WHERE
        account = NEW.account AND date < date_new ORDER BY date desc LIMIT 1 
    LOOP
        NEW.balance = rec_balance.balance;
        date_balance_prev = rec_balance.date;
        --RAISE LOG '[request_payment_before] 1 : date_balance_prev = %, NEW.balance = %', date_balance_prev, NEW.balance;
    END LOOP;

    FOR rec_payment IN SELECT id,COALESCE(payday,due_date) as date_ref,balance FROM request_payment WHERE
        account = NEW.account AND COALESCE(payday,due_date) > date_balance_prev AND ((COALESCE(payday,due_date) < date_new OR (COALESCE(payday,due_date) = date_new AND id <= COALESCE(NEW.id, 999999)))) ORDER BY date_ref desc,id desc LIMIT 1 
    LOOP
        NEW.balance = rec_payment.balance;
        --RAISE LOG '[request_payment_before] 2 : date_balance_prev = %, NEW.balance = %', date_balance_prev, NEW.balance;
    END LOOP;

    RETURN NEW;
END;
$request_payment_before$ LANGUAGE plpgsql;

DO $$
DECLARE
    schema_name text;
    table_name text;
BEGIN
    FOR schema_name IN SELECT nspname FROM pg_catalog.pg_namespace WHERE nspname LIKE 'rufs_customer_%' LOOP
        EXECUTE 'SET LOCAL search_path = ' || schema_name;
        ALTER TABLE request_payment ADD COLUMN IF NOT EXISTS balance_factor integer NOT NULL DEFAULT -1;
        ALTER TABLE ofx_import ADD COLUMN IF NOT EXISTS date_ref timestamp;
        ALTER TABLE ofx_import ADD COLUMN IF NOT EXISTS transfer_media varchar(64);
        ALTER TABLE ofx_import ADD COLUMN IF NOT EXISTS origin_dest varchar(64);
        --DELETE FROM rufs_customer_80803792034.ofx_import where date_ref is null and request_payment is null;
        UPDATE rufs_user set roles[32] = '{"path": "/ofx_import", "mask": 47}'::jsonb where name != 'admin';
    END LOOP;
END $$;
