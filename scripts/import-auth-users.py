#!/usr/bin/env python3
"""Import reserved PrepOS subjects through the Supabase Auth Admin API."""
import argparse
import json
import os
import subprocess
import sys
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def query(sql):
    # libpq reads PGDATABASE (which may be a connection string) or PGSERVICE.
    result = subprocess.run(
        ["psql", "-XAt", "-v", "ON_ERROR_STOP=1", "-c", sql],
        capture_output=True, text=True,
    )
    if result.returncode:
        raise RuntimeError("psql failed; check the connection and migration 0010")
    return result.stdout.strip()


def import_users(apply):
    if not os.getenv("PGDATABASE") and not os.getenv("PGSERVICE"):
        raise ValueError("set PGDATABASE or PGSERVICE to the target project database")
    pending = query("""
        SELECT json_build_object('id', id, 'email', email, 'email_confirm', email_verified,
                                 'hold', totp_enabled OR NOT is_active)
        FROM public.users WHERE auth_import_pending ORDER BY id
    """).splitlines()
    print(f"{len(pending)} PrepOS profiles pending import")
    if not apply or not pending:
        return

    origin = os.environ["SUPABASE_URL"].rstrip("/")
    url = urlsplit(origin)
    local = url.scheme == "http" and url.hostname in {"localhost", "127.0.0.1", "::1"}
    if not (url.scheme == "https" or local) or not url.hostname or url.path or url.query or url.fragment or url.username or url.password:
        raise ValueError("SUPABASE_URL must be a trusted HTTPS project origin or local Supabase")
    key = os.environ["SUPABASE_SECRET_KEY"]
    headers = {"apikey": key, "Content-Type": "application/json"}
    if not key.startswith("sb_secret_"):  # Local stacks can use a legacy service_role JWT.
        headers["Authorization"] = "Bearer " + key
    client = build_opener(NoRedirect())
    for line in pending:
        payload = json.loads(line)
        if payload.pop("hold"):
            payload["ban_duration"] = "876000h"  # Only release after supervised recovery.
        subject = payload["id"]
        request = Request(origin + "/auth/v1/admin/users", data=json.dumps(payload).encode(), headers=headers)
        try:
            with client.open(request, timeout=30) as response:
                user = json.load(response)
        except HTTPError as error:
            raise RuntimeError(f"Admin create failed for {subject} (HTTP {error.code}); reconcile and retry") from None
        if user.get("id") != subject or user.get("email", "").lower() != payload["email"].lower():
            raise RuntimeError(f"Admin API returned a different identity for {subject}; check project and stop")
        # Detect mismatched API/database projects before sending the next row.
        # The ID comes from a PostgreSQL uuid column.
        imported = query(f"SELECT NOT auth_import_pending FROM public.users WHERE id = '{subject}'::uuid")
        if imported != "t":
            raise RuntimeError(f"Profile {subject} still pending; verify API and database target the same project")
    print(f"Imported {len(pending)} profiles")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apply", action="store_true", help="create pending accounts; default prints the count")
    try:
        import_users(parser.parse_args().apply)
    except (ValueError, RuntimeError, KeyError, OSError, URLError) as error:
        sys.exit(str(error))
