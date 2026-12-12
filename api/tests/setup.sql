\set ON_ERROR_STOP on
CREATE SCHEMA auth;
CREATE TABLE auth.users (
 id uuid PRIMARY KEY, email text, email_confirmed_at timestamptz,
 raw_user_meta_data jsonb, is_anonymous boolean DEFAULT false, deleted_at timestamptz,
 banned_until timestamptz, encrypted_password text
);
CREATE TABLE auth.sessions(id uuid PRIMARY KEY,user_id uuid REFERENCES auth.users);
CREATE TABLE auth.mfa_factors(user_id uuid REFERENCES auth.users,status text);
