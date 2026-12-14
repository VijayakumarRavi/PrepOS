import { smtpSender } from './sender.ts';
import { connect, type Env } from './core.ts';

type Message = { from: string; to: string; subject: string; html: string; id: string };

function escape(value: string) {
  return value
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;');
}
const money = (cents: number) => '₹' + (cents / 100).toFixed(2);

async function smtp(env: Env, mail: Message) {
  const { connect: open } = await import('cloudflare:sockets');
  const port = Number(env.SMTP_PORT || 465);
  let socket = open(
    { hostname: env.SMTP_HOST, port },
    { allowHalfOpen: false, secureTransport: port === 587 ? 'starttls' : 'on' },
  );
  const timeout = setTimeout(() => void socket.close().catch(() => {}), 15000);
  let reader = socket.readable.getReader();
  let writer = socket.writable.getWriter();
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  let pending = '';
  async function expect(code: number, command?: string) {
    if (command) await writer.write(encoder.encode(command + '\r\n'));
    for (;;) {
      while (!pending.includes('\r\n')) {
        const chunk = await reader.read();
        if (chunk.done || pending.length > 16384) throw Error('Incomplete SMTP reply');
        pending += decoder.decode(chunk.value);
      }
      const end = pending.indexOf('\r\n');
      const line = pending.slice(0, end);
      pending = pending.slice(end + 2);
      if (!line.startsWith(String(code))) throw Error('SMTP rejected message');
      if (line[3] !== '-') return;
    }
  }
  try {
    await expect(220);
    await expect(250, 'EHLO prepos');
    if (port === 587) {
      await expect(220, 'STARTTLS');
      reader.releaseLock();
      writer.releaseLock();
      pending = '';
      socket = socket.startTls();
      reader = socket.readable.getReader();
      writer = socket.writable.getWriter();
      await expect(250, 'EHLO prepos');
    }
    if (env.SMTP_USERNAME) {
      const auth = Buffer.from('\0' + env.SMTP_USERNAME + '\0' + env.SMTP_PASSWORD).toString('base64');
      await expect(235, 'AUTH PLAIN ' + auth);
    }
    await expect(250, 'MAIL FROM:<' + mail.from + '>');
    await expect(250, 'RCPT TO:<' + mail.to + '>');
    await expect(354, 'DATA');
    const body = Buffer.from(mail.html)
      .toString('base64')
      .match(/.{1,76}/g)!
      .join('\r\n');
    await expect(
      250,
      [
        'From: PrepOS <' + mail.from + '>',
        'To: ' + mail.to,
        'Subject: ' + mail.subject,
        'Message-ID: <' + mail.id + '@' + mail.from.split('@')[1] + '>',
        'Date: ' + new Date().toUTCString(),
        'MIME-Version: 1.0',
        'Content-Type: text/html; charset=UTF-8',
        'Content-Transfer-Encoding: base64',
        '',
        body,
        '.',
      ].join('\r\n'),
    );
  } finally {
    clearTimeout(timeout);
    reader.releaseLock();
    writer.releaseLock();
    await socket.close().catch(() => {});
  }
}

async function deliver(env: Env, mail: Message) {
  if (
    ![mail.from, mail.to].every((address) => /^[^\s<>@]+@[^\s<>@]+$/.test(address)) ||
    /[\r\n]/.test(mail.subject)
  ) {
    throw Error('Invalid email address or subject');
  }
  const { from, to, subject, html, id } = mail;
  const key = env.RESEND_API_KEY || env.BREVO_API_KEY;
  if (!key) return smtp(env, mail);
  const resend = !!env.RESEND_API_KEY;
  const headers = new Headers({ 'Content-Type': 'application/json' });
  if (resend) {
    headers.set('Authorization', 'Bearer ' + key);
    headers.set('Idempotency-Key', id);
  } else headers.set('api-key', key);
  const response = await fetch(
    resend ? 'https://api.resend.com/emails' : 'https://api.brevo.com/v3/smtp/email',
    {
      method: 'POST',
      headers,
      redirect: 'error',
      signal: AbortSignal.timeout(10000),
      body: JSON.stringify(
        resend
          ? { from, to: [to], subject, html }
          : { sender: { email: from }, to: [{ email: to }], subject, htmlContent: html },
      ),
    },
  );
  await response.body?.cancel();
  if (!response.ok) throw Error('Invoice delivery failed');
}

// Lease one due invoice per call. A crashed worker leaves a retryable job without holding a DB lock during SMTP.
export async function drainMail(env: Env) {
  if (!env.SMTP_FROM || !(env.SMTP_HOST || env.RESEND_API_KEY || env.BREVO_API_KEY)) return;
  const db = await connect(env);
  try {
    const {
      rows: [job],
    } = await db.query(`UPDATE mail_outbox SET attempts=attempts+1,
      available_at=now()+interval '1 minute'*least(60,power(2,least(attempts,6)))
      WHERE id=(SELECT id FROM mail_outbox WHERE available_at<=now() AND payload ? 'invoice_order_id'
        AND (expires_at IS NULL OR expires_at>now()) ORDER BY available_at,id LIMIT 1 FOR UPDATE SKIP LOCKED)
      RETURNING id,payload->>'invoice_order_id' AS order_id`);
    if (!job) return;
    const {
      rows: [o],
    } = await db.query("SELECT * FROM orders WHERE id=$1 AND status='delivered'", [job.order_id]);
    if (!o) throw Error('Missing delivered order');
    const { rows } = await db.query('SELECT * FROM order_items WHERE order_id=$1', [job.order_id]);
    const lines = rows.map((line) => {
      const names = [
        line.item_name,
        line.variant_name,
        ...line.addons_json.map((a: { name: string }) => a.name),
      ];
      return (
        '<li>' +
        line.quantity +
        ' × ' +
        escape(names.join(', ')) +
        ' — ' +
        money(line.line_total_cents) +
        '</li>'
      );
    });
    const html = [
      '<h1>Invoice ' + escape(o.order_number) + '</h1>',
      '<p>' +
        escape(o.customer_name) +
        '<br>' +
        escape([o.address_details, o.delivery_address].filter(Boolean).join(', ')) +
        '</p>',
      '<p>Delivered ' + o.delivered_at.toISOString() + '</p><ul>' + lines.join('') + '</ul>',
      '<p>Subtotal ' +
        money(o.subtotal_cents) +
        '<br>Discount ' +
        money(o.discount_cents) +
        '<br>Packaging ' +
        money(o.packaging_fee_cents),
      '<br>Delivery ' + money(o.delivery_fee_cents) + '<br>Tax ' + money(o.tax_cents) + '</p>',
      '<strong>Total ' +
        money(o.total_cents) +
        '</strong><p>' +
        escape(o.payment_method) +
        ' · ' +
        escape(o.payment_status) +
        '</p>',
      '<a href="' + escape(env.PUBLIC_APP_URL) + '/orders/' + o.id + '">View order</a>',
    ].join('');
    const from = smtpSender(env.SMTP_FROM, env.RESEND_API_KEY || env.BREVO_API_KEY ? undefined : env.SMTP_USERNAME);
    await deliver(env, {
      id: o.id,
      from,
      to: o.customer_email,
      subject: 'PrepOS invoice ' + o.order_number,
      html,
    });
    await db.query('DELETE FROM mail_outbox WHERE id=$1', [job.id]);
  } catch {
    console.error({ event: 'invoice_delivery_failed' });
  } finally {
    await db.end();
  }
}
