import { app } from './app.ts';
import { drainMail } from './mail.ts';
import type { Env } from './core.ts';

export default {
  fetch: app.fetch,
  scheduled(_event: ScheduledController, env: Env, ctx: ExecutionContext) {
    ctx.waitUntil(drainMail(env));
  },
};
