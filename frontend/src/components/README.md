# Component catalogue

Every shared component is a folder here (`mod.rs`, plus `style.rs` where it has a look). Components take a `Ctx` (text scale, surface, reduced motion, focus, window width),
use only `theme/` tokens, register their focusable parts with `app/focus.rs`, never call the backend and never decide permissions.

| Group | Components |
|---|---|
| Foundations | `icon`, `separator`, `spinner`, `progress`, `avatar`, `badge` |
| Actions | `button` (primary, secondary, danger, ghost, link, tile, icon-only with tooltip) |
| Inputs | `input`, `checkbox`, `switch`, `select` (mouse and touch only), `date_picker` (month grid), `search`, `label` (field with required, help, error), `form` |
| Content | `card` (plain, KPI, hero, inset), `section_header`, `empty_state`, `alert`, `chart` (grouped bars on a canvas), `illustration` (prayer pictures) |
| Data | `data_table` (sortable, row actions, own horizontal scroll), `pagination`, `toolbar`, `tabs`, `breadcrumb` |
| Navigation | `sidebar`, `top_bar` |
| Overlays | `menu`, `dialog`, `drawer`, `toast` (shown through `layouts/overlay_host`, which traps focus) |

Not yet built (not needed by a screen so far): tooltip as its own component, popover, accordion, stepper, command palette, rich text, file upload dropzone, data grid with cell editing.
