use crate::config::AppConfig;
use crate::error::AppResult;
use crate::infra::db::{connect_hyperdrive, PgClient};
use crate::infra::mailer::MailQueue;
use crate::infra::redis_store::RedisStore;
use crate::infra::storage::ObjectStorage;
use crate::infra::templates::TemplateRenderer;
use std::ops::{Deref, DerefMut};
use tokio::sync::{Mutex, MutexGuard};

pub struct DbGuard<'a> {
    inner: MutexGuard<'a, Option<PgClient>>,
}

impl Deref for DbGuard<'_> {
    type Target = PgClient;
    fn deref(&self) -> &Self::Target {
        self.inner.as_ref().expect("db initialized")
    }
}

impl DerefMut for DbGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.inner.as_mut().expect("db initialized")
    }
}

pub struct AppState {
    env: worker::Env,
    db: Mutex<Option<PgClient>>,
    pub redis: RedisStore,
    pub mailer: MailQueue,
    pub storage: ObjectStorage,
    pub config: AppConfig,
}

impl AppState {
    pub fn from_worker(
        env: worker::Env,
        ctx: worker::Context,
        request_origin: &str,
    ) -> AppResult<Self> {
        let config = AppConfig::from_worker_env(&env, request_origin);
        let redis = RedisStore::from_upstash_rest(
            config.upstash_rest_url.clone(),
            config.upstash_rest_token.clone(),
        );
        let templates = TemplateRenderer::new()?;
        let mailer = MailQueue::from_worker(config.email.clone(), templates, ctx);
        let storage = ObjectStorage::from_worker_env(&env);

        Ok(Self {
            env,
            db: Mutex::new(None),
            redis,
            mailer,
            storage,
            config,
        })
    }

    pub async fn db(&self) -> AppResult<DbGuard<'_>> {
        let mut guard = self.db.lock().await;
        if guard.is_none() {
            let client = connect_hyperdrive(&self.env).await?;
            *guard = Some(client);
        }
        Ok(DbGuard { inner: guard })
    }
}
