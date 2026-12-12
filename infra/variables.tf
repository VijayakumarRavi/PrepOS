variable "cloudflare_api_token" {
  description = "Scoped Cloudflare API token (Workers Scripts Edit, Hyperdrive Edit, R2 Storage Edit, Zone DNS Edit)"
  type        = string
  sensitive   = true
}

variable "cloudflare_account_id" {
  description = "Cloudflare account ID (supply via TF_VAR_cloudflare_account_id secret)"
  type        = string
  sensitive   = true
}

variable "cloudflare_zone_id" {
  description = "Cloudflare DNS zone ID (supply via TF_VAR_cloudflare_zone_id secret)"
  type        = string
  default     = ""
  sensitive   = true
}

variable "cloudflare_workers_subdomain" {
  description = "Account workers.dev subdomain prefix (supply via TF_VAR_cloudflare_workers_subdomain secret)"
  type        = string
  sensitive   = true
}

variable "domain_name" {
  description = "Apex domain managed in Cloudflare DNS (supply via TF_VAR_domain_name secret)"
  type        = string
  default     = ""
  sensitive   = true
}

variable "app_subdomain" {
  description = "Subdomain serving the SvelteKit Cloudflare Worker storefront"
  type        = string
  default     = "prepos"
}

variable "web_worker_name" {
  description = "Cloudflare Worker name for the SvelteKit frontend"
  type        = string
  default     = "prepos-cloud-kitchen"
}

variable "manage_worker_domain" {
  description = "Bind custom domain to the storefront Worker (requires domain_name, cloudflare_zone_id, and existing Worker)"
  type        = bool
  default     = false
}

variable "r2_bucket_name" {
  description = "Cloudflare R2 bucket for menu photos, review photos, and user avatars"
  type        = string
  default     = "prepos-media"
}

variable "r2_location" {
  description = "Cloudflare R2 location hint (apac, eeur, enam, weur, wnam, oc)"
  type        = string
  default     = "apac"
}

variable "supabase_project_ref" {
  description = "Supabase project reference ID (supply via TF_VAR_supabase_project_ref secret)"
  type        = string
  sensitive   = true
}

variable "supabase_db_password" {
  description = "Supabase Postgres password for Cloudflare Hyperdrive origin (supply via TF_VAR_supabase_db_password secret)"
  type        = string
  sensitive   = true
}

variable "hyperdrive_name" {
  description = "Cloudflare Hyperdrive config name for Supabase Postgres pooling"
  type        = string
  default     = "prepos-supabase"
}

variable "upstash_email" {
  description = "Upstash account email (supply via TF_VAR_upstash_email secret)"
  type        = string
  sensitive   = true
}

variable "upstash_api_key" {
  description = "Upstash Management API key"
  type        = string
  sensitive   = true
}

variable "upstash_database_name" {
  description = "Upstash Redis database name"
  type        = string
  default     = "PrepOS"
}

variable "upstash_primary_region" {
  description = "Upstash primary region"
  type        = string
  default     = "ap-south-1"
}

variable "supabase_access_token" {
  description = "Optional Supabase Personal Access Token (only needed if manage_supabase_settings = true)"
  type        = string
  default     = ""
  sensitive   = true
}

variable "manage_supabase_settings" {
  description = "Manage project auth/api/SSL settings via Supabase Management API (requires Pro+ or unrestricted PAT)"
  type        = bool
  default     = false
}
