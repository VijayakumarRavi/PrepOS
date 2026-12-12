-- Run in an empty disposable PostgreSQL database as a schema owner.
\set ON_ERROR_STOP on
BEGIN;
CREATE SCHEMA auth;
CREATE TABLE auth.users (
    id uuid PRIMARY KEY, email text, email_confirmed_at timestamptz,
    raw_user_meta_data jsonb, is_anonymous boolean DEFAULT false, deleted_at timestamptz
);
CREATE ROLE prepos_auth_test_writer;
GRANT USAGE ON SCHEMA auth TO prepos_auth_test_writer;
GRANT SELECT, INSERT, UPDATE, DELETE ON auth.users TO prepos_auth_test_writer;

\ir ../migrations/0001_initial_schema.sql
\ir ../migrations/0002_delivery_coordinates.sql
\ir ../migrations/0003_reviews_and_2fa.sql
\ir ../migrations/0004_review_owner_replies.sql
\ir ../migrations/0005_saved_addresses.sql
\ir ../migrations/0006_order_checkout_keys.sql
\ir ../migrations/0007_mail_outbox.sql
\ir ../migrations/0008_one_default_address.sql
\ir ../migrations/0009_supabase_rls_lockdown.sql

INSERT INTO public.users (id, email, full_name, role, email_verified, is_active, totp_enabled)
VALUES ('00000000-0000-4000-8000-000000000001', 'OWNER@example.test', 'Original owner', 'admin', true, false, true);
INSERT INTO public.orders (order_number, customer_id, customer_name)
VALUES ('test-order', '00000000-0000-4000-8000-000000000001', 'Original owner');
INSERT INTO auth.users (id, email)
VALUES ('00000000-0000-4000-8000-000000000002', 'before@example.test');

\ir ../migrations/0010_supabase_auth_profiles.sql

SET LOCAL ROLE prepos_auth_test_writer;
DO $$
BEGIN
    BEGIN
        INSERT INTO auth.users (id, email) VALUES (gen_random_uuid(), 'owner@example.test');
        RAISE EXCEPTION 'different subject claimed reserved email';
    EXCEPTION WHEN unique_violation THEN NULL;
    END;
    BEGIN
        INSERT INTO auth.users (id, email)
        VALUES ('00000000-0000-4000-8000-000000000001', 'different@example.test');
        RAISE EXCEPTION 'different email claimed reserved ID' USING ERRCODE = 'check_violation';
    EXCEPTION WHEN raise_exception THEN NULL;
    END;
END;
$$;

-- Mirrors the Auth admin create transaction (insert, then confirm).
INSERT INTO auth.users (id, email, raw_user_meta_data)
VALUES ('00000000-0000-4000-8000-000000000001', 'owner@example.test', '{"full_name":"Imposter","role":"customer"}'),
       ('00000000-0000-4000-8000-000000000003', 'new@example.test', '{"role":"admin","full_name":"New customer","phone":"555"}');
UPDATE auth.users SET email_confirmed_at = now() WHERE email = 'owner@example.test';
UPDATE auth.users SET email = 'updated@example.test', email_confirmed_at = now() WHERE email = 'new@example.test';
INSERT INTO auth.users (id, is_anonymous) VALUES ('00000000-0000-4000-8000-000000000004', true);
RESET ROLE;

DO $$
BEGIN
    ASSERT (SELECT role = 'admin' AND NOT is_active AND totp_enabled AND email_verified
                   AND full_name = 'Original owner' AND NOT auth_import_pending
            FROM public.users WHERE email = 'owner@example.test') IS TRUE, 'legacy authorization or profile changed';
    ASSERT (SELECT customer_id = '00000000-0000-4000-8000-000000000001'
            FROM public.orders WHERE order_number = 'test-order'), 'order owner changed';
    ASSERT (SELECT role = 'customer' AND email_verified AND full_name = 'New customer' AND phone = '555'
            FROM public.users WHERE email = 'updated@example.test') IS TRUE, 'new profile or email sync incorrect';
    ASSERT (SELECT role = 'customer' AND NOT email_verified FROM public.users WHERE email = 'before@example.test') IS TRUE;
    ASSERT (SELECT count(*) FROM public.users) = 3;
    ASSERT NOT has_schema_privilege('prepos_auth_test_writer', 'prepos_auth', 'USAGE');
END;
$$;

DELETE FROM auth.users WHERE email = 'updated@example.test';
DO $$
BEGIN
    ASSERT (SELECT NOT is_active AND NOT auth_import_pending FROM public.users WHERE email = 'updated@example.test') IS TRUE;
    BEGIN
        INSERT INTO auth.users (id, email)
        VALUES ('00000000-0000-4000-8000-000000000003', 'updated@example.test');
        RAISE EXCEPTION 'deleted subject was imported again' USING ERRCODE = 'check_violation';
    EXCEPTION WHEN raise_exception THEN NULL;
    END;
END;
$$;
ROLLBACK;
