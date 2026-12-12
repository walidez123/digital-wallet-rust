/* ============================================================
   DW DESIGN DEMO — showcase wiring (js/demo.js)
   ------------------------------------------------------------
   Demo-page-only behavior: theme/mode switcher in the header,
   live token table, and small interactive demos (search +
   filter for transactions, wallet-card sync, donut updates,
   auth form checks). Reusable component behavior lives in
   js/components/*.js — this file should never be shipped
   to a real page.
   ============================================================ */
(function () {
  'use strict';
  var root = document.documentElement;
  var PREFS_KEY = 'dw-components-demo-prefs';
  var state = { theme: 'midnight', mode: 'dark' };
  try {
    var saved = JSON.parse(localStorage.getItem(PREFS_KEY) || '{}');
    if (['oasis', 'midnight', 'pearl'].indexOf(saved.theme) > -1) state.theme = saved.theme;
    if (saved.mode === 'dark' || saved.mode === 'light') state.mode = saved.mode;
  } catch (e) {}
  function savePrefs() {
    try { localStorage.setItem(PREFS_KEY, JSON.stringify(state)); } catch (e) {}
  }
  function $(id) { return document.getElementById(id); }

  /* ---------- Theme / mode ---------- */
  var TOKEN_NAMES = ['--bg', '--surface', '--surface-2', '--ink', '--muted', '--line',
    '--primary', '--primary-ink', '--accent', '--accent-text', '--success', '--danger',
    '--wallet-1', '--wallet-2', '--wallet-accent', '--bar'];
  function renderTokens() {
    var cs = getComputedStyle(root);
    $('tokenSwatches').innerHTML = TOKEN_NAMES.map(function (name) {
      var value = cs.getPropertyValue(name).trim();
      return '<div class="demo-swatch">' +
        '<div class="demo-swatch-color" style="background:var(' + name + ')"></div>' +
        '<div class="demo-swatch-meta"><strong>' + name + '</strong><span>' + value + '</span></div></div>';
    }).join('');
  }
  function applyModeUI() {
    var dark = state.mode === 'dark';
    $('modeIconDemo').setAttribute('href', dark ? '#i-sun' : '#i-moon');
    $('modeTextDemo').textContent = dark ? 'Light' : 'Dark';
    $('modeBtnDemo').setAttribute('aria-label', dark ? 'Switch to light mode' : 'Switch to dark mode');
    var pref = $('demoDarkPref');
    if (pref) pref.checked = dark;
  }
  function applyThemeMode() {
    root.dataset.theme = state.theme;
    root.dataset.mode = state.mode;
    applyModeUI();
    renderTokens();
  }
  document.querySelectorAll('#themeSeg button').forEach(function (b) {
    b.setAttribute('aria-pressed', b.getAttribute('data-value') === state.theme ? 'true' : 'false');
  });
  $('themeSeg').addEventListener('dw:change', function (e) {
    state.theme = e.detail.value;
    applyThemeMode();
    savePrefs();
  });
  $('modeBtnDemo').addEventListener('click', function () {
    state.mode = state.mode === 'dark' ? 'light' : 'dark';
    applyThemeMode();
    savePrefs();
  });
  $('demoDarkPref').addEventListener('change', function () {
    state.mode = this.checked ? 'dark' : 'light';
    applyThemeMode();
    savePrefs();
  });

  /* ---------- Feedback triggers ---------- */
  $('btnToastDemo').addEventListener('click', function () {
    DW.toast.show('Sent EGP 500 to Ahmed Samy.');
  });
  $('btnTopProgressDemo').addEventListener('click', function () {
    DW.topProgress.run(1000);
  });
  $('btnSkeletonDemo').addEventListener('click', function () {
    DW.skeleton.replay($('skeletonStage'), 1500);
  });
  $('btnProgressDemo').addEventListener('click', function () {
    var track = $('demoGoalBar');
    DW.progress.animate(track, 0);
    $('demoGoalPct').textContent = '0%';
    setTimeout(function () {
      DW.progress.animate(track, 72);
      $('demoGoalPct').textContent = '72%';
    }, 380);
  });

  /* ---------- Wallet card selection sync ---------- */
  $('miniCardGroup').addEventListener('dw:change', function (e) {
    var last4 = e.detail.value || '4021';
    $('demoCardNumber').textContent = '•••• •••• •••• ' + last4;
    $('demoCardType').textContent = last4 === '4021' ? 'Mastercard' : 'Visa';
  });

  /* ---------- Transactions: search + filter ---------- */
  var txFilter = 'all';
  function applyTxFilters() {
    var q = $('demoSearch').value.trim().toLowerCase();
    var visible = 0;
    document.querySelectorAll('#demoTxList .dw-tx').forEach(function (row) {
      var showType = txFilter === 'all' || row.getAttribute('data-type') === txFilter;
      var showQuery = !q || row.textContent.toLowerCase().indexOf(q) !== -1;
      var show = showType && showQuery;
      row.classList.toggle('is-hidden', !show);
      if (show) visible++;
    });
    $('demoTxEmpty').classList.toggle('is-hidden', visible > 0);
  }
  $('txFilterSeg').addEventListener('dw:change', function (e) {
    txFilter = e.detail.value;
    applyTxFilters();
  });
  $('demoSearch').addEventListener('input', applyTxFilters);

  /* ---------- Donut demo updates ---------- */
  var demoWallet = 24850.75, demoFund = 13600;
  $('btnDonutAdd').addEventListener('click', function () {
    demoWallet += 500;
    var box = $('demoDonut');
    DW.donut.set(box, demoWallet, demoFund);
    $('demoWalletAmt').textContent = DW.forms.formatMoney(demoWallet);
    DW.toast.show('Added ' + DW.forms.formatMoney(500) + ' to the wallet balance (demo).');
  });

  /* ---------- Notifications (header bell + page list) ---------- */
  DW.notifications.init([
    { icon: 'i-receive', tone: 'in', title: 'Salary received', body: 'Your salary of EGP 12,500 was deposited.', time: '2h ago', unread: true },
    { icon: 'i-plus', tone: '', title: 'Holiday fund', body: 'You are getting closer to your EGP 20,000 goal.', time: '1d ago', unread: true },
    { icon: 'i-card', tone: 'out', title: 'Card payment', body: 'EGP 842 was paid with your main card ending 4021.', time: '1d ago', unread: true },
    { icon: 'i-bell', tone: '', title: 'Security alert', body: 'A new sign-in was detected on this device.', time: '3d ago', unread: false }
  ]);

  /* ---------- Auth demo form ---------- */
  $('demoLoginForm').addEventListener('submit', function (e) {
    e.preventDefault();
    var err = $('demoLoginError');
    err.classList.remove('show');
    if (!DW.forms.validEmail($('demoLoginEmail').value)) {
      err.textContent = 'Enter a valid email address.';
      err.classList.add('show');
      return;
    }
    if ($('demoLoginPassword').value.length < 6) {
      err.textContent = 'Password is too short.';
      err.classList.add('show');
      return;
    }
    DW.toast.show('Welcome back, Sara. (demo sign-in)');
  });
  $('demoOtpRow').addEventListener('dw:change', function (e) {
    $('demoOtpBtn').disabled = e.detail.code.length !== 6;
    $('otpOutput').textContent = e.detail.code.length === 6 ? 'Code: ' + e.detail.code : 'Enter the 6-digit code';
  });
  $('demoOtpBtn').addEventListener('click', function () {
    DW.toast.show('Email verified (demo).');
    DW.forms.clearOtp($('demoOtpRow'));
    $('demoOtpBtn').disabled = true;
    $('otpOutput').textContent = 'Enter the 6-digit code';
  });

  /* ---------- Init ---------- */
  applyThemeMode();
  renderTokens();
})();
