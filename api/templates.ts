type Mail = {
  subject: string;
  title: string;
  body: string;
  action?: string;
  url?: string;
  note: string;
};

const ignore = 'If you didn’t request this, you can safely ignore this email.';
const security = 'If you don’t recognize this change, reset your password and review your sign-in methods right away.';
const notices = {
  password_changed: 'Your password was changed',
  email_changed: 'Your email address was changed',
  phone_changed: 'Your phone number was changed',
  mfa_factor_enrolled: 'Two-step verification was added',
  mfa_factor_unenrolled: 'A verification method was removed',
  identity_linked: 'A sign-in method was linked',
  identity_unlinked: 'A sign-in method was unlinked',
};

const messages: Record<string, Mail> = {
  confirmation: {
    subject: 'Confirm your PrepOS email', title: 'Welcome to PrepOS',
    body: 'Confirm your email address to finish setting up your account. Then you can order a meal and follow it from our kitchen to your door.',
    action: 'Confirm email address', url: '{{ .SiteURL }}/auth/verify-email?token_hash={{ .TokenHash }}',
    note: 'If you didn’t create a PrepOS account, you can safely ignore this email.',
  },
  recovery: {
    subject: 'Reset your PrepOS password', title: 'Reset your password',
    body: 'We received a request to reset your PrepOS password. Use this private, single-use link to choose a new one.',
    action: 'Choose a new password', url: '{{ .SiteURL }}/auth/reset-password?token_hash={{ .TokenHash }}',
    note: 'Didn’t request a reset? Ignore this email. Your password will stay the same.',
  },
  magic_link: {
    subject: 'Your PrepOS sign-in link', title: 'Welcome back',
    body: 'Use this private link to sign in to PrepOS. Please don’t forward it to anyone.',
    action: 'Sign in to PrepOS', note: ignore,
  },
  invite: {
    subject: 'You’re invited to PrepOS', title: 'Join PrepOS',
    body: 'You’ve been invited to join PrepOS. Accept your invitation to set up your account.',
    action: 'Accept invitation', note: 'If you weren’t expecting an invitation, you can ignore this email.',
  },
  email_change: {
    subject: 'Confirm your PrepOS email change', title: 'Confirm your email change',
    body: 'We received a request to change the email address on your PrepOS account.',
    action: 'Confirm email change', note: 'If you didn’t request this change, leave the link unopened and review your account security.',
  },
  reauthentication: {
    subject: 'Your PrepOS verification code', title: 'Verify it’s you',
    body: 'Enter this code in PrepOS to confirm your request. Never share it with anyone.', note: ignore,
  },
};
for (const [name, title] of Object.entries(notices)) {
  messages[name + '_notification'] = {
    subject: 'PrepOS · ' + title, title,
    body: 'We’re letting you know about a security change to your PrepOS account. If you made this change, you’re all set.',
    note: security,
  };
}

function render(name: string, mail: Mail) {
  const action = mail.action
    ? `<table role="presentation" cellspacing="0" cellpadding="0"><tr><td bgcolor="#b73b12" style="border-radius:10px">
<a style="display:inline-block;padding:15px 23px;color:#ffffff;font:bold 16px Arial,sans-serif;text-decoration:none" href="${mail.url ?? '{{ .ConfirmationURL }}'}">${mail.action} &nbsp;→</a>
</td></tr></table>`
    : name === 'reauthentication'
      ? '<p style="font:bold 28px monospace;letter-spacing:5px;color:#153f31">{{ .Token }}</p>'
      : '';
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>${mail.subject}</title></head>
<body style="margin:0;background:#fff9ef">
<div style="display:none;max-height:0;overflow:hidden">${mail.body}</div>
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" bgcolor="#fff9ef">
<tr><td align="center" style="padding:32px 14px">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="max-width:540px;border:1px solid #e5dfd0;border-radius:18px;background:#ffffff">
<tr><td bgcolor="#153f31" style="padding:21px 26px;border-radius:17px 17px 0 0">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0"><tr>
<td style="color:#fff9ef;font:bold 30px Georgia,serif;letter-spacing:-1px">PrepOS<span style="color:#ff9768">.</span></td>
<td align="right" style="color:#fff9ef;font:bold 11px Arial,sans-serif;letter-spacing:1.6px">BENGALURU</td>
</tr></table></td></tr>
<tr><td style="padding:30px 26px 24px;color:#32483e;font:16px/25px Arial,sans-serif">
<h1 style="margin:0 0 14px;color:#153f31;font:bold 30px/36px Georgia,serif">${mail.title}</h1>
<p style="margin:0 0 24px">${mail.body}</p>
${action}
<p style="border-top:1px solid #e7e4da;padding-top:20px;margin:26px 0 0;color:#52645a;font-size:14px;line-height:21px">${mail.note}</p>
</td></tr></table>
<p style="font:13px/20px Arial,sans-serif;color:#52645a;margin:20px 0">PrepOS &nbsp;·&nbsp; Homestyle meals in Bengaluru</p>
</td></tr></table></body></html>\n`;
}

export const mailSettings: Record<string, string> = {};
for (const [name, mail] of Object.entries(messages)) {
  mailSettings['mailer_subjects_' + name] = mail.subject;
  mailSettings['mailer_templates_' + name + '_content'] = render(name, mail);
}
