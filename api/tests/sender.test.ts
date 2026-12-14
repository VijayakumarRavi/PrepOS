import assert from 'node:assert/strict';
import test from 'node:test';
import { smtpSender } from '../sender.ts';

test('SMTP preserves the configured address and rejects ambiguous or injected senders', () => {
  assert.equal(smtpSender('PrepOS <orders@example.org>'), 'orders@example.org');
  assert.equal(smtpSender(' orders@example.org '), 'orders@example.org');
  assert.throws(() => smtpSender('invalid'));
  assert.throws(() => smtpSender('a@example.org, b@example.org'));
  assert.throws(() => smtpSender('a@example.org\r\nBcc: <b@example.org>'));
});
