CREATE OR REPLACE FUNCTION public.update_balances_in_period(_account integer, date_in_or_initial timestamp) RETURNS integer AS $update_balances_in_period$
DECLARE
    balance_aux numeric(9,2);
    value_final numeric(9,2);
    date_ini timestamp;
    date_end timestamp;
    num_rows_changed integer;
    rec RECORD;
BEGIN
    --ALTER TABLE request_payment DISABLE TRIGGER request_payment_trigger;
    --ALTER TABLE request_payment DISABLE TRIGGER request_payment_trigger_before;
    balance_aux = 0.0;
    value_final = 0.0;
    date_ini = '2000-01-01';
    date_end = '2999-12-31';

    FOR rec IN SELECT date,balance FROM account_balance WHERE account = _account AND date <= date_in_or_initial ORDER BY date DESC LIMIT 1 LOOP
        date_ini = rec.date;
        balance_aux = rec.balance;
    END LOOP;

    FOR rec IN SELECT date,balance FROM account_balance WHERE account = _account AND date > date_in_or_initial ORDER BY date ASC LIMIT 1 LOOP
        date_end = rec.date;
        value_final = rec.balance;
    END LOOP;

    --RAISE LOG '[update_balances_in_period] _account : %, date_in_or_initial = %, date_ini = %, balance_aux = %, date_end = %, value_final = %', _account, date_in_or_initial, date_ini, balance_aux, date_end, value_final;

    FOR rec IN SELECT COALESCE(payday,due_date) as date_rec,rp.id as id,(-rp.value * (-1) ^ r.type) as value FROM request_payment rp,request r WHERE rp.request = r.id AND
        account = _account AND COALESCE(payday,due_date) > date_ini AND COALESCE(payday,due_date) <= date_end ORDER BY date_rec ASC,id ASC 
    LOOP
        --RAISE LOG '[update_balances_in_period] _account : %, date_in_or_initial = %, value_final = %, balance_aux = %, rec.value = %', _account, date_in_or_initial, value_final, balance_aux, rec.value;
        balance_aux = balance_aux + rec.value;
        UPDATE request_payment SET balance = balance_aux WHERE id = rec.id;
    END LOOP;

    --ALTER TABLE request_payment ENABLE TRIGGER request_payment_trigger;
    --ALTER TABLE request_payment ENABLE TRIGGER request_payment_trigger_before;

    GET DIAGNOSTICS num_rows_changed = ROW_COUNT;

    --ALTER TABLE account_balance DISABLE TRIGGER trigger_account_balance_before;
    --ALTER TABLE account_balance DISABLE TRIGGER trigger_account_balance;
    --RAISE LOG '[update_balances_in_period] _account : %, date_in_or_initial = %, value_final = %, balance_aux = %, difference = %', _account, date_in_or_initial, value_final, balance_aux, value_final - balance_aux;
    UPDATE account_balance SET difference = value_final - balance_aux WHERE account = _account AND date = date_end;
    --ALTER TABLE account_balance ENABLE TRIGGER trigger_account_balance;
    --ALTER TABLE account_balance ENABLE TRIGGER trigger_account_balance_before;

	RETURN num_rows_changed;
END;
$update_balances_in_period$ LANGUAGE plpgsql;

CREATE OR REPLACE FUNCTION public.request_payment_change() RETURNS TRIGGER AS $request_payment_change$
DECLARE
BEGIN
	PERFORM set_config('search_path', TG_TABLE_SCHEMA, true);

	IF TG_OP = 'INSERT' THEN
        RAISE LOG '[request_payment_change] TG_OP : %, id = %', TG_OP, NEW.id;
		PERFORM public.update_balances_in_period(NEW.account, COALESCE(NEW.payday,NEW.due_date));
		RETURN NEW;
	ELSIF TG_OP = 'UPDATE' THEN
        IF  OLD.due_date != NEW.due_date OR OLD.payday != NEW.payday OR OLD.value != NEW.value OR OLD.account != NEW.account THEN
            RAISE LOG '[request_payment_change] TG_OP : %, id = %', TG_OP, NEW.id;
            PERFORM public.update_balances_in_period(OLD.account, COALESCE(OLD.payday,OLD.due_date));
            PERFORM public.update_balances_in_period(NEW.account, COALESCE(NEW.payday,NEW.due_date));
        END IF;

		RETURN NEW;
	ELSIF TG_OP = 'DELETE' THEN
        RAISE LOG '[request_payment_change] TG_OP : %, id = %', TG_OP, OLD.id;
		PERFORM public.update_balances_in_period(OLD.account, COALESCE(OLD.payday,OLD.due_date));
		RETURN OLD;
	END IF;

	RETURN NULL;
END;
$request_payment_change$ LANGUAGE plpgsql;

CREATE OR REPLACE FUNCTION public.on_change_account_balance_before() RETURNS TRIGGER AS $on_change_account_balance_before$
DECLARE
	rec RECORD;
