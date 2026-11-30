# Requirements

Personal Ibadah Record: a salah (five daily prayers) and sadaqah tracker, as an Iced + Rust web application with a Rust gateway and Turso storage,
open source (MIT). Decisions: `docs/adr/`.

## Screens (docs required by `frontend/admin-panel-layout.md` section 11)

All signed-in screens use the locked layout (`frontend/src/layouts/shell.rs`): sidebar (a menu drawer below the breakpoint), top bar with the user chip,
scrolling content area, shared components only.

| Screen | Route | Permission | Components | Main actions | Data | Empty / loading / error |
|---|---|---|---|---|---|---|
| Dashboard | `/` | none | hero card, KPI cards, prayer cards, chart, select | choose year, pace per prayer, add first day | metrics `overview`, `years`, `yearly_trend` | empty state with "Add your first day"; spinner; problem+json banner |
| Daily records | `/daily` | `records.manage` | tabs, calendar, data table, query UI, menu, dialog | add, edit, delete, search, filter, sort, export | query `prayers`, saved queries, export | "Nothing here yet"/"No results"; spinner; alert |
| Add or edit a day | `/daily/new` | `records.manage` | calendar, checkbox, input, form | save (versioned), delete | `prayer-records` with `If-Match` | reload notice on 412 |
| Sadaqah plan | `/sadaqah` | `records.manage` | KPI cards, query UI, drawer form, dialog | add, edit, delete, export | query `sadaqah`, metric `sadaqah_summary` | as above |
| Import and export | `/transfer` | `data.import_export` | select, button, alert, badge, dialog | template, preview, commit, downloads, delete my records | imports, exports, jobs | preview errors in words |
| Settings | `/settings` | `settings.manage` | form card, select, switch, input | save | `settings` | field errors |
| My profile | `/profile` | none | avatar, badge, input, alert | change password, two-step on/off, recovery codes | `me`, `me/password`, `me/mfa/*` | field errors |
| People | `/admin/people` | `users.manage` | query UI, data table, avatar, badge, drawer, menu, dialog | add, change role/access, reset password, erase | query `users`, `users` | as above |
| Roles | `/admin/roles` | `users.manage` | cards, badges | read only | `roles` | spinner |
| Security | `/admin/security` | `users.manage` | KPI cards, alert | read only (fixed rules explained) | `security` | spinner |
| Change log | `/admin/change-log` | `audit.read` | query UI, select, input | filter by record type and number | query `change_log` | as above |
| Audit log | `/admin/audit-log` | `audit.read` | query UI, inputs, select | filter, export CSV | query `audit_log` | as above |
| Backups | `/admin/backups` | `backup.manage` | list, dialog, alert | make, download, restore | `backups` | empty state; spinner |

Public bundle: Sign in, first-run Set-up, Second step (TOTP or recovery code), Privacy notice, Terms of use, Cookie notice.

## Fixed rules
24-hour hard session limit; 20-minute idle timeout (with a 60-second warning); five failed sign-ins lock for 15 minutes (15 in a day lock for a day); records are kept until their owner deletes them.

## Open items
Passkeys, step-up verification, a password-reset command, encryption of the database and backups, a real-screen-reader check and phone testing are not done (`docs/honest-status.md`).
