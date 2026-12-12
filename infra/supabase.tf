resource "supabase_settings" "prepos" {
  count           = var.manage_supabase_settings && var.supabase_access_token != "" ? 1 : 0
  project_ref     = var.supabase_project_ref
  ssl_enforcement = true

  database = jsonencode({
    statement_timeout = "10s"
  })

  api = jsonencode({
    db_schema            = "public"
    db_extra_search_path = "public,extensions"
    max_rows             = 1000
  })

  auth = jsonencode({
    site_url                                          = "https://${local.app_host}"
    uri_allow_list                                    = "https://${local.app_host}/api/v1/auth/callback"
    mailer_autoconfirm                                = false
    external_anonymous_users_enabled                  = false
    password_min_length                               = 8
    security_update_password_require_current_password = true
    mfa_totp_enroll_enabled                           = true
    mfa_totp_verify_enabled                           = true
    mailer_templates_confirmation_content             = file("${path.module}/../supabase/templates/confirmation.html")
    mailer_templates_recovery_content                 = file("${path.module}/../supabase/templates/recovery.html")
  })
}
