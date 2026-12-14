import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { mailSettings } from '../templates.ts';

test('production auth email links match local templates and application routes', async () => {
  for (const [name, route] of [['confirmation', 'verify-email'], ['recovery', 'reset-password']]) {
    const html = await readFile(new URL('../../supabase/templates/' + name + '.html', import.meta.url), 'utf8');
    assert.equal(mailSettings['mailer_templates_' + name + '_content'], html);
    assert.ok(html.includes('href="{{ .SiteURL }}/auth/' + route + '?token_hash={{ .TokenHash }}"'));
  }
  assert.match(mailSettings.mailer_templates_reauthentication_content, /{{ .Token }}/);
  assert.equal(Object.keys(mailSettings).length, 26);
  for (const [key, value] of Object.entries(mailSettings)) {
    assert.match(value, /PrepOS/);
    if (key.includes('_templates_')) assert.doesNotMatch(value, /<script|<img|\.Data|\.RedirectTo/);
  }
});
