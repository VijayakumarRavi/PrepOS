-- Run after SQLx migrations and before switching the Workers to Supabase Auth.
DO $$
BEGIN
    IF EXISTS (
        SELECT FROM public.users p
        LEFT JOIN auth.users a ON a.id = p.id
        WHERE p.auth_import_pending
           OR (p.is_active AND (
               a.id IS NULL OR a.deleted_at IS NOT NULL
               OR lower(a.email) IS DISTINCT FROM lower(p.email)
               OR p.email_verified IS DISTINCT FROM (a.email_confirmed_at IS NOT NULL)
           ))
    ) THEN
        RAISE EXCEPTION 'Account import incomplete. Follow docs/auth-migration.md before deploying the Workers.';
    END IF;
END
$$;
