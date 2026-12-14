import { z } from 'zod';

// Mailbox SMTP accounts often prohibit sending as a different address.
// Keep the configured sender for relay credentials and non-SMTP providers.
export function smtpSender(from: string, username?: string) {
  const configured = z.email().parse((from.match(/<([^<>]+)>/)?.[1] ?? from).trim());
  const mailbox = z.email().safeParse(username?.trim());
  if (!mailbox.success) return configured;
  const [name, domain] = mailbox.data.toLowerCase().split('@');
  if (domain === configured.toLowerCase().split('@')[1] || /^(no-?reply|notifications?|mailer)$/.test(name)) {
    return mailbox.data;
  }
  return configured;
}
