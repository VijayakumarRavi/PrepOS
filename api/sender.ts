import { z } from 'zod';

// Supabase and invoice SMTP both need the envelope address, without a display name.
export function smtpSender(from: string) {
  if (/[\r\n]/.test(from)) throw Error('Invalid SMTP_FROM');
  const value = from.trim();
  const address = value.match(/^[^<>]*<([^<>]+)>$/)?.[1] ?? value;
  const parsed = z.email().safeParse(address.trim());
  if (!parsed.success) throw Error('Set SMTP_FROM to one authorized sender address');
  return parsed.data;
}
