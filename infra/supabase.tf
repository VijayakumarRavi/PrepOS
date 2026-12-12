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
    site_url       = "https://${local.app_host}"
    uri_allow_list = join(",", [for o in local.allowed_origins : "${o}/**"])
  })
}
