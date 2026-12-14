import { app } from './app.ts';
import { drainMail } from './mail.ts';
import type { Env } from './core.ts';

export default {
  fetch(request: Request, env: Env, ctx: ExecutionContext) {
    if (new URL(request.url).origin !== 'https://prepos-api.internal' ||
        !env.STOREFRONT_KEY || request.headers.get('x-prepos-service') !== env.STOREFRONT_KEY) {
      return new Response(null, { status: 403 });
    }
    return app.fetch(request, env, ctx);
  },
  scheduled(_event: ScheduledController, env: Env, ctx: ExecutionContext) {
    ctx.waitUntil(drainMail(env));
  },
};
