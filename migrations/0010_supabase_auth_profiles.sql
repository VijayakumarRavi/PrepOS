-- SQLx runs this migration in one transaction. An old Worker can still insert a
-- legacy profile before the traffic switch, so its default is pending import.
ALTER TABLE public.users ADD COLUMN auth_import_pending boolean NOT NULL DEFAULT true;

CREATE SCHEMA prepos_auth;
REVOKE ALL ON SCHEMA prepos_auth FROM PUBLIC;

CREATE FUNCTION prepos_auth.sync_profile() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = '' AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        UPDATE public.users SET is_active = false, updated_at = now() WHERE id = OLD.id;
        RETURN OLD;
    END IF;
    IF NEW.deleted_at IS NOT NULL THEN
        UPDATE public.users SET is_active = false, updated_at = now() WHERE id = NEW.id;
        RETURN NEW;
    END IF;
    IF NEW.is_anonymous OR nullif(btrim(NEW.email), '') IS NULL THEN
        RETURN NEW;
    END IF;

    INSERT INTO public.users AS p
        (id, email, full_name, phone, email_verified, email_verified_at, auth_import_pending)
    VALUES
        (NEW.id, lower(NEW.email),
         coalesce(nullif(btrim(NEW.raw_user_meta_data->>'full_name'), ''), split_part(NEW.email, '@', 1)),
         coalesce(NEW.raw_user_meta_data->>'phone', ''),
         NEW.email_confirmed_at IS NOT NULL, NEW.email_confirmed_at, false)
    ON CONFLICT (id) DO UPDATE
        SET email = EXCLUDED.email, email_verified = EXCLUDED.email_verified,
            email_verified_at = EXCLUDED.email_verified_at, auth_import_pending = false, updated_at = now()
        WHERE (TG_OP = 'INSERT' AND p.auth_import_pending AND lower(p.email) = EXCLUDED.email)
           OR (TG_OP = 'UPDATE' AND NOT p.auth_import_pending);

    IF NOT FOUND THEN
        RAISE EXCEPTION 'Supabase subject conflicts with a reserved PrepOS profile';
    END IF;
    RETURN NEW;
END;
$$;

REVOKE ALL ON FUNCTION prepos_auth.sync_profile() FROM PUBLIC;
CREATE TRIGGER prepos_sync_profile
AFTER INSERT OR DELETE OR UPDATE OF email, email_confirmed_at, is_anonymous, deleted_at
ON auth.users FOR EACH ROW EXECUTE FUNCTION prepos_auth.sync_profile();

-- Previously created Auth accounts get customer profiles. Any collision with
-- legacy data aborts the migration for operator review, including matching IDs.
INSERT INTO public.users
    (id, email, full_name, phone, email_verified, email_verified_at, auth_import_pending)
SELECT id, lower(email),
       coalesce(nullif(btrim(raw_user_meta_data->>'full_name'), ''), split_part(email, '@', 1)),
       coalesce(raw_user_meta_data->>'phone', ''),
       email_confirmed_at IS NOT NULL, email_confirmed_at, false
FROM auth.users
WHERE deleted_at IS NULL AND NOT coalesce(is_anonymous, false) AND nullif(btrim(email), '') IS NOT NULL;
