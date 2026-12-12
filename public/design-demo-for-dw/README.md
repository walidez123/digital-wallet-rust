# Design Demo for DW — reusable component library

The current Sahl wallet design, split into reusable components. Each
component lives in its own CSS file (and JS file where it has behavior)
with a **usage documentation comment at the top of the file**. Open
`index.html` to see every component live.

## Structure

```
css/
  tokens.css                  foundation: theme tokens (3 themes × light/dark) + base
  components/
    buttons.css               primary/ghost/icon/mode buttons
    forms.css                 fields, inputs, amount, search, password toggle
    segmented.css             segmented controls + filter pills
    badges.css                badges, pills, avatar, brand, swatches
    panels.css                content panels, stat tiles, summary rows
    feedback.css              spinner, progress bars, skeleton, toast
    wallet-card.css           credit-card surface + selectable mini cards
    quick-actions.css         action tile grid
    charts.css                7-day bar chart + tooltip
    donut.css                 snapshot donut + legend
    transactions.css          activity list rows
    header.css                black top navbar (wordmark/search/icons/user)
    notifications.css         bell badge + dropdown panel + items
    navigation.css            sidebar links + mobile bottom bar
    switches.css              toggle switches + preference rows
    auth.css                  page/auth scaffolding, OTP inputs, success state
  demo.css                    showcase-page chrome only (not part of the library)
js/
  components/
    toast.js                  DW.toast.show()
    progress.js               DW.topProgress / DW.progress (+ [data-dw-progress] auto)
    skeleton.js               DW.skeleton.replay(stage, ms)
    segmented.js              [data-dw-segmented] auto-init → dw:change
    selectable.js             [data-dw-selectable-group] auto-init → dw:change
    forms.js                  DW.forms.* + password toggles + OTP auto-init
    chart.js                  [data-dw-chart] auto-init (hover/tooltip/keys)
    donut.js                  [data-dw-donut] auto-init, DW.donut.set()
    notifications.js          DW.notifications.init(items) / add() / markAll()
  demo.js                     showcase wiring only (theme switcher, tokens table, demos)
```

## Using components on a page

```html
<link rel="stylesheet" href="css/tokens.css">
<link rel="stylesheet" href="css/components/buttons.css">
<link rel="stylesheet" href="css/components/forms.css">
<!-- …only the components you use… -->
<script src="js/components/toast.js"></script>
<script src="js/components/forms.js"></script>
<!-- … -->

<html data-theme="midnight" data-mode="dark">
```

Each file's header comment documents its classes, variants, markup
contract, and JS API. Components depend only on `tokens.css` variables
and use logical CSS properties, so they flip correctly in RTL.
Flat colors only — no gradients anywhere.

## Notes

- Midnight dark is the flagship theme (Thndr-inspired); Oasis and Pearl
  restyle every component from tokens alone.
- The wallet app built on this design lives in
  `public/wallet-themes-demo.html` (single-file demo with profile,
  notifications, login/register/reset/verify pages).
