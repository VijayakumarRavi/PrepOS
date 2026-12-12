import { createApp } from './core.ts';
import { menu } from './menu.ts';
import { inventory } from './inventory.ts';
import { analytics } from './analytics.ts';
import { orders } from './orders.ts';
import { profiles } from './profiles.ts';
import { reviews } from './reviews.ts';

export const app = createApp();
profiles(app);
reviews(app);
menu(app);
inventory(app);
analytics(app);
orders(app);
