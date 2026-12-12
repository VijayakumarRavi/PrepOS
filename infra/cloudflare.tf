locals {
  has_custom_domain = var.domain_name != "" && var.cloudflare_zone_id != ""
  app_host          = local.has_custom_domain ? "${var.app_subdomain}.${var.domain_name}" : "${var.web_worker_name}.${var.cloudflare_workers_subdomain}.workers.dev"
  workers_host      = "${var.web_worker_name}.${var.cloudflare_workers_subdomain}.workers.dev"
  allowed_origins = distinct(compact([
    "https://${local.app_host}",
    "https://${local.workers_host}"
  ]))
}

resource "cloudflare_r2_bucket" "media" {
  account_id = var.cloudflare_account_id
  name       = var.r2_bucket_name
  location   = var.r2_location
}

resource "cloudflare_r2_bucket_cors" "media" {
  account_id  = var.cloudflare_account_id
  bucket_name = cloudflare_r2_bucket.media.name

  rules = [
    {
      id = "prepos-storefront-media"
      allowed = {
        methods = ["GET", "HEAD"]
        origins = local.allowed_origins
        headers = ["*"]
      }
      max_age_seconds = 3600
    }
  ]
}

resource "cloudflare_hyperdrive_config" "supabase" {
  account_id = var.cloudflare_account_id
  name       = var.hyperdrive_name

  origin = {
    database = "postgres"
    host     = "db.${var.supabase_project_ref}.supabase.co"
    port     = 5432
    scheme   = "postgres"
    user     = "postgres"
    password = var.supabase_db_password
  }

  caching = {
    disabled = true
  }
}

resource "cloudflare_workers_custom_domain" "web" {
  count      = var.manage_worker_domain && local.has_custom_domain ? 1 : 0
  account_id = var.cloudflare_account_id
  zone_id    = var.cloudflare_zone_id
  hostname   = local.app_host
  service    = var.web_worker_name
}
