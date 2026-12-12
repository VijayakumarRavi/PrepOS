output "app_url" {
  description = "Primary HTTPS storefront origin"
  value       = "https://${local.app_host}"
  sensitive   = true
}

output "workers_dev_url" {
  description = "workers.dev storefront URL"
  value       = "https://${local.workers_host}"
  sensitive   = true
}

output "r2_bucket_name" {
  description = "Cloudflare R2 media bucket name"
  value       = cloudflare_r2_bucket.media.name
}

output "hyperdrive_id" {
  description = "Cloudflare Hyperdrive ID for Supabase PostgreSQL pooling"
  value       = cloudflare_hyperdrive_config.supabase.id
  sensitive   = true
}

output "upstash_rest_url" {
  description = "Upstash Redis HTTPS REST URL"
  value       = "https://${upstash_redis_database.prepos.endpoint}"
  sensitive   = true
}

output "upstash_rest_token" {
  description = "Upstash Redis REST bearer token"
  value       = upstash_redis_database.prepos.rest_token
  sensitive   = true
}