BEGIN
	PERFORM set_config('search_path', TG_TABLE_SCHEMA, true);
    RAISE LOG '[on_change_account_balance_before] TG_OP : %', TG_OP;

	IF TG_OP = 'INSERT' THEN
        IF (NEW.date::time = '00:00:00') THEN
            NEW.date = NEW.date + '23:59:59'::time;
        END IF;

        FOR rec IN SELECT COALESCE(payday,due_date) as date_ref,balance FROM request_payment WHERE account = NEW.account AND COALESCE(payday,due_date) <= NEW.date ORDER BY date_ref DESC,id DESC LIMIT 1 LOOP
            NEW.difference = rec.balance - NEW.balance;
        END LOOP;

        RETURN NEW;
	END IF;

    RETURN OLD;
END;
$on_change_account_balance_before$ LANGUAGE plpgsql;

CREATE OR REPLACE FUNCTION public.on_change_account_balance() RETURNS TRIGGER AS $on_change_account_balance$
BEGIN
	PERFORM set_config('search_path', TG_TABLE_SCHEMA, true);

	IF TG_OP = 'INSERT' THEN
        RAISE LOG '[on_change_account_balance] TG_OP : %, date = %', TG_OP, NEW.date;
        PERFORM public.update_balances_in_period(NEW.account, NEW.date);
        RETURN NEW;
	ELSIF TG_OP = 'UPDATE' THEN
        IF NEW.account != OLD.account OR NEW.date != OLD.date OR NEW.balance != OLD.balance THEN
            RAISE LOG '[on_change_account_balance] TG_OP : %, date = %', TG_OP, NEW.date;
            PERFORM public.update_balances_in_period(OLD.account, OLD.date);
            PERFORM public.update_balances_in_period(NEW.account, NEW.date);
        END IF;

        RETURN NEW;
	ELSIF TG_OP = 'DELETE' THEN
        RAISE LOG '[on_change_account_balance] TG_OP : %, date = %', TG_OP, OLD.date;
        PERFORM public.update_balances_in_period(OLD.account, OLD.date);
        RETURN OLD;
	END IF;

    RETURN OLD;
END;
$on_change_account_balance$ LANGUAGE plpgsql;

CREATE OR REPLACE FUNCTION public.on_change_request() RETURNS TRIGGER AS $on_change_request$
DECLARE
	rec RECORD;
BEGIN
	PERFORM set_config('search_path', TG_TABLE_SCHEMA, true);

	IF TG_OP = 'INSERT' THEN
		RETURN NEW;
	ELSIF TG_OP = 'UPDATE' THEN
        RAISE LOG '[on_change_request] TG_OP : %, id = %', TG_OP, NEW.id;

        IF NEW.type != OLD.type THEN
            FOR rec IN SELECT COALESCE(payday,due_date) as date_ref,account FROM request_payment WHERE request = OLD.id LOOP
                PERFORM public.update_balances_in_period(rec.account, rec.date_ref);
            END LOOP;
    	END IF;

        RETURN NEW;
	ELSIF TG_OP = 'DELETE' THEN
		RETURN OLD;
	END IF;

	RETURN NULL;
END;
$on_change_request$ LANGUAGE plpgsql;

DO $$
DECLARE
    schema_name text;
BEGIN
    FOR schema_name IN SELECT nspname FROM pg_catalog.pg_namespace WHERE nspname LIKE 'rufs_customer_%' LOOP
        EXECUTE 'SET LOCAL search_path = ' || schema_name;

        DROP TRIGGER IF EXISTS trigger_account_balance ON account_balance;
        CREATE TRIGGER trigger_account_balance AFTER INSERT OR UPDATE OR DELETE ON account_balance FOR EACH ROW WHEN (pg_trigger_depth() = 0) EXECUTE PROCEDURE public.on_change_account_balance();
    END LOOP;
END $$;

DO $$
DECLARE
    schema_name text;
    _account integer;
    date_ini timestamp;
BEGIN
    FOR schema_name IN SELECT nspname FROM pg_catalog.pg_namespace WHERE nspname LIKE 'rufs_customer_%' LOOP
        EXECUTE 'SET LOCAL search_path = ' || schema_name;

        FOR _account IN SELECT id FROM account LOOP
            date_ini = '2000-01-01';
            PERFORM public.update_balances_in_period(_account, date_ini);

            FOR date_ini IN SELECT date FROM account_balance WHERE account = _account LOOP
                PERFORM public.update_balances_in_period(_account, date_ini);
            END LOOP;
        END LOOP;
    END LOOP;
END $$;

--SELECT COALESCE(payday,due_date) as date_ref,p.name,rp.id,r.type,(rp.value * (-1) ^ r.type) as value,balance FROM rufs_customer_80803792034.request_payment rp,rufs_customer_80803792034.request r,rufs_customer_80803792034.person p WHERE r.type in (0,1) AND rp.request = r.id and r.person = p.cnpj_cpf and account = 1 ORDER BY date_ref desc,rp.id desc;
--SELECT COALESCE(payday,due_date) as date_ref,rp.id,balance,r.type,(rp.value * (-1) ^ r.type) as value FROM rufs_customer_80803792034.request_payment rp,rufs_customer_80803792034.request r WHERE r.type in (0,1) AND rp.request = r.id and account = 1 ORDER BY date_ref desc,rp.id desc;
--insert into rufs_customer_80803792034.rufs_user (rufs_group_owner,name,password,path,roles,routes,menu) select rufs_group_owner,'alexsandro' as name,password,path,roles,routes,menu from rufs_customer_80803792034.rufs_user where name = 'juliana';