resource "upstash_redis_database" "prepos" {
  database_name  = var.upstash_database_name
  region         = "global"
  primary_region = var.upstash_primary_region
  tls            = true
  eviction       = true
}
