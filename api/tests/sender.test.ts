import assert from 'node:assert/strict';
import test from 'node:test';
import { smtpSender } from '../sender.ts';

test('SMTP uses its sending mailbox and keeps explicit senders for relay credentials', () => {
  const from = 'PrepOS <orders@example.org>';
  assert.equal(smtpSender(from, 'notify@example.org'), 'notify@example.org');
  assert.equal(smtpSender(from, 'noreply@example.net'), 'noreply@example.net');
  assert.equal(smtpSender(from, 'api-key'), 'orders@example.org');
  assert.equal(smtpSender(from, 'id@relay.example.net'), 'orders@example.org');
  assert.equal(smtpSender(from), 'orders@example.org');
  assert.throws(() => smtpSender('invalid'));
});
